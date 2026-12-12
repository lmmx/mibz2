#![forbid(unsafe_code)]
#![allow(dead_code)]
mod alarm_clock;
mod burst;
mod cursor;
mod enclosure;
mod erase;
mod last;
mod suspect;
mod tape;
use cursor::Cursor;
use enclosure::Cover;

use tape::Tape;
mod lap;
mod lift;
use lift::{Basis, Scratch};
use mibz2::Kernels;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
#[derive(Clone)]
struct Item {
    t: Tape,
    f: Basis,
    d: Tape,
    c: Cursor,
    crc: u32,
    end: Option<u32>,
    flags: [Vec<u32>; 5],
}
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let mut from = 0;
        for e in batch {
            match mode {
                0 => {
                    e.f.find(tmp, k).unwrap();
                    e.f.expand(&tmp.cuts, &mut self.out, from);
                }
                1 => e.c.direct_into(&e.d, &mut self.out, from),
                2 => {
                    assert!(suspect::find(&e.t, &e.flags[mode - 2], &mut tmp.cuts));
                    burst::expand(&e.t, &tmp.cuts, &mut self.out, from);
                }
                3 | 6 => assert!(alarm_clock::write::<true, true>(
                    &e.t,
                    &e.flags[mode - 2],
                    &mut self.out,
                    from
                )),
                4 => assert!(alarm_clock::write::<false, true>(
                    &e.t,
                    &e.flags[2],
                    &mut self.out,
                    from
                )),
                5 => assert!(alarm_clock::write::<false, false>(
                    &e.t,
                    &e.flags[3],
                    &mut self.out,
                    from
                )),
                _ => unreachable!(),
            }
            assert_eq!(mibz2::crc::crc32(&self.out[from..], k), e.crc);
            from = self.out.len();
            self.ends.push(from);
        }
    }
}
include!("service.rs");
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let k = Kernels::detect();
    let mut items = vec![];
    let mut ends = vec![];
    let cnt = std::cell::Cell::new(0);
    let mut ledger = [0; 14];
    let mut durations = [Duration::ZERO; 5];
    let mut l = vec![];
    let mut cv = Cover::default();
    lap::scan(
        &data,
        |b| {
            mibz2::mtf::mtf(b, &mut l, &mut [0; 256], k).unwrap();
            let v = suspect::runs(&l);
            let start = Instant::now();
            let (x, rows, _) = suspect::reference(&l, b.orig_ptr as usize);
            durations[0] += start.elapsed();
            let start = Instant::now();
            let t = Tape::from(&x, 2, b.crc);
            durations[1] += start.elapsed();
            let start = Instant::now();
            let mut position = vec![u32::MAX; rows.len()];
            let mut p = 0;
            for (i, &op) in t.ops.iter().enumerate() {
                let end = p + (op & 63) as usize;
                for (lane, &q) in rows[p..end].iter().enumerate() {
                    assert_eq!(position[q as usize], u32::MAX);
                    position[q as usize] = i as u32 * 32 + lane as u32;
                }
                p = end;
            }
            durations[2] += start.elapsed();
            let mut start_sites = |g, j, charge| {
                let start = Instant::now();
                cv.fill(g, j, v.iter().copied());
                let mut wires = vec![];
                last::replay(&cv, v.iter().copied(), |l, h| wires.push((l, h)));
                if charge {
                    durations[3] += start.elapsed();
                }
                let start = Instant::now();
                let mut list = vec![];
                for (l, h) in wires {
                    list.extend_from_slice(&position[l as usize..h as usize]);
                }
                list.sort_unstable();
                if charge {
                    durations[4] += start.elapsed();
                }
                list
            };
            let q = start_sites(128, 8192, true);
            let cheap = start_sites(1024, u32::MAX, false);
            let mut flags: Vec<_> = q.iter().map(|x| x >> 5).collect();
            flags.dedup();
            suspect::confirm(&t, &flags, &x.bytes);
            let mut exact = vec![];
            assert!(suspect::find(&t, &flags, &mut exact));
            let ahead = alarm_clock::diagnose(&t, &q);
            let flags = [flags, q, ahead, exact, cheap];
            let f = Basis::from_book(&erase::Book::make(&x, 8, 8));
            let mut d = t.clone();
            let c = Cursor::attach(&mut d, &Cursor::classify(&x.bytes));
            for (v, cost) in ledger.iter_mut().zip([
                t.n,
                t.pool.len(),
                t.ops.len(),
                f.bytes(),
                d.pool.len() + 4 * d.ops.len() + c.stops.len() * 8,
                flags[0].len(),
                flags[1].len(),
                flags[2].len(),
                flags[3].len(),
                flags[4].len(),
                v.len(),
                std::mem::size_of::<Tape>() + std::mem::size_of::<Vec<u32>>(),
                t.pool.capacity() + t.ops.capacity() * 4 + flags[1].capacity() * 4,
                c.stops.len(),
            ]) {
                *v += cost;
            }
            items.push(Item {
                t,
                f,
                d,
                c,
                flags,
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
    eprintln!("one x1 n,guarded raw,ops,F,D,flags R Q3 ahead exact cheap,runs,headers,capacity Q3,counts {ledger:?}");
    eprintln!("single diagnostic sums from maximal runs and L: dense reference, tape, reverse ranks, Q3 transfer, map via dense reverse and sort {durations:?}");
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..7 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 20261212u64;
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
