//! admit NAME FILE LIST: which blocks a front beside the lookups would begin, by the header alone, and which of those the dense front refuses, and where
use cfe_lanes::head::{read, TABLES};
use cfe_lanes::tree::Tree;
use mibz2::cfe::Syms;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let mut b = cfe_tables_with_lanes::Quick::default();
    let mut trees: Vec<Tree> = (0..=TABLES).map(|_| Tree::default()).collect();
    let mut list = vec![];
    let (mut full, mut all256, mut begun, mut taken, mut refused, mut missed, mut noheader, mut batches, mut wasted) = (0, 0, 0, 0, 0, 0, 0, 0usize, 0usize);
    let mut widest = 0i64;
    let mut why = vec![];
    for (n, l) in std::fs::read_to_string(&a[2]).unwrap().lines().enumerate() {
        let c: Vec<u64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        let (level, bit) = (c[1] as u32, c[2]);
        if c[3] < 3200 { continue; }
        full += 1;
        let Some(h) = (unsafe { read(&d, bit, level, &mut list, (&mut trees[..]).try_into().unwrap(), &mut b) }) else { noheader += 1; continue };
        let most: u64 = list[..h.runs].iter().map(|x| x >> 32).sum();
        let s = Syms::read(&d, bit, level).unwrap();
        let m = s.bytes().len() as u64;
        widest = widest.max((most as i64 - m as i64 - 1).abs());
        if h.alpha > 257 { all256 += 1; continue; }
        // by the header: the selectors' symbols, one less at the most 49 less
        let begin = most * 25 >= h.max_len as u64 && (most - 49) * 100 < h.max_len as u64 * 32;
        let mut k = cfe_kern::by_name("dense");
        let ok = k.front(&s);
        if ok && !begin { missed += 1; }
        if !begin { continue; }
        begun += 1;
        let nb = s.bytes().len().div_ceil(2048);
        batches += nb;
        if ok { taken += 1; continue; }
        refused += 1;
        let limit = h.max_len * 16 / 100;
        let mut lit = 0;
        let mut at = nb;
        for (k, c) in s.bytes().chunks(2048).enumerate() { lit += c.iter().filter(|&&x| x > 1).count(); if lit > limit { at = k + 1; break; } }
        wasted += at;
        why.push(format!("block {n}: {m} symbols, admits {}, literals over 16% at batch {at} of {nb}{}", s.admits(), if at == nb && lit <= limit { " (no: refused at the end)" } else { "" }));
    }
    println!("{}: full {full}, header not taken {noheader}, all 256 values {all256}, begun {begun} ({batches} batches), taken {taken}, refused after begun {refused} ({wasted} batches in vain), would be taken but not begun {missed}; selectors' symbols less symbols read, at most {widest}", a[0]);
    why.iter().take(6).for_each(|x| println!("   {x}"));
}
