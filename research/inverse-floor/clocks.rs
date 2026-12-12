#![forbid(unsafe_code)]
#![allow(dead_code)]
mod clock;
mod cursor;
mod erase;
mod graph;
mod lap;
mod lift;
use clock::{Chain, Clock};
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
    clock: Clock,
}
#[derive(Clone)]
struct Item {
    t: Chain,
    weighted: Chain,
    d: tape::Tape,
    c: cursor::Cursor,
    r: Roll,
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
                0 => e.r.place::<true>(&mut self.out, base, k).unwrap(),
                1 => e.c.direct_into(&e.d, &mut self.out, base),
                2 => {
                    e.t.apply::<true>(&mut self.out, base, &mut tmp.clock, k)
                        .unwrap()
                }
                3 => {
                    tmp.stage.clear();
                    mibz2::rle::unrle(e.weighted.encoded(), &mut tmp.stage, k).unwrap();
                    tmp.stage.resize(tmp.stage.len() + 32, 0);
                    e.weighted.flat(&mut self.out, base, Some(&tmp.stage));
                }
                4 => {
                    e.t.flat(&mut tmp.stage, 0, None);
                    mibz2::rle::unrle(&tmp.stage, &mut self.out, k).unwrap();
                }
                5 => {
                    e.t.apply::<false>(&mut self.out, base, &mut tmp.clock, k)
                        .unwrap()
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
    let mut ledger = [0usize; 10];
    let mut peak = 0;
    lap::scan(
        &data,
        |b| {
            let g = Meetings::read(&mut input);
            let l = lap::Lap::new(b);
            assert!(g.raw == l.bytes && g.crc == b.crc);
            let mut d = tape::Tape::from(&l, 2, b.crc);
            let c = cursor::Cursor::attach(&mut d, &cursor::Cursor::classify(&l.bytes));
            let plan = Plan::from_hubs(&g, usize::MAX, 4, 8);
            let (r, _, _) = plan.compile(&g.raw, true, false, k);
            let t = Chain::make(&plan, &g.raw, false, k);
            let weighted = Chain::make(&plan, &g.raw, true, k);
            let mut tmp = Clock::default();
            let mut all = vec![];
            mibz2::scan_counts(&g.raw, &mut all, k).unwrap();
            t.apply::<true>(&mut vec![], 0, &mut tmp, k).unwrap();
            tmp.inspect(&all);
            peak = peak.max(tmp.live());
            for (v, cost) in ledger.iter_mut().zip([
                t.n,
                t.encoded().len(),
                t.records(),
                t.bytes(),
                std::mem::size_of::<Chain>(),
                tmp.fresh.len(),
                all.len(),
                tmp.live(),
                r.bytes(),
                weighted.n,
            ]) {
                *v += cost;
            }
            items.push(Item {
                t,
                weighted,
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
    eprintln!("n seed records size headers fresh events live Nsize decoded");
    eprintln!("ledger {ledger:?} peak tmp {peak}");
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
