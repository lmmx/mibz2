#![forbid(unsafe_code)]
//! Exactness on every Open block, then paired timing on one core.
//!
//! Usage: body CORPUS BLOCK_COSTS_TSV [ROUNDS]
//! Each round times, block by block in corpus order: MTF alone (`front`), the shipped decode of
//! the block's symbols through OpenCells forced (`open`: its MTF or run front, inverse, RLE1, CRC)
//! and the body on the same last column (`body`). The order of `open` and `body` alternates by round.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels, Scratch as MScratch};
use revisit_copy_body::{invert, Scratch, Stats};
use std::time::Instant;

fn reference(l: &[u8], p: usize) -> Vec<u8> {
    // T[t] = F[psi^t(p)] with psi the inverse of stable LF
    let n = l.len();
    let mut c = [0usize; 257];
    for &x in l {
        c[x as usize + 1] += 1;
    }
    for a in 0..256 {
        c[a + 1] += c[a];
    }
    let mut psi = vec![0u32; n];
    let mut f = vec![0u8; n];
    for (i, &x) in l.iter().enumerate() {
        let r = c[x as usize];
        psi[r] = i as u32;
        f[r] = x;
        c[x as usize] += 1;
    }
    let mut out = Vec::with_capacity(n);
    let mut x = p;
    for _ in 0..n {
        out.push(f[x]);
        x = psi[x] as usize;
    }
    assert_eq!(x, p);
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let tsv = std::fs::read_to_string(&a[2]).unwrap();
    let rounds: usize = a.get(3).map_or(9, |s| s.parse().unwrap());
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = std::fs::read(&a[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let (mut l, mut counts, mut idx) = (Vec::new(), [0u32; 256], 0usize);
    let mut blocks = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if open.get(idx) == Some(&true) {
            blocks.push(b);
        } else {
            syms = b.syms;
        }
        idx += 1;
    }
    // exactness and counts
    let mut s = Scratch::default();
    let mut out = Vec::new();
    let mut tot = Stats::default();
    let mut cols = Vec::new();
    for b in &blocks {
        mtf::mtf(b, &mut l, &mut counts, k).unwrap();
        let st = invert(&l, b.orig_ptr as usize, &mut s, &mut out);
        assert!(out == reference(&l, b.orig_ptr as usize), "body output differs from the reference");
        tot.first_visits += st.first_visits;
        tot.walked += st.walked;
        tot.band_copies += st.band_copies;
        tot.class_copies += st.class_copies;
        cols.push(l.clone());
    }
    println!("exact\t{} blocks\tfirst_visits {}\twalked {}\tband_copies {}\tclass_copies {}",
        blocks.len(), tot.first_visits, tot.walked, tot.band_copies, tot.class_copies);
    if rounds == 0 {
        return;
    }
    let mut ms: MScratch<mibz2::bwt::ForcedOpenCells> = MScratch::default();
    let mut dec = Vec::new();
    println!("round\tfront_ms\topen_ms\tbody_ms");
    for r in 0..=rounds {
        let t = Instant::now();
        for b in &blocks {
            mtf::mtf(b, &mut l, &mut counts, k).unwrap();
        }
        let front = t.elapsed().as_secs_f64() * 1e3;
        let time_open = |ms: &mut MScratch<_>, dec: &mut Vec<u8>| {
            let t = Instant::now();
            for b in &blocks {
                dec.clear();
                mibz2::decode_block(b, k, ms, dec).unwrap();
            }
            t.elapsed().as_secs_f64() * 1e3
        };
        let time_body = |s: &mut Scratch, out: &mut Vec<u8>| {
            let t = Instant::now();
            for (b, c) in blocks.iter().zip(&cols) {
                invert(c, b.orig_ptr as usize, s, out);
            }
            t.elapsed().as_secs_f64() * 1e3
        };
        let (o, bd) = if r % 2 == 0 {
            let o = time_open(&mut ms, &mut dec);
            (o, time_body(&mut s, &mut out))
        } else {
            let bd = time_body(&mut s, &mut out);
            (time_open(&mut ms, &mut dec), bd)
        };
        if r > 0 {
            println!("{r}\t{front:.2}\t{o:.2}\t{bd:.2}");
        }
    }
}
