//! Exact `#![forbid(unsafe_code)]` BWT walk consumers for evaluating whether coarsened
//! near-Monge locality predicts actual prebuilt and fully paid BWT walk consumption.
//!
//! All consumers work in `LF` (backward) order so base `T`-vector construction is 100%
//! sequential-write (`tt[y] = ll[y] | (LF(y) << 8)`), and every consumer is verified
//! bit-identically against `mibz2::bwt::Plain::invert`.
//!
//! Consumers implemented:
//! - `CtrlU32`: standard 32-bit `LF` table (`4n` B), 1-lane and 4-lane segmented.
//! - `SlabU16`: width-capped (`<= 65,535`) all-slab compact `u16` local-offset table
//!   (`local_next: Vec<u16>`, `2n` B) + `ll: &[u8]` (`1n` B) + `0xFFFF` escape to `t_cold`,
//!   1-lane and 4-lane segmented. Driven by either `alpha_split_dp` or matched `eq_64k`.
//! - `HotCoreLf2`: L2-resident selective 2-step `LF^2` table (`8W` B packed `u64`) built
//!   strictly on a single contiguous hot core `H = [start, start + W)`, with `T` fallback
//!   outside `H` and exact single-step guard for intermediate `orig_ptr`/segment-start
//!   collisions, 1-lane and 4-lane segmented. Driven by width-matched `H_opt` (max `p_stay`),
//!   `H_mid` (midpoint), and `H_low` (min `p_stay`).
//! - `FullLf2`: full-block `LF^2` (`8n` B), 1-lane and 4-lane segmented upper-bound reference.

#![forbid(unsafe_code)]

use crate::{
    build_transition_matrix_from_runs, select_fixed_width_core, solve_coarse_dp, CoarseAtomGrid,
    Run,
};

/// Number of segments for 4-lane segmented walk (matches 4-lane MLP with short segments).
pub const SEGMENTS: usize = 128;
pub const LANES: usize = 4;
pub const MIN_SEG_N: usize = 1 << 14;

/// Bit 16 of packed `u64` `LF^2` entry: 1 = take only 1 step (`b0`), 0 = take 2 steps (`b0`, `b1`).
const LF2_SINGLE_BIT: u64 = 1u64 << 16;

// ---------------------------------------------------------------------------
// 1. Base LF table builder & deterministic segment starts
// ---------------------------------------------------------------------------

/// Build sequential-write `LF` table `tt[y] = (ll[y] as u32) | (LF(y) << 8)` (`4n` B).
pub fn build_lf_table(ll: &[u8], counts: &[u32; 256], tt: &mut Vec<u32>) {
    let n = ll.len();
    tt.clear();
    tt.resize(n, 0);
    let mut ftab = [0u32; 256];
    let mut cum = 0u32;
    for b in 0..256 {
        ftab[b] = cum;
        cum += counts[b];
    }
    for (y, &b) in ll.iter().enumerate() {
        let c = b as usize;
        let dst = ftab[c];
        ftab[c] = dst + 1;
        tt[y] = (b as u32) | (dst << 8);
    }
}

/// Deterministic pseudo-random segment start selector: `starts[0] = orig_ptr`, followed by
/// `SEGMENTS - 1` distinct rows in `0..n`, plus a packed bitmap (`ceil(n/64)` words) and
/// `start_id` map (dense tiny open-addressed hash table from row -> seg_idx).
pub struct SegmentPlan {
    pub starts: Vec<u32>,
    pub stop_bits: Vec<u64>,
    pub seg_of_row: Vec<(u32, u16)>, // tiny linear-probing table (size = 2 * SEGMENTS)
    pub seg_bufs: Vec<Vec<u8>>,
    pub next_seg: Vec<u16>,
}

impl Default for SegmentPlan {
    fn default() -> Self {
        Self::new()
    }
}

impl SegmentPlan {
    pub fn new() -> Self {
        Self {
            starts: Vec::with_capacity(SEGMENTS),
            stop_bits: Vec::new(),
            seg_of_row: vec![(u32::MAX, 0); SEGMENTS * 4],
            seg_bufs: (0..SEGMENTS).map(|_| Vec::with_capacity(8192)).collect(),
            next_seg: vec![0u16; SEGMENTS],
        }
    }

    pub fn prepare(&mut self, n: usize, orig_ptr: u32) -> usize {
        let num_segs = SEGMENTS.min(n.max(1));
        self.starts.clear();
        let words = n.div_ceil(64);
        self.stop_bits.clear();
        self.stop_bits.resize(words, 0);
        self.seg_of_row.fill((u32::MAX, 0));

        let mask = self.seg_of_row.len() - 1;
        let insert_seg =
            |row: u32, id: u16, stop_bits: &mut [u64], tab: &mut [(u32, u16)]| -> bool {
                let r = row as usize;
                let w = r >> 6;
                let bit = 1u64 << (r & 63);
                if (stop_bits[w] & bit) != 0 {
                    return false;
                }
                stop_bits[w] |= bit;
                let mut h = ((row.wrapping_mul(0x9e37_79b1)) as usize) & mask;
                while tab[h].0 != u32::MAX {
                    h = (h + 1) & mask;
                }
                tab[h] = (row, id);
                true
            };

        insert_seg(orig_ptr, 0, &mut self.stop_bits, &mut self.seg_of_row);
        self.starts.push(orig_ptr);

        let mut state: u64 = 0x517c_c1b7_2722_0a95 ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let nu = n as u64;
        while self.starts.len() < num_segs {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let cand = (state.wrapping_mul(0x2545_f491_4f6c_dd1d) % nu) as u32;
            let id = self.starts.len() as u16;
            if insert_seg(cand, id, &mut self.stop_bits, &mut self.seg_of_row) {
                self.starts.push(cand);
            }
        }
        for buf in &mut self.seg_bufs[..num_segs] {
            buf.clear();
        }
        num_segs
    }

    #[inline]
    pub fn is_stop(&self, row: usize) -> bool {
        (self.stop_bits[row >> 6] & (1u64 << (row & 63))) != 0
    }

    #[inline]
    pub fn find_seg(&self, row: u32) -> u16 {
        let mask = self.seg_of_row.len() - 1;
        let mut h = ((row.wrapping_mul(0x9e37_79b1)) as usize) & mask;
        loop {
            let (k, v) = self.seg_of_row[h];
            if k == row {
                return v;
            }
            h = (h + 1) & mask;
        }
    }

    /// Stitch reversed segment buffers starting from segment `0` (`orig_ptr`) into `out`.
    /// Returns `true` iff the cycle visited all `n` bytes (exact single-cycle BWT); returns
    /// `false` on synthetic multi-cycle permutations so the caller falls back cleanly to 1-lane.
    pub fn stitch_reversed(&self, num_segs: usize, n: usize, out: &mut Vec<u8>) -> bool {
        let mut total = 0usize;
        let mut cur = 0usize;
        let mut hops = 0usize;
        loop {
            total += self.seg_bufs[cur].len();
            cur = self.next_seg[cur] as usize;
            hops += 1;
            if cur == 0 || hops > num_segs {
                break;
            }
        }
        if cur != 0 || total != n {
            return false;
        }
        out.clear();
        out.resize(n, 0);
        // Walking LF backward from seg 0 emits the tail of the block first:
        // seg 0 ends at out[n - 1], seg next[0] precedes it, ..., last seg starts at out[0].
        let mut end = n;
        let mut cur = 0usize;
        loop {
            let seg = &self.seg_bufs[cur];
            let slen = seg.len();
            let start = end - slen;
            let dst = &mut out[start..end];
            for (d, &b) in dst.iter_mut().rev().zip(seg.iter()) {
                *d = b;
            }
            end = start;
            cur = self.next_seg[cur] as usize;
            if cur == 0 {
                break;
            }
        }
        debug_assert_eq!(end, 0);
        true
    }

    pub fn scratch_bytes(&self) -> usize {
        self.starts.capacity() * 4
            + self.stop_bits.capacity() * 8
            + self.seg_of_row.capacity() * 8
            + self.seg_bufs.iter().map(|v| v.capacity()).sum::<usize>()
            + self.next_seg.capacity() * 2
    }
}

// ---------------------------------------------------------------------------
// 2. Consumer 0 (Control): Standard 32-bit LF table (`ctrl_u32_1l`, `ctrl_u32_4l`)
// ---------------------------------------------------------------------------

pub fn walk_ctrl_u32_1l(tt: &[u32], orig_ptr: u32, out: &mut Vec<u8>) {
    let n = tt.len();
    out.clear();
    if n == 0 {
        return;
    }
    out.resize(n, 0);
    let mut p = orig_ptr as usize;
    for slot in out.iter_mut().rev() {
        let e = tt[p];
        *slot = e as u8;
        p = (e >> 8) as usize;
    }
}

pub fn walk_ctrl_u32_4l(tt: &[u32], orig_ptr: u32, plan: &mut SegmentPlan, out: &mut Vec<u8>) {
    let n = tt.len();
    if n < MIN_SEG_N {
        walk_ctrl_u32_1l(tt, orig_ptr, out);
        return;
    }
    let num_segs = plan.prepare(n, orig_ptr);
    let mut next_to_launch = 0usize;
    let mut active_seg = [usize::MAX; LANES];
    let mut pos = [0usize; LANES];
    let mut active = 0usize;

    for lane in 0..LANES {
        if next_to_launch < num_segs {
            active_seg[lane] = next_to_launch;
            pos[lane] = plan.starts[next_to_launch] as usize;
            next_to_launch += 1;
            active += 1;
        }
    }

    while active > 0 {
        // Fast 4-lane lockstep when all 4 lanes are live.
        if active == LANES {
            let mut p0 = pos[0];
            let mut p1 = pos[1];
            let mut p2 = pos[2];
            let mut p3 = pos[3];
            let s0 = active_seg[0];
            let s1 = active_seg[1];
            let s2 = active_seg[2];
            let s3 = active_seg[3];
            let (left, right) = plan.seg_bufs.split_at_mut(s0.max(s1).max(s2).max(s3));
            let _ = (left, right);
            loop {
                let e0 = tt[p0];
                let e1 = tt[p1];
                let e2 = tt[p2];
                let e3 = tt[p3];
                plan.seg_bufs[s0].push(e0 as u8);
                plan.seg_bufs[s1].push(e1 as u8);
                plan.seg_bufs[s2].push(e2 as u8);
                plan.seg_bufs[s3].push(e3 as u8);
                p0 = (e0 >> 8) as usize;
                p1 = (e1 >> 8) as usize;
                p2 = (e2 >> 8) as usize;
                p3 = (e3 >> 8) as usize;
                let st0 = (plan.stop_bits[p0 >> 6] >> (p0 & 63)) & 1;
                let st1 = (plan.stop_bits[p1 >> 6] >> (p1 & 63)) & 1;
                let st2 = (plan.stop_bits[p2 >> 6] >> (p2 & 63)) & 1;
                let st3 = (plan.stop_bits[p3 >> 6] >> (p3 & 63)) & 1;
                if (st0 | st1 | st2 | st3) != 0 {
                    pos[0] = p0;
                    pos[1] = p1;
                    pos[2] = p2;
                    pos[3] = p3;
                    break;
                }
            }
            for lane in 0..LANES {
                if plan.is_stop(pos[lane]) {
                    let s = active_seg[lane];
                    plan.next_seg[s] = plan.find_seg(pos[lane] as u32);
                    if next_to_launch < num_segs {
                        active_seg[lane] = next_to_launch;
                        pos[lane] = plan.starts[next_to_launch] as usize;
                        next_to_launch += 1;
                    } else {
                        active_seg[lane] = usize::MAX;
                        active -= 1;
                    }
                }
            }
        } else {
            for lane in 0..LANES {
                let s = active_seg[lane];
                if s == usize::MAX {
                    continue;
                }
                let e = tt[pos[lane]];
                plan.seg_bufs[s].push(e as u8);
                let np = (e >> 8) as usize;
                pos[lane] = np;
                if plan.is_stop(np) {
                    plan.next_seg[s] = plan.find_seg(np as u32);
                    active_seg[lane] = usize::MAX;
                    active -= 1;
                }
            }
        }
    }

    if !plan.stitch_reversed(num_segs, n, out) {
        walk_ctrl_u32_1l(tt, orig_ptr, out);
    }
}

// ---------------------------------------------------------------------------
// 3. Consumer A: Width-capped All-Slab `u16` Local-Offset + Escape (`slab_u16`)
// ---------------------------------------------------------------------------

pub const SLAB_U16_MAX_WIDTH: u32 = 65_535;
const SLAB_U16_ESCAPE: u16 = u16::MAX;

/// All-slab compact `u16` local-offset table (`2n` B) + `ll` (`1n` B, read directly) +
/// `0xFFFF` escape into `t_cold` (`4n` B fallback; we also track compact escape count).
pub struct SlabU16Table {
    pub n: usize,
    pub cuts: Vec<u32>,
    /// `local_next[y] = (LF(y) - slab_base) as u16` if `LF(y)` stays in same slab, else `0xFFFF`.
    pub local_next: Vec<u16>,
    pub escape_count: u64,
    pub slab_of_row_cache_bytes: usize,
}

impl SlabU16Table {
    /// Build `local_next` directly from `tt` and width-capped `cuts` (`|S_k| <= 65,535`).
    /// Single sequential sweep over `tt`: `O(n)`.
    pub fn build_from_lf(tt: &[u32], cuts: Vec<u32>) -> Self {
        let n = tt.len();
        let mut local_next = vec![SLAB_U16_ESCAPE; n];
        let mut escape_count = 0u64;
        for w in cuts.windows(2) {
            let a = w[0];
            let b = w[1];
            debug_assert!(b - a <= SLAB_U16_MAX_WIDTH);
            for (dst_slot, &e) in local_next[a as usize..b as usize]
                .iter_mut()
                .zip(&tt[a as usize..b as usize])
            {
                let next_row = e >> 8;
                if next_row >= a && next_row < b {
                    *dst_slot = (next_row - a) as u16;
                } else {
                    *dst_slot = SLAB_U16_ESCAPE;
                    escape_count += 1;
                }
            }
        }
        Self {
            n,
            cuts,
            local_next,
            escape_count,
            slab_of_row_cache_bytes: 0,
        }
    }

    #[inline]
    fn slab_base(&self, row: u32) -> u32 {
        let idx = self.cuts.partition_point(|&c| c <= row) - 1;
        self.cuts[idx]
    }

    pub fn table_bytes_compact_only(&self) -> usize {
        // local_next (2n) + ll (1n) + cuts + hypothetical compact escape (4 B per escape)
        self.local_next.len() * 2 + self.n + self.cuts.len() * 4 + (self.escape_count as usize) * 4
    }

    pub fn table_bytes_with_t_cold(&self) -> usize {
        // Actual working set paid by our direct-escape implementation: local_next (2n) + ll (1n) + tt (4n)
        self.local_next.len() * 2 + self.n + self.n * 4 + self.cuts.len() * 4
    }
}

pub fn walk_slab_u16_1l(
    slab: &SlabU16Table,
    ll: &[u8],
    tt: &[u32],
    orig_ptr: u32,
    out: &mut Vec<u8>,
) {
    let n = slab.n;
    out.clear();
    if n == 0 {
        return;
    }
    out.resize(n, 0);
    let local = &slab.local_next;
    let mut p = orig_ptr as usize;
    let mut base = slab.slab_base(orig_ptr) as usize;

    for slot in out.iter_mut().rev() {
        *slot = ll[p];
        let rel = local[p];
        if rel != SLAB_U16_ESCAPE {
            p = base + rel as usize;
        } else {
            let np = (tt[p] >> 8) as usize;
            base = slab.slab_base(np as u32) as usize;
            p = np;
        }
    }
}

pub fn walk_slab_u16_4l(
    slab: &SlabU16Table,
    ll: &[u8],
    tt: &[u32],
    orig_ptr: u32,
    plan: &mut SegmentPlan,
    out: &mut Vec<u8>,
) {
    let n = slab.n;
    if n < MIN_SEG_N {
        walk_slab_u16_1l(slab, ll, tt, orig_ptr, out);
        return;
    }
    let num_segs = plan.prepare(n, orig_ptr);
    let local = &slab.local_next;

    let mut next_to_launch = 0usize;
    let mut active_seg = [usize::MAX; LANES];
    let mut pos = [0usize; LANES];
    let mut base = [0usize; LANES];
    let mut active = 0usize;

    for lane in 0..LANES {
        if next_to_launch < num_segs {
            let st = plan.starts[next_to_launch];
            active_seg[lane] = next_to_launch;
            pos[lane] = st as usize;
            base[lane] = slab.slab_base(st) as usize;
            next_to_launch += 1;
            active += 1;
        }
    }

    while active > 0 {
        if active == LANES {
            let (mut p0, mut p1, mut p2, mut p3) = (pos[0], pos[1], pos[2], pos[3]);
            let (mut b0, mut b1, mut b2, mut b3) = (base[0], base[1], base[2], base[3]);
            let (s0, s1, s2, s3) = (active_seg[0], active_seg[1], active_seg[2], active_seg[3]);
            loop {
                let c0 = ll[p0];
                let c1 = ll[p1];
                let c2 = ll[p2];
                let c3 = ll[p3];
                let r0 = local[p0];
                let r1 = local[p1];
                let r2 = local[p2];
                let r3 = local[p3];
                plan.seg_bufs[s0].push(c0);
                plan.seg_bufs[s1].push(c1);
                plan.seg_bufs[s2].push(c2);
                plan.seg_bufs[s3].push(c3);

                if r0 != SLAB_U16_ESCAPE {
                    p0 = b0 + r0 as usize;
                } else {
                    p0 = (tt[p0] >> 8) as usize;
                    b0 = slab.slab_base(p0 as u32) as usize;
                }
                if r1 != SLAB_U16_ESCAPE {
                    p1 = b1 + r1 as usize;
                } else {
                    p1 = (tt[p1] >> 8) as usize;
                    b1 = slab.slab_base(p1 as u32) as usize;
                }
                if r2 != SLAB_U16_ESCAPE {
                    p2 = b2 + r2 as usize;
                } else {
                    p2 = (tt[p2] >> 8) as usize;
                    b2 = slab.slab_base(p2 as u32) as usize;
                }
                if r3 != SLAB_U16_ESCAPE {
                    p3 = b3 + r3 as usize;
                } else {
                    p3 = (tt[p3] >> 8) as usize;
                    b3 = slab.slab_base(p3 as u32) as usize;
                }

                let st0 = (plan.stop_bits[p0 >> 6] >> (p0 & 63)) & 1;
                let st1 = (plan.stop_bits[p1 >> 6] >> (p1 & 63)) & 1;
                let st2 = (plan.stop_bits[p2 >> 6] >> (p2 & 63)) & 1;
                let st3 = (plan.stop_bits[p3 >> 6] >> (p3 & 63)) & 1;
                if (st0 | st1 | st2 | st3) != 0 {
                    pos = [p0, p1, p2, p3];
                    base = [b0, b1, b2, b3];
                    break;
                }
            }
            for lane in 0..LANES {
                if plan.is_stop(pos[lane]) {
                    let s = active_seg[lane];
                    plan.next_seg[s] = plan.find_seg(pos[lane] as u32);
                    if next_to_launch < num_segs {
                        let st = plan.starts[next_to_launch];
                        active_seg[lane] = next_to_launch;
                        pos[lane] = st as usize;
                        base[lane] = slab.slab_base(st) as usize;
                        next_to_launch += 1;
                    } else {
                        active_seg[lane] = usize::MAX;
                        active -= 1;
                    }
                }
            }
        } else {
            for lane in 0..LANES {
                let s = active_seg[lane];
                if s == usize::MAX {
                    continue;
                }
                let p = pos[lane];
                plan.seg_bufs[s].push(ll[p]);
                let r = local[p];
                let np = if r != SLAB_U16_ESCAPE {
                    base[lane] + r as usize
                } else {
                    let np = (tt[p] >> 8) as usize;
                    base[lane] = slab.slab_base(np as u32) as usize;
                    np
                };
                pos[lane] = np;
                if plan.is_stop(np) {
                    plan.next_seg[s] = plan.find_seg(np as u32);
                    active_seg[lane] = usize::MAX;
                    active -= 1;
                }
            }
        }
    }

    if !plan.stitch_reversed(num_segs, n, out) {
        walk_slab_u16_1l(slab, ll, tt, orig_ptr, out);
    }
}

// ---------------------------------------------------------------------------
// 4. Consumer B: L2-Resident Hot-Core Selective `LF^2` (`hotcore_lf2`) & `full_lf2`
// ---------------------------------------------------------------------------

/// Selective 2-step `LF^2` table restricted strictly to one contiguous window `H = [start, end)`.
///
/// Each `u64` entry for row `x = start + delta`:
/// - bits `0..8`:   `b0 = L[x]`
/// - bits `8..16`:  `b1 = L[LF(x)]` (valid iff bit 16 == 0)
/// - bit  `16`:     `LF2_SINGLE_BIT` (1 if `LF(x)` is a segment stop, so only 1 step is taken)
/// - bits `17..41`: `next_row` (`LF(x)` if single-step, else `LF(LF(x))`)
pub struct HotCoreLf2Table {
    pub start: usize,
    pub end: usize,
    pub entries: Vec<u64>,
}

impl HotCoreLf2Table {
    /// Build `hot_lf2` for 1-lane walk (no segment stops; caller handles final odd byte `k == 0`).
    pub fn build_1l(tt: &[u32], start: usize, end: usize, out: &mut Vec<u64>) {
        let len = end - start;
        out.clear();
        out.reserve(len);
        for &e0 in &tt[start..end] {
            let b0 = (e0 & 0xff) as u64;
            let p1 = (e0 >> 8) as usize;
            let e1 = tt[p1];
            let b1 = (e1 & 0xff) as u64;
            let p2 = (e1 >> 8) as u64;
            out.push((p2 << 17) | (b1 << 8) | b0);
        }
    }

    /// Build `hot_lf2` for 4-lane segmented walk: sets `LF2_SINGLE_BIT` whenever the
    /// intermediate node `p1 = LF(x)` is a segment stop in `stop_bits`.
    pub fn build_4l(tt: &[u32], start: usize, end: usize, stop_bits: &[u64], out: &mut Vec<u64>) {
        let len = end - start;
        out.clear();
        out.reserve(len);
        for &e0 in &tt[start..end] {
            let b0 = (e0 & 0xff) as u64;
            let p1 = (e0 >> 8) as usize;
            let is_stop = (stop_bits[p1 >> 6] & (1u64 << (p1 & 63))) != 0;
            if is_stop {
                out.push(((p1 as u64) << 17) | LF2_SINGLE_BIT | b0);
            } else {
                let e1 = tt[p1];
                let b1 = (e1 & 0xff) as u64;
                let p2 = (e1 >> 8) as u64;
                out.push((p2 << 17) | (b1 << 8) | b0);
            }
        }
    }

    pub fn from_1l(tt: &[u32], start: usize, end: usize) -> Self {
        let mut entries = Vec::new();
        Self::build_1l(tt, start, end, &mut entries);
        Self {
            start,
            end,
            entries,
        }
    }

    pub fn from_4l(tt: &[u32], start: usize, end: usize, stop_bits: &[u64]) -> Self {
        let mut entries = Vec::new();
        Self::build_4l(tt, start, end, stop_bits, &mut entries);
        Self {
            start,
            end,
            entries,
        }
    }

    pub fn extra_bytes(&self) -> usize {
        self.entries.len() * std::mem::size_of::<u64>()
    }
}

pub fn walk_hotcore_lf2_1l(tt: &[u32], hot: &HotCoreLf2Table, orig_ptr: u32, out: &mut Vec<u8>) {
    let n = tt.len();
    out.clear();
    if n == 0 {
        return;
    }
    out.resize(n, 0);
    let start = hot.start;
    let width = hot.end - hot.start;
    let entries = &hot.entries;

    let mut p = orig_ptr as usize;
    let mut k = n;
    while k >= 2 {
        let off = p.wrapping_sub(start);
        if off < width {
            let h = entries[off];
            out[k - 1] = h as u8;
            if (h & LF2_SINGLE_BIT) == 0 {
                out[k - 2] = (h >> 8) as u8;
                p = (h >> 17) as usize;
                k -= 2;
            } else {
                p = (h >> 17) as usize;
                k -= 1;
            }
        } else {
            let e = tt[p];
            out[k - 1] = e as u8;
            p = (e >> 8) as usize;
            k -= 1;
        }
    }
    if k == 1 {
        out[0] = tt[p] as u8;
    }
}

/// 4-lane segmented walk using `HotCoreLf2Table` built against `plan.stop_bits`.
/// NOTE: caller must have already called `plan.prepare(n, orig_ptr)` and built `hot` against
/// `plan.stop_bits` (so prebuilt timing separates build from walk cleanly).
pub fn walk_hotcore_lf2_4l_prepared(
    tt: &[u32],
    hot: &HotCoreLf2Table,
    orig_ptr: u32,
    num_segs: usize,
    plan: &mut SegmentPlan,
    out: &mut Vec<u8>,
) {
    let n = tt.len();
    if n < MIN_SEG_N {
        walk_hotcore_lf2_1l(tt, hot, orig_ptr, out);
        return;
    }
    for buf in &mut plan.seg_bufs[..num_segs] {
        buf.clear();
    }

    let start = hot.start;
    let width = hot.end - hot.start;
    let entries = &hot.entries;

    let mut next_to_launch = 0usize;
    let mut active_seg = [usize::MAX; LANES];
    let mut pos = [0usize; LANES];
    let mut active = 0usize;

    for lane in 0..LANES {
        if next_to_launch < num_segs {
            active_seg[lane] = next_to_launch;
            pos[lane] = plan.starts[next_to_launch] as usize;
            next_to_launch += 1;
            active += 1;
        }
    }

    #[inline(always)]
    fn step_lane(
        p: usize,
        start: usize,
        width: usize,
        entries: &[u64],
        tt: &[u32],
        buf: &mut Vec<u8>,
    ) -> usize {
        let off = p.wrapping_sub(start);
        if off < width {
            let h = entries[off];
            buf.push(h as u8);
            if (h & LF2_SINGLE_BIT) == 0 {
                buf.push((h >> 8) as u8);
            }
            (h >> 17) as usize
        } else {
            let e = tt[p];
            buf.push(e as u8);
            (e >> 8) as usize
        }
    }

    while active > 0 {
        if active == LANES {
            let (mut p0, mut p1, mut p2, mut p3) = (pos[0], pos[1], pos[2], pos[3]);
            let (s0, s1, s2, s3) = (active_seg[0], active_seg[1], active_seg[2], active_seg[3]);
            loop {
                p0 = step_lane(p0, start, width, entries, tt, &mut plan.seg_bufs[s0]);
                p1 = step_lane(p1, start, width, entries, tt, &mut plan.seg_bufs[s1]);
                p2 = step_lane(p2, start, width, entries, tt, &mut plan.seg_bufs[s2]);
                p3 = step_lane(p3, start, width, entries, tt, &mut plan.seg_bufs[s3]);
                let st0 = (plan.stop_bits[p0 >> 6] >> (p0 & 63)) & 1;
                let st1 = (plan.stop_bits[p1 >> 6] >> (p1 & 63)) & 1;
                let st2 = (plan.stop_bits[p2 >> 6] >> (p2 & 63)) & 1;
                let st3 = (plan.stop_bits[p3 >> 6] >> (p3 & 63)) & 1;
                if (st0 | st1 | st2 | st3) != 0 {
                    pos = [p0, p1, p2, p3];
                    break;
                }
            }
            for lane in 0..LANES {
                if plan.is_stop(pos[lane]) {
                    let s = active_seg[lane];
                    plan.next_seg[s] = plan.find_seg(pos[lane] as u32);
                    if next_to_launch < num_segs {
                        active_seg[lane] = next_to_launch;
                        pos[lane] = plan.starts[next_to_launch] as usize;
                        next_to_launch += 1;
                    } else {
                        active_seg[lane] = usize::MAX;
                        active -= 1;
                    }
                }
            }
        } else {
            for lane in 0..LANES {
                let s = active_seg[lane];
                if s == usize::MAX {
                    continue;
                }
                let np = step_lane(pos[lane], start, width, entries, tt, &mut plan.seg_bufs[s]);
                pos[lane] = np;
                if plan.is_stop(np) {
                    plan.next_seg[s] = plan.find_seg(np as u32);
                    active_seg[lane] = usize::MAX;
                    active -= 1;
                }
            }
        }
    }

    if !plan.stitch_reversed(num_segs, n, out) {
        walk_hotcore_lf2_1l(tt, hot, orig_ptr, out);
    }
}

/// Full-block `LF^2` 4-lane walk (no range check needed, `8n` B table).
pub fn walk_full_lf2_4l_prepared(
    tt: &[u32],
    entries: &[u64],
    orig_ptr: u32,
    num_segs: usize,
    plan: &mut SegmentPlan,
    out: &mut Vec<u8>,
) {
    let n = tt.len();
    if n < MIN_SEG_N {
        let hot = HotCoreLf2Table {
            start: 0,
            end: n,
            entries: entries.to_vec(),
        };
        walk_hotcore_lf2_1l(tt, &hot, orig_ptr, out);
        return;
    }
    for buf in &mut plan.seg_bufs[..num_segs] {
        buf.clear();
    }

    let mut next_to_launch = 0usize;
    let mut active_seg = [usize::MAX; LANES];
    let mut pos = [0usize; LANES];
    let mut active = 0usize;

    for lane in 0..LANES {
        if next_to_launch < num_segs {
            active_seg[lane] = next_to_launch;
            pos[lane] = plan.starts[next_to_launch] as usize;
            next_to_launch += 1;
            active += 1;
        }
    }

    while active > 0 {
        if active == LANES {
            let (mut p0, mut p1, mut p2, mut p3) = (pos[0], pos[1], pos[2], pos[3]);
            let (s0, s1, s2, s3) = (active_seg[0], active_seg[1], active_seg[2], active_seg[3]);
            loop {
                let h0 = entries[p0];
                let h1 = entries[p1];
                let h2 = entries[p2];
                let h3 = entries[p3];
                plan.seg_bufs[s0].push(h0 as u8);
                if (h0 & LF2_SINGLE_BIT) == 0 {
                    plan.seg_bufs[s0].push((h0 >> 8) as u8);
                }
                plan.seg_bufs[s1].push(h1 as u8);
                if (h1 & LF2_SINGLE_BIT) == 0 {
                    plan.seg_bufs[s1].push((h1 >> 8) as u8);
                }
                plan.seg_bufs[s2].push(h2 as u8);
                if (h2 & LF2_SINGLE_BIT) == 0 {
                    plan.seg_bufs[s2].push((h2 >> 8) as u8);
                }
                plan.seg_bufs[s3].push(h3 as u8);
                if (h3 & LF2_SINGLE_BIT) == 0 {
                    plan.seg_bufs[s3].push((h3 >> 8) as u8);
                }
                p0 = (h0 >> 17) as usize;
                p1 = (h1 >> 17) as usize;
                p2 = (h2 >> 17) as usize;
                p3 = (h3 >> 17) as usize;
                let st0 = (plan.stop_bits[p0 >> 6] >> (p0 & 63)) & 1;
                let st1 = (plan.stop_bits[p1 >> 6] >> (p1 & 63)) & 1;
                let st2 = (plan.stop_bits[p2 >> 6] >> (p2 & 63)) & 1;
                let st3 = (plan.stop_bits[p3 >> 6] >> (p3 & 63)) & 1;
                if (st0 | st1 | st2 | st3) != 0 {
                    pos = [p0, p1, p2, p3];
                    break;
                }
            }
            for lane in 0..LANES {
                if plan.is_stop(pos[lane]) {
                    let s = active_seg[lane];
                    plan.next_seg[s] = plan.find_seg(pos[lane] as u32);
                    if next_to_launch < num_segs {
                        active_seg[lane] = next_to_launch;
                        pos[lane] = plan.starts[next_to_launch] as usize;
                        next_to_launch += 1;
                    } else {
                        active_seg[lane] = usize::MAX;
                        active -= 1;
                    }
                }
            }
        } else {
            for lane in 0..LANES {
                let s = active_seg[lane];
                if s == usize::MAX {
                    continue;
                }
                let h = entries[pos[lane]];
                plan.seg_bufs[s].push(h as u8);
                if (h & LF2_SINGLE_BIT) == 0 {
                    plan.seg_bufs[s].push((h >> 8) as u8);
                }
                let np = (h >> 17) as usize;
                pos[lane] = np;
                if plan.is_stop(np) {
                    plan.next_seg[s] = plan.find_seg(np as u32);
                    active_seg[lane] = usize::MAX;
                    active -= 1;
                }
            }
        }
    }

    if !plan.stitch_reversed(num_segs, n, out) {
        let hot = HotCoreLf2Table {
            start: 0,
            end: n,
            entries: entries.to_vec(),
        };
        walk_hotcore_lf2_1l(tt, &hot, orig_ptr, out);
    }
}

// ---------------------------------------------------------------------------
// 5. Convenience end-to-end paid helpers (charging discovery + selection + build + walk)
// ---------------------------------------------------------------------------

/// Compute width-capped (`<= 65,535`) `alpha_split_dp` cuts directly from `runs` & `counts`.
pub fn select_slab_u16_dp_cuts(runs: &[Run], counts: &[u32; 256], n: usize) -> Vec<u32> {
    let grid = CoarseAtomGrid::alphabet_split(counts, 32_768);
    let mat = build_transition_matrix_from_runs(runs, counts, &grid);
    // Pure in-slab maximization under hard width cap <= 65,535 (small tie-break gamma = 1,
    // lambda = n so maximizing in-slab transitions dominates within the 65,535-row budget).
    let sol = solve_coarse_dp(
        &grid,
        &mat,
        1,
        0,
        (n as i128).max(1),
        Some(SLAB_U16_MAX_WIDTH),
    );
    sol.cuts
}

/// Compute exact fixed-width hot-core window `(start, end)` from `runs` & `counts`.
pub fn select_hotcore_window(
    runs: &[Run],
    counts: &[u32; 256],
    target_width: u32,
    maximize: bool,
) -> (usize, usize) {
    let grid = CoarseAtomGrid::alphabet_split(counts, 16_384);
    let mat = build_transition_matrix_from_runs(runs, counts, &grid);
    let cw = select_fixed_width_core(&grid, &mat, target_width, maximize);
    (cw.start as usize, cw.end as usize)
}
