#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod erase;
mod graph;
mod lap;
mod lift;
mod meetings;
mod peaks;
mod rolling;
mod tape;
use meetings::Meetings;
use mibz2::Kernels;
use rolling::{Plan, Roll};
use std::{
    fs::File,
    io::BufReader,
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Scratch {
    stage: Vec<u8>,
    f: lift::Scratch,
}
#[derive(Clone)]
struct Item {
    t: lift::Basis,
    d: tape::Tape,
    c: cursor::Cursor,
    r: [Roll; 4],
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
        let mut base = 0;
        if mode == 4 {
            self.out.clear();
        }
        for e in batch {
            match mode {
                0 => {
                    e.t.find(&mut tmp.f, k).unwrap();
                    e.t.expand(&tmp.f.cuts, &mut self.out, base);
                }
                1 => e.c.direct_into(&e.d, &mut self.out, base),
                2 | 3 | 5 => e.r[mode - 2].place::<true>(&mut self.out, base, k).unwrap(),
                4 => {
                    e.r[2].place::<false>(&mut tmp.stage, 0, k).unwrap();
                    mibz2::rle::unrle(&tmp.stage, &mut self.out, k).unwrap();
                }
                _ => unreachable!(),
            }
            assert_eq!(mibz2::crc::crc32(&self.out[base..], k), e.crc);
            base = self.out.len();
            self.ends.push(base);
        }
    }
}
include!("service.rs");
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut input = BufReader::with_capacity(1 << 20, File::open(&a[4]).unwrap());
    let k = Kernels::detect();
    let mut items = vec![];
    let mut ends = vec![];
    let cnt = std::cell::Cell::new(0);
    let mut ledger = [[0usize; 11]; 4];
    lap::scan(
        &data,
        |b| {
            let g = Meetings::read(&mut input);
            let l = lap::Lap::new(b);
            assert!(g.raw == l.bytes && g.crc == b.crc);
            let t = lift::Basis::from_book(&erase::Book::make(&l, 8, 8));
            let mut d = tape::Tape::from(&l, 2, b.crc);
            let c = cursor::Cursor::attach(&mut d, &cursor::Cursor::classify(&l.bytes));
            let u = Plan::from_hubs(&g, 0, 2, 8);
            let v = Plan::from_hubs(&g, usize::MAX, 4, 8);
            let r = std::array::from_fn(|i| {
                let plan = if i == 0 { &u } else { &v };
                let (r, m, n) = plan.compile(&g.raw, i != 2, i == 3, k);
                let copies = plan.spans.iter().filter(|s| s.source.is_some()).count();
                let mut counts = vec![];
                mibz2::scan_counts(&r.seed, &mut counts, k).unwrap();
                for (z, value) in ledger[i].iter_mut().zip([
                    r.n,
                    r.seed.len(),
                    m,
                    n,
                    counts.len(),
                    plan.spans.len(),
                    copies,
                    r.map.ops.len(),
                    r.bytes(),
                    std::mem::size_of::<Roll>(),
                    r.map.start,
                ]) {
                    *z += value;
                }
                r
            });
            items.push(Item {
                t,
                d,
                c,
                r,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |z| ends.push((cnt.get(), z)),
    );
    for (n, z) in ends {
        items[n - 1].end = Some(z);
    }
    eprintln!("n seed expanded_seedorraw pads seed_events spans copies ops bytes headers start");
    for (i, row) in ledger.iter().enumerate() {
        eprintln!("{} {row:?}", i + 2);
    }
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..6 {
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
