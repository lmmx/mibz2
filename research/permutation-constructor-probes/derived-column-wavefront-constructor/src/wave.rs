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

use crate::constructors::{
    passes_density_guard, word_table_intern, AnchorGeom, ConstructScratch, ConstructStats,
    FlatSpanMap, PhaseTimings, INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use crate::rle::{push_piece, write_rle, Piece, PrimaryRule, WILD};
use std::time::Instant;

const DIR_SHIFT: u32 = 6;
const LANES: usize = 8;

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
    pub chase_ns: u64,
    pub spell_ns: u64,
    pub emit_tables_ns: u64,
}

#[derive(Default)]
pub struct WaveScratch {
    t: Vec<u32>,
    fs: Vec<u32>,
    fu: Vec<u32>,
    cnt: Vec<u32>,
    dir_f: Vec<u32>,
    dir_l: Vec<u32>,
    live: Vec<u32>,
    next: Vec<u32>,
    bnd: Vec<u32>,
    bands: Vec<[u32; 4]>,
    lane_buf: [Vec<u8>; LANES],
    ht: Vec<u32>,
    ht_hashes: Vec<u64>,
    pieces: Vec<Piece>,
    pub last: WaveDetail,
}

impl WaveScratch {
    fn bytes(&self) -> usize {
        (self.t.capacity()
            + self.fs.capacity()
            + self.fu.capacity()
            + self.cnt.capacity()
            + self.dir_f.capacity()
            + self.dir_l.capacity()
            + self.live.capacity()
            + self.next.capacity()
            + self.bnd.capacity()
            + self.ht.capacity())
            * 4
            + self.bands.capacity() * 16
            + self.ht_hashes.capacity() * 8
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
            + self.lane_buf.iter().map(Vec::capacity).sum::<usize>()
    }
}

/// Builds a 64-row directory over sorted interval starts `s` (with sentinel `s[len-1] = n`):
/// `dir[q]` = the last index `i` with `s[i] <= q << 6`.
fn build_dir(s: &[u32], n: u32, dir: &mut Vec<u32>) {
    let chunks = ((n - 1) >> DIR_SHIFT) as usize + 1;
    dir.clear();
    dir.reserve(chunks);
    let mut i = 0usize;
    for q in 0..chunks {
        let row = (q as u32) << DIR_SHIFT;
        while s[i + 1] <= row {
            i += 1;
        }
        dir.push(i as u32);
    }
}

#[inline(always)]
fn locate(s: &[u32], dir: &[u32], y: u32) -> usize {
    let mut i = dir[(y >> DIR_SHIFT) as usize] as usize;
    while s[i + 1] <= y {
        i += 1;
    }
    i
}

#[allow(clippy::too_many_arguments)]
pub fn construct_w5_wavefront_rle_u8(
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
    ws.t.clear();
    ws.t.reserve(r);
    ws.cnt.clear();
    ws.cnt.resize(257, 0);
    let mut cur = disc.starts;
    for j in 0..r {
        let c = usize::from(run_byte[j]);
        ws.t.push(cur[c]);
        cur[c] += run_pos[j + 1] - run_pos[j];
        ws.cnt[c + 1] += 1;
    }
    for c in 0..256 {
        ws.cnt[c + 1] += ws.cnt[c];
    }
    ws.fs.clear();
    ws.fs.resize(r + 1, 0);
    ws.fu.clear();
    ws.fu.resize(r + 1, 0);
    for j in 0..r {
        let c = usize::from(run_byte[j]);
        let m = ws.cnt[c] as usize;
        ws.cnt[c] += 1;
        ws.fs[m] = ws.t[j];
        ws.fu[m] = run_pos[j];
    }
    ws.fs[r] = n32;
    ws.fu[r] = n32;
    build_dir(&ws.fs, n32, &mut ws.dir_f);
    build_dir(run_pos, n32, &mut ws.dir_l);
    let t2 = Instant::now();
    timings.table_ns = t2.duration_since(t1).as_nanos() as u64;

    // ---- Phase 3a: boundary wavefront (first hits of A's interior under Λ⁻¹) ----
    let (l3, r3, p) = (geom.l3, geom.r3, geom.orig_ptr);
    let inside = |y: u32| y > l3 && y < r3;
    let touching = |y: u32| geom.is_anchor(y - 1) || geom.is_anchor(y);
    ws.live.clear();
    ws.live.extend_from_slice(&run_pos[1..r]);
    for c in [l3, r3, p, p.wrapping_add(1)] {
        if c > 0 && c < n32 {
            ws.live.push(c);
        }
    }
    d.seeds = ws.live.len() as u64;
    ws.bnd.clear();
    ws.next.clear();
    {
        let (fs, fu, dir_f) = (&ws.fs, &ws.fu, &ws.dir_f);
        for &y in &ws.live {
            if inside(y) {
                ws.bnd.push(y);
                d.step0_hits += 1;
                continue;
            }
            let m = locate(fs, dir_f, y);
            let a = fs[m];
            if a < y {
                ws.next.push(fu[m] + (y - a));
                d.moves += 1;
            } else {
                d.step0_dead += 1;
            }
        }
        std::mem::swap(&mut ws.live, &mut ws.next);
        while !ws.live.is_empty() {
            d.rounds += 1;
            ws.next.clear();
            for &y in &ws.live {
                if inside(y) {
                    ws.bnd.push(y);
                    d.hits += 1;
                    continue;
                }
                if touching(y) {
                    d.touch_stops += 1;
                    continue;
                }
                let m = locate(fs, dir_f, y);
                let a = fs[m];
                if a < y {
                    ws.next.push(fu[m] + (y - a));
                    d.moves += 1;
                } else {
                    d.dead += 1;
                }
            }
            std::mem::swap(&mut ws.live, &mut ws.next);
        }
    }
    // Boundaries as anchor indices (a boundary `b` cuts between anchors `b - 1` and `b`).
    let m_anchors = geom.m as u32;
    for x in ws.bnd.iter_mut() {
        *x = geom.anchor_of(*x);
    }
    if geom.orig_outside {
        for b in [geom.mark, geom.mark + 1] {
            if b > 0 && b < m_anchors {
                ws.bnd.push(b);
            }
        }
    }
    ws.bnd.sort_unstable();
    ws.bnd.dedup();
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
        let (t, dir_l) = (&ws.t, &ws.dir_l);
        let nseg = ws.bnd.len() + 1;
        let seg = |i: usize| -> (u32, u32) {
            let a0 = if i == 0 { 0 } else { ws.bnd[i - 1] };
            let a1 = if i == nseg - 1 { m_anchors } else { ws.bnd[i] };
            (a0, a1 - a0)
        };
        let mut lane_seg = [usize::MAX; LANES];
        let mut lane_y = [0u32; LANES];
        let mut next_seg = 0usize;
        let mut active = 0usize;
        for l in 0..LANES {
            if next_seg < nseg {
                lane_seg[l] = next_seg;
                lane_y[l] = geom.row_of_anchor(seg(next_seg).0 as usize);
                ws.lane_buf[l].clear();
                next_seg += 1;
                active += 1;
            }
        }
        while active > 0 {
            for l in 0..LANES {
                let s = lane_seg[l];
                if s == usize::MAX {
                    continue;
                }
                let y = lane_y[l];
                let j = locate(run_pos, dir_l, y);
                ws.lane_buf[l].push(run_byte[j]);
                let y2 = t[j] + (y - run_pos[j]);
                d.spell_steps += 1;
                if !geom.is_anchor(y2) {
                    lane_y[l] = y2;
                    continue;
                }
                let buf = &mut ws.lane_buf[l];
                buf.reverse();
                let code = word_table_intern(
                    buf,
                    &mut rep.spans,
                    &mut rep.spelling,
                    &mut ws.ht,
                    &mut ws.ht_hashes,
                );
                let (a0, w) = seg(s);
                ws.bands.push([geom.anchor_of(y2), w, a0, code]);
                buf.clear();
                if next_seg < nseg {
                    lane_seg[l] = next_seg;
                    lane_y[l] = geom.row_of_anchor(seg(next_seg).0 as usize);
                    next_seg += 1;
                } else {
                    lane_seg[l] = usize::MAX;
                    active -= 1;
                }
            }
        }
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
