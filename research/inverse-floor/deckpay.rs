#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod keep;
mod lap;
mod sheetload;
mod tape;
use mibz2::Kernels;
mod strata;
use cursor::Cursor;
use strata::Deck;
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    p: (Tape, Cursor),
    q: (Tape, Cursor),
    decks: [Deck; 7],
    crc: u32,
    end: Option<u32>,
}
fn cards(data: &[u8], a: &str) -> Vec<Item> {
    let mut src = sheetload::prepare(data, &std::fs::read(a).unwrap());
    src.truncate(431);
    let mut items: Vec<_> = src
        .into_iter()
        .map(|v| {
            let [_, p, q, _, _, _] = v.p;
            let compile = |w| Deck::compile(&p.0, &p.1, w);
            let decks = [
                compile([32, 0, 0, 0]),
                compile([32, 128, 0, 0]),
                compile([32, 64, 128, 0]),
                compile([32, 64, 256, 0]),
                compile([32, 64, 128, 256]),
                compile([16, 64, 128, 256]),
                Deck::compile(&q.0, &q.1, [32, 64, 128, 256]),
            ];
            Item {
                t: v.t,
                c: v.c,
                p,
                q,
                decks,
                crc: v.crc,
                end: v.end,
            }
        })
        .collect();
    for j in 0..7 {
        let mut size = 0;
        for b in &items {
            let t = if j == 6 { &b.q.0 } else { &b.p.0 };
            let d = &b.decks[j];
            size += d.size() + t.pool.len();
        }
        eprintln!("deck {} B {size}", j + 3);
    }
    eprintln!(
        "deck mixed header {} x {}",
        std::mem::size_of::<Item>(),
        items.len()
    );
    for _ in 1..4 {
        items.extend_from_within(..431);
    }
    items
}
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Scratch;
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, _tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let mut from = 0;
        for e in batch {
            let out = &mut self.out;
            let p = &e.p.0;
            let q = &e.q.0;
            let stop = match mode {
                0 => keep::retained(&e.t, &e.c, out, from),
                1 => keep::retained(p, &e.p.1, out, from),
                2 => keep::retained(q, &e.q.1, out, from),
                3 => e.decks[0].play::<32, 0, 0, 0>(p, out, from),
                4 => e.decks[1].play::<32, 128, 0, 0>(p, out, from),
                5 => e.decks[2].play::<32, 64, 128, 0>(p, out, from),
                6 => e.decks[3].play::<32, 64, 256, 0>(p, out, from),
                7 => e.decks[4].play::<32, 64, 128, 256>(p, out, from),
                8 => e.decks[5].play::<16, 64, 128, 256>(p, out, from),
                9 => e.decks[6].play::<32, 64, 128, 256>(q, out, from),
                _ => unreachable!(),
            };
            assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            from = stop;
            self.ends.push(stop);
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
    let items = cards(&data, &a[4]);
    let mut jobs = vec![];
    for mode in 0usize..10 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 202612121517u64;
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
