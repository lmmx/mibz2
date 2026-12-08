//! Lead 0b: price run emission from the RLE2/MTF pass (`runs::front`) against the scanner's
//! column output (`mtf::mtf`) and against post-hoc run emission (`mtf` then a run scan).
//! See registration.md (frozen before data).
#![forbid(unsafe_code)]

use mibz2::block::Symbols;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::time::Instant;

const REPEATS: usize = 7;

struct Blk {
    sym: Symbols,
    n: usize,
    takes: bool,
}

fn expand(recs: &[u16], out: &mut Vec<u8>) {
    out.clear();
    for &r in recs {
        let (b, l) = ((r >> 8) as u8, (r & 0xff) as usize);
        out.extend(std::iter::repeat(b).take(l));
    }
}

fn maximal_runs(ll: &[u8], out: &mut Vec<u32>) {
    out.clear();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        out.push(((j - i) as u32) << 8 | u32::from(c));
        i = j;
    }
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: rle2-fusion-marginal-price WIKIDATA.bz2 OUT.tsv");
    let out_path = std::env::args().nth(2).expect("OUT.tsv");
    let data = std::fs::read(&path).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut syms = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let takes = runs::takes_runs(&b);
        blocks.push(Blk {
            sym: b,
            n: 0,
            takes,
        });
    }
    eprintln!("blocks {}", blocks.len());

    // Exactness and census
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut rr = Runs::default();
    let mut exp = Vec::new();
    let mut mr = Vec::new();
    let mut census = Vec::new();
    let mut bad = 0usize;
    for (i, b) in blocks.iter_mut().enumerate() {
        let n = mtf::mtf(&b.sym, &mut ll, &mut counts, k).unwrap();
        let nf = runs::front(&b.sym, &mut rr, k).unwrap();
        b.n = n;
        let recs = rr.records();
        expand(recs, &mut exp);
        let ok_bytes = nf == n && exp == ll;
        maximal_runs(&ll, &mut mr);
        // records merged across 127-row cuts must equal the maximal runs
        let mut merged: Vec<u32> = Vec::new();
        for &r in recs {
            let (c, l) = (u32::from(r >> 8), u32::from(r & 0xff));
            match merged.last_mut() {
                Some(last) if *last & 0xff == c => *last += l << 8,
                _ => merged.push(l << 8 | c),
            }
        }
        let ok_runs = merged == mr;
        let eob = b.sym.eob;
        let lits = b.sym.syms.iter().filter(|&&s| s >= 2 && s < eob).count();
        let len1 = mr.iter().filter(|&&r| r >> 8 == 1).count();
        let ok_lit = lits + 1 == mr.len();
        if !(ok_bytes && ok_runs) {
            bad += 1;
        }
        census.push((
            i,
            n,
            mr.len(),
            recs.len(),
            lits,
            len1,
            b.takes,
            ok_bytes,
            ok_runs,
            ok_lit,
        ));
    }
    eprintln!("exactness failures {bad}");

    // Timing: warm, rotate arm order per block, median of REPEATS per block and arm.
    let mut t = vec![[[0u64; REPEATS]; 3]; blocks.len()];
    let mut scan = Vec::new();
    for b in &blocks {
        let _ = mtf::mtf(&b.sym, &mut ll, &mut counts, k);
        let _ = runs::front(&b.sym, &mut rr, k);
        maximal_runs(&ll, &mut scan);
    }
    for rep in 0..REPEATS {
        for (i, b) in blocks.iter().enumerate() {
            for j in 0..3 {
                let arm = (i + rep + j) % 3;
                let s = Instant::now();
                match arm {
                    0 => {
                        black_box(mtf::mtf(&b.sym, &mut ll, &mut counts, k).unwrap());
                        black_box(&ll);
                    }
                    1 => {
                        black_box(runs::front(&b.sym, &mut rr, k).unwrap());
                        black_box(rr.records().len());
                    }
                    _ => {
                        black_box(mtf::mtf(&b.sym, &mut ll, &mut counts, k).unwrap());
                        maximal_runs(&ll, &mut scan);
                        black_box(scan.len());
                    }
                }
                t[i][arm][rep] = s.elapsed().as_nanos() as u64;
            }
        }
    }
    let mut f = String::from(
        "block\tn\tr\trecords\tliterals\truns_len1\ttakes_runs\tok_bytes\tok_runs\tok_lit_identity",
    );
    for a in ["mtf", "front", "mtf_scan"] {
        for r in 0..REPEATS {
            f.push_str(&format!("\t{a}_ns_{r}"));
        }
    }
    f.push('\n');
    for (c, ti) in census.iter().zip(&t) {
        f.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            c.0, c.1, c.2, c.3, c.4, c.5, c.6 as u8, c.7 as u8, c.8 as u8, c.9 as u8
        ));
        for arm in ti {
            for v in arm {
                f.push_str(&format!("\t{v}"));
            }
        }
        f.push('\n');
    }
    std::fs::write(out_path, f).unwrap();
}
