#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod lap;
mod page;
mod tape;
use cursor::Cursor;
use mibz2::Kernels;
use page::PageTape;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    p: [PageTape; 8],
    crc: u32,
    end: Option<u32>,
}
#[derive(Default)]
struct Scratch;
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, _tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let mut from = 0;
        for e in batch {
            let out = &mut self.out;
            let stop = match mode {
                0 => {
                    e.c.direct_into(&e.t, out, from);
                    out.len()
                }
                1 => e.p[0].play::<16, false, false>(&e.t, out, from),
                2 => e.p[1].play::<16, true, false>(&e.t, out, from),
                3 => e.p[2].play::<32, false, false>(&e.t, out, from),
                4 => e.p[3].play::<32, true, false>(&e.t, out, from),
                5 => e.p[4].play::<64, false, false>(&e.t, out, from),
                6 => e.p[5].play::<64, true, false>(&e.t, out, from),
                7 => e.p[6].play::<128, false, false>(&e.t, out, from),
                8 => e.p[7].play::<128, true, false>(&e.t, out, from),
                9 => e.p[2].play::<32, false, true>(&e.t, out, from),
                10 => e.p[3].play::<32, true, true>(&e.t, out, from),
                _ => unreachable!(),
            };
            assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            from = stop;
            self.ends.push(stop);
        }
    }
}
include!("service.rs");
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let mut cost = [[0usize; 7]; 8];
    let mut time = [Duration::ZERO; 8];
    let mut baseline = 0;
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            baseline += t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len();
            let size = t.pool.len() - 32;
            t.pool.resize(size + 128, 0);
            let p = std::array::from_fn(|i| {
                let w = 16 << (i / 2);
                let stamp = Instant::now();
                let v = if i & 1 == 1 {
                    PageTape::compile::<true>(&t, &c, w as u32)
                } else {
                    PageTape::compile::<false>(&t, &c, w as u32)
                };
                time[i] += stamp.elapsed();
                let n = v.copies.len();
                let g = v.pages.len();
                for (a, b) in cost[i].iter_mut().zip([
                    size + w,
                    n,
                    g,
                    v.joins,
                    n * w,
                    size + w + 4 * n + 8 * g,
                    4 * v.copies.capacity() + 8 * v.pages.capacity() + t.pool.capacity(),
                ]) {
                    *a += b
                }
                v
            });
            items.push(Item {
                t,
                c,
                p,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    eprintln!(
        "D B {baseline}, mixed header {} x 431",
        std::mem::size_of::<Item>()
    );
    eprintln!("mode\tpool\tops\tpages\tjoins\twrite\tB\tallocated\tns");
    for (j, [pool, n, g, joins, write, size, alloc]) in cost.into_iter().enumerate() {
        eprintln!(
            "{}\t{pool}\t{n}\t{g}\t{joins}\t{write}\t{size}\t{alloc}\t{}",
            j + 1,
            time[j].as_nanos()
        );
    }
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..11 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 2026121210u64;
    let mut want = None;
    println!("round\tmode\tworkers\tms\tbytes\tfold\twait_ms\tgroups");
    let rounds: usize = a[3].parse().unwrap();
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (mode, w, a) in &mut jobs {
            let start = Instant::now();
            let (n, s, wait, g) = a.run(
                &items,
                *mode,
                true,
                *w,
                if r == 0 { Some(&raw) } else { None },
            );
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            assert_eq!(n, raw.len() * 4);
            assert_eq!(*want.get_or_insert((n, s)), (n, s));
            if r > 0 {
                println!(
                    "{r}\t{mode}\t{w}\t{elapsed:.4}\t{n}\t{s}\t{:.4}\t{g}",
                    wait.as_secs_f64() * 1000.
                );
            }
        }
    }
}
