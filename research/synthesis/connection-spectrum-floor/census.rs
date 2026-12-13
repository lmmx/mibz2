//! Journal task T9 (docs/journal/2026-12-08-routing-and-spelling, 17:01Z): the floor before
//! inversion and the connection spectrum, per Wikidata block. Not built by the crate. To run:
//!   cp research/synthesis/connection-spectrum-floor/census.rs examples/t9_census.rs
//!   cargo run --release --example t9_census -- corpora/wikidata.bz2 [MIN_ROWS] > out.jsonl
//! Blocks of at least MIN_ROWS rows (default 65,536) are numbered among themselves, as
//! MONODROMY's `geo` and `width_orders` number them.
//!
//! Cuts are positions p in (0, n): the boundary between rows p - 1 and p.
//! - T, top cuts: ends of the runs of L (r - 1 of them).
//! - B, bottom cuts: ends of the runs' images C[c] + (c's earlier count) + width, read from the
//!   run lengths and C alone, before any inversion (r - 1 of them).
//! - z0 = |T ∩ B|; floor_lc = 2(r - 1) - z0.
//! Checked against the inversion (independent of the formula):
//! - floor_union = |T ∪ B| counted as a set, with B re-derived from LF^{-1};
//! - r_k for k = 1..4 by direct piece counting of pi^k = LF^k (a gap breaks within k steps iff
//!   one of its first k images under LF lies in T), against 1 + Σ_s min(k, l_s);
//! - connections: from each s ∈ B, iterate LF on the gap until it lies in T; each step asserts
//!   LF(p) = LF(p - 1) + 1, the lengths sum to n - 1, #{l = 1} = z0.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let min: usize = args.get(2).map_or(65536, |s| s.parse().unwrap());
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    let mut i = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min {
            census(i, &ll, &counts);
            i += 1;
        }
        syms = b.syms;
    }
}

fn census(block: usize, ll: &[u8], counts: &[u32; 256]) {
    let n = ll.len();
    // runs of L
    let (mut lam, mut byte) = (Vec::new(), Vec::new());
    let mut x = 0;
    while x < n {
        let mut y = x + 1;
        while y < n && ll[y] == ll[x] {
            y += 1;
        }
        lam.push(y - x);
        byte.push(ll[x]);
        x = y;
    }
    let r = lam.len();
    let mut cstart = [0usize; 257];
    for c in 0..256 {
        cstart[c + 1] = cstart[c] + counts[c] as usize;
    }
    assert_eq!(cstart[256], n);
    // --- before inversion: T and B from run lengths and C alone ---
    let mut is_t = vec![false; n + 1];
    let mut is_b = vec![false; n + 1];
    let mut pos = 0;
    let mut seen = cstart;
    for j in 0..r {
        pos += lam[j];
        let c = byte[j] as usize;
        seen[c] += lam[j];
        is_t[pos] = true;
        is_b[seen[c]] = true;
    }
    is_t[n] = false;
    is_b[n] = false;
    let nt = is_t.iter().filter(|&&v| v).count();
    let nb = is_b.iter().filter(|&&v| v).count();
    assert_eq!(nt, r - 1);
    assert_eq!(nb, r - 1);
    let z0 = (1..n).filter(|&p| is_t[p] && is_b[p]).count();
    let floor_lc = 2 * (r - 1) - z0;
    // --- inversion: LF, and B again from LF^{-1} ---
    let mut lf = vec![0u32; n];
    let mut next = cstart;
    for (x, &c) in ll.iter().enumerate() {
        lf[x] = next[c as usize] as u32;
        next[c as usize] += 1;
    }
    let mut inv = vec![0u32; n];
    for x in 0..n {
        inv[lf[x] as usize] = x as u32;
    }
    let mut run_of = vec![0u32; n];
    {
        let mut p = 0;
        for j in 0..r {
            for q in p..p + lam[j] {
                run_of[q] = j as u32;
            }
            p += lam[j];
        }
    }
    let mut union = 0;
    for p in 1..n {
        let b_inv = run_of[inv[p - 1] as usize] != run_of[inv[p] as usize];
        assert_eq!(b_inv, is_b[p], "B from L and C differs from LF^-1 at {p}");
        union += (is_t[p] || b_inv) as usize;
    }
    // --- connections ---
    let mut spec: BTreeMap<usize, usize> = BTreeMap::new();
    let mut total = 0usize;
    let mut maxl = 0usize;
    for s in 1..n {
        if !is_b[s] {
            continue;
        }
        let mut p = s;
        let mut l = 1;
        while !is_t[p] {
            let a = lf[p - 1] as usize;
            assert_eq!(lf[p] as usize, a + 1);
            p = a + 1;
            l += 1;
            assert!(l <= n);
        }
        *spec.entry(l).or_default() += 1;
        total += l;
        maxl = maxl.max(l);
    }
    assert_eq!(total, n - 1);
    assert_eq!(spec.values().sum::<usize>(), r - 1);
    assert_eq!(*spec.get(&1).unwrap_or(&0), z0);
    // --- r_k direct, k = 1..4 ---
    let mut rk_direct = [0usize; 5];
    let mut rk_thm = [0usize; 5];
    for kk in 1..=4 {
        let mut breaks = 0;
        for p in 1..n {
            let mut q = p;
            let mut hit = false;
            for j in 0..kk {
                if is_t[q] {
                    hit = true;
                    break;
                }
                if j + 1 < kk {
                    q = lf[q - 1] as usize + 1;
                }
            }
            breaks += hit as usize;
        }
        rk_direct[kk] = 1 + breaks;
        rk_thm[kk] = 1 + spec.iter().map(|(&l, &c)| c * l.min(kk)).sum::<usize>();
    }
    let sp: Vec<String> = spec.iter().map(|(l, c)| format!("[{l},{c}]")).collect();
    println!(
        "{{\"block\":{block},\"n\":{n},\"runs\":{r},\"z0\":{z0},\"floor_lc\":{floor_lc},\"floor_union\":{union},\"rk_direct\":[{},{},{},{}],\"rk_theorem\":[{},{},{},{}],\"max_l\":{maxl},\"spectrum\":[{}]}}",
        rk_direct[1], rk_direct[2], rk_direct[3], rk_direct[4], rk_thm[1], rk_thm[2], rk_thm[3], rk_thm[4],
        sp.join(",")
    );
}
