#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod graph;
mod holes;
mod lap;
mod meetings;
mod peaks;
mod rolling;
mod tape;
mod twins;
use holes::Windows;
use meetings::Meetings;
use mibz2::Kernels;
use rolling::{Plan, Roll};
use std::{
    fs::File,
    io::BufReader,
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use twins::Dual;
#[derive(Default)]
struct Scratch {
    stage: Vec<u8>,
    events: Vec<(u32, u8, u8)>,
}
#[derive(Clone)]
struct Item {
    t: Roll,
    d: tape::Tape,
    c: cursor::Cursor,
    m: Roll,
    j: Dual,
    crc: u32,
    end: Option<u32>,
}
#[derive(Default)]
struct Loan {
    w: Windows,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        self.w.begin();
        let mut base = 0;
        if mode == 0 {
            self.w.body.clear();
        }
        for e in batch {
            let first = self.w.views.len();
            match mode {
                0 => {
                    e.t.place::<false>(&mut tmp.stage, 0, k).unwrap();
                    mibz2::rle::unrle(&tmp.stage, &mut self.w.body, k).unwrap();
                    self.w.whole(base);
                }
                1 => {
                    e.m.place::<true>(&mut self.w.body, base, k).unwrap();
                    self.w.whole(base);
                }
                2 | 3 | 5 => {
                    if mode == 5 {
                        e.j.expand(&mut self.w.body, base);
                    } else {
                        e.t.place::<false>(&mut self.w.body, base, k).unwrap();
                    }
                    if mode == 3 {
                        self.w.cut::<64>(base, &mut tmp.events, k).unwrap();
                    } else {
                        self.w.cut::<8>(base, &mut tmp.events, k).unwrap();
                    }
                }
                4 => {
                    e.c.direct_into(&e.d, &mut self.w.body, base);
                    self.w.whole(base);
                }
                _ => unreachable!(),
            }
            assert_eq!(self.w.checksum(first, k), e.crc);
            base = self.w.body.len();
            self.ends.push(self.w.views.len());
        }
    }
}
include!("service_cuts.rs");
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut input = BufReader::with_capacity(1 << 20, File::open(&a[4]).unwrap());
    let k = Kernels::detect();
    let mut items = vec![];
    let mut ends = vec![];
    let cnt = std::cell::Cell::new(0);
    let mut ledger = [[0usize; 10]; 2];
    lap::scan(
        &data,
        |b| {
            let g = Meetings::read(&mut input);
            let l = lap::Lap::new(b);
            assert!(g.raw == l.bytes && g.crc == b.crc);
            let mut d = tape::Tape::from(&l, 2, b.crc);
            let c = cursor::Cursor::attach(&mut d, &cursor::Cursor::classify(&l.bytes));
            let v = Plan::from_hubs(&g, usize::MAX, 4, 8);
            let (t, _, _) = v.compile(&g.raw, false, false, k);
            let (m, _, _) = v.compile(&g.raw, true, false, k);
            let j = Dual::make(&t);
            for (i, x) in ledger.iter_mut().enumerate() {
                let mut w = Windows::default();
                let mut tmp = vec![];
                j.expand(&mut w.body, 0);
                assert!(w.body == g.raw);
                let moves = if i == 0 {
                    w.cut::<8>(0, &mut tmp, k)
                } else {
                    w.cut::<64>(0, &mut tmp, k)
                }
                .unwrap();
                let count = |a, b| tmp.iter().filter(|v| v.2 >= a && v.2 <= b).count();
                let total: usize = (0..w.views.len()).map(|j| w.view(j).len()).sum();
                for (z, a) in x.iter_mut().zip([
                    g.raw.len(),
                    tmp.len(),
                    count(0, 0),
                    count(1, 1),
                    count(2, 255),
                    moves,
                    w.patch.len(),
                    w.views.len(),
                    total,
                    j.source.len() + 4 * j.words.len(),
                ]) {
                    *z += a;
                }
            }
            items.push(Item {
                t,
                d,
                c,
                m,
                j,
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
    eprintln!("n events zero one many moved patch views total dual");
    for row in ledger {
        eprintln!("{row:?}");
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
