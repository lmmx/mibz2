#![forbid(unsafe_code)]
//! How many interval hops build Open's bands if each strip whose image lies in one strip is
//! composed with that strip once, and only the rest split intervals? Every band is checked row by
//! row against the first return of LF to the retained rows.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
const LIMIT: u32 = 16;
const NO: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Strip { from: u32, to: u32, w: u32 }

fn strips(l: &[u8], p: u32, c0: &[u32; 256]) -> Vec<Strip> {
    let mut at = *c0;
    let (mut v, mut i) = (Vec::new(), 0);
    while i < l.len() {
        let c = l[i] as usize;
        let mut j = i + 1;
        while j < l.len() && l[j] == l[i] { j += 1; }
        let (from, w, to) = (i as u32, (j - i) as u32, at[c]);
        at[c] += w;
        if w > LIMIT {
            if p >= from && p < from + w {
                let k = p - from;
                if k > 0 { v.push(Strip { from, to, w: k }); }
                if k + 1 < w { v.push(Strip { from: p + 1, to: to + k + 1, w: w - k - 1 }); }
            } else { v.push(Strip { from, to, w }); }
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
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let mut z = [0u64; 12];
    let mut worst = 0f64;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, Kernels::detect()).unwrap();
        if open.get(idx) == Some(&true) {
            let n = l.len() as u32;
            let (mut c0, mut acc) = ([0u32; 256], 0);
            for a in 0..256 { c0[a] = acc; acc += counts[a]; }
            let s = strips(&l, b.orig_ptr, &c0);
            let mut img: Vec<usize> = (0..s.len()).collect();
            img.sort_unstable_by_key(|&i| s[i].to);
            let find = |x: u32| s.partition_point(|q| q.from + q.w <= x);
            // parent: the strip holding the whole image
            let par: Vec<u32> = s.iter().map(|a| {
                let j = find(a.to);
                if j < s.len() && s[j].from <= a.to && a.to + a.w <= s[j].from + s[j].w { j as u32 } else { NO }
            }).collect();
            // composed displacement and root of each strip, memoised (one composition a strip)
            let mut root = vec![NO; s.len()];
            let mut disp = vec![0i64; s.len()];
            let mut len = vec![0u32; s.len()];
            let (mut stack, mut compose, mut bytes) = (Vec::new(), 0u64, 0u64);
            for i in 0..s.len() {
                let mut q = i;
                while root[q] == NO && par[q] != NO { stack.push(q); q = par[q] as usize; }
                if root[q] == NO { root[q] = q as u32; disp[q] = s[q].to as i64 - s[q].from as i64; len[q] = 1; }
                while let Some(c) = stack.pop() {
                    let u = par[c] as usize;
                    root[c] = root[u];
                    disp[c] = s[c].to as i64 - s[c].from as i64 + disp[u];
                    len[c] = len[u] + 1;
                    compose += 1;
                    bytes += len[c] as u64;
                }
            }
            // entries: strip rows that are the image of no strip
            let mut work: Vec<(u32, u32, u32, u32)> = Vec::new(); // (start row, width, first row, length)
            let mut entries = 0u64;
            {
                let mut k = 0;
                for a in &s {
                    let (mut x, end) = (a.from, a.from + a.w);
                    while k < img.len() && s[img[k]].to + s[img[k]].w <= x { k += 1; }
                    let mut h = k;
                    while x < end {
                        let (lo, hi) = if h < img.len() { (s[img[h]].to, s[img[h]].to + s[img[h]].w) } else { (n, n) };
                        if lo > x { let e = lo.min(end); work.push((x, e - x, x, 0)); entries += 1; x = e; } else { x = hi.max(x); h += 1; }
                        if lo >= end { break; }
                    }
                }
            }
            // each work item lies in one strip: jump to its root's image, split there
            let mut lf = vec![0u32; n as usize];
            let mut at = c0;
            for (i, &c) in l.iter().enumerate() { lf[i] = at[c as usize]; at[c as usize] += 1; }
            let mut thin = vec![true; n as usize];
            for a in &s { for r in a.from..a.from + a.w { thin[r as usize] = false; } }
            let (mut hops, mut pieces, mut bands, mut rows, mut word) = (0u64, 0u64, 0u64, 0u64, 0u64);
            while let Some((x, w, first, ln)) = work.pop() {
                hops += 1;
                let j = find(x);
                let y = (x as i64 + disp[j]) as u32;
                let ln = ln + len[j];
                word += len[j] as u64;
                let (mut u, end) = (y, y + w);
                let mut k = find(u);
                while u < end {
                    let (kf, ke) = if k < s.len() { (s[k].from, s[k].from + s[k].w) } else { (n, n) };
                    pieces += 1;
                    if u < kf {
                        let e = kf.min(end);
                        // exact: every row of the band returns here after `ln` steps and not before
                        for d in 0..e - u {
                            let mut r = first + (u - y) + d;
                            let mut t = 0;
                            while !thin[r as usize] { r = lf[r as usize]; t += 1; }
                            assert!(r == u + d && t == ln, "band wrong");
                        }
                        bands += 1;
                        rows += (e - u) as u64;
                        u = e;
                    } else {
                        let e = ke.min(end);
                        work.push((u, e - u, first + (u - y), ln));
                        u = e;
                        k += 1;
                    }
                }
            }
            for (a, v) in z.iter_mut().zip([1, s.len() as u64, entries, compose, hops, pieces, bands, rows, bytes, word]) { *a += v; }
            worst = worst.max(hops as f64 / s.len() as f64);
        }
        idx += 1;
        syms = b.syms;
    }
    for (k, v) in ["blocks", "strips", "entries", "compositions", "hops", "pieces", "nonliteral_bands", "nonliteral_rows", "composed_word_bytes", "hop_word_bytes"].iter().zip(z) { println!("{k}\t{v}"); }
    println!("worst hops/strip in a block\t{worst:.2}");
}
