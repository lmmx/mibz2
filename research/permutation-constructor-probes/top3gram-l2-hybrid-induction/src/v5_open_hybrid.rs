#![allow(dead_code)]
//! Mechanism 2 (`open-precontracted-first-return`):
//! Two-stage hybrid online constructor for exact `top_3gram_flat_c32_1lane`:
//!   - Stage A: Run `OpenCore` thick-strip (`w > LIMIT`) endpoint elimination strictly on
//!     the complement `B = [0, n) \ A` (splitting at the `<= 4` anchor cuts `l3, r3, orig_ptr,
//!     orig_ptr + 1` so every row of `A` is retained as a contiguous rank interval `[a_lo, a_hi)`
//!     plus optional `a_orig`). Zero linked-list elimination over thin runs, zero rule DAG!
//!   - Stage B: 4-lane software-pipelined MLP forward chase from every anchor `ai in 0..m`
//!     on the flat L2/L3-hot `core.edges[0..m_1]` until hitting `A`, directly interning words
//!     into `FlatSpanMap` (`edges`, `spans`, `spelling`).
//!
//! `#![forbid(unsafe_code)]`; produces exact `top_3gram_flat_c32_1lane` (`FlatSpanMap`).

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, FlatSpanMap, PhaseTimings,
    INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use crate::open_core::{long_word, First, OpenCore, Pass, Queues, INLINE, LONG};
use std::time::Instant;

const CONTENT_SLOTS: usize = 16384;

/// Fast 8-byte word hash for direct-mapped word interning.
#[inline(always)]
fn hash_bytes_fast(bytes: &[u8]) -> usize {
    let mut h: u64 =
        0xcbf2_9ce4_8422_2325 ^ (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let (chunks, rem) = bytes.as_chunks::<8>();
    for &ch in chunks {
        let w = u64::from_le_bytes(ch);
        h = (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    if !rem.is_empty() {
        let mut tail = 0u64;
        for (i, &b) in rem.iter().enumerate() {
            tail |= u64::from(b) << (i * 8);
        }
        h = (h ^ tail).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    (h ^ (h >> 17)) as usize
}

const INLINE_CACHE_SLOTS: usize = 4096;

/// Reusable scratch for Mechanism 2 (`v5c` / `v5d` / `v5e`).
#[derive(Default)]
pub struct V5OpenScratch {
    pub core: OpenCore,
    pub q_buf: Vec<u8>,
    pub lane_bufs: [Vec<u8>; 4],
    pub lane8_bufs: [Vec<u8>; 8],
    pub contents: Vec<u32>,
    pub inline_cache_k: Vec<u64>,
    pub inline_cache_v: Vec<u32>,
    // Sub-phase telemetry from last block
    pub last_stage_a_ns: u64,
    pub last_stage_b_ns: u64,
    pub last_m1: u64,
    pub last_ns: u64,
    pub last_steps: u64,
    pub last_peak_cap_bytes: usize,
}

#[inline(always)]
fn intern_word_fast(
    bytes: &[u8],
    contents: &mut [u32],
    inline_cache_k: &mut [u64],
    inline_cache_v: &mut [u32],
    rep: &mut FlatSpanMap,
) -> u32 {
    let len = bytes.len();
    if len <= 7 {
        let mut key = (len as u64) << 56;
        for (i, &b) in bytes.iter().enumerate() {
            key |= u64::from(b) << (i * 8);
        }
        let islot =
            (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize & (INLINE_CACHE_SLOTS - 1);
        if inline_cache_k[islot] == key {
            return inline_cache_v[islot];
        }
        let c = intern_word(bytes, contents, rep);
        inline_cache_k[islot] = key;
        inline_cache_v[islot] = c;
        return c;
    }
    intern_word(bytes, contents, rep)
}

#[inline(always)]
fn append_open_word(
    code: usize,
    buf: &mut Vec<u8>,
    at: &mut usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) {
    let len = lens[code];
    if len != LONG {
        let need = *at + INLINE;
        if need > buf.len() {
            buf.resize(need + 4096, 0);
        }
        buf[*at..*at + INLINE].copy_from_slice(&inline16[code]);
        *at += usize::from(len);
    } else {
        let w = long_word(&inline16[code], spelling);
        let need = *at + w.len() + INLINE;
        if need > buf.len() {
            buf.resize(need + 4096, 0);
        }
        buf[*at..*at + w.len()].copy_from_slice(w);
        *at += w.len();
    }
}

#[inline(always)]
fn intern_word(bytes: &[u8], contents: &mut [u32], rep: &mut FlatSpanMap) -> u32 {
    let len = bytes.len();
    let cslot = hash_bytes_fast(bytes) & (CONTENT_SLOTS - 1);
    let prev = contents[cslot];
    if prev != 0 {
        let old = (prev - 1) as usize;
        let sp = rep.spans[old];
        let ol = (sp >> 32) as usize;
        let os = sp as u32 as usize;
        if ol == len && &rep.spelling[os..os + ol] == bytes {
            return prev - 1;
        }
    }
    let start = rep.spelling.len() as u32;
    rep.spelling.extend_from_slice(bytes);
    let c = rep.spans.len() as u32;
    rep.spans.push(((len as u64) << 32) | u64::from(start));
    contents[cslot] = c + 1;
    c
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn write_rep_edge(
    ai: usize,
    dst_ai: u32,
    code: u32,
    bits: u32,
    code_cap: u32,
    wide: &mut bool,
    rep: &mut FlatSpanMap,
    written_up_to: usize,
) {
    if !*wide && code >= code_cap {
        *wide = true;
        let m = rep.edges.len();
        rep.extra.resize(m, 0);
        let mask = (1u32 << bits) - 1;
        // Convert all previously written edges in 0..written_up_to
        // (note: lanes can finish slightly out of order, so convert ALL m slots;
        // unwritten slots are 0 -> extra[i]=0, edges[i]=0, safe!)
        let _ = written_up_to;
        for i in 0..m {
            let e = rep.edges[i];
            rep.extra[i] = e >> bits;
            rep.edges[i] = e & mask;
        }
    }
    if !*wide {
        rep.edges[ai] = (code << bits) | dst_ai;
    } else {
        rep.edges[ai] = dst_ai;
        rep.extra[ai] = code;
    }
}

/// 4-lane software-pipelined MLP chase over `core.edges[0..m1]` from all `m` anchors `A`.
#[allow(clippy::too_many_arguments)]
fn chase_4lane<const OPEN_WIDE: bool>(
    open_edges: &[u32],
    open_extra: &[u32],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    open_spelling: &[u8],
    open_bits: u32,
    geom: AnchorGeom,
    a_lo: u32,
    a_orig_rank: u32,
    lane_bufs: &mut [Vec<u8>; 4],
    contents: &mut [u32],
    rep: &mut FlatSpanMap,
) -> u64 {
    let open_mask = (1u32 << open_bits) - 1;
    let a_len = geom.r3 - geom.l3;
    let orig_outside = geom.orig_outside;
    let orig_before = orig_outside && geom.orig_ptr < geom.l3;
    let a_orig_check = if orig_outside { a_orig_rank } else { u32::MAX };

    #[inline(always)]
    fn anchor_to_rank(
        ai: u32,
        a_lo: u32,
        a_len: u32,
        a_orig_rank: u32,
        orig_outside: bool,
        orig_before: bool,
    ) -> u32 {
        if !orig_outside {
            a_lo + ai
        } else if orig_before {
            if ai == 0 {
                a_orig_rank
            } else {
                a_lo + (ai - 1)
            }
        } else if ai == a_len {
            a_orig_rank
        } else {
            a_lo + ai
        }
    }

    #[inline(always)]
    fn rank_to_anchor(v: u32, a_lo: u32, a_len: u32, orig_outside: bool, orig_before: bool) -> u32 {
        let off = v.wrapping_sub(a_lo);
        if off < a_len {
            if orig_before {
                off + 1
            } else {
                off
            }
        } else {
            debug_assert!(orig_outside);
            if orig_before {
                0
            } else {
                a_len
            }
        }
    }

    #[inline(always)]
    fn is_anc(v: u32, a_lo: u32, a_len: u32, a_orig_check: u32) -> bool {
        v.wrapping_sub(a_lo) < a_len || v == a_orig_check
    }

    #[inline(always)]
    fn open_code<const WIDE: bool>(
        e: u32,
        v_from: u32,
        open_bits: u32,
        open_extra: &[u32],
    ) -> usize {
        if WIDE {
            open_extra[v_from as usize] as usize
        } else {
            (e >> open_bits) as usize
        }
    }

    let m = geom.m;
    let rep_bits = geom.bits;
    let rep_code_cap = geom.code_cap as u32;
    let mut rep_wide = false;
    let mut steps = 0u64;

    for b in lane_bufs.iter_mut() {
        if b.len() < 4096 {
            b.resize(4096, 0);
        }
    }

    let mut next_ai: u32 = 0;
    let mut lane_active = [false; 4];
    let mut lane_ai = [0u32; 4];
    let mut lane_cur = [0u32; 4]; // current rank whose outgoing edge is lane_e
    let mut lane_e = [0u32; 4];
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;

    for l in 0..4 {
        if (next_ai as usize) < m {
            let r0 = anchor_to_rank(next_ai, a_lo, a_len, a_orig_rank, orig_outside, orig_before);
            lane_active[l] = true;
            lane_ai[l] = next_ai;
            lane_cur[l] = r0;
            lane_e[l] = open_edges[r0 as usize];
            lane_at[l] = 0;
            next_ai += 1;
            active_cnt += 1;
        }
    }

    while active_cnt > 0 {
        if active_cnt == 4 {
            let (mut e0, mut e1, mut e2, mut e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
            let (mut cur0, mut cur1, mut cur2, mut cur3) =
                (lane_cur[0], lane_cur[1], lane_cur[2], lane_cur[3]);
            let (mut a0, mut a1, mut a2, mut a3) = (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
            let (b0, rest) = lane_bufs.split_at_mut(1);
            let (b1, rest) = rest.split_at_mut(1);
            let (b2, b3) = rest.split_at_mut(1);
            let (buf0, buf1, buf2, buf3) = (&mut b0[0], &mut b1[0], &mut b2[0], &mut b3[0]);

            loop {
                let c0 = open_code::<OPEN_WIDE>(e0, cur0, open_bits, open_extra);
                let c1 = open_code::<OPEN_WIDE>(e1, cur1, open_bits, open_extra);
                let c2 = open_code::<OPEN_WIDE>(e2, cur2, open_bits, open_extra);
                let c3 = open_code::<OPEN_WIDE>(e3, cur3, open_bits, open_extra);

                let v0 = e0 & open_mask;
                let v1 = e1 & open_mask;
                let v2 = e2 & open_mask;
                let v3 = e3 & open_mask;

                // Issue all 4 dependent loads before copying words (4-way MLP!)
                let ne0 = open_edges[v0 as usize];
                let ne1 = open_edges[v1 as usize];
                let ne2 = open_edges[v2 as usize];
                let ne3 = open_edges[v3 as usize];

                append_open_word(c0, buf0, &mut a0, inline16, lens, open_spelling);
                append_open_word(c1, buf1, &mut a1, inline16, lens, open_spelling);
                append_open_word(c2, buf2, &mut a2, inline16, lens, open_spelling);
                append_open_word(c3, buf3, &mut a3, inline16, lens, open_spelling);

                steps += 4;

                let h0 = is_anc(v0, a_lo, a_len, a_orig_check);
                let h1 = is_anc(v1, a_lo, a_len, a_orig_check);
                let h2 = is_anc(v2, a_lo, a_len, a_orig_check);
                let h3 = is_anc(v3, a_lo, a_len, a_orig_check);

                if h0 | h1 | h2 | h3 {
                    let hits = [h0, h1, h2, h3];
                    let vs = [v0, v1, v2, v3];
                    let nes = [ne0, ne1, ne2, ne3];
                    let ats = [a0, a1, a2, a3];
                    for l in 0..4 {
                        if hits[l] {
                            let dst_ai =
                                rank_to_anchor(vs[l], a_lo, a_len, orig_outside, orig_before);
                            let slice = match l {
                                0 => &buf0[..ats[0]],
                                1 => &buf1[..ats[1]],
                                2 => &buf2[..ats[2]],
                                _ => &buf3[..ats[3]],
                            };
                            let code = intern_word(slice, contents, rep);
                            write_rep_edge(
                                lane_ai[l] as usize,
                                dst_ai,
                                code,
                                rep_bits,
                                rep_code_cap,
                                &mut rep_wide,
                                rep,
                                next_ai as usize,
                            );
                            if (next_ai as usize) < m {
                                let r0 = anchor_to_rank(
                                    next_ai,
                                    a_lo,
                                    a_len,
                                    a_orig_rank,
                                    orig_outside,
                                    orig_before,
                                );
                                lane_ai[l] = next_ai;
                                lane_cur[l] = r0;
                                lane_e[l] = open_edges[r0 as usize];
                                lane_at[l] = 0;
                                next_ai += 1;
                            } else {
                                lane_active[l] = false;
                                lane_at[l] = 0;
                                active_cnt -= 1;
                            }
                        } else {
                            lane_cur[l] = vs[l];
                            lane_e[l] = nes[l];
                            lane_at[l] = ats[l];
                        }
                    }
                    if active_cnt == 4 {
                        (e0, e1, e2, e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
                        (cur0, cur1, cur2, cur3) =
                            (lane_cur[0], lane_cur[1], lane_cur[2], lane_cur[3]);
                        (a0, a1, a2, a3) = (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
                        continue;
                    }
                    break;
                } else {
                    e0 = ne0;
                    e1 = ne1;
                    e2 = ne2;
                    e3 = ne3;
                    cur0 = v0;
                    cur1 = v1;
                    cur2 = v2;
                    cur3 = v3;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] {
                    continue;
                }
                let mut e = lane_e[l];
                let mut cur = lane_cur[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = open_code::<OPEN_WIDE>(e, cur, open_bits, open_extra);
                    let v = e & open_mask;
                    let ne = open_edges[v as usize];
                    append_open_word(c, buf, &mut a, inline16, lens, open_spelling);
                    steps += 1;
                    if is_anc(v, a_lo, a_len, a_orig_check) {
                        let dst_ai = rank_to_anchor(v, a_lo, a_len, orig_outside, orig_before);
                        let code = intern_word(&buf[..a], contents, rep);
                        write_rep_edge(
                            lane_ai[l] as usize,
                            dst_ai,
                            code,
                            rep_bits,
                            rep_code_cap,
                            &mut rep_wide,
                            rep,
                            next_ai as usize,
                        );
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                    cur = v;
                    e = ne;
                }
            }
        }
    }

    steps
}

/// `v5c_open_precontract_4lane<LIMIT>`:
/// Fused `discover_top_3gram_bnb` -> Stage A (`OpenCore` thick-strip contraction on `B`
/// keeping `A` retained) -> Stage B (4-lane MLP chase from all `m` anchors on `core.edges`).
pub fn construct_v5_open_precontract<const LIMIT: u32>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    v5o: &mut V5OpenScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    // Stage A: OpenCore thick-strip elimination on B = [0, n) \ A (reading run_pos/run_byte directly!)
    let t_a0 = Instant::now();
    let n32 = n as u32;
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n32 && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(geom.l3);
    push_cut(geom.r3);
    if geom.orig_outside {
        push_cut(geom.orig_ptr);
        push_cut(geom.orig_ptr + 1);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let need_q = n + INLINE;
    if v5o.q_buf.len() < need_q {
        v5o.q_buf.resize(need_q, 0);
    }

    let mut a_lo = u32::MAX;
    let (f, heads, ns) = {
        let mut pass = Pass {
            queues: Queues::new(&mut v5o.q_buf[..need_q], &mut v5o.core.spill, u32::MAX),
            edges: &mut v5o.core.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };

        let mut cut_idx = 0usize;
        let mut next_u_cut = cuts[0];

        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];

            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }

            if u_end <= next_u_cut {
                let in_a = geom.is_anchor(u);
                if u == geom.l3 {
                    a_lo = pass.f.m;
                }
                let keep = in_a || w <= LIMIT;
                pass.piece::<true>(c, u, w, keep, orig_ptr);
            } else {
                // Split run at any cut inside (u, u_end)
                let mut cur = u;
                for &cut in &cuts[..ncuts] {
                    if cut <= cur {
                        continue;
                    }
                    if cut >= u_end {
                        break;
                    }
                    let sw = cut - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                    cur = cut;
                }
                if cur < u_end {
                    let sw = u_end - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                }
            }
        }
        let ns = pass.ns;
        let f = pass.f;
        let heads = pass.queues.heads();
        (f, heads, ns)
    };
    debug_assert_ne!(a_lo, u32::MAX);
    let a_orig_rank = f.mark;

    let cursors = v5o.core.finish_a6b(ns, n32, &f);
    let (open_bits, open_wide) =
        v5o.core
            .wire_forward_outq(f.m as usize, &heads, &cursors, &v5o.q_buf[..need_q]);
    let t_a1 = Instant::now();
    timings.table_ns = t_a1.duration_since(t_a0).as_nanos() as u64;

    // Stage B: 4-lane MLP forward chase from every anchor in A on core.edges[0..f.m]
    let t_b0 = Instant::now();
    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.edges.fill(0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    if v5o.contents.len() < CONTENT_SLOTS {
        v5o.contents.resize(CONTENT_SLOTS, 0);
    } else {
        v5o.contents[..CONTENT_SLOTS].fill(0);
    }

    let steps = if open_wide {
        chase_4lane::<true>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            rep,
        )
    } else {
        chase_4lane::<false>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            rep,
        )
    };
    let t_b1 = Instant::now();
    timings.prop_ns = t_b1.duration_since(t_b0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    v5o.last_stage_a_ns = timings.table_ns;
    v5o.last_stage_b_ns = timings.prop_ns;
    v5o.last_m1 = u64::from(f.m);
    v5o.last_ns = ns as u64;
    v5o.last_steps = steps;

    let tg_bytes: usize = scratch
        .v4b
        .two_grams_packed
        .iter()
        .map(|v| v.len() * 4)
        .sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let open_bytes = f.m as usize * 4
        + v5o.core.extra.len() * 4
        + v5o.core.bands.len() * 8
        + v5o.core.inline16.len() * (INLINE + 1)
        + v5o.core.spelling.len()
        + CONTENT_SLOTS * 4
        + v5o.lane_bufs.iter().map(|b| b.len()).sum::<usize>();
    // Note: q_buf (n bytes) overlaps Stage A (same role as OpenCore's `out` buffer);
    // charge it honestly in peak_scratch_cap_bytes and report both open_bytes and full q_buf.
    let peak_scratch_bytes = p1_bytes.max(open_bytes);
    v5o.last_peak_cap_bytes = v5o.core.edges.capacity() * 4
        + v5o.core.extra.capacity() * 4
        + v5o.core.bands.capacity() * 8
        + v5o.core.inline16.capacity() * INLINE
        + v5o.core.lens.capacity()
        + v5o.core.spelling.capacity()
        + v5o.q_buf.capacity()
        + v5o.contents.capacity() * 4
        + v5o.lane_bufs.iter().map(|b| b.capacity()).sum::<usize>();

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: u64::from(f.m),
        pieces: ns as u64,
        levels: 0,
    })
}

// ---------------------------------------------------------------------------
// v5d: Band-Coherent 4-Lane MLP First-Return on OpenCore `edges`
// ---------------------------------------------------------------------------

const BAND_CHUNK: u32 = 64;

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn write_rep_band(
    ai: usize,
    dst_ai: u32,
    w: usize,
    code: u32,
    bits: u32,
    code_cap: u32,
    wide: &mut bool,
    rep: &mut FlatSpanMap,
) {
    if !*wide && code >= code_cap {
        *wide = true;
        let m = rep.edges.len();
        rep.extra.resize(m, 0);
        let mask = (1u32 << bits) - 1;
        for i in 0..m {
            let e = rep.edges[i];
            rep.extra[i] = e >> bits;
            rep.edges[i] = e & mask;
        }
    }
    if !*wide {
        let shifted = code << bits;
        let slice = &mut rep.edges[ai..ai + w];
        for (j, slot) in slice.iter_mut().enumerate() {
            *slot = shifted | (dst_ai + j as u32);
        }
    } else {
        let es = &mut rep.edges[ai..ai + w];
        let xs = &mut rep.extra[ai..ai + w];
        for j in 0..w {
            es[j] = dst_ai + j as u32;
            xs[j] = code;
        }
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn clamp_coherence<const OPEN_WIDE: bool>(
    open_edges: &[u32],
    open_extra: &[u32],
    cur: u32,
    e: u32,
    v: u32,
    c: usize,
    w: usize,
    open_mask: u32,
    m1: u32,
) -> usize {
    if w <= 1 {
        return 1;
    }
    let max_k = w
        .min((open_mask - v + 1) as usize)
        .min((m1 - v) as usize)
        .min((m1 - cur) as usize);
    let mut k = 1usize;
    let base = cur as usize;
    if !OPEN_WIDE {
        while k < max_k && open_edges[base + k] == e + k as u32 {
            k += 1;
        }
    } else {
        let c32 = c as u32;
        while k < max_k && open_edges[base + k] == v + k as u32 && open_extra[base + k] == c32 {
            k += 1;
        }
    }
    k
}

/// Exact band-coherent 4-lane MLP chase over `core.edges[0..m1]`.
/// Walks maximal contiguous anchor intervals `[r, r+w) ⊆ [a_lo, a_hi)` whose trajectories
/// share identical `OpenCore` words and adjacent targets (`edges[cur+k] == e+k`), clamping
/// at anchor-set boundaries so every emitted band `(ai..ai+w -> dst_ai..dst_ai+w, word)` is
/// 100% exact and interned only once per band.
#[allow(clippy::too_many_arguments)]
fn chase_band_4lane<const OPEN_WIDE: bool>(
    open_edges: &[u32],
    open_extra: &[u32],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    open_spelling: &[u8],
    open_bits: u32,
    m1: u32,
    geom: AnchorGeom,
    a_lo: u32,
    a_orig_rank: u32,
    lane_bufs: &mut [Vec<u8>; 4],
    contents: &mut [u32],
    rep: &mut FlatSpanMap,
) -> (u64, u64) {
    let open_mask = (1u32 << open_bits) - 1;
    let a_len = geom.r3 - geom.l3;
    let a_hi = a_lo + a_len;
    let orig_outside = geom.orig_outside;
    let orig_before = orig_outside && geom.orig_ptr < geom.l3;
    let a_orig_check = if orig_outside { a_orig_rank } else { u32::MAX };

    #[inline(always)]
    fn rank_to_anchor(v: u32, a_lo: u32, a_len: u32, orig_outside: bool, orig_before: bool) -> u32 {
        let off = v.wrapping_sub(a_lo);
        if off < a_len {
            if orig_before {
                off + 1
            } else {
                off
            }
        } else {
            debug_assert!(orig_outside);
            if orig_before {
                0
            } else {
                a_len
            }
        }
    }

    #[inline(always)]
    fn is_anc(v: u32, a_lo: u32, a_len: u32, a_orig_check: u32) -> bool {
        v.wrapping_sub(a_lo) < a_len || v == a_orig_check
    }

    #[inline(always)]
    fn open_code<const WIDE: bool>(e: u32, cur: u32, open_bits: u32, open_extra: &[u32]) -> usize {
        if WIDE {
            open_extra[cur as usize] as usize
        } else {
            (e >> open_bits) as usize
        }
    }

    let rep_bits = geom.bits;
    let rep_code_cap = geom.code_cap as u32;
    let mut rep_wide = false;
    let mut steps = 0u64;
    let mut bands_emitted = 0u64;

    for b in lane_bufs.iter_mut() {
        if b.len() < 4096 {
            b.resize(4096, 0);
        }
    }

    // Handle `orig_outside` singleton anchor first (at most 1 anchor per block!)
    if orig_outside {
        let buf = &mut lane_bufs[0];
        let mut a = 0usize;
        let mut cur = a_orig_rank;
        loop {
            let e = open_edges[cur as usize];
            let c = open_code::<OPEN_WIDE>(e, cur, open_bits, open_extra);
            let v = e & open_mask;
            append_open_word(c, buf, &mut a, inline16, lens, open_spelling);
            steps += 1;
            if is_anc(v, a_lo, a_len, a_orig_check) {
                let dst_ai = rank_to_anchor(v, a_lo, a_len, orig_outside, orig_before);
                let code = intern_word(&buf[..a], contents, rep);
                let ai = if orig_before { 0 } else { a_len as usize };
                write_rep_band(
                    ai,
                    dst_ai,
                    1,
                    code,
                    rep_bits,
                    rep_code_cap,
                    &mut rep_wide,
                    rep,
                );
                bands_emitted += 1;
                break;
            }
            cur = v;
        }
    }

    // Work queue of chunks over `[a_lo, a_hi)`
    let mut next_chunk_r = a_lo;
    let mut lane_active = [false; 4];
    let mut lane_start_r = [0u32; 4]; // start anchor rank of current band
    let mut lane_end_r = [0u32; 4]; // end of lane's current chunk
    let mut lane_cur = [0u32; 4]; // current trajectory rank
    let mut lane_e = [0u32; 4];
    let mut lane_w = [0usize; 4]; // current coherent band width
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;

    let refill_lane = |l: usize,
                       next_chunk_r: &mut u32,
                       lane_active: &mut [bool; 4],
                       lane_start_r: &mut [u32; 4],
                       lane_end_r: &mut [u32; 4],
                       lane_cur: &mut [u32; 4],
                       lane_e: &mut [u32; 4],
                       lane_w: &mut [usize; 4],
                       lane_at: &mut [usize; 4],
                       active_cnt: &mut usize| {
        if lane_start_r[l] < lane_end_r[l] {
            let r0 = lane_start_r[l];
            lane_cur[l] = r0;
            lane_e[l] = open_edges[r0 as usize];
            lane_w[l] = (lane_end_r[l] - r0) as usize;
            lane_at[l] = 0;
        } else if *next_chunk_r < a_hi {
            let r0 = *next_chunk_r;
            let r1 = (r0 + BAND_CHUNK).min(a_hi);
            *next_chunk_r = r1;
            lane_start_r[l] = r0;
            lane_end_r[l] = r1;
            lane_cur[l] = r0;
            lane_e[l] = open_edges[r0 as usize];
            lane_w[l] = (r1 - r0) as usize;
            lane_at[l] = 0;
            if !lane_active[l] {
                lane_active[l] = true;
                *active_cnt += 1;
            }
        } else if lane_active[l] {
            lane_active[l] = false;
            lane_at[l] = 0;
            *active_cnt -= 1;
        }
    };

    for l in 0..4 {
        refill_lane(
            l,
            &mut next_chunk_r,
            &mut lane_active,
            &mut lane_start_r,
            &mut lane_end_r,
            &mut lane_cur,
            &mut lane_e,
            &mut lane_w,
            &mut lane_at,
            &mut active_cnt,
        );
    }

    while active_cnt > 0 {
        if active_cnt == 4 {
            let (mut e0, mut e1, mut e2, mut e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
            let (mut cur0, mut cur1, mut cur2, mut cur3) =
                (lane_cur[0], lane_cur[1], lane_cur[2], lane_cur[3]);
            let (mut w0, mut w1, mut w2, mut w3) = (lane_w[0], lane_w[1], lane_w[2], lane_w[3]);
            let (mut a0, mut a1, mut a2, mut a3) = (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
            let (b0, rest) = lane_bufs.split_at_mut(1);
            let (b1, rest) = rest.split_at_mut(1);
            let (b2, b3) = rest.split_at_mut(1);
            let (buf0, buf1, buf2, buf3) = (&mut b0[0], &mut b1[0], &mut b2[0], &mut b3[0]);

            loop {
                let c0 = open_code::<OPEN_WIDE>(e0, cur0, open_bits, open_extra);
                let c1 = open_code::<OPEN_WIDE>(e1, cur1, open_bits, open_extra);
                let c2 = open_code::<OPEN_WIDE>(e2, cur2, open_bits, open_extra);
                let c3 = open_code::<OPEN_WIDE>(e3, cur3, open_bits, open_extra);

                let v0 = e0 & open_mask;
                let v1 = e1 & open_mask;
                let v2 = e2 & open_mask;
                let v3 = e3 & open_mask;

                // Issue all 4 dependent next-step loads in parallel (4-way MLP!)
                let ne0 = open_edges[v0 as usize];
                let ne1 = open_edges[v1 as usize];
                let ne2 = open_edges[v2 as usize];
                let ne3 = open_edges[v3 as usize];

                // Clamp band coherence using L1-hot neighbors of cur0..cur3
                w0 = clamp_coherence::<OPEN_WIDE>(
                    open_edges, open_extra, cur0, e0, v0, c0, w0, open_mask, m1,
                );
                w1 = clamp_coherence::<OPEN_WIDE>(
                    open_edges, open_extra, cur1, e1, v1, c1, w1, open_mask, m1,
                );
                w2 = clamp_coherence::<OPEN_WIDE>(
                    open_edges, open_extra, cur2, e2, v2, c2, w2, open_mask, m1,
                );
                w3 = clamp_coherence::<OPEN_WIDE>(
                    open_edges, open_extra, cur3, e3, v3, c3, w3, open_mask, m1,
                );

                append_open_word(c0, buf0, &mut a0, inline16, lens, open_spelling);
                append_open_word(c1, buf1, &mut a1, inline16, lens, open_spelling);
                append_open_word(c2, buf2, &mut a2, inline16, lens, open_spelling);
                append_open_word(c3, buf3, &mut a3, inline16, lens, open_spelling);

                steps += 4;

                let h0 = is_anc(v0, a_lo, a_len, a_orig_check);
                let h1 = is_anc(v1, a_lo, a_len, a_orig_check);
                let h2 = is_anc(v2, a_lo, a_len, a_orig_check);
                let h3 = is_anc(v3, a_lo, a_len, a_orig_check);

                if h0 | h1 | h2 | h3 {
                    let hits = [h0, h1, h2, h3];
                    let vs = [v0, v1, v2, v3];
                    let nes = [ne0, ne1, ne2, ne3];
                    let ws = [w0, w1, w2, w3];
                    let ats = [a0, a1, a2, a3];
                    for l in 0..4 {
                        let v = vs[l];
                        let mut wl = ws[l];
                        if hits[l] {
                            let dst_ai = rank_to_anchor(v, a_lo, a_len, orig_outside, orig_before);
                            let w_hit = if v.wrapping_sub(a_lo) < a_len {
                                wl.min((a_hi - v) as usize)
                            } else {
                                1
                            };
                            let slice = match l {
                                0 => &buf0[..ats[0]],
                                1 => &buf1[..ats[1]],
                                2 => &buf2[..ats[2]],
                                _ => &buf3[..ats[3]],
                            };
                            let code = intern_word(slice, contents, rep);
                            let start_ai = rank_to_anchor(
                                lane_start_r[l],
                                a_lo,
                                a_len,
                                orig_outside,
                                orig_before,
                            ) as usize;
                            write_rep_band(
                                start_ai,
                                dst_ai,
                                w_hit,
                                code,
                                rep_bits,
                                rep_code_cap,
                                &mut rep_wide,
                                rep,
                            );
                            bands_emitted += 1;
                            lane_start_r[l] += w_hit as u32;
                            refill_lane(
                                l,
                                &mut next_chunk_r,
                                &mut lane_active,
                                &mut lane_start_r,
                                &mut lane_end_r,
                                &mut lane_cur,
                                &mut lane_e,
                                &mut lane_w,
                                &mut lane_at,
                                &mut active_cnt,
                            );
                        } else {
                            if v < a_lo && v + (wl as u32) > a_lo {
                                wl = (a_lo - v) as usize;
                            }
                            if a_orig_check != u32::MAX
                                && v < a_orig_check
                                && v + (wl as u32) > a_orig_check
                            {
                                wl = (a_orig_check - v) as usize;
                            }
                            lane_cur[l] = v;
                            lane_e[l] = nes[l];
                            lane_w[l] = wl;
                            lane_at[l] = ats[l];
                        }
                    }
                    if active_cnt == 4 {
                        (e0, e1, e2, e3) = (lane_e[0], lane_e[1], lane_e[2], lane_e[3]);
                        (cur0, cur1, cur2, cur3) =
                            (lane_cur[0], lane_cur[1], lane_cur[2], lane_cur[3]);
                        (w0, w1, w2, w3) = (lane_w[0], lane_w[1], lane_w[2], lane_w[3]);
                        (a0, a1, a2, a3) = (lane_at[0], lane_at[1], lane_at[2], lane_at[3]);
                        continue;
                    }
                    break;
                } else {
                    if v0 < a_lo && v0 + (w0 as u32) > a_lo {
                        w0 = (a_lo - v0) as usize;
                    }
                    if v1 < a_lo && v1 + (w1 as u32) > a_lo {
                        w1 = (a_lo - v1) as usize;
                    }
                    if v2 < a_lo && v2 + (w2 as u32) > a_lo {
                        w2 = (a_lo - v2) as usize;
                    }
                    if v3 < a_lo && v3 + (w3 as u32) > a_lo {
                        w3 = (a_lo - v3) as usize;
                    }
                    if a_orig_check != u32::MAX {
                        if v0 < a_orig_check && v0 + (w0 as u32) > a_orig_check {
                            w0 = (a_orig_check - v0) as usize;
                        }
                        if v1 < a_orig_check && v1 + (w1 as u32) > a_orig_check {
                            w1 = (a_orig_check - v1) as usize;
                        }
                        if v2 < a_orig_check && v2 + (w2 as u32) > a_orig_check {
                            w2 = (a_orig_check - v2) as usize;
                        }
                        if v3 < a_orig_check && v3 + (w3 as u32) > a_orig_check {
                            w3 = (a_orig_check - v3) as usize;
                        }
                    }
                    e0 = ne0;
                    e1 = ne1;
                    e2 = ne2;
                    e3 = ne3;
                    cur0 = v0;
                    cur1 = v1;
                    cur2 = v2;
                    cur3 = v3;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] {
                    continue;
                }
                let mut e = lane_e[l];
                let mut cur = lane_cur[l];
                let mut w = lane_w[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = open_code::<OPEN_WIDE>(e, cur, open_bits, open_extra);
                    let v = e & open_mask;
                    let ne = open_edges[v as usize];
                    w = clamp_coherence::<OPEN_WIDE>(
                        open_edges, open_extra, cur, e, v, c, w, open_mask, m1,
                    );
                    append_open_word(c, buf, &mut a, inline16, lens, open_spelling);
                    steps += 1;
                    if is_anc(v, a_lo, a_len, a_orig_check) {
                        let dst_ai = rank_to_anchor(v, a_lo, a_len, orig_outside, orig_before);
                        let w_hit = if v.wrapping_sub(a_lo) < a_len {
                            w.min((a_hi - v) as usize)
                        } else {
                            1
                        };
                        let code = intern_word(&buf[..a], contents, rep);
                        let start_ai =
                            rank_to_anchor(lane_start_r[l], a_lo, a_len, orig_outside, orig_before)
                                as usize;
                        write_rep_band(
                            start_ai,
                            dst_ai,
                            w_hit,
                            code,
                            rep_bits,
                            rep_code_cap,
                            &mut rep_wide,
                            rep,
                        );
                        bands_emitted += 1;
                        lane_start_r[l] += w_hit as u32;
                        refill_lane(
                            l,
                            &mut next_chunk_r,
                            &mut lane_active,
                            &mut lane_start_r,
                            &mut lane_end_r,
                            &mut lane_cur,
                            &mut lane_e,
                            &mut lane_w,
                            &mut lane_at,
                            &mut active_cnt,
                        );
                        break;
                    }
                    if v < a_lo && v + (w as u32) > a_lo {
                        w = (a_lo - v) as usize;
                    }
                    if a_orig_check != u32::MAX && v < a_orig_check && v + (w as u32) > a_orig_check
                    {
                        w = (a_orig_check - v) as usize;
                    }
                    cur = v;
                    e = ne;
                }
            }
        }
    }

    (steps, bands_emitted)
}

/// `v5d_open_band_4lane<LIMIT>`:
/// Stage A (`OpenCore` thick-strip contraction on `B` with threshold `LIMIT`) +
/// Stage B (exact band-coherent 4-lane MLP first-return chase over `core.edges`).
pub fn construct_v5_open_band<const LIMIT: u32>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    v5o: &mut V5OpenScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let t_a0 = Instant::now();
    let n32 = n as u32;
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n32 && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(geom.l3);
    push_cut(geom.r3);
    if geom.orig_outside {
        push_cut(geom.orig_ptr);
        push_cut(geom.orig_ptr + 1);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let need_q = n + INLINE;
    if v5o.q_buf.len() < need_q {
        v5o.q_buf.resize(need_q, 0);
    }

    let mut a_lo = u32::MAX;
    let (f, heads, ns) = {
        let mut pass = Pass {
            queues: Queues::new(&mut v5o.q_buf[..need_q], &mut v5o.core.spill, u32::MAX),
            edges: &mut v5o.core.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };

        let mut cut_idx = 0usize;
        let mut next_u_cut = cuts[0];

        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];

            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }

            if u_end <= next_u_cut {
                let in_a = geom.is_anchor(u);
                if u == geom.l3 {
                    a_lo = pass.f.m;
                }
                let keep = in_a || w <= LIMIT;
                pass.piece::<true>(c, u, w, keep, orig_ptr);
            } else {
                let mut cur = u;
                for &cut in &cuts[..ncuts] {
                    if cut <= cur {
                        continue;
                    }
                    if cut >= u_end {
                        break;
                    }
                    let sw = cut - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                    cur = cut;
                }
                if cur < u_end {
                    let sw = u_end - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                }
            }
        }
        let ns = pass.ns;
        let f = pass.f;
        let heads = pass.queues.heads();
        (f, heads, ns)
    };
    debug_assert_ne!(a_lo, u32::MAX);
    let a_orig_rank = f.mark;

    let cursors = v5o.core.finish_a6b(ns, n32, &f);
    let (open_bits, open_wide) =
        v5o.core
            .wire_forward_outq(f.m as usize, &heads, &cursors, &v5o.q_buf[..need_q]);
    let t_a1 = Instant::now();
    timings.table_ns = t_a1.duration_since(t_a0).as_nanos() as u64;

    let t_b0 = Instant::now();
    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.edges.fill(0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    if v5o.contents.len() < CONTENT_SLOTS {
        v5o.contents.resize(CONTENT_SLOTS, 0);
    } else {
        v5o.contents[..CONTENT_SLOTS].fill(0);
    }

    let (steps, bands_emitted) = if open_wide {
        chase_band_4lane::<true>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            f.m,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            rep,
        )
    } else {
        chase_band_4lane::<false>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            f.m,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            rep,
        )
    };
    let t_b1 = Instant::now();
    timings.prop_ns = t_b1.duration_since(t_b0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    v5o.last_stage_a_ns = timings.table_ns;
    v5o.last_stage_b_ns = timings.prop_ns;
    v5o.last_m1 = u64::from(f.m);
    v5o.last_ns = ns as u64;
    v5o.last_steps = steps;

    let tg_bytes: usize = scratch
        .v4b
        .two_grams_packed
        .iter()
        .map(|v| v.len() * 4)
        .sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let open_bytes = f.m as usize * 4
        + v5o.core.extra.len() * 4
        + v5o.core.bands.len() * 8
        + v5o.core.inline16.len() * (INLINE + 1)
        + v5o.core.spelling.len()
        + CONTENT_SLOTS * 4
        + v5o.lane_bufs.iter().map(|b| b.len()).sum::<usize>();
    let peak_scratch_bytes = p1_bytes.max(open_bytes);
    v5o.last_peak_cap_bytes = v5o.core.edges.capacity() * 4
        + v5o.core.extra.capacity() * 4
        + v5o.core.bands.capacity() * 8
        + v5o.core.inline16.capacity() * INLINE
        + v5o.core.lens.capacity()
        + v5o.core.spelling.capacity()
        + v5o.q_buf.capacity()
        + v5o.contents.capacity() * 4
        + v5o.lane_bufs.iter().map(|b| b.capacity()).sum::<usize>();

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: u64::from(f.m),
        pieces: bands_emitted,
        levels: ns as u64,
    })
}

// ---------------------------------------------------------------------------
// v5e: 8-Lane MLP First-Return Chase + inline_cache on OpenCore `edges`
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn chase_8lane<const OPEN_WIDE: bool>(
    open_edges: &[u32],
    open_extra: &[u32],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    open_spelling: &[u8],
    open_bits: u32,
    geom: AnchorGeom,
    a_lo: u32,
    a_orig_rank: u32,
    lane_bufs: &mut [Vec<u8>; 8],
    contents: &mut [u32],
    inline_cache_k: &mut [u64],
    inline_cache_v: &mut [u32],
    rep: &mut FlatSpanMap,
) -> u64 {
    let open_mask = (1u32 << open_bits) - 1;
    let a_len = geom.r3 - geom.l3;
    let orig_outside = geom.orig_outside;
    let orig_before = orig_outside && geom.orig_ptr < geom.l3;
    let a_orig_check = if orig_outside { a_orig_rank } else { u32::MAX };

    #[inline(always)]
    fn anchor_to_rank(
        ai: u32,
        a_lo: u32,
        a_len: u32,
        a_orig_rank: u32,
        orig_outside: bool,
        orig_before: bool,
    ) -> u32 {
        if !orig_outside {
            a_lo + ai
        } else if orig_before {
            if ai == 0 {
                a_orig_rank
            } else {
                a_lo + (ai - 1)
            }
        } else if ai == a_len {
            a_orig_rank
        } else {
            a_lo + ai
        }
    }

    #[inline(always)]
    fn rank_to_anchor(v: u32, a_lo: u32, a_len: u32, orig_outside: bool, orig_before: bool) -> u32 {
        let off = v.wrapping_sub(a_lo);
        if off < a_len {
            if orig_before {
                off + 1
            } else {
                off
            }
        } else {
            debug_assert!(orig_outside);
            if orig_before {
                0
            } else {
                a_len
            }
        }
    }

    #[inline(always)]
    fn is_anc(v: u32, a_lo: u32, a_len: u32, a_orig_check: u32) -> bool {
        v.wrapping_sub(a_lo) < a_len || v == a_orig_check
    }

    #[inline(always)]
    fn open_code<const WIDE: bool>(e: u32, cur: u32, open_bits: u32, open_extra: &[u32]) -> usize {
        if WIDE {
            open_extra[cur as usize] as usize
        } else {
            (e >> open_bits) as usize
        }
    }

    let m = geom.m;
    let rep_bits = geom.bits;
    let rep_code_cap = geom.code_cap as u32;
    let mut rep_wide = false;
    let mut steps = 0u64;

    for b in lane_bufs.iter_mut() {
        if b.len() < 4096 {
            b.resize(4096, 0);
        }
    }

    let mut next_ai: u32 = 0;
    let mut lane_active = [false; 8];
    let mut lane_ai = [0u32; 8];
    let mut lane_cur = [0u32; 8];
    let mut lane_e = [0u32; 8];
    let mut lane_at = [0usize; 8];
    let mut active_cnt = 0usize;

    for l in 0..8 {
        if (next_ai as usize) < m {
            let r0 = anchor_to_rank(next_ai, a_lo, a_len, a_orig_rank, orig_outside, orig_before);
            lane_active[l] = true;
            lane_ai[l] = next_ai;
            lane_cur[l] = r0;
            lane_e[l] = open_edges[r0 as usize];
            lane_at[l] = 0;
            next_ai += 1;
            active_cnt += 1;
        }
    }

    while active_cnt > 0 {
        if active_cnt == 8 {
            let mut e = lane_e;
            let mut cur = lane_cur;
            let mut at = lane_at;
            loop {
                let mut c = [0usize; 8];
                let mut v = [0u32; 8];
                let mut ne = [0u32; 8];
                for l in 0..8 {
                    c[l] = open_code::<OPEN_WIDE>(e[l], cur[l], open_bits, open_extra);
                    v[l] = e[l] & open_mask;
                }
                // Issue all 8 dependent random loads in parallel (8-way MLP!)
                for l in 0..8 {
                    ne[l] = open_edges[v[l] as usize];
                }
                for l in 0..8 {
                    append_open_word(
                        c[l],
                        &mut lane_bufs[l],
                        &mut at[l],
                        inline16,
                        lens,
                        open_spelling,
                    );
                }
                steps += 8;

                let mut any_hit = false;
                let mut hits = [false; 8];
                for l in 0..8 {
                    let h = is_anc(v[l], a_lo, a_len, a_orig_check);
                    hits[l] = h;
                    any_hit |= h;
                }

                if any_hit {
                    for l in 0..8 {
                        if hits[l] {
                            let dst_ai =
                                rank_to_anchor(v[l], a_lo, a_len, orig_outside, orig_before);
                            let code = intern_word_fast(
                                &lane_bufs[l][..at[l]],
                                contents,
                                inline_cache_k,
                                inline_cache_v,
                                rep,
                            );
                            write_rep_edge(
                                lane_ai[l] as usize,
                                dst_ai,
                                code,
                                rep_bits,
                                rep_code_cap,
                                &mut rep_wide,
                                rep,
                                next_ai as usize,
                            );
                            if (next_ai as usize) < m {
                                let r0 = anchor_to_rank(
                                    next_ai,
                                    a_lo,
                                    a_len,
                                    a_orig_rank,
                                    orig_outside,
                                    orig_before,
                                );
                                lane_ai[l] = next_ai;
                                cur[l] = r0;
                                e[l] = open_edges[r0 as usize];
                                at[l] = 0;
                                next_ai += 1;
                            } else {
                                lane_active[l] = false;
                                at[l] = 0;
                                active_cnt -= 1;
                            }
                        } else {
                            cur[l] = v[l];
                            e[l] = ne[l];
                        }
                    }
                    if active_cnt < 8 {
                        lane_cur = cur;
                        lane_e = e;
                        lane_at = at;
                        break;
                    }
                } else {
                    cur = v;
                    e = ne;
                }
            }
        } else {
            for l in 0..8 {
                if !lane_active[l] {
                    continue;
                }
                let mut e = lane_e[l];
                let mut cur = lane_cur[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = open_code::<OPEN_WIDE>(e, cur, open_bits, open_extra);
                    let v = e & open_mask;
                    let ne = open_edges[v as usize];
                    append_open_word(c, buf, &mut a, inline16, lens, open_spelling);
                    steps += 1;
                    if is_anc(v, a_lo, a_len, a_orig_check) {
                        let dst_ai = rank_to_anchor(v, a_lo, a_len, orig_outside, orig_before);
                        let code = intern_word_fast(
                            &buf[..a],
                            contents,
                            inline_cache_k,
                            inline_cache_v,
                            rep,
                        );
                        write_rep_edge(
                            lane_ai[l] as usize,
                            dst_ai,
                            code,
                            rep_bits,
                            rep_code_cap,
                            &mut rep_wide,
                            rep,
                            next_ai as usize,
                        );
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                    cur = v;
                    e = ne;
                }
            }
        }
    }

    steps
}

/// `v5e_open_pre_8lane<LIMIT>`:
/// Stage A (`OpenCore` thick-strip contraction on `B` with threshold `LIMIT`) +
/// Stage B (8-lane MLP first-return chase with 1-instruction `inline_cache` for `len <= 7`).
pub fn construct_v5_open_pre8<const LIMIT: u32>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    v5o: &mut V5OpenScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let t_a0 = Instant::now();
    let n32 = n as u32;
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n32 && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(geom.l3);
    push_cut(geom.r3);
    if geom.orig_outside {
        push_cut(geom.orig_ptr);
        push_cut(geom.orig_ptr + 1);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let need_q = n + INLINE;
    if v5o.q_buf.len() < need_q {
        v5o.q_buf.resize(need_q, 0);
    }

    let mut a_lo = u32::MAX;
    let (f, heads, ns) = {
        let mut pass = Pass {
            queues: Queues::new(&mut v5o.q_buf[..need_q], &mut v5o.core.spill, u32::MAX),
            edges: &mut v5o.core.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };

        let mut cut_idx = 0usize;
        let mut next_u_cut = cuts[0];

        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];

            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }

            if u_end <= next_u_cut {
                let in_a = geom.is_anchor(u);
                if u == geom.l3 {
                    a_lo = pass.f.m;
                }
                let keep = in_a || w <= LIMIT;
                pass.piece::<true>(c, u, w, keep, orig_ptr);
            } else {
                let mut cur = u;
                for &cut in &cuts[..ncuts] {
                    if cut <= cur {
                        continue;
                    }
                    if cut >= u_end {
                        break;
                    }
                    let sw = cut - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                    cur = cut;
                }
                if cur < u_end {
                    let sw = u_end - cur;
                    if cur == geom.l3 {
                        a_lo = pass.f.m;
                    }
                    let keep = geom.is_anchor(cur) || sw <= LIMIT;
                    pass.piece::<true>(c, cur, sw, keep, orig_ptr);
                }
            }
        }
        let ns = pass.ns;
        let f = pass.f;
        let heads = pass.queues.heads();
        (f, heads, ns)
    };
    debug_assert_ne!(a_lo, u32::MAX);
    let a_orig_rank = f.mark;

    let cursors = v5o.core.finish_a6b(ns, n32, &f);
    let (open_bits, open_wide) =
        v5o.core
            .wire_forward_outq(f.m as usize, &heads, &cursors, &v5o.q_buf[..need_q]);
    let t_a1 = Instant::now();
    timings.table_ns = t_a1.duration_since(t_a0).as_nanos() as u64;

    let t_b0 = Instant::now();
    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.edges.fill(0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    if v5o.contents.len() < CONTENT_SLOTS {
        v5o.contents.resize(CONTENT_SLOTS, 0);
    } else {
        v5o.contents[..CONTENT_SLOTS].fill(0);
    }
    if v5o.inline_cache_k.len() < INLINE_CACHE_SLOTS {
        v5o.inline_cache_k.resize(INLINE_CACHE_SLOTS, 0);
        v5o.inline_cache_v.resize(INLINE_CACHE_SLOTS, 0);
    } else {
        v5o.inline_cache_k[..INLINE_CACHE_SLOTS].fill(0);
    }

    let steps = if open_wide {
        chase_8lane::<true>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane8_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            &mut v5o.inline_cache_k[..INLINE_CACHE_SLOTS],
            &mut v5o.inline_cache_v[..INLINE_CACHE_SLOTS],
            rep,
        )
    } else {
        chase_8lane::<false>(
            &v5o.core.edges[..f.m as usize],
            &v5o.core.extra,
            &v5o.core.inline16,
            &v5o.core.lens,
            &v5o.core.spelling,
            open_bits,
            geom,
            a_lo,
            a_orig_rank,
            &mut v5o.lane8_bufs,
            &mut v5o.contents[..CONTENT_SLOTS],
            &mut v5o.inline_cache_k[..INLINE_CACHE_SLOTS],
            &mut v5o.inline_cache_v[..INLINE_CACHE_SLOTS],
            rep,
        )
    };
    let t_b1 = Instant::now();
    timings.prop_ns = t_b1.duration_since(t_b0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    v5o.last_stage_a_ns = timings.table_ns;
    v5o.last_stage_b_ns = timings.prop_ns;
    v5o.last_m1 = u64::from(f.m);
    v5o.last_ns = ns as u64;
    v5o.last_steps = steps;

    let tg_bytes: usize = scratch
        .v4b
        .two_grams_packed
        .iter()
        .map(|v| v.len() * 4)
        .sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let open_bytes = f.m as usize * 4
        + v5o.core.extra.len() * 4
        + v5o.core.bands.len() * 8
        + v5o.core.inline16.len() * (INLINE + 1)
        + v5o.core.spelling.len()
        + CONTENT_SLOTS * 4
        + INLINE_CACHE_SLOTS * 12
        + v5o.lane8_bufs.iter().map(|b| b.len()).sum::<usize>();
    let peak_scratch_bytes = p1_bytes.max(open_bytes);
    v5o.last_peak_cap_bytes = v5o.core.edges.capacity() * 4
        + v5o.core.extra.capacity() * 4
        + v5o.core.bands.capacity() * 8
        + v5o.core.inline16.capacity() * INLINE
        + v5o.core.lens.capacity()
        + v5o.core.spelling.capacity()
        + v5o.q_buf.capacity()
        + v5o.contents.capacity() * 4
        + v5o.inline_cache_k.capacity() * 8
        + v5o.inline_cache_v.capacity() * 4
        + v5o.lane8_bufs.iter().map(|b| b.capacity()).sum::<usize>();

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: u64::from(f.m),
        pieces: ns as u64,
        levels: 0,
    })
}
