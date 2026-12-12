#![forbid(unsafe_code)]
mod erase;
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
    t: Basis,
    crc: u32,
    end: Option<u32>,
    oracle: Vec<u32>,
}
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        if mode == 0 {
            self.out.clear();
        }
        let mut from = 0;
        for e in batch {
            match mode {
                0 => {
                    e.t.dense(&mut tmp.temp);
                    mibz2::rle::unrle(&tmp.temp, &mut self.out, k).unwrap();
                }
                1 => e.t.expand(&e.oracle, &mut self.out, from),
                2 => {
                    e.t.find(tmp, k).unwrap();
                    e.t.expand(&tmp.cuts, &mut self.out, from);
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
    let mut tmp = Scratch::default();
    let mut ledger = [0; 8];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let (book, _, _) = erase::check(&l, 8, 8);
            let t = Basis::from_book(&book);
            let mut oracle = vec![];
            for i in erase::classify(book.master()).0 {
                book.positions(i, &mut oracle);
            }
            oracle.sort_unstable();
            t.find(&mut tmp, k).unwrap();
            assert_eq!(tmp.cuts, oracle);
            for (d, x) in ledger.iter_mut().zip([
                t.n,
                t.raw.len(),
                t.ops.len(),
                t.high.len(),
                t.later.len(),
                t.bytes(),
                oracle.len(),
                std::mem::size_of::<Item>(),
            ]) {
                *d += x;
            }
            items.push(Item {
                t,
                crc: b.crc,
                end: None,
                oracle,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    eprintln!("one copy n, guarded raw, command count, maxima, later heads, payload bytes, oracle entries, headers: {ledger:?}");
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..3 {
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
