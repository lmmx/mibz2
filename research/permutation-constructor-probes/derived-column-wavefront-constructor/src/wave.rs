//! `w5_wavefront_rle_u8`: the derived column on `A = I(top_3gram) ∪ {orig_ptr}` obtained in run
//! space, without an `n`-row table and without eliminating the `n − m` non-anchor rows.
//!
//! 1. **Run-space tables** (`O(r + n/64)`): each L-run's F-band start `t[j]`, the F-bands in row
//!    order (`fs`, `fu`), and two 64-row directories (`dir_f` over F-band starts, `dir_l` over
//!    L-run starts).
//! 2. **Boundary wavefront** (#2561 M3 + M1): the derived column's run boundaries are the first hits
//!    of `A`'s interior by `Λ⁻¹` (FL on gaps, defined only strictly inside an F-band) started at
//!    every split gap: each L-run start (an LF pair splits there) and the `≤ 4` gaps that touch
//!    `A` without lying inside it. Seeds die at step 0 when they sit on an F-band cut (width-1
//!    extinction); survivors advance in synchronous rounds over a dense live array.
//! 3. **Spelling**: one LF walk per derived run (8 interleaved lanes, `dir_l` lookups), from the
//!    run's first destination anchor back to its source anchor; the reversed bytes are the
//!    forward return word, interned into the dictionary inside the paid phase.
//! 4. **Emission tables**: bands sorted by source, the primary-row rule and `derived_select_rle_u8`
//!    written exactly as `v4e_bands_rle_u8` writes them; consumed by `consume_rle_u8`.

#![allow(clippy::needless_range_loop)]

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, FlatSpanMap, PhaseTimings,
    INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use crate::rle::{push_piece, write_rle, Piece, PrimaryRule, WILD};
use std::time::Instant;

const LANES: usize = 8;
const NONE: u32 = u32::MAX;
const Y_MASK: u32 = 0xFF_FFFF;

#[derive(Clone, Copy, Debug, Default)]
pub struct WaveDetail {
    pub seeds: u64,
    pub step0_hits: u64,
    pub step0_dead: u64,
    pub moves: u64,
    pub hits: u64,
    pub touch_stops: u64,
    pub dead: u64,
    pub rounds: u64,
    pub boundaries: u64,
    pub bands: u64,
    pub spell_steps: u64,
    pub fused_steps: u64,
    pub chase_ns: u64,
    pub spell_ns: u64,
    pub emit_tables_ns: u64,
}

#[derive(Default)]
pub struct WaveScratch {
    /// L-run starts / F-band starts as bitmaps, with per-64-row rank bases.
    /// `[bits, rank base]` per 64 rows: one 16-byte record, one cache line per lookup.
    rk_l: Vec<[u64; 2]>,
    rk_f: Vec<[u64; 2]>,
    /// `LF(y) = y + off_l[j]` for `y` in L-run `j`; `Λ⁻¹(g) = g + off_f[m]` inside F-band `m`.
    off_l: Vec<u32>,
    off_f: Vec<u32>,
    /// Live wavefront entries `(gap, log index)`; `NONE` before the first move.
    live: Vec<(u32, u32)>,
    next: Vec<(u32, u32)>,
    /// Hitting chases: bytes (forward) in `arena`; `(τ, offset, length)` in `hits`.
    arena: Vec<u8>,
    hits: Vec<(u32, u32, u32)>,
    /// Boundaries: `(anchor index << 32) | log index of the hitting chase` (`NONE`: none).
    bnd: Vec<u64>,
    bands: Vec<[u32; 4]>,
    lane_buf: [Vec<u8>; LANES],
    ht: Vec<u32>,
    ht_hashes: Vec<u64>,
    pieces: Vec<Piece>,
    pub last: WaveDetail,
}

impl WaveScratch {
    fn bytes(&self) -> usize {
        (self.off_l.capacity()
            + self.off_f.capacity()
            + self.live.capacity() * 2
            + self.next.capacity() * 2
            + self.hits.capacity() * 3
            + self.bnd.capacity() * 2
            + self.ht.capacity())
            * 4
            + self.bands.capacity() * 16
            + self.ht_hashes.capacity() * 8
            + (self.rk_l.capacity() + self.rk_f.capacity()) * 16
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
            + self.lane_buf.iter().map(Vec::capacity).sum::<usize>()
            + self.arena.capacity()
    }
}

/// Fills each record's rank base: set bits in all earlier records.
fn build_base(rk: &mut [[u64; 2]]) {
    let mut acc = 0u64;
    for w in rk.iter_mut() {
        w[1] = acc;
        acc += u64::from(w[0].count_ones());
    }
}

/// Index of the interval containing row `y`: (set bits at positions `<= y`) − 1. Branchless.
#[inline(always)]
fn rank_idx(rk: &[[u64; 2]], y: u32) -> usize {
    let w = rk[(y >> 6) as usize];
    let mask = u64::MAX >> (63 - (y & 63));
    (w[1] as usize + (w[0] & mask).count_ones() as usize) - 1
}

#[inline(always)]
fn bit(rk: &[[u64; 2]], y: u32) -> bool {
    (rk[(y >> 6) as usize][0] >> (y & 63)) & 1 != 0
}

/// The registered arm: fused spelling (resume each run's walk at its hitting chase's seed).
pub fn construct_w5_wavefront_rle_u8(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_w5_impl::<true>(records, n, orig_ptr, enforce_guard, scratch, rep)
}

/// `FUSED = false`: no move log; every run is spelled from its own first anchor (diagnostic).
pub fn construct_w5_impl<const FUSED: bool>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;
    let declined = || ConstructStats {
        timings,
        peak_scratch_bytes: scratch_phase1(scratch),
        declined: true,
        ..Default::default()
    };
    let Some(disc) = disc_opt else {
        return Ok(declined());
    };
    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(declined());
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let n32 = n as u32;
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();
    debug_assert_eq!(run_pos.len(), r + 1);
    let ws = &mut scratch.wave;
    let mut d = WaveDetail::default();

    // ---- Phase 2: run-space tables, O(r + n / 64) ----
    let words = n.div_ceil(64);
    ws.off_l.clear();
    ws.off_l.resize(r, 0);
    ws.off_f.clear();
    ws.off_f.resize(r, 0);
    ws.rk_l.clear();
    ws.rk_l.resize(words, [0; 2]);
    ws.rk_f.clear();
    ws.rk_f.resize(words, [0; 2]);
    // F-band rank of each byte's first run: runs per byte, prefix-summed.
    let mut fm = [0u32; 256];
    for &c in run_byte.iter() {
        fm[usize::from(c)] += 1;
    }
    let mut acc = 0u32;
    for x in fm.iter_mut() {
        let k = *x;
        *x = acc;
        acc += k;
    }
    let mut cur = disc.starts;
    for j in 0..r {
        let c = run_byte[j];
        let ci = usize::from(c);
        let u = run_pos[j];
        let t = cur[ci];
        cur[ci] = t + (run_pos[j + 1] - u);
        let hi = u32::from(c) << 24;
        ws.off_l[j] = hi | (t.wrapping_sub(u) & Y_MASK);
        let m = fm[ci] as usize;
        fm[ci] += 1;
        ws.off_f[m] = hi | (u.wrapping_sub(t) & Y_MASK);
        ws.rk_l[(u >> 6) as usize][0] |= 1u64 << (u & 63);
        ws.rk_f[(t >> 6) as usize][0] |= 1u64 << (t & 63);
    }
    build_base(&mut ws.rk_l);
    build_base(&mut ws.rk_f);
    let t2 = Instant::now();
    timings.table_ns = t2.duration_since(t1).as_nanos() as u64;

    // ---- Phase 3a: boundary wavefront (first hits of A's interior under Λ⁻¹) ----
    let (l3, r3, p) = (geom.l3, geom.r3, geom.orig_ptr);
    let len3 = r3 - l3;
    let anc = |y: u32| (y.wrapping_sub(l3) < len3) | (y == p);
    let inside = |y: u32| y.wrapping_sub(l3 + 1) < len3.wrapping_sub(1);
    let touching = |y: u32| anc(y - 1) | anc(y);
    // Step 0 (M3, width-1 extinction) over the sorted seeds; survivors carry `(byte << 24) | τ`.
    ws.bnd.clear();
    ws.next.clear();
    ws.arena.clear();
    ws.hits.clear();
    {
        let (rk_f, off_f) = (&ws.rk_f, &ws.off_f);
        let mut seed = |y: u32, d: &mut WaveDetail| {
            d.seeds += 1;
            if inside(y) {
                ws.bnd
                    .push((u64::from(geom.anchor_of(y)) << 32) | u64::from(NONE));
                d.step0_hits += 1;
            } else if !bit(rk_f, y) {
                let o = off_f[rank_idx(rk_f, y)];
                ws.next
                    .push((y.wrapping_add(o) & Y_MASK, (o & !Y_MASK) | y));
                d.moves += 1;
            } else {
                d.step0_dead += 1;
            }
        };
        for &u in &run_pos[1..r] {
            seed(u, &mut d);
        }
        for c in [l3, r3, p, p.wrapping_add(1)] {
            if c > 0 && c < n32 && !bit(&ws.rk_l, c) {
                seed(c, &mut d);
            }
        }
    }
    // Later steps: each surviving chase depth-first in one of 8 interleaved lanes; a hitting
    // chase's bytes (forward order, from its seed τ to the hit) are kept contiguously.
    {
        let (rk_f, off_f) = (&ws.rk_f, &ws.off_f);
        let surv = &ws.next;
        let mut lane_y = [0u32; LANES];
        let mut lane_tau = [NONE; LANES];
        let mut lane_depth = [0u64; LANES];
        let mut next_i = 0usize;
        let mut active = 0usize;
        let bufs = &mut ws.lane_buf;
        let mut refill = |l: usize,
                          lane_y: &mut [u32; LANES],
                          lane_tau: &mut [u32; LANES],
                          bufs: &mut [Vec<u8>; LANES]|
         -> bool {
            if next_i < surv.len() {
                let (y, bt) = surv[next_i];
                next_i += 1;
                lane_y[l] = y;
                lane_tau[l] = bt & Y_MASK;
                bufs[l].clear();
                if FUSED {
                    bufs[l].push((bt >> 24) as u8);
                }
                true
            } else {
                lane_tau[l] = NONE;
                false
            }
        };
        for l in 0..LANES {
            if refill(l, &mut lane_y, &mut lane_tau, bufs) {
                active += 1;
            }
        }
        while active > 0 {
            for l in 0..LANES {
                if lane_tau[l] == NONE {
                    continue;
                }
                let y = lane_y[l];
                if !inside(y) && !touching(y) && !bit(rk_f, y) {
                    let o = off_f[rank_idx(rk_f, y)];
                    if FUSED {
                        bufs[l].push((o >> 24) as u8);
                    }
                    lane_y[l] = y.wrapping_add(o) & Y_MASK;
                    lane_depth[l] += 1;
                    d.moves += 1;
                    continue;
                }
                if inside(y) {
                    d.hits += 1;
                    let hi = if FUSED {
                        let off = ws.arena.len() as u32;
                        ws.arena.extend_from_slice(&bufs[l]);
                        ws.hits.push((lane_tau[l], off, bufs[l].len() as u32));
                        (ws.hits.len() - 1) as u32
                    } else {
                        NONE
                    };
                    ws.bnd
                        .push((u64::from(geom.anchor_of(y)) << 32) | u64::from(hi));
                } else if touching(y) {
                    d.touch_stops += 1;
                } else {
                    d.dead += 1;
                }
                d.rounds = d.rounds.max(lane_depth[l] + 1);
                lane_depth[l] = 0;
                if !refill(l, &mut lane_y, &mut lane_tau, bufs) {
                    active -= 1;
                }
            }
        }
    }
    // Boundaries as anchor indices (a boundary `b` cuts between anchors `b - 1` and `b`).
    let m_anchors = geom.m as u32;
    if geom.orig_outside {
        for b in [geom.mark, geom.mark + 1] {
            if b > 0 && b < m_anchors {
                ws.bnd.push((u64::from(b) << 32) | u64::from(NONE));
            }
        }
    }
    ws.bnd.sort_unstable();
    ws.bnd.dedup_by_key(|x| *x >> 32);
    d.boundaries = ws.bnd.len() as u64;
    let t3 = Instant::now();
    d.chase_ns = t3.duration_since(t2).as_nanos() as u64;

    // ---- Phase 3b: one LF walk per derived run (8 lanes), interning each return word ----
    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    let init_cap = (ws.bnd.len() + 1).next_power_of_two().max(1024) * 2;
    ws.ht.clear();
    ws.ht.resize(init_cap, 0);
    ws.ht_hashes.clear();
    ws.ht_hashes.resize(init_cap, 0);
    ws.bands.clear();
    ws.bands.reserve(ws.bnd.len() + 1);
    {
        let (rk_l, off_l) = (&ws.rk_l, &ws.off_l);
        let nseg = ws.bnd.len() + 1;
        let bnd = &ws.bnd;
        let (arena, hits) = (&ws.arena, &ws.hits);
        let seg = |i: usize| -> (u32, u32, u32) {
            let (a0, li) = if i == 0 {
                (0, NONE)
            } else {
                ((bnd[i - 1] >> 32) as u32, bnd[i - 1] as u32)
            };
            let a1 = if i == nseg - 1 {
                m_anchors
            } else {
                (bnd[i] >> 32) as u32
            };
            (a0, a1 - a0, li)
        };
        // Start a lane on segment `i`. A run shares its last `h` letters with each neighbour:
        // the hitting chase at its left boundary covers its first anchor (resume at the seed's
        // right row `τ`), the one at its right boundary covers its last anchor (resume at
        // `τ − 1`). Take the deeper chase's bytes as the suffix and walk only the rest.
        let start =
            |i: usize, buf: &mut Vec<u8>, suf: &mut (u32, u32, u32), steps: &mut u64| -> u32 {
                let (a0, w, li) = seg(i);
                let ri = if i + 1 < nseg { bnd[i] as u32 } else { NONE };
                buf.clear();
                let len = |h: u32| if h == NONE { 0 } else { hits[h as usize].2 };
                let (ll, rl) = (len(li), len(ri));
                if ll == 0 && rl == 0 {
                    *suf = (0, 0, 0);
                    return geom.row_of_anchor(a0 as usize);
                }
                let (row, off, l, back) = if rl > ll {
                    let (tau, off, l) = hits[ri as usize];
                    (tau - 1, off, l, w - 1)
                } else {
                    let (tau, off, l) = hits[li as usize];
                    (tau, off, l, 0)
                };
                *suf = (off, l, back);
                *steps += u64::from(l);
                row
            };
        let mut lane_seg = [usize::MAX; LANES];
        let mut lane_y = [0u32; LANES];
        let mut next_seg = 0usize;
        let mut active = 0usize;
        let mut fused = 0u64;
        let mut lane_suf = [(0u32, 0u32, 0u32); LANES];
        for l in 0..LANES {
            if next_seg < nseg {
                lane_seg[l] = next_seg;
                lane_y[l] = start(next_seg, &mut ws.lane_buf[l], &mut lane_suf[l], &mut fused);
                next_seg += 1;
                active += 1;
            }
        }
        // Full-lane phase: a lane that starts on an anchor (its suffix is the whole word) is
        // settled by the general loop below, so only enter with every lane mid-walk.
        let mut full =
            active == LANES && (0..LANES).all(|l| !(lane_suf[l].1 > 0 && anc(lane_y[l])));
        while full {
            let mut done = 0u32;
            for l in 0..LANES {
                let y = lane_y[l];
                let o = off_l[rank_idx(rk_l, y)];
                ws.lane_buf[l].push((o >> 24) as u8);
                let y2 = y.wrapping_add(o) & Y_MASK;
                lane_y[l] = y2;
                done |= u32::from(anc(y2)) << l;
            }
            d.spell_steps += LANES as u64;
            let mut m = done;
            while m != 0 {
                let l = m.trailing_zeros() as usize;
                m &= m - 1;
                let y2 = lane_y[l];
                let buf = &mut ws.lane_buf[l];
                buf.reverse();
                let (so, sl, _) = lane_suf[l];
                buf.extend_from_slice(&arena[so as usize..(so + sl) as usize]);
                let code = intern(
                    buf,
                    &mut rep.spans,
                    &mut rep.spelling,
                    &mut ws.ht,
                    &mut ws.ht_hashes,
                );
                let (a0, w, _) = seg(lane_seg[l]);
                ws.bands
                    .push([geom.anchor_of(y2) - lane_suf[l].2, w, a0, code]);
                loop {
                    if next_seg >= nseg {
                        lane_seg[l] = usize::MAX;
                        active -= 1;
                        full = false;
                        break;
                    }
                    lane_seg[l] = next_seg;
                    lane_y[l] = start(next_seg, buf, &mut lane_suf[l], &mut fused);
                    next_seg += 1;
                    let (so, sl, _) = lane_suf[l];
                    if sl == 0 || !anc(lane_y[l]) {
                        break;
                    }
                    // The chase reached the source anchor itself: the suffix is the whole word.
                    buf.extend_from_slice(&arena[so as usize..(so + sl) as usize]);
                    let code = intern(
                        buf,
                        &mut rep.spans,
                        &mut rep.spelling,
                        &mut ws.ht,
                        &mut ws.ht_hashes,
                    );
                    let (a0, w, _) = seg(lane_seg[l]);
                    ws.bands
                        .push([geom.anchor_of(lane_y[l]) - lane_suf[l].2, w, a0, code]);
                }
            }
        }
        while active > 0 {
            for l in 0..LANES {
                let s = lane_seg[l];
                if s == usize::MAX {
                    continue;
                }
                let mut y2 = lane_y[l];
                if !(lane_suf[l].1 > 0 && ws.lane_buf[l].is_empty() && anc(y2)) {
                    let o = off_l[rank_idx(rk_l, y2)];
                    ws.lane_buf[l].push((o >> 24) as u8);
                    y2 = y2.wrapping_add(o) & Y_MASK;
                    d.spell_steps += 1;
                    if !anc(y2) {
                        lane_y[l] = y2;
                        continue;
                    }
                }
                let buf = &mut ws.lane_buf[l];
                buf.reverse();
                let (so, sl, _) = lane_suf[l];
                buf.extend_from_slice(&arena[so as usize..(so + sl) as usize]);
                let code = intern(
                    buf,
                    &mut rep.spans,
                    &mut rep.spelling,
                    &mut ws.ht,
                    &mut ws.ht_hashes,
                );
                let (a0, w, _) = seg(s);
                ws.bands
                    .push([geom.anchor_of(y2) - lane_suf[l].2, w, a0, code]);
                if next_seg < nseg {
                    lane_seg[l] = next_seg;
                    lane_y[l] = start(next_seg, buf, &mut lane_suf[l], &mut fused);
                    next_seg += 1;
                } else {
                    lane_seg[l] = usize::MAX;
                    active -= 1;
                }
            }
        }
        d.fused_steps = fused;
    }
    d.bands = ws.bands.len() as u64;
    let t4 = Instant::now();
    d.spell_ns = t4.duration_since(t3).as_nanos() as u64;

    // ---- Phase 3c: bands in source order -> primary-row rule + derived_select_rle_u8 ----
    ws.bands.sort_unstable_by_key(|b| b[0]);
    let mark = geom.mark;
    let outside = geom.orig_outside;
    let shift = u32::from(outside && geom.orig_ptr < geom.l3);
    let mut s2: Option<(u32, u32)> = None;
    let mut s1: Option<(u32, u32)> = None;
    let pieces = &mut ws.pieces;
    pieces.clear();
    let mut k = 0u32;
    for &[src, w, dst, code] in &ws.bands {
        assert_eq!(src, k, "w5: derived bands do not tile the anchors");
        if !outside || (k + w <= mark || k > mark) && !(dst <= mark && mark < dst + w) {
            let start = k - if k > mark { shift } else { 0 };
            let delta = (dst - shift).wrapping_sub(start) as u16;
            push_piece(pieces, start, w, code, delta);
        } else {
            for jj in 0..w {
                let a = k + jj;
                let dd = dst + jj;
                if a == mark {
                    s2 = Some((dd, code));
                    continue;
                }
                let rr = a - if a > mark { shift } else { 0 };
                if dd == mark {
                    s1 = Some((rr, code));
                    pieces.push(Piece {
                        start: rr,
                        width: 1,
                        code: WILD,
                        delta: 0,
                    });
                    continue;
                }
                let delta = (dd - shift).wrapping_sub(rr) as u16;
                push_piece(pieces, rr, 1, code, delta);
            }
        }
        k += w;
    }
    assert_eq!(k, m_anchors, "w5: anchors not covered");
    let rule = if !outside {
        PrimaryRule::Inside { mark_r: mark }
    } else {
        let (d2, c2) = s2.expect("mark anchor");
        if d2 == mark {
            PrimaryRule::OutsideDisjoint {
                self_span: rep.spans[c2 as usize],
            }
        } else {
            let (r_split, c1) = s1.expect("r_split anchor");
            PrimaryRule::OutsideMeeting {
                r_split,
                r_dest: d2 - shift,
                s1_span: rep.spans[c1 as usize],
                s2_span: rep.spans[c2 as usize],
            }
        }
    };
    let kk = geom.r3 - geom.l3;
    let rle = &mut scratch.rle;
    rle.clear();
    assert!(
        write_rle(rle, pieces, kk, rule, rep),
        "w5: k or code exceeds 16 bits"
    );
    rle.n = n;
    let t5 = Instant::now();
    d.emit_tables_ns = t5.duration_since(t4).as_nanos() as u64;
    timings.prop_ns = t5.duration_since(t2).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    timings.pad_ns = t_pad0.elapsed().as_nanos() as u64;

    let p1 = scratch_phase1(scratch);
    let ws = &mut scratch.wave;
    let peak = p1 + ws.bytes();
    ws.last = d;
    Ok(ConstructStats {
        timings,
        peak_scratch_bytes: peak,
        declined: false,
        singleton_steps: d.spell_steps,
        multi_nodes: d.moves,
        pieces: d.bands,
        levels: d.rounds,
    })
}

fn scratch_phase1(s: &ConstructScratch) -> usize {
    s.run_pos.capacity() * 4 + s.run_byte.capacity()
}

/// Word-at-a-time hash of a return word (8 bytes per multiply).
#[inline(always)]
fn hash_word(bytes: &[u8]) -> u64 {
    let mut h = (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let (chunks, rem) = bytes.as_chunks::<8>();
    for c in chunks {
        let v = u64::from_le_bytes(*c);
        h = (h ^ v).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(29);
    }
    if !rem.is_empty() {
        let mut t = [0u8; 8];
        t[..rem.len()].copy_from_slice(rem);
        h = (h ^ u64::from_le_bytes(t)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    }
    h ^ (h >> 32)
}

/// Open-addressing intern into the dictionary `E` reads (`spans`: `len << 32 | start`).
fn intern(
    word: &[u8],
    spans: &mut Vec<u64>,
    spelling: &mut Vec<u8>,
    ht: &mut Vec<u32>,
    ht_hashes: &mut Vec<u64>,
) -> u32 {
    let h = hash_word(word);
    if spans.len() * 2 >= ht.len() {
        let cap = (ht.len() * 2).max(1024);
        let mut nh = vec![0u32; cap];
        let mut nhh = vec![0u64; cap];
        for (slot, &e) in ht.iter().enumerate() {
            if e != 0 {
                let eh = ht_hashes[slot];
                let mut i = (eh as usize) & (cap - 1);
                while nh[i] != 0 {
                    i = (i + 1) & (cap - 1);
                }
                nh[i] = e;
                nhh[i] = eh;
            }
        }
        *ht = nh;
        *ht_hashes = nhh;
    }
    let mask = ht.len() - 1;
    let mut i = (h as usize) & mask;
    loop {
        let e = ht[i];
        if e == 0 {
            let id = spans.len() as u32;
            spans.push(((word.len() as u64) << 32) | spelling.len() as u64);
            spelling.extend_from_slice(word);
            ht[i] = id + 1;
            ht_hashes[i] = h;
            return id;
        }
        if ht_hashes[i] == h {
            let sp = spans[(e - 1) as usize];
            let (st, len) = (sp as u32 as usize, (sp >> 32) as usize);
            if len == word.len() && &spelling[st..st + len] == word {
                return e - 1;
            }
        }
        i = (i + 1) & mask;
    }
}
