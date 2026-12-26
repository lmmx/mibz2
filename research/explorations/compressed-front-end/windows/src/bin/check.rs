//! usage: check FILE.bz2 FILE.blocks [EVERY] [DAMAGED]
//! The kernel against the shipped front: every block's records, rows of each byte, length and flags, then DAMAGED damaged copies of each
//! block's symbols. A sound block must be taken; a damaged one is taken by both with the same result, or left to the shipped front.
use cfe_windows::{blocks, Pair, Rnd};
use mibz2::cfe::{block, takes_runs, Syms};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let every: usize = a.get(2).map_or(1, |x| x.parse().unwrap());
    let damaged: usize = a.get(3).map_or(0, |x| x.parse().unwrap());
    let mut p = Pair::default();
    let mut r = Rnd(0x9e37_79b9_7f4a_7c15);
    let (mut n, mut route, mut with256) = (0, 0, 0);
    for (i, (level, bit, _)) in blocks(&a[1]).into_iter().enumerate().step_by(every) {
        let Some(b) = Syms::read(&d, bit, level) else { panic!("block {i} is not read") };
        n += 1;
        route += u64::from(takes_runs(&b));
        with256 += u64::from(!b.pos256().is_empty());
        assert!(p.compare(&b, &|| format!("block {i}")), "block {i}: a sound block was left");
        for f in 0..damaged {
            let (mut v, mut w, mut ml, mut eob, mut seq) = (b.bytes().to_vec(), b.pos256().to_vec(), b.max_len(), b.eob(), *b.seq());
            let n = v.len();
            match f % 8 {
                0 => (0..1 + r.n(8)).for_each(|_| { let q = r.n(n); v[q] = r.n(256) as u8 }),
                1 => { let (q, l) = (r.n(n), 1 + r.n(40)); (q..(q + l).min(n)).for_each(|q| v[q] = r.n(2) as u8) }
                2 => { v.truncate(r.n(n)); let m = v.len(); if r.n(2) == 0 { w.retain(|&q| (q as usize) < m) } }
                3 => ml = 1 + r.n(1_000_000),
                4 => { let (q, l) = (r.n(n), 1 + r.n(200)); let m = 1 + r.n(b.alphabet()); (q..(q + l).min(n)).for_each(|q| v[q] = r.n(m) as u8) }
                5 => eob = r.n(300) as u16,
                6 => { let q = r.n(256); seq[q] = seq[r.n(256)] }
                _ => { w.push(r.n(n + 10) as u32); if r.n(2) == 0 { w.sort() } }
            }
            p.compare(&block(v, w, seq, eob, ml), &|| format!("block {i} damage {f}"));
        }
    }
    println!("{}: {n} blocks ({route} take the records route, {with256} hold symbol 256); {} compared the same, {} refused by the shipped front and left, {} left alone ({} of them inside the alphabet)", a[0].rsplit('/').next().unwrap(), p.same, p.refused, p.left, p.left_inside);
}
