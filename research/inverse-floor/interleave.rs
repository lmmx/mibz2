#![forbid(unsafe_code)]
#![allow(dead_code)]
mod erase;
mod lap;
mod lift;
mod splices;
use mibz2::{Kernels, Supply};
use splices::{Sheet, Workspace};
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Scratch {
    a: Workspace,
    b: lift::Scratch,
}
#[derive(Clone)]
struct Item {
    t: Sheet,
    f: lift::Basis,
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
        if mode == 0 || mode == 2 {
            self.out.clear();
        }
        let mut from = 0;
        for e in batch {
            match mode {
                0 => {
                    e.t.dense(&mut tmp.a.temp);
                    mibz2::rle::unrle(&tmp.a.temp, &mut self.out, k).unwrap();
                }
                1 => {
                    e.f.find(&mut tmp.b, k).unwrap();
                    e.f.expand(&tmp.b.cuts, &mut self.out, from);
                }
                2 => {
                    e.t.render::<false>(&mut tmp.a, k, &mut self.out, from)
                        .unwrap()
                }
                3 => {
                    e.t.render::<true>(&mut tmp.a, k, &mut self.out, from)
                        .unwrap()
                }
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
    let mut supply = Supply::default();
    let mut x = Workspace::default();
    let mut ledger = [0; 10];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let f = lift::Basis::from_book(&erase::Book::make(&l, 8, 8));
            supply.front(b, k);
            supply.construct(b.orig_ptr, 8);
            let mut t = Sheet::default();
            t.build(&supply.view(), 8);
            t.dense(&mut x.temp);
            assert!(x.temp == l.bytes);
            t.classify(&mut x, k).unwrap();
            let mut counts = 0;
            for w in t.ends.windows(2) {
                counts += erase::classify(&t.pool[w[0] as usize..w[1] as usize])
                    .0
                    .len();
            }
            for (d, v) in ledger.iter_mut().zip([
                t.n,
                t.border.len(),
                t.pool.len(),
                t.ends.len(),
                t.sites.len(),
                t.size(),
                std::mem::size_of::<Sheet>(),
                x.runs.len(),
                counts,
                x.dict.len(),
            ]) {
                *d += v;
            }
            items.push(Item {
                t,
                f,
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
    eprintln!("n border pool ends sites payload headers exterior_events core_events expanded_pool {ledger:?}");
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..4 {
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
