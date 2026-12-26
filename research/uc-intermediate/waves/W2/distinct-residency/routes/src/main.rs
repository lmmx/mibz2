#![forbid(unsafe_code)]
//! Route census of the first BLOCKS blocks of a corpus (distinct-residency, W2): per block the run-route counts
//! that decide Open's admission (records, n, p, maximal runs r, retained rows m at LIMIT 16, thick strips ns),
//! classified with the shipped rules (src/open.rs:2329-2420, src/cells_lazy.rs:28): `cap(records, n, p)`, then
//! `m <= cap.m && ns <= cap.strips`. Blocks with n < 100,000 are counted only. The capture split's HELD ordinals
//! (full-block ordinal % 50 == 25) are skipped without being decoded past their run records.
//! Usage: dr-routes CORPUS BLOCKS
use mibz2::{bits::Bits, block::{read_item, Item, BLOCK_MAGIC}, runs::{self, Runs}, Kernels};
use std::{env, fs};

fn main() {
    let a: Vec<String> = env::args().collect();
    let data = fs::read(&a[1]).unwrap();
    let blocks: usize = a[2].parse().unwrap();
    let k = Kernels::detect();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| { let mut br = Bits::at(&data, i); (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC })
        .unwrap();
    let (mut idx, mut ord) = (0usize, 0usize);
    println!("idx\tord\tn\tp\trecords\tr\tm\tns\troute");
    while bit + 48 < data.len() as u64 * 8 && idx < blocks {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => { bit = bit.div_ceil(8) * 8 + 32; if bit + 48 >= data.len() as u64 * 8 { break } continue }
            Item::Block(b) => b,
        };
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        let p = b.orig_ptr as usize;
        if n >= 100_000 {
            let held = ord % 50 == 25;
            ord += 1;
            if held { idx += 1; println!("{idx}\t{}\t-\t-\t-\t-\t-\t-\theld-skipped", ord - 1); continue; }
        }
        let recs = r.records();
        // maximal runs from the records (byte << 8 | width)
        let mut runs: Vec<(u8, usize)> = Vec::new();
        for &rec in recs {
            let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
            match runs.last_mut() { Some(l) if l.0 == c => l.1 += w, _ => runs.push((c, w)) }
        }
        let (mut m, mut ns, mut at) = (0usize, 0usize, 0usize);
        for &(_, w) in &runs {
            if w <= 16 { m += w } else if at <= p && p < at + w {
                m += 1; ns += (p > at) as usize + (p < at + w - 1) as usize
            } else { ns += 1 }
            at += w;
        }
        let rc = recs.len();
        let cap = if n == 0 || n > 900_000 || p >= n { None }
            else if rc * 20 < n * 3 && rc * 64 >= n { if rc * 10 < n { Some((u32::MAX as usize, usize::MAX)) } else { Some((256_000usize.min(n * 27 / 100), 16_384)) } }
            else if rc * 64 >= n && rc * 100 < n * 21 { Some((256_000usize.min(n * 27 / 100), 16_384)) }
            else { None };
        let route = if n < 100_000 { "small" } else { match cap { None => "segmented-cap", Some((cm, cs)) => if m <= cm && ns <= cs { "open" } else { "segmented-within" } } };
        println!("{idx}\t{}\t{n}\t{p}\t{rc}\t{}\t{m}\t{ns}\t{route}", if n >= 100_000 { (ord - 1).to_string() } else { "-".into() }, runs.len());
        idx += 1;
    }
}
