#![forbid(unsafe_code)]
#![allow(dead_code)]
mod alarm_clock;
mod cursor;
mod erase;
mod lap;
mod local_program;
mod suspect;
mod tape;
use cursor::Cursor;
use local_program::{Linear, Program, Scratch};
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
    pair: [(Program, Linear); 2],
    crc: u32,
    end: Option<u32>,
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
            let mut computed = None;
            if mode == 0 {
                e.c.direct_into(&e.t, &mut self.out, from);
            } else {
                let (p, f) = &e.pair[(mode - 1) / 4];
                if p.ring() {
                    p.rotate(&mut tmp.aux);
                    self.out.truncate(from);
                    mibz2::rle::unrle(&tmp.aux, &mut self.out, k).unwrap();
                } else {
                    match (mode - 1) % 4 {
                        0 => assert!(alarm_clock::write::<false, true>(
                            &f.tape,
                            &f.alarms,
                            &mut self.out,
                            from
                        )),
                        1 => assert!(p.run::<false, true>(tmp, &mut self.out, from)),
                        2 => assert!(p.run::<true, true>(tmp, &mut self.out, from)),
                        _ => {
                            if from == 0 {
                                assert!(p.run::<false, false>(tmp, &mut self.out, 0));
                                computed = Some(
                                    mibz2::finish_lap(
                                        &mut self.out,
                                        &mut tmp.runs,
                                        &mut tmp.stage,
                                        k,
                                    )
                                    .unwrap(),
                                );
                            } else {
                                let mut v = std::mem::take(&mut tmp.aux);
                                assert!(p.run::<false, false>(tmp, &mut v, 0));
                                computed = Some(
                                    mibz2::finish_lap(&mut v, &mut tmp.runs, &mut tmp.stage, k)
                                        .unwrap(),
                                );
                                self.out.extend_from_slice(&v);
                                tmp.aux = v;
                            }
                        }
                    }
                }
            }
            assert_eq!(
                computed.unwrap_or_else(|| mibz2::crc::crc32(&self.out[from..], k)),
                e.crc
            );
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
    let source = std::fs::read(&a[4]).unwrap();
    let mut pf = source.as_slice();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let mut size = [[0usize; 3]; 2];
    let mut reference = 0;
    let mut elapsed = [[Duration::ZERO; 2]; 2];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            reference += t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len();
            let pair = std::array::from_fn(|i| {
                let timer = Instant::now();
                let p = Program::parse(&mut pf);
                elapsed[i][0] += timer.elapsed();
                let timer = Instant::now();
                let f = p.linear(&l.bytes);
                elapsed[i][1] += timer.elapsed();
                for (a, b) in
                    size[i]
                        .iter_mut()
                        .zip([f.tape.pool.len(), f.tape.ops.len(), f.alarms.len()])
                {
                    *a += b;
                }
                (p, f)
            });
            items.push(Item {
                t,
                c,
                pair,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    assert!(pf.is_empty());
    drop(source);
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    eprintln!("D anchor B {reference}, combined parse and reference linear compile (including raw and all quartet parity) {elapsed:?}");
    eprintln!("k0 then k8 linear pool bytes, ops, alarms count {size:?}");
    eprintln!("actual harness header including D, direct and indirect graph, both linear controls {} x {}",std::mem::size_of::<Item>(),items.len());
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..9 {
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
