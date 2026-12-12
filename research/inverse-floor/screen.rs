#![forbid(unsafe_code)]
mod lap;
mod tape;
use mibz2::Kernels;
use std::{sync::mpsc::sync_channel, time::Instant};
use tape::Tape;

fn inputs(data: &[u8], copies: usize) -> Vec<Vec<Tape>> {
    let mut ret = vec![vec![]; 3];
    let count = std::cell::Cell::new(0);
    let mut ends = vec![];
    lap::scan(
        data,
        |b| {
            let l = lap::Lap::new(b);
            for (i, arm) in ret.iter_mut().enumerate() {
                let t = Tape::from(&l, i, b.crc);
                let mut v = vec![];
                t.supply(&mut v);
                assert_eq!(v, l.bytes);
                arm.push(t);
            }
            count.set(count.get() + 1);
        },
        |e| {
            ends.push((count.get(), e));
        },
    );
    for (i, arm) in ret.iter_mut().enumerate() {
        for &(n, e) in &ends {
            arm[n - 1].end = Some(e);
        }
        let len = arm.len();
        for _ in 1..copies {
            arm.extend_from_within(..len);
        }
        eprintln!(
            "kind={i} blocks={} header={} pool={} ops={} reserved={}",
            arm.len(),
            std::mem::size_of::<Tape>() * arm.len(),
            arm.iter().map(|t| t.pool.len()).sum::<usize>(),
            arm.iter().map(|t| t.ops.len()).sum::<usize>(),
            arm.iter()
                .map(|t| t.pool.capacity() + t.ops.capacity() * 4)
                .sum::<usize>()
        );
    }
    ret
}

#[derive(Default)]
struct Work {
    rle: Vec<u8>,
    runs: Vec<(u32, u8, u8)>,
    stage: Vec<u8>,
}
impl Work {
    fn render(&mut self, t: &Tape, inplace: bool, out: &mut Vec<u8>, k: Kernels) -> u32 {
        let crc = if inplace {
            t.supply(out);
            mibz2::finish_lap(out, &mut self.runs, &mut self.stage, k).unwrap()
        } else {
            t.supply(&mut self.rle);
            out.clear();
            mibz2::rle::unrle(&self.rle, out, k).unwrap();
            mibz2::crc::crc32(out, k)
        };
        assert_eq!(crc, t.crc);
        crc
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
    work: Vec<Work>,
    buf: Vec<Vec<u8>>,
}
fn mobile<F: FnMut(&Tape, u32, &[u8]) + Send>(
    arena: &mut Arena,
    ts: &[Tape],
    inplace: bool,
    w: usize,
    k: Kernels,
    consume: F,
) {
    // Pass the *only* callable along a ring, after each in-order visit.
    assert!(ts.len() >= w);
    let (mut tx, mut rx): (Vec<_>, Vec<_>) = (0..w).map(|_| sync_channel::<F>(1)).unzip();
    tx[0].send(consume).ok().unwrap();
    tx.rotate_left(1);
    std::thread::scope(|s| {
        for (id, ((work, out), (send, take))) in arena
            .work
            .iter_mut()
            .zip(&mut arena.buf)
            .zip(tx.into_iter().zip(rx.drain(..)))
            .enumerate()
        {
            s.spawn(move || {
                for i in (id..ts.len()).step_by(w) {
                    let t = &ts[i];
                    let crc = work.render(t, inplace, out, k);
                    let mut call = take.recv().unwrap();
                    call(t, crc, out);
                    if i + 1 < ts.len() {
                        send.send(call).ok().unwrap();
                    }
                }
            });
        }
    });
}

impl Arena {
    fn new(w: usize) -> Self {
        Self {
            work: (0..w.max(1)).map(|_| Work::default()).collect(),
            buf: vec![vec![0u8; 900032]; (w * 2).max(1)],
        }
    }
    fn run(
        &mut self,
        ts: &[Tape],
        inplace: bool,
        w: usize,
        reference: Option<&[u8]>,
    ) -> (usize, u64) {
        let k = Kernels::detect();
        let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
        let mut consume = |t: &Tape, crc: u32, bytes: &[u8]| {
            combined = combined.rotate_left(1) ^ crc;
            if let Some(end) = t.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert!(
                    bytes == &raw[p..p + bytes.len()],
                    "mismatch at block starting {total}"
                );
            }
            total += bytes.len();
            sum = fold(sum, std::hint::black_box(bytes));
        };
        if w >= 10 {
            mobile(self, ts, inplace, w - 10, k, consume);
        } else if w == 0 {
            for t in ts {
                let out = &mut self.buf[0];
                let crc = self.work[0].render(t, inplace, out, k);
                consume(t, crc, out);
            }
        } else {
            std::thread::scope(|s| {
                let mut channels = vec![];
                let mut handles = vec![];
                for (id, (work, buffers)) in self
                    .work
                    .iter_mut()
                    .zip(self.buf.chunks_exact_mut(2))
                    .enumerate()
                {
                    let (give, take) = sync_channel::<Vec<u8>>(2);
                    let (send, recv) = sync_channel(2);
                    for b in buffers {
                        give.send(std::mem::take(b)).unwrap();
                    }
                    channels.push((give, recv));
                    let steps = ts.iter().skip(id).step_by(w);
                    handles.push(s.spawn(move || {
                        for t in steps {
                            let mut out = take.recv().unwrap();
                            let crc = work.render(t, inplace, &mut out, k);
                            send.send((crc, out)).unwrap();
                        }
                        // Ownership of both buffers returns at the barrier.
                        [take.recv().unwrap(), take.recv().unwrap()]
                    }));
                }
                for (i, t) in ts.iter().enumerate() {
                    let (give, recv) = &channels[i % w];
                    let (crc, out) = recv.recv().unwrap();
                    consume(t, crc, &out);
                    give.send(out).unwrap();
                }
                for (h, b) in handles.into_iter().zip(self.buf.chunks_exact_mut(2)) {
                    let [x, y] = h.join().unwrap();
                    b[0] = x;
                    b[1] = y;
                }
            });
        }
        assert_eq!(combined, 0);
        (total, sum)
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let copies: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();
    let start = Instant::now();
    let arms = inputs(&data, copies);
    eprintln!(
        "reference generation and pre-RLE checks {:.3}s",
        start.elapsed().as_secs_f64()
    );
    let mut jobs = vec![];
    for i in 0..3 {
        for ip in [true, false] {
            let cell = args.get(5).is_some_and(|x| x == "mobile");
            if cell && ip && i != 2 {
                continue;
            }
            for &w in if cell { &[3, 13, 14][..] } else { &[0, 3][..] } {
                jobs.push((i, ip, w, Arena::new(w % 10)));
            }
        }
    }
    let mut rng = 12012026u64;
    let mut want = None;
    println!("round\tkind\tinplace\tworkers\tms\tbytes\tfold");
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (i, ip, w, a) in &mut jobs {
            let start = Instant::now();
            let got = a.run(&arms[*i], *ip, *w, if r == 0 { Some(&raw) } else { None });
            let ms = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(got.0, copies * raw.len());
            assert_eq!(*want.get_or_insert(got), got);
            if r > 0 {
                println!("{r}\t{i}\t{ip}\t{w}\t{ms:.4}\t{}\t{}", got.0, got.1);
            }
        }
    }
}
