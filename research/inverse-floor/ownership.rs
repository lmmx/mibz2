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

fn prepare(data: &[u8], copies: usize) -> [Vec<Item>; 2] {
    let mut arms = [vec![], vec![]];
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
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let copies: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();
    let arms = prepare(&data, copies);
    let mut jobs = vec![];
    for d in [false, true] {
        for g in [false, true] {
            for w in [0, 3] {
                jobs.push((d, g, w, Arena::new(w)));
            }
        }
    }
    let mut rng = 12012027u64;
    let mut want = None;
    println!("round\tdirect\tgroup\tworkers\tms\tbytes\tfold\twait_ms\tbatches\tloan_capacity\ttemp_capacity");
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (d, g, w, a) in &mut jobs {
            let start = Instant::now();
            let (n, s, wait, b) = a.run(
                &arms[*d as usize],
                *d,
                *g,
                *w,
                if r == 0 { Some(&raw) } else { None },
            );
            let ms = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(n, copies * raw.len());
            assert_eq!(*want.get_or_insert((n, s)), (n, s));
            if r > 0 {
                println!(
                    "{r}\t{d}\t{g}\t{w}\t{ms:.4}\t{n}\t{s}\t{:.4}\t{b}\t{}\t{}",
                    wait.as_secs_f64() * 1000.,
                    a.buf.iter().map(|b| b.out.capacity()).sum::<usize>(),
                    a.tmp.iter().map(Vec::capacity).sum::<usize>()
                );
            }
        }
    }
}
