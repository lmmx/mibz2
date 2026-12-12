#![forbid(unsafe_code)]
mod cursor;
mod lap;
mod tape;
use cursor::Cursor;
use mibz2::Kernels;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;

#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
}

fn prepare(data: &[u8], copies: usize) -> [Vec<Item>; 4] {
    let mut arms = [vec![], vec![], vec![], vec![]];
    let mut ends = vec![];
    let count = std::cell::Cell::new(0);
    let (mut dense, mut tape, mut classify, mut attach) = (
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
    );
    lap::scan(
        data,
        |b| {
            let begin = Instant::now();
            let l = lap::Lap::new(b);
            dense += begin.elapsed();
            let begin = Instant::now();
            let mut t = Tape::from(&l, 2, b.crc);
            tape += begin.elapsed();
            arms[0].push(Item {
                t: t.clone(),
                c: Cursor::default(),
            });
            let begin = Instant::now();
            let cuts = Cursor::classify(&l.bytes);
            classify += begin.elapsed();
            let begin = Instant::now();
            let c = Cursor::attach(&mut t, &cuts);
            attach += begin.elapsed();
            arms[1].push(Item { t, c });
            for kind in 0..2 {
                let tape = Tape::from(&l, kind, b.crc);
                arms[kind + 2].push(Item {
                    t: tape,
                    c: Cursor::default(),
                });
            }
            count.set(count.get() + 1);
        },
        |e| ends.push((count.get(), e)),
    );
    eprintln!("x1 supply diagnostic dense={dense:?} tape={tape:?} scalar_classify={classify:?} split={attach:?}");
    for (i, a) in arms.iter_mut().enumerate() {
        for &(n, crc) in &ends {
            a[n - 1].t.end = Some(crc);
        }
        let n = a.len();
        for _ in 1..copies {
            a.extend_from_within(..n);
        }
        eprintln!(
            "arm={i} headers={} pool={} ops={} cursors={} capacity={}",
            std::mem::size_of::<Item>() * a.len(),
            a.iter().map(|e| e.t.pool.len()).sum::<usize>(),
            a.iter().map(|e| e.t.ops.len()).sum::<usize>(),
            a.iter().map(|e| e.c.stops.len()).sum::<usize>(),
            a.iter()
                .map(|e| e.t.pool.capacity() + 4 * e.t.ops.capacity() + 8 * e.c.stops.capacity())
                .sum::<usize>()
        );
    }
    arms
}

#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], direct: bool, temp: &mut Vec<u8>, k: Kernels) {
        self.ends.clear();
        if batch.len() == 1 && direct {
            let e = &batch[0];
            e.c.direct(&e.t, &mut self.out);
            assert_eq!(mibz2::crc::crc32(&self.out, k), e.t.crc);
            self.ends.push(self.out.len());
            return;
        }
        self.out.clear();
        for e in batch {
            let from = self.out.len();
            if direct {
                e.c.direct_into(&e.t, &mut self.out, from);
            } else {
                e.t.supply(temp);
                mibz2::rle::unrle(temp, &mut self.out, k).unwrap();
            }
            assert_eq!(mibz2::crc::crc32(&self.out[from..], k), e.t.crc);
            self.ends.push(self.out.len());
        }
    }
}
#[inline(never)]
fn fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}
struct Arena {
    buf: Vec<Loan>,
    tmp: Vec<Vec<u8>>,
}
impl Arena {
    fn new(w: usize) -> Self {
        Self {
            buf: (0..(w * 2).max(1)).map(|_| Loan::default()).collect(),
            tmp: vec![vec![]; w.max(1)],
        }
    }
    fn run(
        &mut self,
        data: &[Item],
        direct: bool,
        group: bool,
        w: usize,
        reference: Option<&[u8]>,
    ) -> (usize, u64, Duration, usize) {
        let k = Kernels::detect();
        let mut groups = vec![];
        let mut i = 0;
        while i < data.len() {
            let mut j = i + 1;
            let mut n = data[i].t.n;
            // Stop immediately after one large block or a full group of runts.
            while group && n < 450000 && j < data.len() {
                n += data[j].t.n;
                j += 1;
            }
            groups.push(&data[i..j]);
            i = j;
        }
        let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
        let mut consume = |batch: &[Item], b: &Loan| {
            let mut from = 0;
            assert_eq!(batch.len(), b.ends.len());
            for (e, &end) in batch.iter().zip(&b.ends) {
                let bytes = &b.out[from..end];
                from = end;
                combined = combined.rotate_left(1) ^ e.t.crc;
                if let Some(end) = e.t.end {
                    assert_eq!(combined, end);
                    combined = 0;
                }
                if let Some(raw) = reference {
                    let p = total % raw.len();
                    assert!(bytes == &raw[p..p + bytes.len()], "mismatch at {total}");
                }
                total += bytes.len();
                sum = fold(sum, std::hint::black_box(bytes));
            }
        };
        let mut wait = Duration::ZERO;
        if w == 0 {
            for &batch in &groups {
                let b = &mut self.buf[0];
                b.render(batch, direct, &mut self.tmp[0], k);
                consume(batch, b);
            }
        } else {
            std::thread::scope(|s| {
                let mut channels = vec![];
                let mut handles = vec![];
                for (id, (temp, loans)) in self
                    .tmp
                    .iter_mut()
                    .zip(self.buf.chunks_exact_mut(2))
                    .enumerate()
                {
                    let (give, take) = sync_channel::<Loan>(2);
                    let (send, recv) = sync_channel(2);
                    for b in loans {
                        give.send(std::mem::take(b)).unwrap();
                    }
                    channels.push((give, recv));
                    let work = groups.iter().skip(id).step_by(w);
                    handles.push(s.spawn(move || {
                        for &batch in work {
                            let mut b = take.recv().unwrap();
                            b.render(batch, direct, temp, k);
                            send.send(b).unwrap();
                        }
                        [take.recv().unwrap(), take.recv().unwrap()]
                    }));
                }
                for (i, &batch) in groups.iter().enumerate() {
                    let (give, recv) = &channels[i % w];
                    let now = Instant::now();
                    let b = recv.recv().unwrap();
                    wait += now.elapsed();
                    consume(batch, &b);
                    give.send(b).unwrap();
                }
                for (h, b) in handles.into_iter().zip(self.buf.chunks_exact_mut(2)) {
                    let [x, y] = h.join().unwrap();
                    b[0] = x;
                    b[1] = y;
                }
            });
        }
        assert_eq!(combined, 0);
        (total, sum, wait, groups.len())
    }
}
fn main() {
    use std::io::{self, BufRead, Write};
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let inputs = prepare(&data, 4);
    assert_eq!(raw.len(), 209700196);
    for a in &inputs {
        assert_eq!(a.len(), 1724);
        assert_eq!(a.iter().map(|e| e.t.n).sum::<usize>(), 838826228);
    }
    let jobs = [
        ('R', 3, false, 9),
        ('B', 2, false, 9),
        ('I', 0, false, 9),
        ('G', 0, true, 9),
        ('C', 1, false, 9),
        ('P', 1, true, 9),
        ('F', 1, true, 5),
        ('S', 1, true, 7),
    ];
    let mut arenas = jobs.map(|(_, _, _, w)| Arena::new(w));
    let mut run = |id: usize, reference: Option<&[u8]>| {
        let (letter, index, group, w) = jobs[id];
        let a = &mut arenas[id];
        let start = Instant::now();
        let (n, sum, wait, count) = a.run(&inputs[index], index == 1, group, w, reference);
        let nanos = start.elapsed().as_nanos();
        assert_eq!((n, sum), (838800784, 2207528678264994632));
        let loans = a.buf.iter().map(|b| b.out.capacity()).sum::<usize>();
        let temp = a.tmp.iter().map(Vec::capacity).sum::<usize>();
        format!(
            "{letter} {nanos} {} {n} {sum} {count} {loans} {temp}",
            wait.as_nanos()
        )
    };
    for id in 0..jobs.len() {
        run(id, Some(&raw));
    }
    for id in 0..jobs.len() {
        run(id, None);
    }
    println!("verified");
    io::stdout().flush().unwrap();
    for line in io::stdin().lock().lines() {
        let request = line.unwrap();
        for arm in request.chars() {
            let id = jobs.iter().position(|j| j.0 == arm).unwrap();
            println!("{}", run(id, None));
        }
        io::stdout().flush().unwrap();
    }
}
