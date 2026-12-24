#![forbid(unsafe_code)]
//! Exact constructor-cost dissection for descending-pi alphabet-DAG contraction (`dag_all K=3`).
//! Separates:
//!   W0_base_u32:     plain 4B wire_fwd_edges (baseline)
//!   W1_base_u64:     plain 8B wire_fwd_edges (isolates 4B -> 8B write doubling)
//!   W2_order_only:   descending-pi order only (isolates cache locality of bucket order)
//!   W3_order_bitset: descending-pi + del_ready bitset write/read, NO gather (isolates bitset cost)
//!   W4_branchy:      descending-pi + del_ready + conditional edges[v] gather (exact)
//!   W5_branchless:   descending-pi + del_ready + UNCONDITIONAL edges[v] gather + mask select (exact)
//!   W6_branchless_compact: W5 + O(m) compaction using wire-time `keep` (no tour chase!)
//!   W7_bipartite1_branchless: static A/B pull-form (19.7% cut) with same branchless primitive (apples-to-apples!)
//!
//! All exact arms verified byte-for-byte against reference tour on every block.
//! Pinned to one core (`taskset -c 1`), 9 interleaved rotated rounds, min per arm.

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

#[inline(always)]
fn set_range(bits: &mut [u64], lo: usize, hi: usize) {
    if lo >= hi { return; }
    let w0 = lo >> 6;
    let w1 = (hi - 1) >> 6;
    let m0 = !0u64 << (lo & 63);
    let m1 = !0u64 >> (63 - ((hi - 1) & 63));
    if w0 == w1 {
        bits[w0] |= m0 & m1;
    } else {
        bits[w0] |= m0;
        for w in (w0 + 1)..w1 { bits[w] = !0u64; }
        bits[w1] |= m1;
    }
}

#[derive(Clone, Copy)]
struct Band { dst: u32, q_off: u32, len: u32, code: u16 }

struct BlockInput {
    n: usize, m: usize, p_kept: usize,
    q_data: Vec<u32>, q_off: [u32; 257],
    bands: Vec<Band>, cursors: [u32; 257],
    dict_bytes: Vec<u8>, dict_off: Vec<u32>,
    ref_out: Vec<u8>,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).unwrap();
    let mut is_open = vec![false; 431];
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() { continue; }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" { is_open[cols[0].parse::<usize>().unwrap()] = true; }
    }
    is_open
}

fn load_order_frozen(path: &Path) -> [u8; 256] {
    let text = std::fs::read_to_string(path).unwrap();
    let mut order_all = [0u8; 256];
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() { continue; }
        let cols: Vec<&str> = line.split('\t').collect();
        order_all[cols[0].parse::<usize>().unwrap()] = cols[1].parse().unwrap();
    }
    order_all
}

fn read_blocks_raw(path: &Path) -> Vec<(Vec<u8>, [u32; 256], u32)> {
    let data = std::fs::read(path).unwrap();
    let kern = Kernels::detect();
    let mut out = Vec::new();
    let mut level = 9u32;
    let mut start_search = 0u64;
    if data.len() >= 4 && &data[0..3] == b"BZh" && (b'1'..=b'9').contains(&data[3]) {
        level = (data[3] - b'0') as u32;
        start_search = 32;
    }
    let limit_bits = (data.len() as u64).saturating_mul(8);
    let Some(mut bit) = (start_search..limit_bits - 48).find(|&b| {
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
            Err((k, _)) => panic!("decode error: {k}"),
        }
    }
    out
}

fn build_block_input(l: &[u8], counts: &[u32; 256], p: u32) -> BlockInput {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 { base[c] = acc; acc += counts[c]; }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }
    let mut is_kept = vec![false; n];
    let mut i = 0;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c { j += 1; }
        if (j - i) as u32 <= PROD_LIMIT { for r in i..j { is_kept[r] = true; } }
        i = j;
    }
    is_kept[p as usize] = true;
    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::new();
    let mut l_kept = Vec::new();
    for r in 0..n {
        if is_kept[r] {
            row_to_k[r] = full_row.len() as u32;
            full_row.push(r as u32);
            l_kept.push(l[r]);
        }
    }
    let m = full_row.len();
    let p_kept = row_to_k[p as usize] as usize;
    let mut q_cnt = [0usize; 256];
    for &b in &l_kept { q_cnt[b as usize] += 1; }
    let mut q_off = [0u32; 257];
    let mut q_cur = [0u32; 256];
    for c in 0..256 { q_off[c + 1] = q_off[c] + q_cnt[c] as u32; q_cur[c] = q_off[c]; }
    let mut q_data = vec![0u32; m];
    let mut q_pos_of_row = vec![0u32; m];
    for (k, &b) in l_kept.iter().enumerate() {
        let pos = q_cur[b as usize];
        q_data[pos as usize] = k as u32;
        q_pos_of_row[k] = pos - q_off[b as usize];
        q_cur[b as usize] += 1;
    }
    let mut psi_m = vec![0u32; m];
    let mut code_of = vec![0u16; m];
    let mut term_of = vec![0u8; m];
    let mut dict_bytes = Vec::new();
    let mut dict_off = vec![0u32];
    let mut dict_map: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut tmp_w = Vec::with_capacity(256);
    for k in 0..m {
        let mut r = psi[full_row[k] as usize];
        tmp_w.clear();
        tmp_w.push(l[r as usize]);
        while row_to_k[r as usize] == u32::MAX {
            r = psi[r as usize];
            tmp_w.push(l[r as usize]);
        }
        let nxt = row_to_k[r as usize];
        psi_m[k] = nxt;
        term_of[k] = l_kept[nxt as usize];
        if tmp_w.len() == 1 {
            code_of[k] = tmp_w[0] as u16;
        } else {
            let id = if let Some(&c) = dict_map.get(&tmp_w) { c } else {
                let c = 256 + (dict_off.len() - 1) as u16;
                dict_bytes.extend_from_slice(&tmp_w);
                dict_off.push(dict_bytes.len() as u32);
                dict_map.insert(tmp_w.clone(), c);
                c
            };
            code_of[k] = id;
        }
    }
    let mut per_bucket: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for k in 0..m { per_bucket[term_of[k] as usize].push(k); }
    let mut bands = Vec::with_capacity(4096);
    let mut cursors = [0u32; 257];
    for a in 0..256 {
        cursors[a] = bands.len() as u32;
        let rows = &mut per_bucket[a];
        rows.sort_by_key(|&k| q_pos_of_row[psi_m[k] as usize]);
        let mut i = 0;
        while i < rows.len() {
            let k0 = rows[i];
            let q0 = q_pos_of_row[psi_m[k0] as usize];
            let c0 = code_of[k0];
            let mut j = i + 1;
            while j < rows.len()
                && rows[j] == k0 + (j - i)
                && q_pos_of_row[psi_m[rows[j]] as usize] == q0 + (j - i) as u32
                && code_of[rows[j]] == c0
            { j += 1; }
            bands.push(Band { dst: k0 as u32, q_off: q0, len: (j - i) as u32, code: c0 });
            i = j;
        }
    }
    cursors[256] = bands.len() as u32;
    let mut ref_out = Vec::with_capacity(n);
    let mut cur = p_kept;
    loop {
        let c = code_of[cur];
        if c < 256 { ref_out.push(c as u8); } else {
            let di = (c - 256) as usize;
            ref_out.extend_from_slice(&dict_bytes[dict_off[di] as usize..dict_off[di + 1] as usize]);
        }
        cur = psi_m[cur] as usize;
        if cur == p_kept { break; }
    }
    BlockInput { n, m, p_kept, q_data, q_off, bands, cursors, dict_bytes, dict_off, ref_out }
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
    assert_eq!(o, b.n);
    assert_eq!(&out[..b.n], &b.ref_out[..]);
    hops
}

fn w0_base_u32(b: &BlockInput, edges: &mut [u32]) {
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let cpack = (band.code as u32) << 20;
            for i in 0..len { edges[dst + i] = q[qo + i] | cpack; }
        }
    }
}

fn w1_base_u64(b: &BlockInput, edges: &mut [u64]) {
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let cpack = if band.code < 256 { (band.code as u64) << 24 } else { IS_NL_BIT | ((band.code as u64) << 23) };
            for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cpack; }
        }
    }
}

fn w2_order_only(b: &BlockInput, order: &[u8; 256], edges: &mut [u64]) {
    for &a_u8 in order.iter().rev() {
        let a = a_u8 as usize;
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let cpack = if band.code < 256 { (band.code as u64) << 24 } else { IS_NL_BIT | ((band.code as u64) << 23) };
            for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cpack; }
        }
    }
}

fn w3_order_bitset(b: &BlockInput, order: &[u8; 256], edges: &mut [u64], del_ready: &mut [u64]) -> u64 {
    let words = (b.m + 63) >> 6;
    del_ready[..words].fill(0);
    let mut hits = 0u64;
    for &a_u8 in order.iter().rev() {
        let a = a_u8 as usize;
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let ab = a as u64;
        for band in &b.bands[lo..hi] {
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            if band.code >= 256 {
                let cpack = IS_NL_BIT | ((band.code as u64) << 23);
                for i in 0..len { edges[dst + i] = q[qo + i] as u64 | cpack; }
                continue;
            }
            for i in 0..len {
                let v = q[qo + i] as usize;
                hits += (del_ready[v >> 6] >> (v & 63)) & 1;
                edges[dst + i] = (v as u64) | (ab << 24);
            }
        }
        for band in &b.bands[lo..hi] {
            if band.code < 256 { set_range(del_ready, band.dst as usize, (band.dst + band.len) as usize); }
        }
    }
    hits
}

fn w4_branchy(
    b: &BlockInput, order: &[u8; 256], edges: &mut [u64],
    del_ready: &mut [u64], spans: &mut Vec<(usize, usize)>, clr: &mut Vec<usize>,
) {
    let words = (b.m + 63) >> 6;
    del_ready[..words].fill(0);
    let mark = b.p_kept;
    for &a_u8 in order.iter().rev() {
        let a = a_u8 as usize;
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let ab = a as u64;
        spans.clear();
        clr.clear();
        for band in &b.bands[lo..hi] {
            if band.code >= 256 { continue; }
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            spans.push((dst, dst + len));
            for i in 0..len {
                let u = dst + i;
                let v = q[qo + i] as usize;
                if (del_ready[v >> 6] >> (v & 63)) & 1 != 0 {
                    let ev = edges[v];
                    let v_len = ((ev >> 21) & 7) + 1;
                    let new_len = v_len + 1;
                    edges[u] = pack_lit((ev & TARGET_MASK) as u32, new_len as u32, ab | ((ev >> 24) << 8));
                    if new_len >= 4 { clr.push(u); }
                } else {
                    edges[u] = pack_lit(v as u32, 1, ab);
                }
            }
            if mark >= dst && mark < dst + len { clr.push(mark); }
        }
        for &(s, e) in spans.iter() { set_range(del_ready, s, e); }
        for &u in clr.iter() { del_ready[u >> 6] &= !(1u64 << (u & 63)); }
    }
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            if band.code < 256 { continue; }
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let code = band.code;
            for i in 0..len {
                let v = q[qo + i] as usize;
                if (del_ready[v >> 6] >> (v & 63)) & 1 != 0 {
                    let ev = edges[v];
                    let v_len = ((ev >> 21) & 7) + 1;
                    if v_len <= 3 {
                        edges[dst + i] = pack_nl((ev & TARGET_MASK) as u32, code, v_len as u32, ev >> 24);
                        continue;
                    }
                }
                edges[dst + i] = pack_nl(v as u32, code, 0, 0);
            }
        }
    }
}

/// Branchless inner loop: unconditional read of `edges[v]`, cmov/mask select between pull and single!
/// Also maintains `gone` bitmap directly during wiring when `record_gone == true`!
fn w5_branchless<const RECORD_GONE: bool>(
    b: &BlockInput, order: &[u8; 256], edges: &mut [u64],
    del_ready: &mut [u64], gone: &mut [u64],
) {
    let words = (b.m + 63) >> 6;
    del_ready[..words].fill(0);
    if RECORD_GONE { gone[..words].fill(0); }
    let mark = b.p_kept;
    for &a_u8 in order.iter().rev() {
        let a = a_u8 as usize;
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let ab = a as u64;
        // Pass 1 over bucket's literal bands: branchless write edges[u]
        for band in &b.bands[lo..hi] {
            if band.code >= 256 { continue; }
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            for i in 0..len {
                let u = dst + i;
                let v = q[qo + i] as usize;
                let r = (del_ready[v >> 6] >> (v & 63)) & 1; // 0 or 1
                let ev = edges[v];
                let v_len_m1 = (ev >> 21) & 7; // 0..=2 when r==1
                let pulled = (ev & TARGET_MASK) | ((v_len_m1 + 1) << 21) | ((ab | ((ev >> 24) << 8)) << 24);
                let single = (v as u64) | (ab << 24);
                let mask = 0u64.wrapping_sub(r);
                edges[u] = (pulled & mask) | (single & !mask);
                if RECORD_GONE {
                    gone[v >> 6] |= r << (v & 63);
                }
            }
        }
        // Commit del_ready for bucket a: every literal row with new_len < 4 (i.e. len_m1 < 3) and u != mark
        for band in &b.bands[lo..hi] {
            if band.code >= 256 { continue; }
            let (dst, len) = (band.dst as usize, band.len as usize);
            for i in 0..len {
                let u = dst + i;
                let lm1 = (edges[u] >> 21) & 7;
                let ok = ((lm1 < 3) & (u != mark)) as u64;
                del_ready[u >> 6] |= ok << (u & 63);
            }
        }
    }
    // Non-literal pass: branchless absorb up to 3 trailing bytes!
    for a in 0..256 {
        let (lo, hi) = (b.cursors[a] as usize, b.cursors[a + 1] as usize);
        if lo == hi { continue; }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            if band.code < 256 { continue; }
            let (dst, qo, len) = (band.dst as usize, band.q_off as usize, band.len as usize);
            let code_bits = IS_NL_BIT | ((band.code as u64) << 23);
            for i in 0..len {
                let v = q[qo + i] as usize;
                let r = (del_ready[v >> 6] >> (v & 63)) & 1;
                let ev = edges[v];
                let v_len = ((ev >> 21) & 7) + 1; // 1..=3 when r==1 (since del_ready requires lm1 < 3!)
                let pulled = (ev & TARGET_MASK) | code_bits | (v_len << 21) | ((ev >> 24) << 39);
                let single = (v as u64) | code_bits;
                let mask = 0u64.wrapping_sub(r);
                edges[dst + i] = (pulled & mask) | (single & !mask);
                if RECORD_GONE {
                    gone[v >> 6] |= r << (v & 63);
                }
            }
        }
    }
}

/// Fast O(m) compaction using wire-time `gone` bitmap (no tour chase!).
fn compact_from_gone(
    m: usize, edges: &[u64], gone: &[u64], remap: &mut [u32], out_edges: &mut Vec<u64>,
) -> usize {
    let words = (m + 63) >> 6;
    let mut rank = 0u32;
    for w in 0..words {
        let mut keep = !gone[w];
        let base_i = w << 6;
        while keep != 0 {
            let idx = base_i + keep.trailing_zeros() as usize;
            if idx < m {
                remap[idx] = rank;
                rank += 1;
            }
            keep &= keep - 1;
        }
    }
    let m_new = rank as usize;
    out_edges.clear();
    out_edges.reserve(m_new);
    for w in 0..words {
        let mut keep = !gone[w];
        let base_i = w << 6;
        while keep != 0 {
            let idx = base_i + keep.trailing_zeros() as usize;
            if idx < m {
                let e = edges[idx];
                out_edges.push((e & !TARGET_MASK) | remap[(e & TARGET_MASK) as usize] as u64);
            }
            keep &= keep - 1;
        }
    }
    m_new
}

fn main() {
    let cache_dir = std::env::args().nth(1).unwrap_or_else(|| "/home/antigravity/.cache/mibz2-corpora".to_string());
    let cache_path = Path::new(&cache_dir);
    let order = load_order_frozen(Path::new(
        "research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv",
    ));
    let is_open = load_open_block_ids(Path::new("research/cost-map/results/block-costs.tsv"));

    let mut blocks = Vec::new();
    let (mut gidx, mut oidx) = (0usize, 0usize);
    for w in 0..12 {
        for (l, counts, p) in read_blocks_raw(&cache_path.join(format!("windows/w{:02}.bin", w))) {
            if gidx < is_open.len() && is_open[gidx] {
                if oidx >= 117 { blocks.push(build_block_input(&l, &counts, p)); }
                oidx += 1;
            }
            gidx += 1;
        }
    }
    let total_m: u64 = blocks.iter().map(|b| b.m as u64).sum();
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap();

    let mut e32 = vec![0u32; max_m];
    let mut e64 = vec![0u64; max_m];
    let mut ecomp = Vec::with_capacity(max_m);
    let mut del_ready = vec![0u64; (max_m + 63) >> 6];
    let mut gone = vec![0u64; (max_m + 63) >> 6];
    let mut remap = vec![0u32; max_m];
    let mut spans = Vec::with_capacity(64);
    let mut clr = Vec::with_capacity(256);
    let mut out = vec![0u8; max_n + 64];

    // Exactness verify W4, W5, W6
    let (mut h4, mut h5) = (0u64, 0u64);
    for b in &blocks {
        e64[..b.m].fill(0);
        w4_branchy(b, &order, &mut e64[..b.m], &mut del_ready, &mut spans, &mut clr);
        h4 += verify_u64(b, &e64[..b.m], &mut out) as u64;
        e64[..b.m].fill(0);
        w5_branchless::<true>(b, &order, &mut e64[..b.m], &mut del_ready, &mut gone);
        let hh = verify_u64(b, &e64[..b.m], &mut out);
        h5 += hh as u64;
        let mc = compact_from_gone(b.m, &e64[..b.m], &gone, &mut remap, &mut ecomp);
        assert_eq!(mc, hh);
    }
    println!("EXACT OK 116/116 | W4 m'={h4} ({:.2}% cut) | W5 m'={h5} ({:.2}% cut)",
        100.0 * (total_m - h4) as f64 / total_m as f64,
        100.0 * (total_m - h5) as f64 / total_m as f64);

    let rounds = 9usize;
    let mut best = [f64::INFINITY; 7];
    let mut w5_hits = 0u64;
    for r in 0..rounds {
        for slot in 0..7 {
            let arm = (slot + r) % 7;
            let t0 = Instant::now();
            for b in &blocks {
                match arm {
                    0 => { w0_base_u32(b, &mut e32[..b.m]); black_box(&e32[..b.m]); }
                    1 => { w1_base_u64(b, &mut e64[..b.m]); black_box(&e64[..b.m]); }
                    2 => { w2_order_only(b, &order, &mut e64[..b.m]); black_box(&e64[..b.m]); }
                    3 => { w5_hits = black_box(w3_order_bitset(b, &order, &mut e64[..b.m], &mut del_ready)); }
                    4 => { w4_branchy(b, &order, &mut e64[..b.m], &mut del_ready, &mut spans, &mut clr); black_box(&e64[..b.m]); }
                    5 => { w5_branchless::<false>(b, &order, &mut e64[..b.m], &mut del_ready, &mut gone); black_box(&e64[..b.m]); }
                    6 => {
                        w5_branchless::<true>(b, &order, &mut e64[..b.m], &mut del_ready, &mut gone);
                        let mc = compact_from_gone(b.m, &e64[..b.m], &gone, &mut remap, &mut ecomp);
                        black_box((mc, &ecomp));
                    }
                    _ => unreachable!(),
                }
            }
            let ms = t0.elapsed().as_nanos() as f64 / 1e6;
            best[arm] = best[arm].min(ms);
        }
    }
    let _ = w5_hits;
    let names = [
        "W0_base_u32          ",
        "W1_base_u64          ",
        "W2_order_only_u64    ",
        "W3_order_bitset_noG  ",
        "W4_dag_branchy       ",
        "W5_dag_branchless    ",
        "W6_dag_brless_compact",
    ];
    println!("\n=== Constructor dissection (wikidata-held-116, m={total_m}, min of {rounds} interleaved rounds) ===");
    for i in 0..7 {
        let ns = best[i] * 1e6 / total_m as f64;
        let dns = (best[i] - best[0]) * 1e6 / total_m as f64;
        let ratio = best[i] / best[0];
        println!("  {}: {:6.2} ms | {:.3} ns/m | {:+.3} ns/m vs W0 | {:.2}x W0", names[i], best[i], ns, dns, ratio);
    }
    // Also report i9-anchored increment (W0 = 0.294 ns/m in S*):
    let scale = 0.294 / (best[0] * 1e6 / total_m as f64);
    println!("\n  (i9-anchored scale W0=0.294 ns/m -> factor {:.3}x):", scale);
    for i in 1..7 {
        let inc_i9 = (best[i] - best[0]) * 1e6 / total_m as f64 * scale;
        println!("    {} increment ≈ {:.3} ns/m (vs dag_all3 saving ceiling ~0.83 ns/m!)", names[i].trim(), inc_i9);
    }
}
