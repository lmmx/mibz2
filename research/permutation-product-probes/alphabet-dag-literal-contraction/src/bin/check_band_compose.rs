#![forbid(unsafe_code)]
//! Quick check:
//! 1. Exact number of band-level pieces when composing literal bands B_a with literal bands B_c
//!    in descending-pi order (tests whether band-level DAG composition avoids row-level gathers!).
//! 2. Exact W3/W4 timing with byte-table `del_ready: Vec<u8>` vs bitset `u64`, and unrolled 4-way
//!    pull (isolating whether W3's 1.96 ns/m was bit-shift+hits serial dependency).
//! 3. Exact `L`-bucket stride of `q[a]` across `F`-buckets and `B_c` bands.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const PROD_LIMIT: u32 = 16;
const TARGET_MASK: u64 = (1u64 << 20) - 1;
const IS_NL_BIT: u64 = 1u64 << 20;

#[derive(Clone, Copy)]
struct Band { dst: u32, q_off: u32, len: u32, code: u16 }

struct BlockInput {
    m: usize, p_kept: usize,
    q_data: Vec<u32>, q_off: [u32; 257],
    bands: Vec<Band>, cursors: [u32; 257],
    // Source F-order index of literal bands: sorted by dst
    lit_src_bands: Vec<(u32, u32, u8)>, // (dst, end, byte_a)
}

fn load_open_block_ids(p: &Path) -> Vec<bool> {
    let t = std::fs::read_to_string(p).unwrap();
    let mut v = vec![false; 431];
    for (li, l) in t.lines().enumerate() {
        if li == 0 || l.trim().is_empty() { continue; }
        let c: Vec<&str> = l.split('\t').collect();
        if c[1] == "1" { v[c[0].parse::<usize>().unwrap()] = true; }
    }
    v
}

fn load_order(p: &Path) -> ([u8; 256], [u8; 256]) {
    let t = std::fs::read_to_string(p).unwrap();
    let (mut ord, mut rho) = ([0u8; 256], [0u8; 256]);
    for l in t.lines() {
        if l.starts_with('#') || l.trim().is_empty() { continue; }
        let c: Vec<&str> = l.split('\t').collect();
        let r: usize = c[0].parse().unwrap();
        let b: u8 = c[1].parse().unwrap();
        ord[r] = b;
        rho[b as usize] = r as u8;
    }
    (ord, rho)
}

fn read_blocks(path: &Path) -> Vec<(Vec<u8>, [u32; 256], u32)> {
    let data = std::fs::read(path).unwrap();
    let kern = Kernels::detect();
    let mut out = Vec::new();
    let mut level = 9u32;
    let mut start = if data.len() >= 4 && &data[0..3] == b"BZh" { level = (data[3] - b'0') as u32; 32 } else { 0 };
    let _ = start;
    let limit = (data.len() as u64) * 8;
    let Some(mut bit) = (start..limit - 48).find(|&b| {
        let mut br = Bits::at(&data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    }) else { return out; };
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    loop {
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, level, std::mem::take(&mut syms));
        if br.overran() { break; }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                mtf::mtf(&b, &mut ll, &mut counts, kern).unwrap();
                out.push((ll.clone(), counts, b.orig_ptr));
                syms = b.syms;
                bit = end;
            }
            Ok(Item::End(_)) => {
                let at = end.div_ceil(8) as usize;
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        level = (l - b'0') as u32;
                        bit = (at as u64 + 4) * 8;
                        syms = Vec::new();
                    }
                    _ => break,
                }
            }
            Err((k, _)) => panic!("{k}"),
        }
    }
    out
}

fn build(l: &[u8], counts: &[u32; 256], p: u32) -> BlockInput {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 { base[c] = acc; acc += counts[c]; }
    let mut psi = vec![0u32; n];
    for (pos, &s) in l.iter().enumerate() {
        let i = base[s as usize] as usize; base[s as usize] += 1; psi[i] = pos as u32;
    }
    let mut kept = vec![false; n];
    let mut i = 0;
    while i < n {
        let c = l[i]; let mut j = i + 1;
        while j < n && l[j] == c { j += 1; }
        if (j - i) as u32 <= PROD_LIMIT { for r in i..j { kept[r] = true; } }
        i = j;
    }
    kept[p as usize] = true;
    let mut r2k = vec![u32::MAX; n];
    let mut full = Vec::new();
    let mut lk = Vec::new();
    for r in 0..n {
        if kept[r] { r2k[r] = full.len() as u32; full.push(r as u32); lk.push(l[r]); }
    }
    let m = full.len();
    let p_kept = r2k[p as usize] as usize;
    let mut qcnt = [0usize; 256];
    for &b in &lk { qcnt[b as usize] += 1; }
    let mut q_off = [0u32; 257]; let mut qcur = [0u32; 256];
    for c in 0..256 { q_off[c + 1] = q_off[c] + qcnt[c] as u32; qcur[c] = q_off[c]; }
    let mut q_data = vec![0u32; m]; let mut qpos = vec![0u32; m];
    for (k, &b) in lk.iter().enumerate() {
        let pos = qcur[b as usize]; q_data[pos as usize] = k as u32; qpos[k] = pos - q_off[b as usize]; qcur[b as usize] += 1;
    }
    let mut psi_m = vec![0u32; m]; let mut code = vec![0u16; m]; let mut term = vec![0u8; m];
    let mut dm: HashMap<Vec<u8>, u16> = HashMap::new(); let mut w = Vec::new(); let mut nc = 256u16;
    for k in 0..m {
        let mut r = psi[full[k] as usize]; w.clear(); w.push(l[r as usize]);
        while r2k[r as usize] == u32::MAX { r = psi[r as usize]; w.push(l[r as usize]); }
        let nxt = r2k[r as usize]; psi_m[k] = nxt; term[k] = lk[nxt as usize];
        if w.len() == 1 { code[k] = w[0] as u16; } else {
            code[k] = *dm.entry(w.clone()).or_insert_with(|| { let c = nc; nc += 1; c });
        }
    }
    let mut pb: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for k in 0..m { pb[term[k] as usize].push(k); }
    let mut bands = Vec::new(); let mut cursors = [0u32; 257]; let mut lit_src_bands = Vec::new();
    for a in 0..256 {
        cursors[a] = bands.len() as u32;
        let rows = &mut pb[a];
        rows.sort_by_key(|&k| qpos[psi_m[k] as usize]);
        let mut i = 0;
        while i < rows.len() {
            let k0 = rows[i]; let q0 = qpos[psi_m[k0] as usize]; let c0 = code[k0];
            let mut j = i + 1;
            while j < rows.len() && rows[j] == k0 + (j - i) && qpos[psi_m[rows[j]] as usize] == q0 + (j - i) as u32 && code[rows[j]] == c0 { j += 1; }
            let len = (j - i) as u32;
            bands.push(Band { dst: k0 as u32, q_off: q0, len, code: c0 });
            if c0 < 256 { lit_src_bands.push((k0 as u32, k0 as u32 + len, a as u8)); }
            i = j;
        }
    }
    cursors[256] = bands.len() as u32;
    lit_src_bands.sort_by_key(|x| x.0);
    BlockInput { m, p_kept, q_data, q_off, bands, cursors, lit_src_bands }
}

fn main() {
    let cache = std::env::args().nth(1).unwrap_or_else(|| "/home/antigravity/.cache/mibz2-corpora".to_string());
    let (ord, rho) = load_order(Path::new("research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv"));
    let is_open = load_open_block_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let mut blocks = Vec::new();
    let (mut g, mut o) = (0usize, 0usize);
    for w in 0..12 {
        for (l, cnt, p) in read_blocks(&Path::new(&cache).join(format!("windows/w{:02}.bin", w))) {
            if g < is_open.len() && is_open[g] {
                if o >= 117 { blocks.push(build(&l, &cnt, p)); }
                o += 1;
            }
            g += 1;
        }
    }
    // 1. Count band-level composition pieces & runs of eligible v inside literal bands
    let (mut tot_m, mut tot_lit_bands, mut tot_lit_rows) = (0u64, 0u64, 0u64);
    let (mut tot_elig_runs, mut tot_elig_rows, mut tot_band_switches) = (0u64, 0u64, 0u64);
    let (mut tot_same_f_runs) = 0u64;
    for b in &blocks {
        tot_m += b.m as u64;
        // Map each row k -> (lit_band_id, byte_a)
        let mut row_band = vec![u32::MAX; b.m];
        let mut row_a = vec![255u8; b.m];
        for (bi, &(s, e, ba)) in b.lit_src_bands.iter().enumerate() {
            for r in s..e {
                row_band[r as usize] = bi as u32;
                row_a[r as usize] = ba;
            }
        }
        for a in 0..256 {
            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
            if lo == hi { continue; }
            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
            for band in &b.bands[lo..hi] {
                if band.code >= 256 { continue; }
                tot_lit_bands += 1;
                tot_lit_rows += band.len as u64;
                let mut prev_elig = false;
                let mut prev_bid = u32::MAX;
                let mut prev_fb = 255u8;
                for i in 0..band.len as usize {
                    let v = q[band.q_off as usize + i] as usize;
                    let bid = row_band[v];
                    let fb = row_a[v];
                    let elig = bid != u32::MAX && rho[a] < rho[fb as usize];
                    if elig {
                        tot_elig_rows += 1;
                        if !prev_elig { tot_elig_runs += 1; }
                        if bid != prev_bid { tot_band_switches += 1; }
                        if fb != prev_fb { tot_same_f_runs += 1; }
                        prev_bid = bid;
                        prev_fb = fb;
                    } else {
                        prev_bid = u32::MAX;
                        prev_fb = 255;
                    }
                    prev_elig = elig;
                }
            }
        }
    }
    println!("=== Band-level structure of eligible pulls (wikidata-held-116, m={tot_m}) ===");
    println!("  lit_bands={} ({:.1}/blk), lit_rows={} ({:.2}% of m), mean lit band={:.2} rows",
        tot_lit_bands, tot_lit_bands as f64 / blocks.len() as f64,
        tot_lit_rows, 100.0 * tot_lit_rows as f64 / tot_m as f64,
        tot_lit_rows as f64 / tot_lit_bands as f64);
    println!("  elig_rows={} ({:.2}% of m)", tot_elig_rows, 100.0 * tot_elig_rows as f64 / tot_m as f64);
    println!("  contiguous elig runs in band: {} ({:.2} rows/run)", tot_elig_runs, tot_elig_rows as f64 / tot_elig_runs as f64);
    println!("  contiguous (elig & same F-bucket) runs: {} ({:.2} rows/run)", tot_same_f_runs, tot_elig_rows as f64 / tot_same_f_runs as f64);
    println!("  contiguous (elig & same target band B_c) runs: {} ({:.2} rows/run)", tot_band_switches, tot_elig_rows as f64 / tot_band_switches as f64);

    // 2. Micro-test: W3 with u8 table (no bit shift) vs u64 bitset, and W4 with u8 table vs u64 bitset!
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();
    let mut e64 = vec![0u64; max_m];
    let mut del_u8 = vec![0u8; max_m];
    let mut del_u64 = vec![0u64; (max_m + 63) >> 6];
    let mut spans = Vec::with_capacity(64);
    let mut clr = Vec::with_capacity(256);
    let mut best = [f64::INFINITY; 5];
    for r in 0..9 {
        for slot in 0..5 {
            let arm = (slot + r) % 5;
            let t0 = Instant::now();
            for b in &blocks {
                match arm {
                    0 => {
                        // Plain W2 order-only
                        for &au in ord.iter().rev() {
                            let a = au as usize;
                            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
                            if lo == hi { continue; }
                            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
                            for band in &b.bands[lo..hi] {
                                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                                let cp = if band.code < 256 { (band.code as u64) << 24 } else { IS_NL_BIT | ((band.code as u64) << 23) };
                                for i in 0..len { e64[dst + i] = q[qo + i] as u64 | cp; }
                            }
                        }
                        black_box(&e64[..b.m]);
                    }
                    1 => {
                        // W3 with u8 array, NO hits sum (just OR into edge tag bit 63)
                        del_u8[..b.m].fill(0);
                        for &au in ord.iter().rev() {
                            let a = au as usize;
                            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
                            if lo == hi { continue; }
                            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
                            let ab = a as u64;
                            for band in &b.bands[lo..hi] {
                                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                                if band.code >= 256 {
                                    let cp = IS_NL_BIT | ((band.code as u64) << 23);
                                    for i in 0..len { e64[dst + i] = q[qo + i] as u64 | cp; }
                                    continue;
                                }
                                for i in 0..len {
                                    let v = q[qo + i] as usize;
                                    e64[dst + i] = (v as u64) | (ab << 24) | ((del_u8[v] as u64) << 63);
                                }
                            }
                            for band in &b.bands[lo..hi] {
                                if band.code < 256 {
                                    del_u8[band.dst as usize..(band.dst + band.len) as usize].fill(1);
                                }
                            }
                        }
                        black_box(&e64[..b.m]);
                    }
                    2 => {
                        // W4 branchy with u8 del_ready
                        del_u8[..b.m].fill(0);
                        let mark = b.p_kept;
                        for &au in ord.iter().rev() {
                            let a = au as usize;
                            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
                            if lo == hi { continue; }
                            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
                            let ab = a as u64;
                            spans.clear(); clr.clear();
                            for band in &b.bands[lo..hi] {
                                if band.code >= 256 { continue; }
                                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                                spans.push((dst, dst + len));
                                for i in 0..len {
                                    let u = dst + i;
                                    let v = q[qo + i] as usize;
                                    if del_u8[v] != 0 {
                                        let ev = e64[v];
                                        let v_len = ((ev >> 21) & 7) + 1;
                                        let nl = v_len + 1;
                                        e64[u] = (ev & TARGET_MASK) | ((nl - 1) << 21) | ((ab | ((ev >> 24) << 8)) << 24);
                                        if nl >= 4 { clr.push(u); }
                                    } else {
                                        e64[u] = (v as u64) | (ab << 24);
                                    }
                                }
                                if mark >= dst && mark < dst + len { clr.push(mark); }
                            }
                            for &(s, e) in &spans { del_u8[s..e].fill(1); }
                            for &u in &clr { del_u8[u] = 0; }
                        }
                        black_box(&e64[..b.m]);
                    }
                    3 => {
                        // W4 branchy with u8 del_ready storing `len_m1 + 1` (1..=3 = eligible, 0 = not eligible)!
                        // Eliminates the extra `if nl >= 4` test on write? Wait: still sets 0.
                        // Even better: only gather `edges[v]` when `del_u8[v] != 0`, AND write `del_u8` inline via a 1-step lag? No, flush at end.
                        let words = (b.m + 63) >> 6;
                        del_u64[..words].fill(0);
                        for &au in ord.iter().rev() {
                            let a = au as usize;
                            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
                            if lo == hi { continue; }
                            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
                            let ab = a as u64;
                            for band in &b.bands[lo..hi] {
                                if band.code >= 256 { continue; }
                                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                                for i in 0..len {
                                    let v = q[qo + i] as usize;
                                    e64[dst + i] = (v as u64) | (ab << 24) | (((del_u64[v >> 6] >> (v & 63)) & 1) << 63);
                                }
                            }
                            for band in &b.bands[lo..hi] {
                                if band.code < 256 {
                                    let s = band.dst as usize; let e = s + band.len as usize;
                                    let w0 = s >> 6; let w1 = (e - 1) >> 6;
                                    if w0 == w1 { del_u64[w0] |= (!0u64 << (s & 63)) & (!0u64 >> (63 - ((e - 1) & 63))); }
                                    else {
                                        del_u64[w0] |= !0u64 << (s & 63);
                                        for w in (w0 + 1)..w1 { del_u64[w] = !0u64; }
                                        del_u64[w1] |= !0u64 >> (63 - ((e - 1) & 63));
                                    }
                                }
                            }
                        }
                        black_box(&e64[..b.m]);
                    }
                    4 => {
                        // Pure K=1 (no len check, no clr vec!) with u8 del_ready storing 0/1!
                        del_u8[..b.m].fill(0);
                        for &au in ord.iter().rev() {
                            let a = au as usize;
                            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
                            if lo == hi { continue; }
                            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
                            let ab = a as u64;
                            spans.clear();
                            for band in &b.bands[lo..hi] {
                                if band.code >= 256 { continue; }
                                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                                let mut had_pull = false;
                                for i in 0..len {
                                    let u = dst + i;
                                    let v = q[qo + i] as usize;
                                    if del_u8[v] != 0 {
                                        let ev = e64[v];
                                        e64[u] = (ev & TARGET_MASK) | (1u64 << 21) | ((ab | ((ev >> 24) << 8)) << 24);
                                        had_pull = true;
                                    } else {
                                        e64[u] = (v as u64) | (ab << 24);
                                    }
                                }
                                let _ = had_pull;
                                spans.push((dst, dst + len));
                            }
                            for &(s, e) in &spans { del_u8[s..e].fill(1); }
                        }
                        black_box(&e64[..b.m]);
                    }
                    _ => unreachable!(),
                }
            }
            best[arm] = best[arm].min(t0.elapsed().as_nanos() as f64 / 1e6);
        }
    }
    let names = [
        "W2_order_only_u64  ",
        "W3a_u8_tag_noG     ",
        "W4a_u8_dag_k3      ",
        "W3b_u64bit_tag_noG ",
        "W4b_u8_dag_k1_nolim",
    ];
    println!("\n=== Byte-table vs bitset & K=1 micro-test (m={tot_m}, min of 9 rounds) ===");
    for i in 0..5 {
        let ns = best[i] * 1e6 / tot_m as f64;
        println!("  {}: {:6.2} ms | {:.3} ns/m | {:+.3} ns/m vs W2", names[i], best[i], ns, ns - best[0] * 1e6 / tot_m as f64);
    }
}
