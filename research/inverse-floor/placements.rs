#![forbid(unsafe_code)]
#![allow(dead_code)]
mod chronicle;
mod cursor;
mod keep;
mod lap;
mod place;
mod tape;
use chronicle::{Diary, Protect, Scheme};
use cursor::Cursor;
use mibz2::Kernels;
use place::{Bursts, Housing, Pairs, Scratch, Window, START};
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    f: Housing,
    intervals: [Pairs; 3],
    x: [Bursts; 4],
    crc: u32,
    end: Option<u32>,
}
#[derive(Default)]
struct Loan {
    out: Window,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, tmp: &mut Scratch, k: Kernels) {
        let out = &mut self.out.0;
        self.ends.clear();
        let mut i = START;
        if out.len() < i {
            out.resize(i, 0);
        }
        for e in batch {
            let stop = match mode {
                0 => keep::retained(&e.t, &e.c, out, i),
                1 => e.intervals[0].put_weighted::<false>(&e.f, out, i, tmp, k),
                2 => e.intervals[1].put_weighted::<true>(&e.f, out, i, tmp, k),
                3 => e.intervals[2].put_raw(&e.f, out, i, tmp, k),
                4 => e.x[0].put::<32, true>(&e.f, out, i, tmp, k),
                5 => e.x[1].put::<64, true>(&e.f, out, i, tmp, k),
                6 => e.x[2].put::<128, true>(&e.f, out, i, tmp, k),
                7 => e.x[3].put::<64, false>(&e.f, out, i, tmp, k),
                _ => unreachable!(),
            };
            assert_eq!(mibz2::crc::crc32(&out[i..stop], k), e.crc);
            i = stop;
            self.ends.push(i - START);
        }
    }
}
include!("service.rs");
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
    let source = std::fs::read(&a[4]).unwrap();
    let mut bytes = &source[..];
    let mut ledger = [0usize; 8];
    let mut compiler = [0u128; 2];
    lap::scan(
        &data,
        |b| {
            let diary = Diary::read(&mut bytes);
            let l = lap::Lap::new(b);
            assert!(l.bytes == diary.bytes);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            ledger[0] += t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len();
            let stamp = Instant::now();
            let mask = Protect::build(diary.bytes);
            let s = Scheme::compile(diary.bytes, &diary.act[0], &mask, 16, false);
            compiler[0] += stamp.elapsed().as_nanos();
            let stamp = Instant::now();
            let intervals = [
                Pairs::new::<true, false>(&s),
                Pairs::new::<false, true>(&s),
                Pairs::new::<false, false>(&s),
            ];
            let x = [
                Bursts::new::<32, true>(&s),
                Bursts::new::<64, true>(&s),
                Bursts::new::<128, true>(&s),
                Bursts::new::<64, false>(&s),
            ];
            for (j, y) in intervals.iter().enumerate() {
                ledger[j + 1] += s.seed.len() + y.bytes();
            }
            for (j, y) in x.iter().enumerate() {
                ledger[j + 4] += s.seed.len() + y.bytes();
            }
            let f = Housing::new(s);
            compiler[1] += stamp.elapsed().as_nanos();
            items.push(Item {
                t,
                c,
                f,
                intervals,
                x,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    assert!(bytes.is_empty());
    drop(source);
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    eprintln!(
        "per-copy payload {ledger:?}, compiler ns {compiler:?}, mixed Item {} bytes per block",
        std::mem::size_of::<Item>()
    );
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..8 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 2026121214u64;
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
            assert_eq!(n, raw.len() * 4);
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
