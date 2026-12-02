//! Stage B: Contracted-domain `top_3gram_flat_c32_1lane` constructors (`v5a`–`v5e`).
//!
//! Variant progression:
//! - `v5a_open16_chase1`: baseline sequential 1-lane chase + 1-hop direct cache.
//! - `v5b_open_mlp8`: 8-lane Vec-buffered chase + 2-hop memo (dev ablation showing Vec overhead on 1-hop anchors).
//! - `v5c_fused_wide_mlp8`: fused run-array Stage A + 8-lane chase.
//! - `v5d_split_fast`: sequential 1-hop fast path (resolving 61-75% of anchors directly from contiguous
//!   `core.edges[a_lo..a_lo+a_len]` with zero queue/Vec overhead) + 8-lane stack-buffered MLP chase
//!   over only the `hops >= 2` remainder + 2-hop/3-hop L1 canonical memos + single-load packed-u64
//!   `PackedWordTable` (L2-resident, zero-double-copy tail-append).
//! - `v5e_soa_split`: `v5d_split_fast` paired with unpacked SoA `Narrow` endpoint induction in Stage A.
//!
//! All variants output the exact canonical `FlatSpanMap` contract verified per-anchor against
//! `v0_fl_chase` and `v4d_endpoint_direct7`. `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, FlatSpanMap, INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use crate::open_core::{long_word, OpenCore, INLINE, LONG};
use crate::open_stage::{
    run_protected_open_fast_outq, run_protected_open_records, FastSpill, ProtectedMeta,
    SoaEndpointScratch,
};
use std::time::Instant;

const PAIR_MEMO_SLOTS: usize = 4096;
const PAIR_MEMO_MASK: usize = PAIR_MEMO_SLOTS - 1;
const TRIPLE_MEMO_SLOTS: usize = 4096;
const TRIPLE_MEMO_MASK: usize = TRIPLE_MEMO_SLOTS - 1;

/// Detailed phase & structural census for Stage 0 / dev analysis.
#[derive(Default, Clone, Copy, Debug)]
pub struct V5Census {
    pub blocks: u64,
    pub total_n: u64,
    pub total_m1: u64,
    pub total_m3: u64,
    pub total_ns: u64,
    pub total_chase_steps: u64,
    pub hops_1: u64,
    pub hops_2: u64,
    pub hops_3: u64,
    pub hops_4p: u64,
    pub hop1_memo_hits: u64,
    pub hop2_memo_hits: u64,
    pub hop3_memo_hits: u64,
    pub disc_ns: u64,
    pub pass1_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
    pub chase_ns: u64,
    pub pad_ns: u64,
    pub peak_scratch_sum: u64,
    pub peak_scratch_max: usize,
}

#[derive(Clone, Copy, Default)]
pub struct Pending2 {
    u: u32,
    r1: u32,
    c0: u32,
}

/// Reusable scratch for all `v5` constructors (honestly charged per live phase peak).
pub struct V5Scratch {
    pub disc: ConstructScratch,
    pub core: OpenCore,
    pub fast_spill: FastSpill,
    pub soa: SoaEndpointScratch,
    pub out_q_buf: Vec<u8>,
    pub code_to_wid: Vec<u32>,
    pub wt_packed: Vec<u64>,
    pub pair_keys: Vec<u64>,
    pub pair_vals: Vec<u32>,
    pub triple_k0: Vec<u64>,
    pub triple_k1: Vec<u32>,
    pub triple_vals: Vec<u32>,
    pub pending: Vec<Pending2>,
    pub lane_codes: [Vec<u32>; 8],
}

impl Default for V5Scratch {
    fn default() -> Self {
        Self {
            disc: ConstructScratch::default(),
            core: OpenCore::default(),
            fast_spill: FastSpill::default(),
            soa: SoaEndpointScratch::default(),
            out_q_buf: Vec::new(),
            code_to_wid: Vec::new(),
            wt_packed: Vec::new(),
            pair_keys: vec![u64::MAX; PAIR_MEMO_SLOTS],
            pair_vals: vec![0; PAIR_MEMO_SLOTS],
            triple_k0: vec![u64::MAX; TRIPLE_MEMO_SLOTS],
            triple_k1: vec![0; TRIPLE_MEMO_SLOTS],
            triple_vals: vec![0; TRIPLE_MEMO_SLOTS],
            pending: Vec::new(),
            lane_codes: std::array::from_fn(|_| Vec::with_capacity(64)),
        }
    }
}

impl V5Scratch {
    /// Honest live length-based scratch bytes during Stage B (after Stage A's `out_q_buf`,
    /// `fast_spill`, `bands`, `stack`, and discovery buffers are no longer live).
    fn stage_b_live_bytes(&self, use_pair: bool, use_triple: bool, use_pending: bool) -> usize {
        let mut s = self.core.edges.len() * 4
            + self.core.extra.len() * 4
            + self.core.spelling.len()
            + self.core.inline16.len() * INLINE
            + self.core.lens.len()
            + self.code_to_wid.len() * 4
            + self.wt_packed.len() * 8;
        if use_pair {
            s += self.pair_keys.len() * 8 + self.pair_vals.len() * 4;
        }
        if use_triple {
            s += self.triple_k0.len() * 8 + self.triple_k1.len() * 4 + self.triple_vals.len() * 4;
        }
        if use_pending {
            s += self.pending.len() * 12;
        }
        for lc in &self.lane_codes {
            s += lc.len() * 4;
        }
        s
    }
}

/// Fast 64-bit word hash (deterministic, zero external crates).
#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let len = bytes.len();
    let mut h = (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x517C_C1B7_2722_0A95;
    let mut i = 0usize;
    while i + 8 <= len {
        let w = u64::from_le_bytes([
            bytes[i],
            bytes[i + 1],
            bytes[i + 2],
            bytes[i + 3],
            bytes[i + 4],
            bytes[i + 5],
            bytes[i + 6],
            bytes[i + 7],
        ]);
        h = (h ^ w).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        i += 8;
    }
    if i + 4 <= len {
        let w = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as u64;
        h = (h ^ w).wrapping_mul(0x94D0_49BB_1331_11EB);
        i += 4;
    }
    while i < len {
        h = (h ^ u64::from(bytes[i])).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        i += 1;
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 31)
}

/// Single-cache-line packed-u64 canonical word interner:
/// Each slot holds `(hash_hi32 << 32) | (wid + 1)`, eliminating the separate `wt_hashes` array
/// and halving L2 footprint while keeping zero-double-copy tail-append into `out_map.spelling`.
struct PackedWordTable<'a> {
    slots: &'a mut Vec<u64>,
    mask: usize,
}

impl<'a> PackedWordTable<'a> {
    fn new(slots: &'a mut Vec<u64>, init_cap: usize) -> Self {
        let cap = init_cap.next_power_of_two().max(512);
        slots.clear();
        slots.resize(cap, 0);
        Self {
            slots,
            mask: cap - 1,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow(&mut self, out_map: &FlatSpanMap) {
        let new_cap = self.slots.len() * 2;
        let new_mask = new_cap - 1;
        self.slots.clear();
        self.slots.resize(new_cap, 0);
        for (wid, &sp) in out_map.spans.iter().enumerate() {
            let start = sp as u32 as usize;
            let len = (sp >> 32) as usize;
            let h = hash_bytes(&out_map.spelling[start..start + len]);
            let fp = h & 0xFFFF_FFFF_0000_0000;
            let mut idx = (h as usize) & new_mask;
            while self.slots[idx] != 0 {
                idx = (idx + 1) & new_mask;
            }
            self.slots[idx] = fp | ((wid as u64) + 1);
        }
        self.mask = new_mask;
    }

    #[inline(always)]
    fn intern_tail(&mut self, out_map: &mut FlatSpanMap, start: usize) -> u32 {
        let bytes = &out_map.spelling[start..];
        let len = bytes.len();
        let h = hash_bytes(bytes);
        let fp = h & 0xFFFF_FFFF_0000_0000;
        let mut idx = (h as usize) & self.mask;
        loop {
            let entry = self.slots[idx];
            if entry == 0 {
                let wid = out_map.spans.len() as u32;
                out_map.spans.push(((len as u64) << 32) | (start as u64));
                self.slots[idx] = fp | (u64::from(wid) + 1);
                if out_map.spans.len() * 2 >= self.slots.len() {
                    self.grow(out_map);
                }
                return wid;
            }
            if (entry & 0xFFFF_FFFF_0000_0000) == fp {
                let wid = ((entry & 0xFFFF_FFFF) - 1) as usize;
                let sp = out_map.spans[wid];
                let old_len = (sp >> 32) as usize;
                if old_len == len {
                    let old_start = sp as u32 as usize;
                    if out_map.spelling[old_start..old_start + len]
                        == out_map.spelling[start..start + len]
                    {
                        out_map.spelling.truncate(start);
                        return wid as u32;
                    }
                }
            }
            idx = (idx + 1) & self.mask;
        }
    }
}

/// Maps `V_1` ranks in `0..m_1` to/from `AnchorGeom` indices `0..m_3`.
#[derive(Clone, Copy)]
struct RankMap {
    a_lo: u32,
    a_len: u32,
    range_shift: u32,
    extra_mark_rank: u32,
    extra_mark_anchor: u32,
}

impl RankMap {
    fn new(meta: &ProtectedMeta, geom: &AnchorGeom) -> Self {
        if !geom.orig_outside {
            Self {
                a_lo: meta.a_lo,
                a_len: meta.a_len,
                range_shift: 0,
                extra_mark_rank: u32::MAX,
                extra_mark_anchor: 0,
            }
        } else if geom.orig_ptr < geom.l3 {
            Self {
                a_lo: meta.a_lo,
                a_len: meta.a_len,
                range_shift: 1,
                extra_mark_rank: meta.mark_1,
                extra_mark_anchor: 0,
            }
        } else {
            Self {
                a_lo: meta.a_lo,
                a_len: meta.a_len,
                range_shift: 0,
                extra_mark_rank: meta.mark_1,
                extra_mark_anchor: meta.a_len,
            }
        }
    }

    #[inline(always)]
    fn try_anchor(self, rank: u32) -> Option<u32> {
        let d = rank.wrapping_sub(self.a_lo);
        if d < self.a_len {
            Some(d + self.range_shift)
        } else if rank == self.extra_mark_rank {
            Some(self.extra_mark_anchor)
        } else {
            None
        }
    }

    #[inline(always)]
    fn anchor_to_rank(self, u: u32) -> u32 {
        if self.extra_mark_rank != u32::MAX && u == self.extra_mark_anchor {
            self.extra_mark_rank
        } else {
            self.a_lo + (u - self.range_shift)
        }
    }
}

#[inline(always)]
fn append_open_word(
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    open_spelling: &[u8],
    dst: &mut Vec<u8>,
) {
    let len = lens[code];
    if len != LONG {
        dst.extend_from_slice(&inline16[code][..usize::from(len)]);
    } else {
        dst.extend_from_slice(long_word(&inline16[code], open_spelling));
    }
}

#[inline(always)]
fn write_edge(out_map: &mut FlatSpanMap, geom: &AnchorGeom, u: usize, next_anchor: u32, wid: u32) {
    if out_map.extra.is_empty() {
        if (wid as usize) < geom.code_cap {
            out_map.edges[u] = (wid << geom.bits) | next_anchor;
            return;
        }
        promote_to_extra(out_map, geom, u);
    }
    out_map.edges[u] = next_anchor;
    out_map.extra[u] = wid;
}

#[cold]
#[inline(never)]
fn promote_to_extra(out_map: &mut FlatSpanMap, geom: &AnchorGeom, filled_until: usize) {
    let mask = (1u32 << geom.bits) - 1;
    out_map.extra.resize(geom.m, 0);
    for i in 0..filled_until {
        let e = out_map.edges[i];
        out_map.extra[i] = e >> geom.bits;
        out_map.edges[i] = e & mask;
    }
}

#[inline(always)]
fn intern_1hop(
    c0: usize,
    code_to_wid: &mut [u32],
    wt: &mut PackedWordTable<'_>,
    core: &OpenCore,
    out_map: &mut FlatSpanMap,
    census: Option<&mut V5Census>,
) -> u32 {
    let cached = code_to_wid[c0];
    if cached != u32::MAX {
        if let Some(cs) = census {
            cs.hop1_memo_hits += 1;
        }
        return cached;
    }
    let start = out_map.spelling.len();
    append_open_word(
        c0,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    let wid = wt.intern_tail(out_map, start);
    code_to_wid[c0] = wid;
    wid
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn intern_2hop(
    c0: u32,
    c1: u32,
    pair_keys: &mut [u64],
    pair_vals: &mut [u32],
    wt: &mut PackedWordTable<'_>,
    core: &OpenCore,
    out_map: &mut FlatSpanMap,
    census: Option<&mut V5Census>,
) -> u32 {
    let key = (u64::from(c0) << 32) | u64::from(c1);
    let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let slot = ((h ^ (h >> 32)) as usize) & PAIR_MEMO_MASK;
    if pair_keys[slot] == key {
        if let Some(cs) = census {
            cs.hop2_memo_hits += 1;
        }
        return pair_vals[slot];
    }
    let start = out_map.spelling.len();
    append_open_word(
        c0 as usize,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    append_open_word(
        c1 as usize,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    let wid = wt.intern_tail(out_map, start);
    pair_keys[slot] = key;
    pair_vals[slot] = wid;
    wid
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn intern_3hop(
    c0: u32,
    c1: u32,
    c2: u32,
    triple_k0: &mut [u64],
    triple_k1: &mut [u32],
    triple_vals: &mut [u32],
    wt: &mut PackedWordTable<'_>,
    core: &OpenCore,
    out_map: &mut FlatSpanMap,
    census: Option<&mut V5Census>,
) -> u32 {
    let k0 = (u64::from(c0) << 32) | u64::from(c1);
    let h = k0
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(u64::from(c2).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let slot = ((h ^ (h >> 31)) as usize) & TRIPLE_MEMO_MASK;
    if triple_k0[slot] == k0 && triple_k1[slot] == c2 {
        if let Some(cs) = census {
            cs.hop3_memo_hits += 1;
        }
        return triple_vals[slot];
    }
    let start = out_map.spelling.len();
    append_open_word(
        c0 as usize,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    append_open_word(
        c1 as usize,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    append_open_word(
        c2 as usize,
        &core.inline16,
        &core.lens,
        &core.spelling,
        &mut out_map.spelling,
    );
    let wid = wt.intern_tail(out_map, start);
    triple_k0[slot] = k0;
    triple_k1[slot] = c2;
    triple_vals[slot] = wid;
    wid
}

/// `v5a_open16_chase1`: Baseline sequential 1-lane chase + 1-hop direct `code_to_wid`.
pub fn construct_v5a_open16_chase1(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = match discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, &mut scratch.disc)?
    {
        Some(d) => d,
        None => {
            stats.declined = true;
            stats.peak_scratch_bytes = scratch.disc.phase1_bytes_pub();
            return Ok(stats);
        }
    };
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;
    let peak_disc = scratch.disc.phase1_bytes_pub();

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = peak_disc;
        return Ok(stats);
    }

    let meta = run_protected_open_records(
        &mut scratch.core,
        &mut scratch.fast_spill,
        &mut scratch.out_q_buf,
        records,
        n as u32,
        orig_ptr,
        disc.l3,
        disc.r3,
        16,
    );
    stats.timings.table_ns = meta.pass1_ns + meta.induce_ns + meta.wire_ns;

    let t_chase0 = Instant::now();
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    out_map.spelling.clear();

    let rmap = RankMap::new(&meta, &geom);
    let open_mask = (1u32 << meta.bits) - 1;
    let open_bits = meta.bits;
    let open_wide = meta.wide;

    let n_open_codes = scratch.core.lens.len();
    scratch.code_to_wid.clear();
    scratch.code_to_wid.resize(n_open_codes, u32::MAX);

    let init_cap = (geom.m / 4).next_power_of_two().max(512);
    let mut wt = PackedWordTable::new(&mut scratch.wt_packed, init_cap);

    for u in 0..geom.m {
        let r0 = rmap.anchor_to_rank(u as u32) as usize;
        let e0 = scratch.core.edges[r0];
        let c0 = if open_wide {
            scratch.core.extra[r0] as usize
        } else {
            (e0 >> open_bits) as usize
        };
        let mut r = e0 & open_mask;
        if let Some(v) = rmap.try_anchor(r) {
            let wid = intern_1hop(
                c0,
                &mut scratch.code_to_wid,
                &mut wt,
                &scratch.core,
                out_map,
                None,
            );
            write_edge(out_map, &geom, u, v, wid);
            continue;
        }
        let start = out_map.spelling.len();
        append_open_word(
            c0,
            &scratch.core.inline16,
            &scratch.core.lens,
            &scratch.core.spelling,
            &mut out_map.spelling,
        );
        let v = loop {
            let e = scratch.core.edges[r as usize];
            let c = if open_wide {
                scratch.core.extra[r as usize] as usize
            } else {
                (e >> open_bits) as usize
            };
            append_open_word(
                c,
                &scratch.core.inline16,
                &scratch.core.lens,
                &scratch.core.spelling,
                &mut out_map.spelling,
            );
            r = e & open_mask;
            if let Some(anc) = rmap.try_anchor(r) {
                break anc;
            }
        };
        let wid = wt.intern_tail(out_map, start);
        write_edge(out_map, &geom, u, v, wid);
    }
    let t_chase1 = Instant::now();
    stats.timings.prop_ns = t_chase1.duration_since(t_chase0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    out_map
        .spelling
        .resize(out_map.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    stats.timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;
    let peak_b = scratch.stage_b_live_bytes(false, false, false);
    stats.peak_scratch_bytes = peak_disc.max(meta.peak_stage_a_bytes).max(peak_b);
    Ok(stats)
}

/// Fixed-stack-buffer lane for `v5d`/`v5e` (`hops <= 8` zero-Vec path!).
#[derive(Clone, Copy, Default)]
struct StackLane {
    active: bool,
    u: u32,
    cur_rank: u32,
    hops: usize,
    buf: [u32; 8],
}

/// Two-pass split chase (`v5d` / `v5e`):
/// - Pass 1: 100% sequential scan over `0..geom.m` resolving all 1-hop anchors (`61-75%`) directly
///   via `code_to_wid[c0]`, enqueuing only `hops >= 2` into `scratch.pending`.
/// - Pass 2: 8-lane fixed-stack-buffered MLP chase over `pending` with 2-hop/3-hop L1 memos and
///   single-cache-line `PackedWordTable`.
#[allow(clippy::too_many_arguments)]
fn chase_split_fast<const K: usize>(
    scratch: &mut V5Scratch,
    meta: &ProtectedMeta,
    geom: &AnchorGeom,
    use_triple: bool,
    out_map: &mut FlatSpanMap,
    mut census: Option<&mut V5Census>,
) {
    let rmap = RankMap::new(meta, geom);
    let open_mask = (1u32 << meta.bits) - 1;
    let open_bits = meta.bits;
    let open_wide = meta.wide;

    let n_open_codes = scratch.core.lens.len();
    scratch.code_to_wid.clear();
    scratch.code_to_wid.resize(n_open_codes, u32::MAX);
    scratch.pair_keys.fill(u64::MAX);
    if use_triple {
        scratch.triple_k0.fill(u64::MAX);
    }
    scratch.pending.clear();

    let init_cap = (geom.m / 4).next_power_of_two().max(512);
    let mut wt = PackedWordTable::new(&mut scratch.wt_packed, init_cap);

    // Pass 1: Sequential 1-hop fast path (zero Vec/lane overhead for 61-75% of anchors).
    if !open_wide {
        for u in 0..geom.m {
            let r0 = rmap.anchor_to_rank(u as u32) as usize;
            let e0 = scratch.core.edges[r0];
            let c0 = e0 >> open_bits;
            let r1 = e0 & open_mask;
            if let Some(ref mut cs) = census {
                cs.total_chase_steps += 1;
            }
            if let Some(v) = rmap.try_anchor(r1) {
                if let Some(ref mut cs) = census {
                    cs.hops_1 += 1;
                }
                let wid = intern_1hop(
                    c0 as usize,
                    &mut scratch.code_to_wid,
                    &mut wt,
                    &scratch.core,
                    out_map,
                    census.as_deref_mut(),
                );
                write_edge(out_map, geom, u, v, wid);
            } else {
                scratch.pending.push(Pending2 {
                    u: u as u32,
                    r1,
                    c0,
                });
            }
        }
    } else {
        for u in 0..geom.m {
            let r0 = rmap.anchor_to_rank(u as u32) as usize;
            let e0 = scratch.core.edges[r0];
            let c0 = scratch.core.extra[r0];
            let r1 = e0 & open_mask;
            if let Some(ref mut cs) = census {
                cs.total_chase_steps += 1;
            }
            if let Some(v) = rmap.try_anchor(r1) {
                if let Some(ref mut cs) = census {
                    cs.hops_1 += 1;
                }
                let wid = intern_1hop(
                    c0 as usize,
                    &mut scratch.code_to_wid,
                    &mut wt,
                    &scratch.core,
                    out_map,
                    census.as_deref_mut(),
                );
                write_edge(out_map, geom, u, v, wid);
            } else {
                scratch.pending.push(Pending2 {
                    u: u as u32,
                    r1,
                    c0,
                });
            }
        }
    }

    if scratch.pending.is_empty() {
        return;
    }

    // Pass 2: K-lane stack-buffered MLP chase over ONLY the `hops >= 2` anchors.
    let mut lanes = [StackLane::default(); 8];
    let n_pend = scratch.pending.len();
    let mut next_p = 0usize;
    let mut active_cnt = 0usize;

    for l in 0..K {
        if next_p < n_pend {
            let p = scratch.pending[next_p];
            lanes[l] = StackLane {
                active: true,
                u: p.u,
                cur_rank: p.r1,
                hops: 1,
                buf: [p.c0, 0, 0, 0, 0, 0, 0, 0],
            };
            scratch.lane_codes[l].clear();
            next_p += 1;
            active_cnt += 1;
        }
    }

    if !open_wide {
        while active_cnt > 0 {
            for l in 0..K {
                if !lanes[l].active {
                    continue;
                }
                let e = scratch.core.edges[lanes[l].cur_rank as usize];
                let c = e >> open_bits;
                let nr = e & open_mask;
                let h_idx = lanes[l].hops;
                if h_idx < 8 {
                    lanes[l].buf[h_idx] = c;
                } else {
                    scratch.lane_codes[l].push(c);
                }
                lanes[l].hops = h_idx + 1;
                lanes[l].cur_rank = nr;
                if let Some(ref mut cs) = census {
                    cs.total_chase_steps += 1;
                }
                if let Some(v) = rmap.try_anchor(nr) {
                    let hops = lanes[l].hops;
                    let wid = match hops {
                        2 => {
                            if let Some(ref mut cs) = census {
                                cs.hops_2 += 1;
                            }
                            intern_2hop(
                                lanes[l].buf[0],
                                lanes[l].buf[1],
                                &mut scratch.pair_keys,
                                &mut scratch.pair_vals,
                                &mut wt,
                                &scratch.core,
                                out_map,
                                census.as_deref_mut(),
                            )
                        }
                        3 if use_triple => {
                            if let Some(ref mut cs) = census {
                                cs.hops_3 += 1;
                            }
                            intern_3hop(
                                lanes[l].buf[0],
                                lanes[l].buf[1],
                                lanes[l].buf[2],
                                &mut scratch.triple_k0,
                                &mut scratch.triple_k1,
                                &mut scratch.triple_vals,
                                &mut wt,
                                &scratch.core,
                                out_map,
                                census.as_deref_mut(),
                            )
                        }
                        _ => {
                            if let Some(ref mut cs) = census {
                                if hops == 3 {
                                    cs.hops_3 += 1;
                                } else {
                                    cs.hops_4p += 1;
                                }
                            }
                            let start = out_map.spelling.len();
                            let in_buf = hops.min(8);
                            for i in 0..in_buf {
                                append_open_word(
                                    lanes[l].buf[i] as usize,
                                    &scratch.core.inline16,
                                    &scratch.core.lens,
                                    &scratch.core.spelling,
                                    &mut out_map.spelling,
                                );
                            }
                            if hops > 8 {
                                for &cc in &scratch.lane_codes[l] {
                                    append_open_word(
                                        cc as usize,
                                        &scratch.core.inline16,
                                        &scratch.core.lens,
                                        &scratch.core.spelling,
                                        &mut out_map.spelling,
                                    );
                                }
                                scratch.lane_codes[l].clear();
                            }
                            wt.intern_tail(out_map, start)
                        }
                    };
                    write_edge(out_map, geom, lanes[l].u as usize, v, wid);
                    if next_p < n_pend {
                        let p = scratch.pending[next_p];
                        lanes[l].u = p.u;
                        lanes[l].cur_rank = p.r1;
                        lanes[l].hops = 1;
                        lanes[l].buf[0] = p.c0;
                        next_p += 1;
                    } else {
                        lanes[l].active = false;
                        active_cnt -= 1;
                    }
                }
            }
        }
    } else {
        while active_cnt > 0 {
            for l in 0..K {
                if !lanes[l].active {
                    continue;
                }
                let r = lanes[l].cur_rank as usize;
                let e = scratch.core.edges[r];
                let c = scratch.core.extra[r];
                let nr = e & open_mask;
                let h_idx = lanes[l].hops;
                if h_idx < 8 {
                    lanes[l].buf[h_idx] = c;
                } else {
                    scratch.lane_codes[l].push(c);
                }
                lanes[l].hops = h_idx + 1;
                lanes[l].cur_rank = nr;
                if let Some(ref mut cs) = census {
                    cs.total_chase_steps += 1;
                }
                if let Some(v) = rmap.try_anchor(nr) {
                    let hops = lanes[l].hops;
                    let wid = match hops {
                        2 => intern_2hop(
                            lanes[l].buf[0],
                            lanes[l].buf[1],
                            &mut scratch.pair_keys,
                            &mut scratch.pair_vals,
                            &mut wt,
                            &scratch.core,
                            out_map,
                            census.as_deref_mut(),
                        ),
                        3 if use_triple => intern_3hop(
                            lanes[l].buf[0],
                            lanes[l].buf[1],
                            lanes[l].buf[2],
                            &mut scratch.triple_k0,
                            &mut scratch.triple_k1,
                            &mut scratch.triple_vals,
                            &mut wt,
                            &scratch.core,
                            out_map,
                            census.as_deref_mut(),
                        ),
                        _ => {
                            let start = out_map.spelling.len();
                            let in_buf = hops.min(8);
                            for i in 0..in_buf {
                                append_open_word(
                                    lanes[l].buf[i] as usize,
                                    &scratch.core.inline16,
                                    &scratch.core.lens,
                                    &scratch.core.spelling,
                                    &mut out_map.spelling,
                                );
                            }
                            if hops > 8 {
                                for &cc in &scratch.lane_codes[l] {
                                    append_open_word(
                                        cc as usize,
                                        &scratch.core.inline16,
                                        &scratch.core.lens,
                                        &scratch.core.spelling,
                                        &mut out_map.spelling,
                                    );
                                }
                                scratch.lane_codes[l].clear();
                            }
                            wt.intern_tail(out_map, start)
                        }
                    };
                    write_edge(out_map, geom, lanes[l].u as usize, v, wid);
                    if next_p < n_pend {
                        let p = scratch.pending[next_p];
                        lanes[l].u = p.u;
                        lanes[l].cur_rank = p.r1;
                        lanes[l].hops = 1;
                        lanes[l].buf[0] = p.c0;
                        next_p += 1;
                    } else {
                        lanes[l].active = false;
                        active_cnt -= 1;
                    }
                }
            }
        }
    }
}

/// `v5d_split_fast` (`use_soa = false`) and `v5e_soa_split` (`use_soa = true`):
/// Fused run-array Stage A + compact 240/256 OutQ + optional SoA endpoint induction + two-pass
/// sequential-1-hop / stack-buffered K-lane MLP chase + 2-hop/3-hop memos + packed-u64 WordTable.
#[allow(clippy::too_many_arguments)]
pub fn construct_v5de_split<const K: usize>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    limit: u32,
    use_soa: bool,
    use_triple: bool,
    scratch: &mut V5Scratch,
    out_map: &mut FlatSpanMap,
    mut census: Option<&mut V5Census>,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = match discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, &mut scratch.disc)?
    {
        Some(d) => d,
        None => {
            stats.declined = true;
            stats.peak_scratch_bytes = scratch.disc.phase1_bytes_pub();
            return Ok(stats);
        }
    };
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;
    let peak_disc = scratch.disc.phase1_bytes_pub();

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = peak_disc;
        return Ok(stats);
    }

    let meta = run_protected_open_fast_outq(
        &mut scratch.core,
        &mut scratch.fast_spill,
        if use_soa {
            Some(&mut scratch.soa)
        } else {
            None
        },
        &mut scratch.out_q_buf,
        &scratch.disc.run_pos,
        &scratch.disc.run_byte,
        disc.r,
        n as u32,
        orig_ptr,
        disc.l3,
        disc.r3,
        limit,
    );
    stats.timings.table_ns = meta.pass1_ns + meta.induce_ns + meta.wire_ns;

    let t_chase0 = Instant::now();
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    out_map.spelling.clear();

    chase_split_fast::<K>(
        scratch,
        &meta,
        &geom,
        use_triple,
        out_map,
        census.as_deref_mut(),
    );
    let t_chase1 = Instant::now();
    stats.timings.prop_ns = t_chase1.duration_since(t_chase0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    out_map
        .spelling
        .resize(out_map.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    stats.timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let peak_b = scratch.stage_b_live_bytes(true, use_triple, true);
    stats.peak_scratch_bytes = peak_disc.max(meta.peak_stage_a_bytes).max(peak_b);

    if let Some(cs) = census {
        cs.blocks += 1;
        cs.total_n += n as u64;
        cs.total_m1 += u64::from(meta.m1);
        cs.total_m3 += geom.m as u64;
        cs.total_ns += meta.ns as u64;
        cs.disc_ns += stats.timings.discover_ns;
        cs.pass1_ns += meta.pass1_ns;
        cs.induce_ns += meta.induce_ns;
        cs.wire_ns += meta.wire_ns;
        cs.chase_ns += stats.timings.prop_ns;
        cs.pad_ns += stats.timings.pad_ns;
        cs.peak_scratch_sum += stats.peak_scratch_bytes as u64;
        cs.peak_scratch_max = cs.peak_scratch_max.max(stats.peak_scratch_bytes);
    }
    Ok(stats)
}

const DIRECT_PAIR_SLOTS: usize = 1024;
const DIRECT_PAIR_MASK: usize = DIRECT_PAIR_SLOTS - 1;

#[cold]
#[inline(never)]
fn grow_spelling(buf: &mut Vec<u8>, need: usize) {
    let target = need.max(buf.len().saturating_mul(2)).max(64 * 1024);
    buf.resize(target, 0);
}

#[inline(always)]
fn write_open_word_fast(
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    open_spelling: &[u8],
    dst: &mut Vec<u8>,
    cur: &mut usize,
) {
    let len = lens[code];
    if len != LONG {
        let p = *cur;
        if p + INLINE > dst.len() {
            grow_spelling(dst, p + INLINE);
        }
        dst[p..p + INLINE].copy_from_slice(&inline16[code]);
        *cur = p + usize::from(len);
    } else {
        let w = long_word(&inline16[code], open_spelling);
        let p = *cur;
        if p + w.len() + INLINE > dst.len() {
            grow_spelling(dst, p + w.len() + INLINE);
        }
        dst[p..p + w.len()].copy_from_slice(w);
        *cur = p + w.len();
    }
}

impl PackedWordTable<'_> {
    /// Interns `&out_map.spelling[start..end]` canonically without mutating `out_map.spelling.len()`.
    /// Returns `(wid, new_committed_cursor)` where `new_committed_cursor` is `start` on hit and
    /// `end` on miss.
    #[inline(always)]
    fn intern_range(
        &mut self,
        out_map: &mut FlatSpanMap,
        start: usize,
        end: usize,
    ) -> (u32, usize) {
        let len = end - start;
        let bytes = &out_map.spelling[start..end];
        let h = hash_bytes(bytes);
        let fp = h & 0xFFFF_FFFF_0000_0000;
        let mut idx = (h as usize) & self.mask;
        loop {
            let entry = self.slots[idx];
            if entry == 0 {
                let wid = out_map.spans.len() as u32;
                out_map.spans.push(((len as u64) << 32) | (start as u64));
                self.slots[idx] = fp | (u64::from(wid) + 1);
                if out_map.spans.len() * 2 >= self.slots.len() {
                    self.grow(out_map);
                }
                return (wid, end);
            }
            if (entry & 0xFFFF_FFFF_0000_0000) == fp {
                let wid = ((entry & 0xFFFF_FFFF) - 1) as usize;
                let sp = out_map.spans[wid];
                let old_len = (sp >> 32) as usize;
                if old_len == len {
                    let old_start = sp as u32 as usize;
                    if out_map.spelling[old_start..old_start + len] == out_map.spelling[start..end]
                    {
                        return (wid as u32, start);
                    }
                }
            }
            idx = (idx + 1) & self.mask;
        }
    }
}

/// `v5e_direct_soa`: Zero-overhead single-loop contracted forward chase combining every winning
/// element from `v5a`–`v5d`:
/// - Fused `(run_pos, run_byte, r)` Stage A + compact 240/256 OutQ + unpacked SoA endpoint IET
/// - Single sequential loop over `0..geom.m` (zero `pending` queue, zero `StackLane`, zero `Vec` push)
/// - 1-hop direct `code_to_wid[c0]` fast path (`61-68%` of anchors, `~99%` L1 hit)
/// - Optional L1-resident 1024-slot (`12 KiB`) 2-hop `(c0, c1)` canonical pair memo (`11%` of anchors)
/// - Fixed-16B `copy_from_slice` cursor into pre-sized `out_map.spelling` + single-cache-line
///   packed-u64 `PackedWordTable` (zero `Vec::extend_from_slice` / `truncate` per hit)
#[allow(clippy::too_many_arguments)]
pub fn construct_v5e_direct_soa(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    limit: u32,
    use_soa: bool,
    use_pair: bool,
    scratch: &mut V5Scratch,
    out_map: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    let mut stats = ConstructStats::default();
    let t0 = Instant::now();
    let disc = match discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, &mut scratch.disc)?
    {
        Some(d) => d,
        None => {
            stats.declined = true;
            stats.peak_scratch_bytes = scratch.disc.phase1_bytes_pub();
            return Ok(stats);
        }
    };
    let t1 = Instant::now();
    stats.timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;
    let peak_disc = scratch.disc.phase1_bytes_pub();

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        stats.declined = true;
        stats.peak_scratch_bytes = peak_disc;
        return Ok(stats);
    }

    let meta = run_protected_open_fast_outq(
        &mut scratch.core,
        &mut scratch.fast_spill,
        if use_soa {
            Some(&mut scratch.soa)
        } else {
            None
        },
        &mut scratch.out_q_buf,
        &scratch.disc.run_pos,
        &scratch.disc.run_byte,
        disc.r,
        n as u32,
        orig_ptr,
        disc.l3,
        disc.r3,
        limit,
    );
    stats.timings.table_ns = meta.pass1_ns + meta.induce_ns + meta.wire_ns;

    let t_chase0 = Instant::now();
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    out_map.n = n;
    out_map.mark = geom.mark;
    out_map.bits = geom.bits;
    out_map.l3 = disc.l3;
    out_map.r3 = disc.r3;
    out_map.edges.clear();
    out_map.edges.resize(geom.m, 0);
    out_map.extra.clear();
    out_map.spans.clear();
    let init_spell = (n / 3).max(64 * 1024);
    if out_map.spelling.len() < init_spell {
        out_map.spelling.resize(init_spell, 0);
    }
    let mut committed = 0usize;

    let rmap = RankMap::new(&meta, &geom);
    let open_mask = (1u32 << meta.bits) - 1;
    let open_bits = meta.bits;
    let open_wide = meta.wide;

    let n_open_codes = scratch.core.lens.len();
    scratch.code_to_wid.clear();
    scratch.code_to_wid.resize(n_open_codes, u32::MAX);
    if use_pair {
        scratch.pair_keys[..DIRECT_PAIR_SLOTS].fill(u64::MAX);
    }

    let init_cap = (geom.m / 4).next_power_of_two().max(512);
    let mut wt = PackedWordTable::new(&mut scratch.wt_packed, init_cap);

    if !open_wide {
        for u in 0..geom.m {
            let r0 = rmap.anchor_to_rank(u as u32) as usize;
            let e0 = scratch.core.edges[r0];
            let c0 = e0 >> open_bits;
            let r1 = e0 & open_mask;
            if let Some(v) = rmap.try_anchor(r1) {
                let cached = scratch.code_to_wid[c0 as usize];
                let wid = if cached != u32::MAX {
                    cached
                } else {
                    let start = committed;
                    let mut cur = start;
                    write_open_word_fast(
                        c0 as usize,
                        &scratch.core.inline16,
                        &scratch.core.lens,
                        &scratch.core.spelling,
                        &mut out_map.spelling,
                        &mut cur,
                    );
                    let (w, next_c) = wt.intern_range(out_map, start, cur);
                    committed = next_c;
                    scratch.code_to_wid[c0 as usize] = w;
                    w
                };
                write_edge(out_map, &geom, u, v, wid);
                continue;
            }
            let e1 = scratch.core.edges[r1 as usize];
            let c1 = e1 >> open_bits;
            let mut r = e1 & open_mask;
            if let Some(v) = rmap.try_anchor(r) {
                let wid = if use_pair {
                    let key = (u64::from(c0) << 32) | u64::from(c1);
                    let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    let slot = ((h ^ (h >> 32)) as usize) & DIRECT_PAIR_MASK;
                    if scratch.pair_keys[slot] == key {
                        scratch.pair_vals[slot]
                    } else {
                        let start = committed;
                        let mut cur = start;
                        write_open_word_fast(
                            c0 as usize,
                            &scratch.core.inline16,
                            &scratch.core.lens,
                            &scratch.core.spelling,
                            &mut out_map.spelling,
                            &mut cur,
                        );
                        write_open_word_fast(
                            c1 as usize,
                            &scratch.core.inline16,
                            &scratch.core.lens,
                            &scratch.core.spelling,
                            &mut out_map.spelling,
                            &mut cur,
                        );
                        let (w, next_c) = wt.intern_range(out_map, start, cur);
                        committed = next_c;
                        scratch.pair_keys[slot] = key;
                        scratch.pair_vals[slot] = w;
                        w
                    }
                } else {
                    let start = committed;
                    let mut cur = start;
                    write_open_word_fast(
                        c0 as usize,
                        &scratch.core.inline16,
                        &scratch.core.lens,
                        &scratch.core.spelling,
                        &mut out_map.spelling,
                        &mut cur,
                    );
                    write_open_word_fast(
                        c1 as usize,
                        &scratch.core.inline16,
                        &scratch.core.lens,
                        &scratch.core.spelling,
                        &mut out_map.spelling,
                        &mut cur,
                    );
                    let (w, next_c) = wt.intern_range(out_map, start, cur);
                    committed = next_c;
                    w
                };
                write_edge(out_map, &geom, u, v, wid);
                continue;
            }
            let start = committed;
            let mut cur = start;
            write_open_word_fast(
                c0 as usize,
                &scratch.core.inline16,
                &scratch.core.lens,
                &scratch.core.spelling,
                &mut out_map.spelling,
                &mut cur,
            );
            write_open_word_fast(
                c1 as usize,
                &scratch.core.inline16,
                &scratch.core.lens,
                &scratch.core.spelling,
                &mut out_map.spelling,
                &mut cur,
            );
            let v = loop {
                let e = scratch.core.edges[r as usize];
                let c = (e >> open_bits) as usize;
                write_open_word_fast(
                    c,
                    &scratch.core.inline16,
                    &scratch.core.lens,
                    &scratch.core.spelling,
                    &mut out_map.spelling,
                    &mut cur,
                );
                r = e & open_mask;
                if let Some(anc) = rmap.try_anchor(r) {
                    break anc;
                }
            };
            let (wid, next_c) = wt.intern_range(out_map, start, cur);
            committed = next_c;
            write_edge(out_map, &geom, u, v, wid);
        }
    } else {
        for u in 0..geom.m {
            let r0 = rmap.anchor_to_rank(u as u32) as usize;
            let e0 = scratch.core.edges[r0];
            let c0 = scratch.core.extra[r0] as usize;
            let mut r = e0 & open_mask;
            if let Some(v) = rmap.try_anchor(r) {
                let cached = scratch.code_to_wid[c0];
                let wid = if cached != u32::MAX {
                    cached
                } else {
                    let start = committed;
                    let mut cur = start;
                    write_open_word_fast(
                        c0,
                        &scratch.core.inline16,
                        &scratch.core.lens,
                        &scratch.core.spelling,
                        &mut out_map.spelling,
                        &mut cur,
                    );
                    let (w, next_c) = wt.intern_range(out_map, start, cur);
                    committed = next_c;
                    scratch.code_to_wid[c0] = w;
                    w
                };
                write_edge(out_map, &geom, u, v, wid);
                continue;
            }
            let start = committed;
            let mut cur = start;
            write_open_word_fast(
                c0,
                &scratch.core.inline16,
                &scratch.core.lens,
                &scratch.core.spelling,
                &mut out_map.spelling,
                &mut cur,
            );
            let v = loop {
                let e = scratch.core.edges[r as usize];
                let c = scratch.core.extra[r as usize] as usize;
                write_open_word_fast(
                    c,
                    &scratch.core.inline16,
                    &scratch.core.lens,
                    &scratch.core.spelling,
                    &mut out_map.spelling,
                    &mut cur,
                );
                r = e & open_mask;
                if let Some(anc) = rmap.try_anchor(r) {
                    break anc;
                }
            };
            let (wid, next_c) = wt.intern_range(out_map, start, cur);
            committed = next_c;
            write_edge(out_map, &geom, u, v, wid);
        }
    }
    let t_chase1 = Instant::now();
    stats.timings.prop_ns = t_chase1.duration_since(t_chase0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    out_map.spelling.truncate(committed);
    out_map.spelling.resize(committed + INLINE32, 0);
    let t_pad1 = Instant::now();
    stats.timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let mut peak_b = scratch.core.edges.len() * 4
        + scratch.core.extra.len() * 4
        + scratch.core.spelling.len()
        + scratch.core.inline16.len() * INLINE
        + scratch.core.lens.len()
        + scratch.code_to_wid.len() * 4
        + scratch.wt_packed.len() * 8;
    if use_pair {
        peak_b += DIRECT_PAIR_SLOTS * 12;
    }
    stats.peak_scratch_bytes = peak_disc.max(meta.peak_stage_a_bytes).max(peak_b);
    Ok(stats)
}
