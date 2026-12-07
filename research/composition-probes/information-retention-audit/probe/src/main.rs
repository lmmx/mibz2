//! Information-retention audit probe (PROTOCOL.md, frozen at 50078328). No timing.
//! Usage: retention-probe BLOCKS.bz2... ; prints one TSV row per block to stdout.
#![forbid(unsafe_code)]

use mibz2::runs::{front_scalar, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};

const LIMIT: u32 = 16; // src/open.rs:946
const ANCHORS: usize = 16; // src/open/lanes.rs
const SLAB: usize = 4096; // src/open/lanes.rs

/// C1: maximal L-run widths from the symbol stream alone (no MTF list): a non-run symbol opens
/// a run of one row; a RUNA/RUNB group extends the open run (or opens the block's first run).
fn widths_from_symbols(syms: &[u16], eob: u16) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut open, mut run, mut weight) = (0u32, 0u32, 1u32);
    for &s in syms {
        if s <= 1 {
            run += (u32::from(s) + 1) * weight;
            weight <<= 1;
            continue;
        }
        open += run;
        (run, weight) = (0, 1);
        if s == eob {
            break;
        }
        if open > 0 {
            out.push(open);
        }
        open = 1;
    }
    if open > 0 {
        out.push(open);
    }
    out
}

/// `open::maximal` (src/open.rs:120) over records: adjacent records of one byte merged
fn maximal(records: &[u16]) -> Vec<(u8, u32)> {
    let mut v: Vec<(u8, u32)> = Vec::new();
    for &r in records {
        let (c, w) = ((r >> 8) as u8, u32::from(r & 255));
        match v.last_mut() {
            Some(last) if last.0 == c => last.1 += w,
            _ => v.push((c, w)),
        }
    }
    v
}

fn main() {
    println!(
        "file\tblock\tn\tsyms\trecords\tmaximal_runs\tc1_equal\tretained_m\tthick_strips\t\
         retained_frac\tspan_min\tspan_max\tspan_cv\tmax_rel_err_even\tflush_bytes\ttail_bytes\t\
         shift_bytes\tpermute_bound_bytes"
    );
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).expect("read");
        let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut runs = Runs::default();
        let mut bi = 0usize;
        loop {
            let ev = sc.next(Vec::new()).expect("scan");
            let sym = match ev {
                Event::Block { symbols, .. } => symbols,
                Event::Done => break,
            };
            let n = front_scalar(&sym, &mut runs).expect("front");
            let p = sym.orig_ptr;
            let maxi = maximal(runs.records());
            let from_syms = widths_from_symbols(&sym.syms, sym.eob);
            let c1 = from_syms.len() == maxi.len()
                && from_syms.iter().zip(&maxi).all(|(a, b)| *a == b.1);

            // retained rows in L order (src/open.rs `split`/`Pass::piece`): thin runs whole,
            // the marked row alone inside a thick run; thick strips the rest
            let mut retained: Vec<u32> = Vec::new();
            let mut thick = 0usize;
            let mut pos = 0u32;
            for &w in &from_syms {
                let end = pos + w;
                if w <= LIMIT {
                    retained.extend(pos..end);
                } else if (pos..end).contains(&p) {
                    thick += usize::from(pos < p) + usize::from(p + 1 < end);
                    retained.push(p);
                } else {
                    thick += 1;
                }
                pos = end;
            }
            assert_eq!(pos as usize, n);
            let m = retained.len();

            // C3: the text position of every row by a plain inverse BWT (bzip2's T vector)
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            let n2 = mibz2::mtf::mtf_scalar(&sym, &mut ll, &mut counts).expect("mtf");
            assert_eq!(n, n2);
            let mut start = [0u32; 256];
            let mut t = 0;
            for c in 0..256 {
                start[c] = t;
                t += counts[c];
            }
            let mut tt = vec![0u32; n];
            for (i, &b) in ll.iter().enumerate() {
                tt[start[b as usize] as usize] = i as u32;
                start[b as usize] += 1;
            }
            let mut step = vec![u32::MAX; n];
            let mut r = tt[p as usize];
            for k in 0..n {
                step[r as usize] = k as u32;
                r = tt[r as usize];
            }
            let mark = retained.iter().position(|&x| x == p).expect("mark retained");
            let mut pos16: Vec<u32> = (0..ANCHORS)
                .map(|k| {
                    let a = (mark as u64 + (k as u64 * m as u64) / ANCHORS as u64) % m as u64;
                    step[retained[a as usize] as usize]
                })
                .collect();
            pos16.sort_unstable();
            pos16.dedup();
            let spans: Vec<usize> = (0..pos16.len())
                .map(|i| {
                    let a = pos16[i] as usize;
                    let b = if i + 1 < pos16.len() { pos16[i + 1] as usize } else { pos16[0] as usize + n };
                    b - a
                })
                .collect();
            let k = spans.len() as f64;
            let mean = n as f64 / k;
            let var = spans.iter().map(|&s| (s as f64 - mean).powi(2)).sum::<f64>() / k;
            let cv = var.sqrt() / mean;
            let even = n as f64 / ANCHORS as f64;
            let max_rel = spans.iter().map(|&s| ((s as f64) - even).abs() / even).fold(0.0, f64::max);
            // the stitch (src/open/lanes.rs:440-523), segments in cycle order from the mark's
            let full: Vec<usize> = spans.iter().map(|s| s / SLAB * SLAB).collect();
            let tails: Vec<usize> = spans.iter().map(|s| s % SLAB).collect();
            let flush: usize = full.iter().sum();
            let tail_bytes: usize = tails.iter().sum();
            let (mut src, mut dst, mut shift) = (flush, n, 0usize);
            for i in (0..spans.len()).rev() {
                dst -= tails[i];
                src -= full[i];
                dst -= full[i];
                if dst != src {
                    shift += full[i];
                }
            }
            println!(
                "{name}\t{bi}\t{n}\t{}\t{}\t{}\t{c1}\t{m}\t{thick}\t{:.4}\t{}\t{}\t{:.3}\t{:.3}\t{flush}\t{tail_bytes}\t{shift}\t{flush}",
                sym.syms.len(),
                runs.records().len(),
                maxi.len(),
                m as f64 / n as f64,
                spans.iter().min().unwrap(),
                spans.iter().max().unwrap(),
                cv,
                max_rel,
            );
            bi += 1;
        }
    }
}
