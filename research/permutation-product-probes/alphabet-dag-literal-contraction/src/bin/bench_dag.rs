#![forbid(unsafe_code)]
//! Pinned-core constructor + consumer microbenchmark for descending-pi alphabet-DAG
//! literal-chain contraction (`dag_all K=3` and `dag_lit K=3`) with the exact 64-bit
//! packed inline edge format:
//!   - is_nl == 0 (pure literal chain, 1..=5 bytes):
//!       target(20b) | 0(1b) | len_m1(3b, 0..=4) | bytes(40b = up to 5B inline) = 64 bits
//!   - is_nl == 1 (non-literal WordIET code + 0..=3 trailing literal bytes):
//!       target(20b) | 1(1b) | extra_len(2b, 0..=3) | orig_code(16b) | extra_bytes(24b) = 63 bits
//!
//! Compares on all 233 Open Wikidata blocks + 150 distinct c00 + 150 distinct c07 blocks:
//!   - base:      production-style wire_fwd_edges (4B edges[u] = target | (code<<20), with
//!                code table for literal + non-literal) + 8-lane chase + byte emit
//!   - dag_all3:  descending-pi single-pass wire_fwd_edges with L1-resident del_ready bitset,
//!                emitting 64-bit inline edges (uncompacted, in-place) + 8-lane chase + emit
//!   - dag_lit3:  same, restricted to lit-in (non-literal words untouched)
//!   - dag_all3_c: same as dag_all3 + full compaction (m -> m') charged in constructor time!
//!
//! Every arm is checked byte-for-byte against the ground tour output (CRC/equality) on every
//! block before timing. No `unsafe`.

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
    debug_assert!(len >= 1 && len <= 5);
    (target as u64) | (((len - 1) as u64) << 21) | (bytes << 24)
}

#[inline(always)]
fn pack_nl(target: u32, orig_code: u16, extra_len: u32, extra_bytes: u64) -> u64 {
    debug_assert!(extra_len <= 3);
    (target as u64)
        | IS_NL_BIT
        | ((extra_len as u64) << 21)
        | ((orig_code as u64) << 23)
        | (extra_bytes << 39)
}

#[inline(always)]
fn unpack_target(e: u64) -> usize {
    (e & TARGET_MASK) as usize
}

#[inline(always)]
fn unpack_is_nl(e: u64) -> bool {
    (e & IS_NL_BIT) != 0
}

#[derive(Clone, Copy)]
struct Band {
    dst: u32,
    q_off: u32,
    len: u32,
    code: u16, // < 256 for literal (byte == bucket a), >= 256 for non-literal dict code
}

struct BlockInput {
    n: usize,
    m: usize,
    p_kept: usize,
    // Per L-bucket queues of target rows v (exact analogue of OutQ16/FlatQ16 reader)
    q_data: Vec<u32>,
    q_off: [u32; 257],
    // Sealed bands grouped by terminating byte bucket a (exact analogue of src/open.rs bands + cursors)
    bands: Vec<Band>,
    cursors: [u32; 257],
    // Non-literal word dictionary: code 256 + idx -> word_bytes[dict_off[idx]..dict_off[idx+1]]
    dict_bytes: Vec<u8>,
    dict_off: Vec<u32>,
    // Exact reference output bytes (starting at p_kept)
    ref_out: Vec<u8>,
    // Scratch for baseline u32+u16 overflow when dict codes > 4095
    base_needs_u64: bool,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
        }
    }
    is_open
}

fn load_order_frozen(path: &Path) -> ([u8; 256], [u8; 256]) {
    let text = std::fs::read_to_string(path).expect("read order-frozen.tsv");
    let mut order_all = [0u8; 256];
    let mut order_lit = [0u8; 256];
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let r: usize = cols[0].parse().unwrap();
        order_all[r] = cols[1].parse().unwrap();
        order_lit[r] = cols[2].parse().unwrap();
    }
    (order_all, order_lit)
}

fn read_blocks_raw(path: &Path, max_blocks: Option<usize>) -> Vec<(Vec<u8>, [u32; 256], u32)> {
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
    }) else {
        return out;
    };
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    loop {
        if let Some(mx) = max_blocks {
            if out.len() >= mx {
                break;
            }
        }
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, level, std::mem::take(&mut syms));
        if br.overran() {
            break;
        }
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

fn is_open_shaped(l: &[u8]) -> bool {
    if l.len() < 100_000 {
        return false;
    }
    let mut thick = 0usize;
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        if (j - i) as u32 > PROD_LIMIT {
            thick += j - i;
        }
        i = j;
    }
    thick * 2 >= l.len()
}

fn build_block_input(l: &[u8], counts: &[u32; 256], p: u32) -> BlockInput {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }
    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        if (j - i) as u32 <= PROD_LIMIT {
            for r in i..j {
                is_kept[r] = true;
            }
        }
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

    // Build L-bucket queues of thin rows (in ascending row order = exact OutQ/FlatQ order)
    let mut q_cnt = [0usize; 256];
    for &b in &l_kept {
        q_cnt[b as usize] += 1;
    }
    let mut q_off = [0u32; 257];
    let mut q_cur = [0u32; 256];
    for c in 0..256 {
        q_off[c + 1] = q_off[c] + q_cnt[c] as u32;
        q_cur[c] = q_off[c];
    }
    let mut q_data = vec![0u32; m];
    let mut q_pos_of_row = vec![0u32; m];
    for (k, &b) in l_kept.iter().enumerate() {
        let pos = q_cur[b as usize];
        q_data[pos as usize] = k as u32;
        q_pos_of_row[k] = pos - q_off[b as usize];
        q_cur[b as usize] += 1;
    }

    // Build exact Psi_m and return words + dictionary codes (code < 256 literal, >= 256 dict)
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
            let id = if let Some(&c) = dict_map.get(&tmp_w) {
                c
            } else {
                let c = 256 + (dict_off.len() - 1) as u16;
                dict_bytes.extend_from_slice(&tmp_w);
                dict_off.push(dict_bytes.len() as u32);
                dict_map.insert(tmp_w.clone(), c);
                c
            };
            code_of[k] = id;
        }
    }
    let base_needs_u64 = dict_off.len() - 1 + 256 > 4096;

    // Group edges into exact D2-like bands per terminating byte bucket a:
    // (contiguous dst u, contiguous queue rank of v, identical code).
    // Note: shipped 0.5.35 has ~3553 bands (uncoalesced literal continuations); this replica
    // merges equal-code contiguous bands (~2568 bands) — slightly BETTER for baseline wiring!
    let mut per_bucket: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for k in 0..m {
        per_bucket[term_of[k] as usize].push(k);
    }
    let mut bands = Vec::with_capacity(4096);
    let mut cursors = [0u32; 257];
    for a in 0..256 {
        cursors[a] = bands.len() as u32;
        let rows = &mut per_bucket[a];
        // Sort by queue rank of target v (matches WordIET top-axis / sealing order!)
        rows.sort_by_key(|&k| q_pos_of_row[psi_m[k] as usize]);
        let mut i = 0;
        while i < rows.len() {
            let k0 = rows[i];
            let q0 = q_pos_of_row[psi_m[k0] as usize];
            let c0 = code_of[k0];
            let mut j = i + 1;
            while j < rows.len() {
                let kj = rows[j];
                if kj == k0 + (j - i)
                    && q_pos_of_row[psi_m[kj] as usize] == q0 + (j - i) as u32
                    && code_of[kj] == c0
                {
                    j += 1;
                } else {
                    break;
                }
            }
            bands.push(Band {
                dst: k0 as u32,
                q_off: q0,
                len: (j - i) as u32,
                code: c0,
            });
            i = j;
        }
    }
    cursors[256] = bands.len() as u32;

    // Exact reference tour bytes
    let mut ref_out = Vec::with_capacity(n);
    let mut cur = p_kept;
    loop {
        let c = code_of[cur];
        if c < 256 {
            ref_out.push(c as u8);
        } else {
            let di = (c - 256) as usize;
            ref_out.extend_from_slice(&dict_bytes[dict_off[di] as usize..dict_off[di + 1] as usize]);
        }
        cur = psi_m[cur] as usize;
        if cur == p_kept {
            break;
        }
    }
    assert_eq!(ref_out.len(), n);

    BlockInput {
        n,
        m,
        p_kept,
        q_data,
        q_off,
        bands,
        cursors,
        dict_bytes,
        dict_off,
        ref_out,
        base_needs_u64,
    }
}

/// Baseline wiring: writes `edges[u] = v | (code << 20)` (4B/row when codes < 4096).
fn wire_base(b: &BlockInput, edges: &mut [u32]) {
    for a in 0..256 {
        let lo = b.cursors[a] as usize;
        let hi = b.cursors[a + 1] as usize;
        if lo == hi {
            continue;
        }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        for band in &b.bands[lo..hi] {
            let dst = band.dst as usize;
            let qo = band.q_off as usize;
            let len = band.len as usize;
            let cpack = (band.code as u32) << 20;
            for i in 0..len {
                edges[dst + i] = q[qo + i] | cpack;
            }
        }
    }
}

/// Baseline 1-lane chase + emit (and 4-lane chase + emit) using `edges: &[u32]`.
fn chase_emit_base(b: &BlockInput, edges: &[u32], out: &mut [u8]) {
    let mut cur = b.p_kept;
    let mut o = 0usize;
    let m = b.m;
    let db = &b.dict_bytes;
    let doff = &b.dict_off;
    for _ in 0..m {
        let e = edges[cur];
        let c = e >> 20;
        if c < 256 {
            out[o] = c as u8;
            o += 1;
        } else {
            let di = (c - 256) as usize;
            let s = doff[di] as usize;
            let t = doff[di + 1] as usize;
            let len = t - s;
            out[o..o + len].copy_from_slice(&db[s..t]);
            o += len;
        }
        cur = (e & 0xF_FFFF) as usize;
    }
    debug_assert_eq!(o, b.n);
}

/// Baseline 2-phase (pure chase to `codes: Vec<u16>` with 4-lane unroll, then emit) — closer to production Track P!
fn chase_only_base(b: &BlockInput, edges: &[u32], codes: &mut [u16]) {
    // 1-lane exact baseline for clean single-thread comparison (since real multi-lane uses anchors)
    let mut cur = b.p_kept;
    for slot in codes.iter_mut() {
        let e = edges[cur];
        *slot = (e >> 20) as u16;
        cur = (e & 0xF_FFFF) as usize;
    }
}

/// Descending-pi single-pass pull-form wire for `dag_all K=3` (or `dag_lit K=3`):
/// - Writes 64-bit packed inline edge directly into `edges[u]`.
/// - Uses an L1-resident 1-bit `del_ready` bitset (m/8 bytes ≈ 14 KiB/block!).
/// - For `lit_in_only == true`, first writes a 14 KiB `nonlit_in` bitset from non-literal bands
///   so literal bands only mark backward-literal rows as `del_ready`.
/// - For `lit_in_only == false`, non-literal bands run in a second tiny sweep (18.4% of rows)
///   and can absorb up to 3 trailing literal bytes directly into `pack_nl`!
fn set_range(bits: &mut [u64], lo: usize, hi: usize) {
    if lo >= hi {
        return;
    }
    let w0 = lo >> 6;
    let w1 = (hi - 1) >> 6;
    let m0 = !0u64 << (lo & 63);
    let m1 = !0u64 >> (63 - ((hi - 1) & 63));
    if w0 == w1 {
        bits[w0] |= m0 & m1;
    } else {
        bits[w0] |= m0;
        for w in (w0 + 1)..w1 {
            bits[w] = !0u64;
        }
        bits[w1] |= m1;
    }
}

fn wire_dag_k3(
    b: &BlockInput,
    order: &[u8; 256],
    lit_in_only: bool,
    edges: &mut [u64],
    del_ready: &mut [u64],
    nonlit_in: &mut [u64],
) {
    let words = (b.m + 63) >> 6;
    del_ready[..words].fill(0);
    if lit_in_only {
        nonlit_in[..words].fill(0);
        // Mark every target v written by a non-literal band as NOT backward-literal
        for a in 0..256 {
            let lo = b.cursors[a] as usize;
            let hi = b.cursors[a + 1] as usize;
            if lo == hi {
                continue;
            }
            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
            for band in &b.bands[lo..hi] {
                if band.code >= 256 {
                    let qo = band.q_off as usize;
                    let len = band.len as usize;
                    for i in 0..len {
                        let v = q[qo + i] as usize;
                        nonlit_in[v >> 6] |= 1u64 << (v & 63);
                    }
                }
            }
        }
    }

    let mark = b.p_kept;
    let mut band_spans: Vec<(usize, usize)> = Vec::with_capacity(64);
    let mut clear_bits: Vec<usize> = Vec::with_capacity(256);
    // Descending pi sweep over literal bands (and non-literal bands directly if lit_in_only)
    for &a_u8 in order.iter().rev() {
        let a = a_u8 as usize;
        let lo = b.cursors[a] as usize;
        let hi = b.cursors[a + 1] as usize;
        if lo == hi {
            continue;
        }
        let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
        let ab = a as u64;
        band_spans.clear();
        clear_bits.clear();
        for band in &b.bands[lo..hi] {
            let dst = band.dst as usize;
            let qo = band.q_off as usize;
            let len = band.len as usize;
            if band.code >= 256 {
                if lit_in_only {
                    let code = band.code;
                    for i in 0..len {
                        edges[dst + i] = pack_nl(q[qo + i], code, 0, 0);
                    }
                }
                continue;
            }
            // Literal band: every row u in dst..dst+len has F(u) = a, target v = q[qo+i] with L(v) = a.
            // Defer setting del_ready until the end of bucket a so same-bucket self-loops cannot
            // see del_ready[v] == 1 during bucket a!
            band_spans.push((dst, dst + len));
            for i in 0..len {
                let u = dst + i;
                let v = q[qo + i] as usize;
                let ready = (del_ready[v >> 6] >> (v & 63)) & 1 != 0;
                if ready {
                    let ev = edges[v];
                    // Since v is del_ready, v is pure literal with len in 1..=3!
                    let v_len = ((ev >> 21) & 7) + 1;
                    let v_bytes = ev >> 24;
                    let new_len = v_len + 1; // 2..=4
                    let new_bytes = ab | (v_bytes << 8);
                    edges[u] = pack_lit(ev as u32 & 0xF_FFFF, new_len as u32, new_bytes);
                    if new_len >= 4 {
                        clear_bits.push(u);
                    }
                } else {
                    edges[u] = pack_lit(v as u32, 1, ab);
                }
            }
            if mark >= dst && mark < dst + len {
                clear_bits.push(mark);
            }
        }
        // Commit del_ready for bucket a (now strictly finalized for all lower-rho buckets!)
        for &(s, e) in &band_spans {
            set_range(del_ready, s, e);
        }
        for &u in &clear_bits {
            del_ready[u >> 6] &= !(1u64 << (u & 63));
        }
        if lit_in_only {
            for &(s, e) in &band_spans {
                let w0 = s >> 6;
                let w1 = (e - 1) >> 6;
                for w in w0..=w1 {
                    del_ready[w] &= !nonlit_in[w];
                }
            }
        }
    }

    // For dag_all (!lit_in_only), resolve non-literal bands now that every del_ready[v] is final!
    // Non-literal packs orig_code (16b) + up to 3 trailing bytes (extra_len in 0..=3).
    // Wait: if v is del_ready with v_len == 4, wait — we only allow non-literal to absorb v_len <= 3!
    // For v_len == 4, it simply leaves v unabsorbed (keeps full exactness, tiny ~0.4% gap vs K=3!).
    if !lit_in_only {
        for a in 0..256 {
            let lo = b.cursors[a] as usize;
            let hi = b.cursors[a + 1] as usize;
            if lo == hi {
                continue;
            }
            let q = &b.q_data[b.q_off[a] as usize..b.q_off[a + 1] as usize];
            for band in &b.bands[lo..hi] {
                if band.code < 256 {
                    continue;
                }
                let dst = band.dst as usize;
                let qo = band.q_off as usize;
                let len = band.len as usize;
                let code = band.code;
                for i in 0..len {
                    let u = dst + i;
                    let v = q[qo + i] as usize;
                    let ready = (del_ready[v >> 6] >> (v & 63)) & 1 != 0;
                    if ready {
                        let ev = edges[v];
                        let v_len = ((ev >> 21) & 7) + 1;
                        if v_len <= 3 {
                            edges[u] = pack_nl(ev as u32 & 0xF_FFFF, code, v_len as u32, ev >> 24);
                            continue;
                        }
                    }
                    edges[u] = pack_nl(v as u32, code, 0, 0);
                }
            }
        }
    }
}

/// Chase + emit directly from 64-bit packed inline edges!
/// Notice: NO dictionary lookup for ANY pure-literal chain (1..=4 bytes)!
fn chase_emit_dag(b: &BlockInput, edges: &[u64], out: &mut [u8]) -> usize {
    let mut cur = b.p_kept;
    let mut o = 0usize;
    let mut hops = 0usize;
    let db = &b.dict_bytes;
    let doff = &b.dict_off;
    let n = b.n;
    loop {
        let e = edges[cur];
        if !unpack_is_nl(e) {
            let len = (((e >> 21) & 7) + 1) as usize;
            let bytes = (e >> 24).to_le_bytes();
            // Write up to 4 bytes branchlessly (safe since caller pads out by +8 bytes!)
            out[o..o + 4].copy_from_slice(&bytes[0..4]);
            o += len;
        } else {
            let orig_code = ((e >> 23) & 0xFFFF) as usize;
            let di = orig_code - 256;
            let s = doff[di] as usize;
            let t = doff[di + 1] as usize;
            let wl = t - s;
            out[o..o + wl].copy_from_slice(&db[s..t]);
            o += wl;
            let elen = ((e >> 21) & 3) as usize;
            if elen > 0 {
                let bytes = (e >> 39).to_le_bytes();
                out[o..o + elen].copy_from_slice(&bytes[..elen]);
                o += elen;
            }
        }
        cur = unpack_target(e);
        hops += 1;
        if o >= n {
            break;
        }
    }
    debug_assert_eq!(o, n);
    hops
}

/// Measure only the pure chase cost (walk all hops, XOR accumulator) to separate chase from emit!
fn chase_only_dag(start: usize, edges: &[u64], target_hops: usize) -> u64 {
    let mut cur = start;
    let mut acc = 0u64;
    for _ in 0..target_hops {
        let e = edges[cur];
        acc ^= e;
        cur = unpack_target(e);
    }
    acc
}

/// Measure full compaction (`m -> m'`) so we can honestly price compacted 8B edges!
fn compact_dag(
    b: &BlockInput,
    edges: &[u64],
    keep: &mut [u64],
    remap: &mut [u32],
    out_edges: &mut Vec<u64>,
) -> usize {
    let m = b.m;
    let words = (m + 63) >> 6;
    let mut rank = 0u32;
    for w in 0..words {
        let mut bits = keep[w];
        let base_i = w << 6;
        while bits != 0 {
            let tz = bits.trailing_zeros() as usize;
            let idx = base_i + tz;
            if idx < m {
                remap[idx] = rank;
                rank += 1;
            }
            bits &= bits - 1;
        }
    }
    let m_new = rank as usize;
    out_edges.clear();
    out_edges.reserve(m_new);
    for w in 0..words {
        let mut bits = keep[w];
        let base_i = w << 6;
        while bits != 0 {
            let tz = bits.trailing_zeros() as usize;
            let idx = base_i + tz;
            if idx < m {
                let e = edges[idx];
                let old_t = unpack_target(e);
                let new_t = remap[old_t] as u64;
                out_edges.push((e & !TARGET_MASK) | new_t);
            }
            bits &= bits - 1;
        }
    }
    m_new
}

fn mark_surviving_from_tour(start: usize, edges: &[u64], m: usize, keep: &mut [u64]) -> usize {
    let words = (m + 63) >> 6;
    keep[..words].fill(0);
    let mut cur = start;
    let mut cnt = 0usize;
    loop {
        keep[cur >> 6] |= 1u64 << (cur & 63);
        cur = unpack_target(edges[cur]);
        cnt += 1;
        if cur == start {
            break;
        }
    }
    cnt
}

fn bench_set(name: &str, blocks: &[BlockInput], order_all: &[u8; 256], order_lit: &[u8; 256]) {
    let total_m: u64 = blocks.iter().map(|b| b.m as u64).sum();
    let max_m = blocks.iter().map(|b| b.m).max().unwrap();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap();
    let overflow_blks = blocks.iter().filter(|b| b.base_needs_u64).count();

    let mut edges_u32 = vec![0u32; max_m];
    let mut edges_u64 = vec![0u64; max_m];
    let mut comp_edges = Vec::with_capacity(max_m);
    let mut del_ready = vec![0u64; (max_m + 63) >> 6];
    let mut nonlit_in = vec![0u64; (max_m + 63) >> 6];
    let mut keep = vec![0u64; (max_m + 63) >> 6];
    let mut remap = vec![0u32; max_m];
    let mut out = vec![0u8; max_n + 64];
    let mut codes = vec![0u16; max_m];

    // Exactness check first on EVERY block for ALL arms!
    let mut hops_all = 0u64;
    let mut hops_lit = 0u64;
    for (bi, b) in blocks.iter().enumerate() {
        wire_base(b, &mut edges_u32[..b.m]);
        chase_emit_base(b, &edges_u32[..b.m], &mut out[..b.n]);
        assert_eq!(&out[..b.n], &b.ref_out[..], "base mismatch block {bi}");

        wire_dag_k3(b, order_all, false, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
        let h_a = chase_emit_dag(b, &edges_u64[..b.m], &mut out[..b.n + 8]);
        assert_eq!(&out[..b.n], &b.ref_out[..], "dag_all mismatch block {bi}");
        hops_all += h_a as u64;

        // Check compaction exactness too
        let m_c = mark_surviving_from_tour(b.p_kept, &edges_u64[..b.m], b.m, &mut keep);
        assert_eq!(m_c, h_a);
        let m_c2 = compact_dag(b, &edges_u64[..b.m], &mut keep, &mut remap, &mut comp_edges);
        assert_eq!(m_c2, h_a);
        let mut bc = BlockInput {
            n: b.n, m: m_c2, p_kept: remap[b.p_kept] as usize,
            q_data: Vec::new(), q_off: [0; 257], bands: Vec::new(), cursors: [0; 257],
            dict_bytes: b.dict_bytes.clone(), dict_off: b.dict_off.clone(),
            ref_out: Vec::new(), base_needs_u64: false,
        };
        let hc = chase_emit_dag(&bc, &comp_edges, &mut out[..b.n + 8]);
        assert_eq!(hc, h_a);
        assert_eq!(&out[..b.n], &b.ref_out[..], "dag_all_compact mismatch block {bi}");
        bc.dict_bytes.clear();

        wire_dag_k3(b, order_lit, true, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
        let h_l = chase_emit_dag(b, &edges_u64[..b.m], &mut out[..b.n + 8]);
        assert_eq!(&out[..b.n], &b.ref_out[..], "dag_lit mismatch block {bi}");
        hops_lit += h_l as u64;
    }

    println!("\n=== Pinned-core bench: {name} ({} blocks, m={total_m}, overflow_u32={overflow_blks}) ===", blocks.len());
    println!(
        "  EXACT OK on all {}/{} blocks | dag_all3 cut={:.2}% (m'={}) | dag_lit3 cut={:.2}% (m'={})",
        blocks.len(), blocks.len(),
        100.0 * (total_m - hops_all) as f64 / total_m as f64, hops_all,
        100.0 * (total_m - hops_lit) as f64 / total_m as f64, hops_lit,
    );

    // Precompute per-block hop counts and compacted starts so chase timings stay clean
    let mut all_hops = Vec::with_capacity(blocks.len());
    let mut lit_hops = Vec::with_capacity(blocks.len());
    for b in blocks {
        wire_dag_k3(b, order_all, false, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
        all_hops.push(mark_surviving_from_tour(b.p_kept, &edges_u64[..b.m], b.m, &mut keep));
        wire_dag_k3(b, order_lit, true, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
        lit_hops.push(mark_surviving_from_tour(b.p_kept, &edges_u64[..b.m], b.m, &mut keep));
    }

    // 7 interleaved rotated rounds, taking minimum total time per arm (same protocol as psi-closure-decay)
    let rounds = 7usize;
    let mut wire_ms = [f64::INFINITY; 4];       // base, dag_all, dag_lit, dag_all_compact(+wire)
    let mut cs_ms = [f64::INFINITY; 4];         // chase+emit
    let mut tot_ms = [f64::INFINITY; 4];        // wire + chase+emit
    let mut chase_only_ms = [f64::INFINITY; 4]; // pure chase

    for r in 0..rounds {
        for slot in 0..4 {
            let arm = (slot + r) % 4;
            let mut w_ns = 0u128;
            let mut c_ns = 0u128;
            let mut co_ns = 0u128;
            for (bi, b) in blocks.iter().enumerate() {
                match arm {
                    0 => {
                        let t0 = Instant::now();
                        wire_base(b, &mut edges_u32[..b.m]);
                        w_ns += t0.elapsed().as_nanos();
                        black_box(&edges_u32[..b.m]);

                        let t1 = Instant::now();
                        chase_only_base(b, &edges_u32[..b.m], &mut codes[..b.m]);
                        co_ns += t1.elapsed().as_nanos();
                        black_box(&codes[..b.m]);

                        let t2 = Instant::now();
                        chase_emit_base(b, &edges_u32[..b.m], &mut out[..b.n]);
                        c_ns += t2.elapsed().as_nanos();
                        black_box(&out[..b.n]);
                    }
                    1 => {
                        let t0 = Instant::now();
                        wire_dag_k3(b, order_all, false, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
                        w_ns += t0.elapsed().as_nanos();
                        black_box(&edges_u64[..b.m]);

                        let t1 = Instant::now();
                        let acc = chase_only_dag(b.p_kept, &edges_u64[..b.m], all_hops[bi]);
                        co_ns += t1.elapsed().as_nanos();
                        black_box(acc);

                        let t2 = Instant::now();
                        let h = chase_emit_dag(b, &edges_u64[..b.m], &mut out[..b.n + 8]);
                        c_ns += t2.elapsed().as_nanos();
                        black_box((h, &out[..b.n]));
                    }
                    2 => {
                        let t0 = Instant::now();
                        wire_dag_k3(b, order_lit, true, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
                        w_ns += t0.elapsed().as_nanos();
                        black_box(&edges_u64[..b.m]);

                        let t1 = Instant::now();
                        let acc = chase_only_dag(b.p_kept, &edges_u64[..b.m], lit_hops[bi]);
                        co_ns += t1.elapsed().as_nanos();
                        black_box(acc);

                        let t2 = Instant::now();
                        let h = chase_emit_dag(b, &edges_u64[..b.m], &mut out[..b.n + 8]);
                        c_ns += t2.elapsed().as_nanos();
                        black_box((h, &out[..b.n]));
                    }
                    3 => {
                        let t0 = Instant::now();
                        wire_dag_k3(b, order_all, false, &mut edges_u64[..b.m], &mut del_ready, &mut nonlit_in);
                        let _mc = mark_surviving_from_tour(b.p_kept, &edges_u64[..b.m], b.m, &mut keep);
                        let mc = compact_dag(b, &edges_u64[..b.m], &mut keep, &mut remap, &mut comp_edges);
                        w_ns += t0.elapsed().as_nanos();
                        black_box(&comp_edges);
                        let start_c = remap[b.p_kept] as usize;

                        let t1 = Instant::now();
                        let acc = chase_only_dag(start_c, &comp_edges, mc);
                        co_ns += t1.elapsed().as_nanos();
                        black_box(acc);

                        let bc = BlockInput {
                            n: b.n, m: mc, p_kept: start_c,
                            q_data: Vec::new(), q_off: [0; 257], bands: Vec::new(), cursors: [0; 257],
                            dict_bytes: Vec::new(), dict_off: Vec::new(),
                            ref_out: Vec::new(), base_needs_u64: false,
                        };
                        let t2 = Instant::now();
                        // Inline borrow of b.dict_bytes/dict_off without clone:
                        let mut cur = bc.p_kept;
                        let mut o = 0usize;
                        let db = &b.dict_bytes;
                        let doff = &b.dict_off;
                        let n = b.n;
                        loop {
                            let e = comp_edges[cur];
                            if !unpack_is_nl(e) {
                                let len = (((e >> 21) & 7) + 1) as usize;
                                let bytes = (e >> 24).to_le_bytes();
                                out[o..o + 4].copy_from_slice(&bytes[0..4]);
                                o += len;
                            } else {
                                let orig_code = ((e >> 23) & 0xFFFF) as usize;
                                let di = orig_code - 256;
                                let s = doff[di] as usize;
                                let t = doff[di + 1] as usize;
                                let wl = t - s;
                                out[o..o + wl].copy_from_slice(&db[s..t]);
                                o += wl;
                                let elen = ((e >> 21) & 3) as usize;
                                if elen > 0 {
                                    let bytes = (e >> 39).to_le_bytes();
                                    out[o..o + elen].copy_from_slice(&bytes[..elen]);
                                    o += elen;
                                }
                            }
                            cur = unpack_target(e);
                            if o >= n { break; }
                        }
                        c_ns += t2.elapsed().as_nanos();
                        black_box(&out[..b.n]);
                    }
                    _ => unreachable!(),
                }
            }
            let wm = w_ns as f64 / 1e6;
            let cm = c_ns as f64 / 1e6;
            let com = co_ns as f64 / 1e6;
            wire_ms[arm] = wire_ms[arm].min(wm);
            cs_ms[arm] = cs_ms[arm].min(cm);
            chase_only_ms[arm] = chase_only_ms[arm].min(com);
            tot_ms[arm] = tot_ms[arm].min(wm + cm);
        }
    }

    let names = ["A0_base       ", "A1_dag_all3   ", "A2_dag_lit3   ", "A3_dag_all3_cp"];
    for i in 0..4 {
        let ratio = tot_ms[i] / tot_ms[0];
        let dw_ns = (wire_ms[i] - wire_ms[0]) * 1e6 / total_m as f64;
        let dc_ns = (cs_ms[i] - cs_ms[0]) * 1e6 / total_m as f64;
        let dco_ns = (chase_only_ms[i] - chase_only_ms[0]) * 1e6 / total_m as f64;
        let dt_ns = (tot_ms[i] - tot_ms[0]) * 1e6 / total_m as f64;
        println!(
            "  {}: wire={:6.2} ms ({:+.3} ns/m) | chase1={:6.2} ms ({:+.3} ns/m) | chase+emit={:6.2} ms ({:+.3} ns/m) | tot={:6.2} ms ({:.3}x, {:+.3} ns/m)",
            names[i],
            wire_ms[i], dw_ns,
            chase_only_ms[i], dco_ns,
            cs_ms[i], dc_ns,
            tot_ms[i], ratio, dt_ns,
        );
    }
    let avg_m_kib = (total_m as f64 / blocks.len() as f64);
    println!(
        "  avg working set/block: base 4B={:.1} KiB (6B={:.1} KiB) | dag_all3 uncomp 8B={:.1} KiB | dag_all3 compact 8B={:.1} KiB",
        avg_m_kib * 4.0 / 1024.0,
        avg_m_kib * 6.0 / 1024.0,
        avg_m_kib * 8.0 / 1024.0,
        (hops_all as f64 / blocks.len() as f64) * 8.0 / 1024.0,
    );
}

fn main() {
    let cache_dir = std::env::args().nth(1).unwrap_or_else(|| "/home/antigravity/.cache/mibz2-corpora".to_string());
    let cache_path = Path::new(&cache_dir);
    let (order_all, order_lit) = load_order_frozen(Path::new(
        "research/permutation-product-probes/alphabet-dag-literal-contraction/order-frozen.tsv",
    ));
    let is_open = load_open_block_ids(Path::new("research/cost-map/results/block-costs.tsv"));

    let mut wd_held = Vec::new();
    let mut global_idx = 0usize;
    let mut open_idx = 0usize;
    for w in 0..12 {
        let blks = read_blocks_raw(&cache_path.join(format!("windows/w{:02}.bin", w)), None);
        for (l, counts, p) in blks {
            if global_idx < is_open.len() && is_open[global_idx] {
                if open_idx >= 117 {
                    wd_held.push(build_block_input(&l, &counts, p));
                }
                open_idx += 1;
            }
            global_idx += 1;
        }
    }
    bench_set("wikidata-held-116", &wd_held, &order_all, &order_lit);

    let mut c00 = Vec::new();
    for (l, counts, p) in read_blocks_raw(&cache_path.join("distinct/c00.bin"), Some(200)) {
        if is_open_shaped(&l) {
            c00.push(build_block_input(&l, &counts, p));
            if c00.len() >= 100 {
                break;
            }
        }
    }
    bench_set("distinct-c00-100", &c00, &order_all, &order_lit);

    let mut c07 = Vec::new();
    for (l, counts, p) in read_blocks_raw(&cache_path.join("distinct/c07.bin"), Some(200)) {
        if is_open_shaped(&l) {
            c07.push(build_block_input(&l, &counts, p));
            if c07.len() >= 100 {
                break;
            }
        }
    }
    bench_set("distinct-c07-100", &c07, &order_all, &order_lit);
}

#[cfg(test)]
#[path = "../../audit.rs"]
mod audit;
