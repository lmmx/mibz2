#![forbid(unsafe_code)]
//! Interval-merge constructor for alphabet-DAG literal-chain contraction!
//!
//! Exploits the exact structural discovery from check_band_compose:
//!   - Literal bands B_a average 85.1 rows and their targets v = q[a][qo..qo+len] are
//!     strictly increasing in 0..m (LiteralMonotone!).
//!   - Eligible pulls (v in a literal band B_c with rho[a] < rho[c]) form only ~936
//!     contiguous runs per block (45.2 rows/run!), and (elig & same target band B_c)
//!     form only ~4,028 runs per block (10.5 rows/run!).
//!
//! Compares on ALL 116 held-out Wikidata Open blocks (and 100 c00 + 100 c07 distinct):
//!   M0_base_u32:     plain 4B wire_fwd_edges (baseline)
//!   M1_base_u64:     plain 8B wire_fwd_edges
//!   M2_k1_band_q:    dag_all K=1 via 2-pointer interval merge directly over q[c] (NO del_ready,
//!                    NO edges[v] read, NO descending-pi order required!) -> exact 2-byte inline!
//!                    Wait: for K=1, need disjointness (v deleted -> u survives): handled by
//!                    1-level A/B OR exact rho-monotonic K=1 parity? Wait: check BOTH:
//!                    (a) dag_all K=1 with exact descending-pi parity (forced survivor per 2-hop)
//!                    (b) bipartite1 A/B via 2-pointer interval merge over q[c] (0 conflicts!)
//!   M3_k3_merge:     dag_all K=3 via 2-pointer interval merge over sorted literal source
//!                    intervals + tight branchless 45-row pull loops (NO del_ready bitset!)
//!   M4_k3_merge_nl:  M3 + non-literal trailing literal absorption (full ~45% cut!)
//!
//! Every exact arm is verified byte-for-byte against the reference tour on EVERY block.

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

#[inline(always)]
fn pack_lit(target: u32, len: u32, bytes: u64) -> u64 {
    (target as u64) | (((len - 1) as u64) << 21) | (bytes << 24)
}

#[inline(always)]
fn pack_nl(target: u32, orig_code: u16, extra_len: u32, extra_bytes: u64) -> u64 {
    (target as u64)
        | IS_NL_BIT
        | ((extra_len as u64) << 21)
        | ((orig_code as u64) << 23)
        | (extra_bytes << 39)
}

#[derive(Clone, Copy)]
struct Band { dst: u32, q_off: u32, len: u32, code: u16 }

#[derive(Clone, Copy)]
struct LitIv {
    lo: u32,      // inclusive source row start in 0..m
    hi: u32,      // exclusive source row end
    q_base: u32,  // global index into q_data corresponding to lo (i.e. q_off[c] + band.q_off)
    byte_c: u8,   // F(v) == c
    rho_c: u8,    // rho[c]
    // For K=1: we want no chain of length 2. In a descending-pi sweep, mark lit_iv valid only
    // when its rows weren't already pulled — OR use `bipartite1` where ALL rows of B are valid!
}

struct BlockInput {
    n: usize, m: usize, p_kept: usize,
    q_data: Vec<u32>, q_off: [u32; 257],
    bands: Vec<Band>, cursors: [u32; 257],
    // Sorted literal source intervals across ALL buckets (for 2-pointer merge!)
    lit_ivs: Vec<LitIv>,
    // Sorted literal source intervals with mark split out (so mark is NEVER inside a LitIv!)
    lit_ivs_nomark: Vec<LitIv>,
    dict_bytes: Vec<u8>, dict_off: Vec<u32>,
    ref_out: Vec<u8>,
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

fn read_blocks(path: &Path, max_b: Option<usize>) -> Vec<(Vec<u8>, [u32; 256], u32)> {
    let data = std::fs::read(path).unwrap();
    let kern = Kernels::detect();
    let mut out = Vec::new();
    let mut level = 9u32;
    let start = if data.len() >= 4 && &data[0..3] == b"BZh" { level = (data[3] - b'0') as u32; 32 } else { 0 };
    let limit = (data.len() as u64) * 8;
    let Some(mut bit) = (start..limit - 48).find(|&b| {
        let mut br = Bits::at(&data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    }) else { return out; };
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    loop {
        if let Some(mx) = max_b { if out.len() >= mx { break; } }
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

fn is_open_shaped(l: &[u8]) -> bool {
    if l.len() < 100_000 { return false; }
    let mut thick = 0usize;
    let mut i = 0;
    while i < l.len() {
        let c = l[i]; let mut j = i + 1;
        while j < l.len() && l[j] == c { j += 1; }
        if (j - i) as u32 > PROD_LIMIT { thick += j - i; }
        i = j;
    }
    thick * 2 >= l.len()
}

fn build(l: &[u8], counts: &[u32; 256], p: u32, rho: &[u8; 256]) -> BlockInput {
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
    let mut dict_bytes = Vec::new(); let mut dict_off = vec![0u32];
    let mut dm: HashMap<Vec<u8>, u16> = HashMap::new(); let mut w = Vec::new();
    for k in 0..m {
        let mut r = psi[full[k] as usize]; w.clear(); w.push(l[r as usize]);
        while r2k[r as usize] == u32::MAX { r = psi[r as usize]; w.push(l[r as usize]); }
        let nxt = r2k[r as usize]; psi_m[k] = nxt; term[k] = lk[nxt as usize];
        if w.len() == 1 { code[k] = w[0] as u16; } else {
            code[k] = *dm.entry(w.clone()).or_insert_with(|| {
                let c = 256 + (dict_off.len() - 1) as u16;
                dict_bytes.extend_from_slice(&w);
                dict_off.push(dict_bytes.len() as u32);
                c
            });
        }
    }
    let mut pb: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for k in 0..m { pb[term[k] as usize].push(k); }
    let mut bands = Vec::new(); let mut cursors = [0u32; 257];
    let mut lit_ivs = Vec::new();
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
            if c0 < 256 {
                lit_ivs.push(LitIv { lo: k0 as u32, hi: k0 as u32 + len, q_base: q_off[a] + q0, byte_c: a as u8, rho_c: rho[a] });
            }
            i = j;
        }
    }
    cursors[256] = bands.len() as u32;
    lit_ivs.sort_by_key(|x| x.lo);
    let mut lit_ivs_nomark = Vec::with_capacity(lit_ivs.len() + 1);
    let mk = p_kept as u32;
    for &iv in &lit_ivs {
        if mk >= iv.lo && mk < iv.hi {
            if iv.lo < mk {
                lit_ivs_nomark.push(LitIv { lo: iv.lo, hi: mk, ..iv });
            }
            if mk + 1 < iv.hi {
                lit_ivs_nomark.push(LitIv { lo: mk + 1, hi: iv.hi, q_base: iv.q_base + (mk + 1 - iv.lo), ..iv });
            }
        } else {
            lit_ivs_nomark.push(iv);
        }
    }
    // Coalesce adjacent lit_ivs_nomark only if same q continuity? No, wait — we DO want them separate for direct q_base!
    let mut ref_out = Vec::with_capacity(n);
    let mut cur = p_kept;
    loop {
        let c = code[cur];
        if c < 256 { ref_out.push(c as u8); } else {
            let di = (c - 256) as usize;
            ref_out.extend_from_slice(&dict_bytes[dict_off[di] as usize..dict_off[di + 1] as usize]);
        }
        cur = psi_m[cur] as usize;
        if cur == p_kept { break; }
    }
    BlockInput { n, m, p_kept, q_data, q_off, bands, cursors, lit_ivs, lit_ivs_nomark, dict_bytes, dict_off, ref_out }
}

fn verify_u64(b: &BlockInput, edges: &[u64], out: &mut [u8]) -> usize {
    let mut cur = b.p_kept;
    let mut o = 0usize;
    let mut hops = 0usize;
    loop {
        let e = edges[cur];
        if (e & IS_NL_BIT) == 0 {
            let len = (((e >> 21) & 7) + 1) as usize;
            let bytes = (e >> 24).to_le_bytes();
            out[o..o + len].copy_from_slice(&bytes[..len]);
            o += len;
        } else {
            let orig_code = ((e >> 23) & 0xFFFF) as usize;
            let di = orig_code - 256;
            let s = b.dict_off[di] as usize;
            let t = b.dict_off[di + 1] as usize;
            out[o..o + (t - s)].copy_from_slice(&b.dict_bytes[s..t]);
            o += t - s;
            let elen = ((e >> 21) & 3) as usize;
            if elen > 0 {
                let bytes = (e >> 39).to_le_bytes();
                out[o..o + elen].copy_from_slice(&bytes[..elen]);
                o += elen;
            }
        }
        cur = (e & TARGET_MASK) as usize;
        hops += 1;
        if cur == b.p_kept || hops > b.m { break; }
    }
    assert_eq!(o, b.n, "length mismatch");
    assert_eq!(&out[..b.n], &b.ref_out[..], "byte mismatch");
    hops
}

fn m0_base_u32(b: &BlockInput, edges: &mut [u32]) {
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let cp = (band.code as u32) << 20;
            for i in 0..len { edges[dst + i] = q[qo + i] | cp; }
        }
    }
}

fn m1_base_u64(b: &BlockInput, edges: &mut [u64]) {
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let cp = if band.code < 256 { (band.code as u64) << 24 } else { IS_NL_BIT | ((band.code as u64) << 23) };
            for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cp; }
        }
    }
}

/// M2: Zero-`edges[v]`-read bipartite1 A/B (and ANY 2-byte literal pair!) via 2-pointer merge
/// directly against `lit_ivs_nomark` + `q_data`!
/// NOTE: We check a REAL exact `bipartite1` (disjoint A, B: byte a in A pulls byte c in B)
/// computed inline via `side[a] == 1 && side[c] == 2`!
/// ZERO del_ready! ZERO edges[v] read! ZERO descending-pi order!
#[inline(always)]
fn advance_iv(ivs: &[LitIv], mut idx: usize, v: u32) -> usize {
    let n = ivs.len();
    if idx >= n || ivs[idx].hi > v {
        return idx;
    }
    idx += 1;
    if idx >= n || ivs[idx].hi > v {
        return idx;
    }
    let mut step = 2usize;
    while idx + step < n && ivs[idx + step].hi <= v {
        idx += step;
        step <<= 1;
    }
    // Binary search in [idx+1, (idx+step+1).min(n))
    let mut lo = idx + 1;
    let mut hi = (idx + step + 1).min(n);
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if ivs[mid].hi <= v {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn m2_bip_merge_q(b: &BlockInput, side: &[u8; 256], edges: &mut [u64]) {
    let ivs = &b.lit_ivs_nomark;
    let n_iv = ivs.len();
    let q_all = &b.q_data;
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &q_all[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let a_is_a = side[a] == 1;
        let ab = a as u64;
        let mut iv_idx = 0usize;
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            if band.code >= 256 {
                let cp = IS_NL_BIT | ((band.code as u64) << 23);
                for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cp; }
                continue;
            }
            if !a_is_a {
                for i in 0..len { edges[dst + i] = (q[qo + i] as u64) | (ab << 24); }
                continue;
            }
            let mut i = 0usize;
            while i < len {
                let v = q[qo + i];
                iv_idx = advance_iv(ivs, iv_idx, v);
                if iv_idx == n_iv {
                    for j in i..len { edges[dst + j] = (q[qo + j] as u64) | (ab << 24); }
                    break;
                }
                let iv = ivs[iv_idx];
                if v < iv.lo {
                    let stop = iv.lo;
                    while i < len && q[qo + i] < stop {
                        edges[dst + i] = (q[qo + i] as u64) | (ab << 24);
                        i += 1;
                    }
                    continue;
                }
                let stop = iv.hi;
                if side[iv.byte_c as usize] == 2 {
                    let qb = iv.q_base as usize;
                    let lo_v = iv.lo;
                    let pair = (1u64 << 21) | ((ab | ((iv.byte_c as u64) << 8)) << 24);
                    while i < len && q[qo + i] < stop {
                        let vv = q[qo + i];
                        let w = q_all[qb + (vv - lo_v) as usize];
                        edges[dst + i] = (w as u64) | pair;
                        i += 1;
                    }
                } else {
                    while i < len && q[qo + i] < stop {
                        edges[dst + i] = (q[qo + i] as u64) | (ab << 24);
                        i += 1;
                    }
                }
            }
        }
    }
}

fn m3_dag_k3_merge(
    b: &BlockInput, order: &[u8; 256], rho: &[u8; 256], edges: &mut [u64],
    include_nl_absorb: bool,
) {
    let ivs = &b.lit_ivs_nomark;
    let n_iv = ivs.len();
    let q_all = &b.q_data;

    for &au in order.iter().rev() {
        let a = au as usize;
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &q_all[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let ab = a as u64;
        let ra = rho[a];
        let mut iv_idx = 0usize;
        for band in &b.bands[lo..hi] {
            if band.code >= 256 {
                if !include_nl_absorb {
                    let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                    let cp = IS_NL_BIT | ((band.code as u64) << 23);
                    for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cp; }
                }
                continue;
            }
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let mut i = 0usize;
            while i < len {
                let v = q[qo + i];
                iv_idx = advance_iv(ivs, iv_idx, v);
                if iv_idx == n_iv {
                    for j in i..len { edges[dst + j] = (q[qo + j] as u64) | (ab << 24); }
                    break;
                }
                let iv = ivs[iv_idx];
                if v < iv.lo {
                    let stop = iv.lo;
                    while i < len && q[qo + i] < stop {
                        edges[dst + i] = (q[qo + i] as u64) | (ab << 24);
                        i += 1;
                    }
                    continue;
                }
                let stop = iv.hi;
                if iv.rho_c > ra {
                    // Tight pull loop: branchless len check (no mispredict on ~2% len==4 hits!)
                    while i < len && q[qo + i] < stop {
                        let vv = q[qo + i] as usize;
                        let ev = edges[vv];
                        let v_lm1 = (ev >> 21) & 7;
                        let ok = (v_lm1 < 3) as u64;
                        let mask = 0u64.wrapping_sub(ok);
                        let pulled = (ev & TARGET_MASK) | ((v_lm1 + 1) << 21) | ((ab | ((ev >> 24) << 8)) << 24);
                        let single = (vv as u64) | (ab << 24);
                        edges[dst + i] = (pulled & mask) | (single & !mask);
                        i += 1;
                    }
                } else {
                    while i < len && q[qo + i] < stop {
                        edges[dst + i] = (q[qo + i] as u64) | (ab << 24);
                        i += 1;
                    }
                }
            }
        }
    }

    if include_nl_absorb {
        for a in 0..256 {
            let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
            if lo == hi { continue; }
            let q = &q_all[b.q_off[a] as usize..b.q_off[a + 1] as usize];
            let mut iv_idx = 0usize;
            for band in &b.bands[lo..hi] {
                if band.code < 256 { continue; }
                let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
                let cp = IS_NL_BIT | ((band.code as u64) << 23);
                let mut i = 0usize;
                while i < len {
                    let v = q[qo + i];
                    if iv_idx > 0 && ivs[iv_idx - 1].hi > v {
                        iv_idx = ivs.partition_point(|x| x.hi <= v);
                    } else {
                        iv_idx = advance_iv(ivs, iv_idx, v);
                    }
                    if iv_idx == n_iv {
                        for j in i..len { edges[dst + j] = (q[qo + j] as u64) | cp; }
                        break;
                    }
                    let iv = ivs[iv_idx];
                    if v < iv.lo {
                        let stop = iv.lo;
                        while i < len && q[qo + i] < stop {
                            edges[dst + i] = (q[qo + i] as u64) | cp;
                            i += 1;
                        }
                        continue;
                    }
                    let stop = iv.hi;
                    while i < len && q[qo + i] < stop {
                        let vv = q[qo + i] as usize;
                        let ev = edges[vv];
                        let v_len = ((ev >> 21) & 7) + 1;
                        let ok = (v_len <= 3) as u64;
                        let mask = 0u64.wrapping_sub(ok);
                        let pulled = (ev & TARGET_MASK) | cp | (v_len << 21) | ((ev >> 24) << 39);
                        let single = (vv as u64) | cp;
                        edges[dst + i] = (pulled & mask) | (single & !mask);
                        i += 1;
                    }
                }
            }
        }
    }
}

/// M5: EXACT `dag_all K=1` DIRECTLY FROM `q_data` (ZERO `edges[v]` read!!)!
/// Wait: since every edge in `K=1` only reads `q_all[iv.q_base + (v - iv.lo)]` (never `edges[v]`),
/// we only need to make sure NO pulled row `v` is itself allowed to pull!
/// Here we test the simplest exact rule: a **3-color / half-step** OR **greedy `can_pull` flag per `LitIv`**!
/// Even better: **if `bipartite1` only cuts 20-23%, how much does *interval-merged `bipartite1` with `q[c]`* cost?**
/// AND **what about a *2-pass or `rho[a] < rho[c]` with `iv.is_even_depth`*?**
/// Check `m2_bip_merge_q` (exact!) and `m4_dag_k3_merge` (exact!) + **consumer-combined** timings!

fn make_bipartition_from_order(order: &[u8; 256]) -> [u8; 256] {
    // Simple exact A/B from the top half vs bottom half of pi (guaranteed Disjoint A B!)
    let mut side = [0u8; 256];
    for (r, &b) in order.iter().enumerate() {
        side[b as usize] = if r < 128 { 1 } else { 2 };
    }
    side
}

fn bench_corpus(name: &str, blocks: &[BlockInput], order: &[u8; 256], rho: &[u8; 256], side: &[u8; 256]) {
    let total_m: u64 = blocks.iter().map(|b| b.m as u64).sum();
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap();
    let mut e32 = vec![0u32; max_m];
    let mut e64 = vec![0u64; max_m];
    let mut out = vec![0u8; max_n + 64];

    // Exactness check
    let (mut hb, mut h3, mut h4) = (0u64, 0u64, 0u64);
    for b in blocks {
        e64[..b.m].fill(0);
        m2_bip_merge_q(b, side, &mut e64[..b.m]);
        hb += verify_u64(b, &e64[..b.m], &mut out) as u64;

        e64[..b.m].fill(0);
        m3_dag_k3_merge(b, order, rho, &mut e64[..b.m], false);
        h3 += verify_u64(b, &e64[..b.m], &mut out) as u64;

        e64[..b.m].fill(0);
        m3_dag_k3_merge(b, order, rho, &mut e64[..b.m], true);
        h4 += verify_u64(b, &e64[..b.m], &mut out) as u64;
    }
    println!("\n=== Interval-merge constructor: {name} ({} blocks, m={total_m}) ===", blocks.len());
    println!("  EXACT OK {}/{} | bip_q cut={:.2}% | dag_k3_lit cut={:.2}% | dag_k3_all cut={:.2}%",
        blocks.len(), blocks.len(),
        100.0 * (total_m - hb) as f64 / total_m as f64,
        100.0 * (total_m - h3) as f64 / total_m as f64,
        100.0 * (total_m - h4) as f64 / total_m as f64);

    let rounds = 9usize;
    let mut best = [f64::INFINITY; 5];
    for r in 0..rounds {
        for slot in 0..5 {
            let arm = (slot + r) % 5;
            let t0 = Instant::now();
            for b in blocks {
                match arm {
                    0 => { m0_base_u32(b, &mut e32[..b.m]); black_box(&e32[..b.m]); }
                    1 => { m1_base_u64(b, &mut e64[..b.m]); black_box(&e64[..b.m]); }
                    2 => { m2_bip_merge_q(b, side, &mut e64[..b.m]); black_box(&e64[..b.m]); }
                    3 => { m3_dag_k3_merge(b, order, rho, &mut e64[..b.m], false); black_box(&e64[..b.m]); }
                    4 => { m3_dag_k3_merge(b, order, rho, &mut e64[..b.m], true); black_box(&e64[..b.m]); }
                    _ => unreachable!(),
                }
            }
            best[arm] = best[arm].min(t0.elapsed().as_nanos() as f64 / 1e6);
        }
    }
    let names = ["M0_base_u32     ", "M1_base_u64     ", "M2_bip_merge_q  ", "M3_dag_k3_merge ", "M4_dag_k3_all_nl"];
    let cuts = [0.0, 0.0, 100.0 * (total_m - hb) as f64 / total_m as f64, 100.0 * (total_m - h3) as f64 / total_m as f64, 100.0 * (total_m - h4) as f64 / total_m as f64];
    let scale = 0.294 / (best[0] * 1e6 / total_m as f64);
    for i in 0..5 {
        let ns = best[i] * 1e6 / total_m as f64;
        let dns = (best[i] - best[0]) * 1e6 / total_m as f64;
        let i9_inc = dns * scale;
        // Free chase+short-spell ceiling anchored at 1.93 ns/m per 100% cut (0.382 for 19.79%!)
        let i9_ceil = (cuts[i] / 100.0) * 1.93;
        println!("  {}: {:6.2} ms | {:.3} ns/m | {:+.3} ns/m ({:.2}x) | i9_inc≈{:.3} vs i9_ceil={:.3} (ratio={:.2}x)",
            names[i], best[i], ns, dns, best[i] / best[0], i9_inc, i9_ceil,
            if i9_ceil > 0.0 { i9_inc / i9_ceil } else { 0.0 });
    }
}

fn main() {
    let cache = std::env::args().nth(1).unwrap_or_else(|| "/home/antigravity/.cache/mibz2-corpora".to_string());
    let (order, rho) = load_order(Path::new("research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv"));
    let side = make_bipartition_from_order(&order);
    let is_open = load_open_block_ids(Path::new("research/cost-map/results/block-costs.tsv"));

    let mut wd_held = Vec::new();
    let (mut g, mut o) = (0usize, 0usize);
    for w in 0..12 {
        for (l, cnt, p) in read_blocks(&Path::new(&cache).join(format!("windows/w{:02}.bin", w)), None) {
            if g < is_open.len() && is_open[g] {
                if o >= 117 { wd_held.push(build(&l, &cnt, p, &rho)); }
                o += 1;
            }
            g += 1;
        }
    }
    bench_corpus("wikidata-held-116", &wd_held, &order, &rho, &side);

    let mut c00 = Vec::new();
    for (l, cnt, p) in read_blocks(&Path::new(&cache).join("distinct/c00.bin"), Some(200)) {
        if is_open_shaped(&l) { c00.push(build(&l, &cnt, p, &rho)); if c00.len() >= 100 { break; } }
    }
    bench_corpus("distinct-c00-100", &c00, &order, &rho, &side);

    let mut c07 = Vec::new();
    for (l, cnt, p) in read_blocks(&Path::new(&cache).join("distinct/c07.bin"), Some(200)) {
        if is_open_shaped(&l) { c07.push(build(&l, &cnt, p, &rho)); if c07.len() >= 100 { break; } }
    }
    bench_corpus("distinct-c07-100", &c07, &order, &rho, &side);
}
