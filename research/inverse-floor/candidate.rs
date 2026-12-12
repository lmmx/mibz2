#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod lap;
mod packets;
mod tape;
use cursor::Cursor;
use mibz2::Kernels;
use packets::{Ideal, Packets, Scratch};
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    pair: [(Packets, Ideal); 2],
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
                e.c.direct_into(&e.t, &mut self.out, from);
            } else {
                let (p, i) = &e.pair[((mode - 1) % 12) / 6];
                p.evaluate(
                    i,
                    (mode - 1) % 6 + 6 * usize::from(mode > 12),
                    tmp,
                    &mut self.out,
                    from,
                    k,
                );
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
    let packet = std::fs::read(&a[4]).unwrap();
    let mut pf = packet.as_slice();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let mut size = [[0; 12]; 2];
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
                let p = Packets::parse(&mut pf);
                elapsed[i][0] += timer.elapsed();
                let timer = Instant::now();
                let ideal = p.ideal(&l.bytes);
                elapsed[i][1] += timer.elapsed();
                for (t, a) in size[i].iter_mut().zip(p.ledger(&ideal)) {
                    *t += a
                }
                (p, ideal)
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
    drop(packet);
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    eprintln!("D anchor B {reference}, parse and reference compile (including full raw parity) {elapsed:?}");
    eprintln!("closure then hash: n guard arc m fragments chunks stops | D-like live all links fragments bytes {size:?}");
    eprintln!(
        "base header (D+both stores) {} B, total {}",
        std::mem::size_of::<Item>(),
        std::mem::size_of::<Item>() * items.len()
    );
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    let modes: Vec<_> = if a.get(5).map(String::as_str) == Some("scratch") {
        vec![0usize, 5, 6, 8, 11, 12, 17, 18, 20, 23, 24]
    } else {
        (0usize..13).collect()
    };
    for mode in modes {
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
