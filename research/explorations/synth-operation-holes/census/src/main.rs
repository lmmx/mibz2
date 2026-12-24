#![forbid(unsafe_code)]
//! Exact strip-space counts on the 233 Open Wikidata blocks. A strip is a run of more than LIMIT
//! rows of the last column, cut at the primary row. LF sends its rows `[from, from + w)` to
//! `[to, to + w)`. Counts strips whose image is exactly another strip, the chains and cycles these
//! make, and what is left.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

const LIMIT: u32 = 16;

pub struct Strip {
    pub from: u32,
    pub to: u32,
    pub w: u32,
    pub byte: u8,
}

pub fn strips(l: &[u8], p: u32) -> Vec<Strip> {
    let mut at = [0u32; 256];
    for &b in l {
        at[b as usize] += 1;
    }
    let mut acc = 0;
    for a in at.iter_mut() {
        let c = *a;
        *a = acc;
        acc += c;
    }
    let mut v = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        let (from, w) = (i as u32, (j - i) as u32);
        let to = at[c as usize];
        at[c as usize] += w;
        if w > LIMIT {
            if (from..from + w).contains(&p) {
                let k = p - from;
                if k > 0 {
                    v.push(Strip { from, to, w: k, byte: c });
                }
                if k + 1 < w {
                    v.push(Strip { from: p + 1, to: to + k + 1, w: w - k - 1, byte: c });
                }
            } else {
                v.push(Strip { from, to, w, byte: c });
            }
        }
        i = j;
    }
    v
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let tsv = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    // exact: image == a strip; left/right: shares one end; inside: strictly within one strip;
    // thin: meets no strip; multi: the rest
    let mut t = [0u64; 8];
    let (mut blocks, mut total, mut chains, mut longest, mut cyc) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 8];
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) {
            blocks += 1;
            let s = strips(&l, b.orig_ptr);
            total += s.len() as u64;
            let mut next = vec![u32::MAX; s.len()];
            let mut has_prev = vec![false; s.len()];
            for (i, a) in s.iter().enumerate() {
                let (x, y) = (a.to, a.to + a.w);
                let lo = s.partition_point(|q| q.from + q.w <= x);
                let hi = s.partition_point(|q| q.from < y);
                let c = if lo == hi {
                    4
                } else if hi - lo == 1 {
                    let q = &s[lo];
                    let (l0, r0) = (q.from == x, q.from + q.w == y);
                    let within = q.from <= x && q.from + q.w >= y;
                    if l0 && r0 {
                        next[i] = lo as u32;
                        has_prev[lo] = true;
                        0
                    } else if within && l0 {
                        1
                    } else if within && r0 {
                        2
                    } else if within {
                        3
                    } else {
                        5
                    }
                } else {
                    6
                };
                t[c] += 1;
            }
            let mut seen = 0u64;
            for i in 0..s.len() {
                if !has_prev[i] {
                    let (mut len, mut q) = (1u64, i);
                    while next[q] != u32::MAX {
                        q = next[q] as usize;
                        len += 1;
                    }
                    chains += 1;
                    seen += len;
                    longest = longest.max(len);
                    hist[(63 - len.leading_zeros() as usize).min(7)] += 1;
                }
            }
            cyc += s.len() as u64 - seen;
        }
        idx += 1;
        syms = b.syms;
    }
    println!("blocks {blocks} strips {total}");
    for (n, c) in ["exact", "within_left", "within_right", "strictly_inside", "no_strip", "one_partial", "several"].iter().zip(t) {
        println!("{n}\t{c}\t{:.4}", c as f64 / total as f64);
    }
    println!("chains (incl. singletons) {chains}\tlongest {longest}\tstrips on pure cycles {cyc}\tchain length log2 histogram {hist:?}");
}
