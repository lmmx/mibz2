#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod keep;
mod lap;
mod perms;
mod sealroute;
mod tape;
use cursor::Cursor;
use mibz2::Kernels;
use sealroute::Path;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    p: Path,
    crc: u32,
    end: Option<u32>,
}
#[derive(Default)]
struct Scratch {
    buf: Vec<u64>,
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
            let out = &mut self.out;
            let stop = if mode == 0 {
                keep::retained(&e.t, &e.c, out, from)
            } else {
                e.p.play(mode, out, from, &mut tmp.buf).unwrap()
            };
            assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            from = stop;
            self.ends.push(stop);
        }
    }
}
include!("service.rs");
fn exposure(items: &[Item], mode: usize, w: usize, a: &Arena, mut lens: Vec<usize>) {
    let mut init = 0usize;
    let mut trunc = 0usize;
    let mut groups = 0;
    let mut at = 0;
    let mut charge = 0;
    let retain = true;
    let guard = 32;
    while at < items.len() {
        let slot = if w == 0 {
            0
        } else {
            2 * (groups % w) + (groups / w) % 2
        };
        let size = &mut lens[slot];
        let mut m = 0;
        let mut used = 0;
        while at < items.len() && (m == 0 || m < 450000) {
            let e = &items[at];
            at += 1;
            m += e.t.n;
            let mut need = used + e.t.n + guard;
            if !retain || *size < need {
                init += need.saturating_sub(*size);
                trunc += (*size).saturating_sub(need);
                *size = need;
            }
            for &(_, p) in &e.c.stops {
                need = need - 1 + e.t.pool[p as usize] as usize;
                if need > *size {
                    init += need - *size;
                    *size = need;
                }
            }
            used = need - guard;
            if !retain {
                trunc += *size - used;
                *size = used;
            }
        }
        charge += used;
        groups += 1;
    }
    assert_eq!(charge, 838800784);
    if w != 0 {
        for i in 0..w {
            if (groups + w - 1 - i) / w % 2 == 1 {
                lens.swap(2 * i, 2 * i + 1);
            }
        }
    }
    let observed: Vec<_> = a.buf.iter().map(|b| b.out.len()).collect();
    assert_eq!(observed, lens);
    let cap: usize = a.buf.iter().map(|b| b.out.capacity()).sum();
    let peak = a.buf.iter().map(|b| b.out.capacity()).max().unwrap();
    eprintln!("usage {mode} {w} {groups} {init} {trunc} {cap} {peak}");
}
fn tally() -> (u64, u64) {
    let st = std::fs::read_to_string("/proc/self/stat").unwrap();
    let mut z = st.rsplit_once(')').unwrap().1.split_whitespace().skip(11);
    let user: u64 = z.next().unwrap().parse().unwrap();
    let sys: u64 = z.next().unwrap().parse().unwrap();
    let all = std::fs::read_to_string("/proc/stat").unwrap();
    let steal = all
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(8)
        .unwrap()
        .parse::<u64>()
        .unwrap();
    (user + sys, steal)
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let wire_body = std::fs::read(&a[4]).unwrap();
    let count_body = std::fs::read(&a[5]).unwrap();
    let (mut wire, mut counts) = (wire_body.as_slice(), count_body.as_slice());
    let mut sizes = [0usize; 4];
    let mut counted = 0usize;
    let mut time = Duration::ZERO;
    let mut baseline = 0;
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            baseline += t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len();
            let mut p = Path::load(&mut wire, &mut counts, items.len(), b.crc);
            p.verify(&l.bytes);
            counted += p.wire();
            for (y, x) in sizes.iter_mut().zip(p.sizes()) {
                *y += x;
            }
            let stamp = Instant::now();
            p.prepare();
            time += stamp.elapsed();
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
    assert_eq!(counted, wire_body.len() + count_body.len());
    assert!(wire.is_empty() && counts.is_empty());
    eprintln!("wire {counted} supplied {sizes:?} all preparations together {time:?}");
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..=8 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 2026121222u64;
    let mut want = None;
    println!("round\tmode\tworkers\tms\tbytes\tfold\twait_ms\tgroups\tcpu_ticks\tsteal_ticks");
    let rounds: usize = a[3].parse().unwrap();
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (mode, w, a) in &mut jobs {
            let before = if r == rounds {
                a.buf.iter().map(|b| b.out.len()).collect()
            } else {
                vec![]
            };
            let (ct, st) = tally();
            let start = Instant::now();
            let (n, s, wait, g) = a.run(
                &items,
                *mode,
                true,
                *w,
                if r == 0 { Some(&raw) } else { None },
            );
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            let (ct1, st1) = tally();
            if r == rounds {
                exposure(&items, *mode, *w, a, before);
            }
            assert_eq!((n, s, g), (838800784, 2207528678264994632, 933));
            assert_eq!(*want.get_or_insert((n, s)), (n, s));
            if r > 0 {
                println!(
                    "{r}\t{mode}\t{w}\t{elapsed:.4}\t{n}\t{s}\t{:.4}\t{g}\t{}\t{}",
                    wait.as_secs_f64() * 1000.,
                    ct1 - ct,
                    st1 - st
                );
            }
        }
    }
}
