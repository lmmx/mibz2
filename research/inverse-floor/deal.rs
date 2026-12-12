#![forbid(unsafe_code)]
#![allow(dead_code)]
mod erase;
mod fanout;
mod lap;
mod lift;
mod splices;
use fanout::{Fan, Prime, Work};
use mibz2::{Kernels, Supply};
use splices::Sheet;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Scratch {
    a: Work,
    b: lift::Scratch,
}
#[derive(Clone)]
struct Item {
    t: Prime,
    coord: Fan,
    ops: Vec<u32>,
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
        let mut from = 0;
        for e in batch {
            if mode == 0 {
                e.f.find(&mut tmp.b, k).unwrap();
                e.f.expand(&tmp.b.cuts, &mut self.out, from);
            } else {
                e.t.expand(&mut tmp.a, k).unwrap();
                match mode {
                    1 => fanout::serial(&e.ops, &tmp.a.flat, &mut self.out, from, e.coord.len),
                    2 => e.coord.scatter::<false>(&tmp.a, &mut self.out, from),
                    3 => e.coord.scatter::<true>(&tmp.a, &mut self.out, from),
                    _ => unreachable!(),
                }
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
    let mut x = Work::default();
    let mut ledger = [0; 12];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let f = lift::Basis::from_book(&erase::Book::make(&l, 8, 8));
            supply.front(b, k);
            supply.construct(b.orig_ptr, 8);
            let mut p = Sheet::default();
            p.build(&supply.view(), 8);
            let t = Prime::raw(&p);
            t.expand(&mut x, k).unwrap();
            let (coord, ops) = Fan::oracle(&p, &x, k);
            let mut test = vec![];
            mibz2::rle::unrle_scalar(&l.bytes, &mut test, 0).unwrap();
            for (i, w) in coord.counts.windows(2).enumerate() {
                let word = &x.flat[x.starts[i] as usize..x.starts[i + 1] as usize];
                for &p in &coord.dest[w[0] as usize..w[1] as usize] {
                    assert!(test[p as usize..].starts_with(word));
                }
            }
            for (d, v) in ledger.iter_mut().zip([
                t.n,
                t.bytes(),
                coord.literal.len(),
                coord.counts.len(),
                coord.dest.len(),
                coord.bytes(),
                coord.len,
                ops.len(),
                f.bytes(),
                std::mem::size_of::<Prime>(),
                std::mem::size_of::<Fan>(),
                std::mem::size_of::<Vec<u32>>(),
            ]) {
                *d += v;
            }
            items.push(Item {
                t,
                f,
                coord,
                ops,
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
    eprintln!("n prime literal counts dest coord_bytes expanded ops F prime_header fan_header op_header {ledger:?}");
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
