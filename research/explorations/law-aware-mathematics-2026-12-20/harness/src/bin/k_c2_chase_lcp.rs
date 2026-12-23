//! Real-data kernel `k_c2_chase_lcp`: 233 Open Wikidata blocks (`26,567,581` hops).
//! Compares exact tour parity on real `edges[0..m]` (same 12-lane chase loop):
//!   Arm 0: Uniform spacing `N = 96`
//!   Arm 1: Clustered LCP `N = 96` (`8 x 12` consecutive rows, zero extra anchors!)
//!   Arm 2: Clustered LCP `N = 384` (`32 x 12` consecutive rows)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;

struct ChaseBlock {
    edges: Vec<u32>,
    m: usize,
    bits: u32,
    root: u32,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" { out[c[0].parse::<usize>().unwrap()] = true; }
    }
    out
}

fn build_chase_block(l: &[u8], counts: &[u32; 256], p: u32) -> ChaseBlock {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 { first[c] = acc; acc += counts[c]; }
    let mut is_kept = vec![true; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c { j += 1; }
        if (j - i) as u32 > LIMIT {
            for q in i..j { if q as u32 != p { is_kept[q] = false; } }
        }
        i = j;
    }
    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        psi[next_occ[c] as usize] = pos as u32;
        next_occ[c] += 1;
    }
    let mut kept_rank = vec![u32::MAX; n];
    let mut kept_to_n = Vec::new();
    let mut rk = 0u32;
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = rk;
            kept_to_n.push(pos as u32);
            rk += 1;
        }
    }
    let m = kept_to_n.len();
    let bits = (m as u32).next_power_of_two().trailing_zeros().max(1);
    let mut edges = vec![0u32; m];
    for r in 0..m {
        let mut cur = psi[kept_to_n[r] as usize];
        let code = l[cur as usize] as u32;
        while !is_kept[cur as usize] { cur = psi[cur as usize]; }
        edges[r] = (code << bits) | kept_rank[cur as usize];
    }
    let root = kept_rank[p as usize];
    ChaseBlock { edges, m, bits, root }
}

fn run_chase_12(b: &ChaseBlock, n_anchors: usize, clustered: bool, out_sum: &mut u64) -> usize {
    let m = b.m;
    let mask = (1u32 << b.bits) - 1;
    let mut starts = Vec::with_capacity(n_anchors);
    if !clustered {
        for i in 0..n_anchors {
            starts.push((b.root as usize + i * m / n_anchors) % m);
        }
    } else {
        let nc = n_anchors / 12;
        for c in 0..nc {
            let base = (b.root as usize + c * m / nc) % m;
            for j in 0..12 { starts.push((base + j) % m); }
        }
    }
    let mut edges = b.edges.clone();
    let stop = 0x7FFu32;
    let mut saved = Vec::with_capacity(n_anchors);
    for &s in &starts {
        saved.push(edges[s]);
        edges[s] = (stop << b.bits) | s as u32;
    }
    let mut xor_sum = 0u64;
    let mut visited = 0usize;
    let ep = edges.as_ptr();
    for chunk in saved.chunks_exact(12) {
        let mut lane = [0u32; 12];
        let mut alive = 0xFFFu32;
        for j in 0..12 {
            let e = chunk[j];
            xor_sum = xor_sum.wrapping_add((e >> b.bits) as u64);
            lane[j] = e & mask;
            visited += 1;
        }
        while alive != 0 {
            let mut mbit = alive;
            while mbit != 0 {
                let j = mbit.trailing_zeros() as usize;
                mbit &= mbit - 1;
                let e = unsafe { *ep.add(lane[j] as usize) };
                let code = e >> b.bits;
                if code == stop {
                    alive &= !(1u32 << j);
                } else {
                    xor_sum = xor_sum.wrapping_add(code as u64);
                    lane[j] = e & mask;
                    visited += 1;
                }
            }
        }
    }
    *out_sum = xor_sum;
    visited
}

fn run_chase_refill(b: &ChaseBlock, n_anchors: usize, clustered: bool, out_sum: &mut u64) -> usize {
    let m = b.m;
    let mask = (1u32 << b.bits) - 1;
    let mut starts = Vec::with_capacity(n_anchors);
    if !clustered {
        for i in 0..n_anchors {
            starts.push((b.root as usize + i * m / n_anchors) % m);
        }
    } else {
        let nc = n_anchors / 12;
        for c in 0..nc {
            let base = (b.root as usize + c * m / nc) % m;
            for j in 0..12 { starts.push((base + j) % m); }
        }
    }
    let mut edges = b.edges.clone();
    let stop = 0x7FFu32;
    let mut saved = Vec::with_capacity(n_anchors);
    for &s in &starts {
        saved.push(edges[s]);
        edges[s] = (stop << b.bits) | s as u32;
    }
    let mut xor_sum = 0u64;
    let mut visited = 0usize;
    let ep = edges.as_ptr();
    let mut lane = [0u32; 12];
    let mut alive = 0xFFFu32;
    let mut next_a = 12usize;
    for j in 0..12 {
        let e = saved[j];
        xor_sum = xor_sum.wrapping_add((e >> b.bits) as u64);
        lane[j] = e & mask;
        visited += 1;
    }
    while alive != 0 {
        let mut mbit = alive;
        while mbit != 0 {
            let j = mbit.trailing_zeros() as usize;
            mbit &= mbit - 1;
            let e = unsafe { *ep.add(lane[j] as usize) };
            let code = e >> b.bits;
            if code == stop {
                if next_a < n_anchors {
                    let ne = saved[next_a];
                    next_a += 1;
                    xor_sum = xor_sum.wrapping_add((ne >> b.bits) as u64);
                    lane[j] = ne & mask;
                    visited += 1;
                } else {
                    alive &= !(1u32 << j);
                }
            } else {
                xor_sum = xor_sum.wrapping_add(code as u64);
                lane[j] = e & mask;
                visited += 1;
            }
        }
    }
    *out_sum = xor_sum;
    visited
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
    let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut idx = 0usize;
    let mut blocks = Vec::with_capacity(233);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = idx < is_open.len() && is_open[idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        syms = b.syms;
        if is_o { blocks.push(build_chase_block(&ll, &counts, b.orig_ptr)); }
        idx += 1;
    }

    // Verify exactness on all 233 blocks (sum of codes & exact visit count == m)
    for (bi, blk) in blocks.iter().enumerate() {
        let (mut s0, mut s1, mut s2, mut s3, mut s4) = (0, 0, 0, 0, 0);
        let v0 = run_chase_12(blk, 96, false, &mut s0);
        let v1 = run_chase_12(blk, 96, true, &mut s1);
        let v2 = run_chase_12(blk, 384, true, &mut s2);
        let v3 = run_chase_refill(blk, 96, false, &mut s3);
        let v4 = run_chase_refill(blk, 96, true, &mut s4);
        assert_eq!((v0, v1, v2, v3, v4), (blk.m, blk.m, blk.m, blk.m, blk.m), "visit mismatch blk {bi}");
        assert_eq!((s0, s1, s2, s3, s4), (s0, s0, s0, s0, s0), "code sum mismatch blk {bi}");
    }
    println!("EXACTNESS OK: 233/233 blocks (exact m visits + code-sum parity, all 5 arms)");

    let mut tm = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut work: Vec<Vec<u32>> = blocks.iter().map(|b| b.edges.clone()).collect();
    for r in 0..11 {
        for off in 0..5 {
            let arm = (r + off) % 5;
            let n_a = if arm == 2 { 384 } else { 96 };
            let cl = arm == 1 || arm == 2 || arm == 4;
            let refill = arm >= 3;
            let ts = Instant::now();
            let mut chk = 0u64;
            for (bi, blk) in blocks.iter().enumerate() {
                let m = blk.m;
                let mask = (1u32 << blk.bits) - 1;
                let edges = &mut work[bi];
                let stop = 0x7FFu32;
                let nc = n_a / 12;
                let mut saved = [0u32; 384];
                let mut pos = [0usize; 384];
                if !cl {
                    for i in 0..n_a {
                        let s = (blk.root as usize + i * m / n_a) % m;
                        pos[i] = s;
                        saved[i] = edges[s];
                        edges[s] = (stop << blk.bits) | s as u32;
                    }
                } else {
                    for c in 0..nc {
                        let base = (blk.root as usize + c * m / nc) % m;
                        for j in 0..12 {
                            let s = (base + j) % m;
                            pos[c * 12 + j] = s;
                            saved[c * 12 + j] = edges[s];
                            edges[s] = (stop << blk.bits) | s as u32;
                        }
                    }
                }
                let ep = edges.as_ptr();
                if !refill {
                    for c in 0..nc {
                        let mut lane = [0u32; 12];
                        let mut alive = 0xFFFu32;
                        for j in 0..12 {
                            let e = saved[c * 12 + j];
                            chk = chk.wrapping_add((e >> blk.bits) as u64);
                            lane[j] = e & mask;
                        }
                        while alive != 0 {
                            let mut mbit = alive;
                            while mbit != 0 {
                                let j = mbit.trailing_zeros() as usize;
                                mbit &= mbit - 1;
                                let e = unsafe { *ep.add(lane[j] as usize) };
                                let code = e >> blk.bits;
                                if code == stop {
                                    alive &= !(1u32 << j);
                                } else {
                                    chk = chk.wrapping_add(code as u64);
                                    lane[j] = e & mask;
                                }
                            }
                        }
                    }
                } else {
                    let mut lane = [0u32; 12];
                    let mut alive = 0xFFFu32;
                    let mut next_a = 12usize;
                    for j in 0..12 {
                        let e = saved[j];
                        chk = chk.wrapping_add((e >> blk.bits) as u64);
                        lane[j] = e & mask;
                    }
                    while alive != 0 {
                        let mut mbit = alive;
                        while mbit != 0 {
                            let j = mbit.trailing_zeros() as usize;
                            mbit &= mbit - 1;
                            let e = unsafe { *ep.add(lane[j] as usize) };
                            let code = e >> blk.bits;
                            if code == stop {
                                if next_a < n_a {
                                    let ne = saved[next_a];
                                    next_a += 1;
                                    chk = chk.wrapping_add((ne >> blk.bits) as u64);
                                    lane[j] = ne & mask;
                                } else {
                                    alive &= !(1u32 << j);
                                }
                            } else {
                                chk = chk.wrapping_add(code as u64);
                                lane[j] = e & mask;
                            }
                        }
                    }
                }
                for i in 0..n_a { edges[pos[i]] = saved[i]; }
            }
            std::hint::black_box(chk);
            tm[arm].push(ts.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let m_tot: f64 = blocks.iter().map(|b| b.m as f64).sum();
    let names = [
        "Arm 0: uniform  N=96   ",
        "Arm 1: cluster  N=96   ",
        "Arm 2: cluster  N=384  ",
        "Arm 3: unif-ref N=96   ",
        "Arm 4: clus-ref N=96   ",
    ];
    for v in &mut tm { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
    let base = tm[0][5];
    let base_ref = tm[3][5];
    for i in 0..5 {
        let extra = if i == 4 { format!(" ({:.3}x vs unif-ref)", tm[i][5] / base_ref) } else { String::new() };
        println!("{} : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.3} ns/row){}",
            names[i], tm[i][5], tm[i][0], tm[i][10], tm[i][5] / base, tm[i][5] * 1e6 / m_tot, extra);
    }
}
