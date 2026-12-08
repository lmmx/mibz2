//! Φ-copy naming census for `L_D` run heads on `I(top_3gram)` (registration.md).
//!
//! Usage: phi-copy-spelling census WIKIDATA.bz2 OUT.tsv
//!        phi-copy-spelling exhaustive
//!
//! Admission (`open_core.rs`, `load_admitted`) and the top-3-gram interval are the
//! long-chain-global-certificate probe's, byte for byte. For each run head `x` of `L_D` the
//! return word is read backwards along `LF` (`z_0 = x`, `z_{k+1} = LF z_k`, `k < ret(x)`):
//! - `N_pred` counts positions with no predecessor copy (`z = 0` or `L[z] != L[z-1]`);
//! - `N_best` is the greedy minimum number of pieces, each copying from one fixed SA-neighbour
//!   side, a position copyable from neither being a one-letter literal piece.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::io::Write;

const TRAIN_SPLIT_BLOCKS: usize = 117;

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, same admission as the receipts' loader.
fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

#[derive(Default, Debug, Clone)]
struct Row {
    n: usize,
    r: usize,
    lo: usize,
    hi: usize,
    r_d: usize,
    c_word: u64,
    n_pred: u64,
    n_best: u64,
    n_pred_pieces: u64,
}

/// LF of an extended-BWT column, and the top-3-gram interval (ties to smallest lo).
fn lf_and_interval(l: &[u8]) -> (Vec<u32>, usize, usize) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c = [0usize; 256];
    let mut acc = 0;
    for b in 0..256 {
        c[b] = acc;
        acc += counts[b];
    }
    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    let mut cur = c;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] += 1;
        lf[i] = j as u32;
        fl[j] = i as u32;
        f[j] = b;
    }
    let key = |i: usize| -> u32 {
        let a = f[i];
        let i1 = fl[i] as usize;
        let b = f[i1];
        let c2 = f[fl[i1] as usize];
        (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c2)
    };
    let (mut lo, mut hi) = (0usize, 0usize);
    let mut s = 0usize;
    let mut ks = key(0);
    for i in 1..=n {
        let ki = if i < n { key(i) } else { u32::MAX };
        if i == n || ki != ks {
            if i - s > hi - lo {
                lo = s;
                hi = i;
            }
            s = i;
            ks = ki;
        }
    }
    (lf, lo, hi)
}

/// The census for interval `[lo, hi)` of column `l`.
fn census_interval(l: &[u8], lf: &[u32], lo: usize, hi: usize) -> Row {
    let n = l.len();
    let in_i = |x: usize| lo <= x && x < hi;
    let mut row = Row {
        n,
        lo,
        hi,
        r: 1 + (0..n - 1).filter(|&i| l[i] != l[i + 1]).count(),
        ..Row::default()
    };
    if hi <= lo {
        return row;
    }
    // ret(x): LF steps from x to the next I row (at most n; a cycle without another I row
    // returns to x itself after its own length).
    let ret: Vec<u32> = (lo..hi)
        .map(|x| {
            let mut z = lf[x] as usize;
            let mut k = 1u32;
            while !in_i(z) {
                z = lf[z] as usize;
                k += 1;
            }
            k
        })
        .collect();
    let same_word = |a: usize, b: usize| -> bool {
        if ret[a - lo] != ret[b - lo] {
            return false;
        }
        let (mut za, mut zb) = (a, b);
        for _ in 0..ret[a - lo] {
            if l[za] != l[zb] {
                return false;
            }
            za = lf[za] as usize;
            zb = lf[zb] as usize;
        }
        true
    };
    let mut heads = vec![lo];
    for x in lo + 1..hi {
        if !same_word(x - 1, x) {
            heads.push(x);
        }
    }
    row.r_d = heads.len();
    for &x in &heads {
        let len = ret[x - lo];
        row.c_word += u64::from(len);
        let mut z = x;
        // Greedy two-sided cover: `sides` bit 0 = predecessor, bit 1 = successor; 0 = no piece open.
        let mut sides = 0u8;
        let mut pred_open = false;
        for _ in 0..len {
            let p_ok = z > 0 && l[z] == l[z - 1];
            let s_ok = z + 1 < n && l[z] == l[z + 1];
            if !p_ok {
                row.n_pred += 1;
                pred_open = false;
            } else if !pred_open {
                row.n_pred_pieces += 1;
                pred_open = true;
            }
            let here = u8::from(p_ok) | (u8::from(s_ok) << 1);
            if here == 0 {
                row.n_best += 1;
                sides = 0;
            } else if sides & here != 0 {
                sides &= here;
            } else {
                row.n_best += 1;
                sides = here;
            }
            z = lf[z] as usize;
        }
    }
    row
}

/// Exhaustive check of the copy invariant the counts rest on: for every column over {a,b}
/// (n <= 12) and {a,b,c} (n <= 8), every row z and every k, when L[z] == L[z-1] the readings
/// of rows z-1 and z agree on that letter and LF keeps them adjacent. Returns cases checked.
fn exhaustive() -> u64 {
    let mut cases = 0u64;
    for (sigma, nmax) in [(2u8, 12usize), (3u8, 8usize)] {
        for n in 2..=nmax {
            let total = (sigma as u64).pow(n as u32);
            for code in 0..total {
                let mut v = code;
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let d = (v % sigma as u64) as u8;
                        v /= sigma as u64;
                        d
                    })
                    .collect();
                let (lf, lo, hi) = lf_and_interval(&l);
                for z in 1..n {
                    if l[z] == l[z - 1] {
                        assert_eq!(lf[z], lf[z - 1] + 1, "adjacency {l:?} z={z}");
                    }
                    cases += 1;
                }
                // The census itself runs to completion on every column (multi-cycle included).
                let row = census_interval(&l, &lf, lo, hi);
                assert!(row.n_best <= row.c_word && row.n_pred <= row.c_word);
                assert!(row.n_best >= row.r_d as u64 || hi <= lo);
                // Literal identity: N_pred = literal positions (z = 0 or L[z] != L[z-1]) on the
                // LF cycles that meet I; non-head readings contain none.
                let mut meets = vec![false; n];
                let mut seen = vec![false; n];
                for s0 in 0..n {
                    if seen[s0] {
                        continue;
                    }
                    let mut cyc = Vec::new();
                    let mut z = s0;
                    while !seen[z] {
                        seen[z] = true;
                        cyc.push(z);
                        z = lf[z] as usize;
                    }
                    let m = cyc.iter().any(|&z| lo <= z && z < hi);
                    for z in cyc {
                        meets[z] = m;
                    }
                }
                let lits = (0..n)
                    .filter(|&z| meets[z] && (z == 0 || l[z] != l[z - 1]))
                    .count() as u64;
                if hi > lo {
                    assert_eq!(row.n_pred, lits, "literal identity {l:?}");
                }
            }
        }
    }
    cases
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("exhaustive") => {
            println!("exhaustive cases {}", exhaustive());
        }
        Some("census") => {
            let (total, blocks) = load_admitted(&args[2]);
            let held = &blocks[TRAIN_SPLIT_BLOCKS.min(blocks.len())..];
            let mut out = std::fs::File::create(&args[3]).unwrap();
            writeln!(
                out,
                "block\tn\tr\tlo\thi\tr_d\tc_word\tn_pred\tn_pred_pieces\tn_best"
            )
            .unwrap();
            let mut t = Row::default();
            for (bi, (l, _p)) in held.iter().enumerate() {
                let (lf, lo, hi) = lf_and_interval(l);
                let row = census_interval(l, &lf, lo, hi);
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    bi + TRAIN_SPLIT_BLOCKS,
                    row.n,
                    row.r,
                    row.lo,
                    row.hi,
                    row.r_d,
                    row.c_word,
                    row.n_pred,
                    row.n_pred_pieces,
                    row.n_best
                )
                .unwrap();
                t.n += row.n;
                t.r += row.r;
                t.r_d += row.r_d;
                t.c_word += row.c_word;
                t.n_pred += row.n_pred;
                t.n_pred_pieces += row.n_pred_pieces;
                t.n_best += row.n_best;
            }
            println!(
                "blocks {total} admitted {} held-out {}\nn {}\nr {}\nr_d {}\nc_word {}\nn_pred {}\nn_pred_pieces {}\nn_best {}",
                blocks.len(),
                held.len(),
                t.n,
                t.r,
                t.r_d,
                t.c_word,
                t.n_pred,
                t.n_pred_pieces,
                t.n_best
            );
        }
        _ => eprintln!("usage: census WIKIDATA.bz2 OUT.tsv | exhaustive"),
    }
}
