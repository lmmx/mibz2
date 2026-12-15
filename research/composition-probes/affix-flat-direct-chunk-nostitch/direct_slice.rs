//! Direct-Slice-in-Scratch Zero-Stitch Touring (`DirectSlice`):
//! - 8-lane absorbing-sentinel decoupled `Q`-step stack-batch traversal (`<= 2 KiB` stack batch,
//!   0 B tour tape, 0 B lane slabs, 0 B tail buffer).
//! - Spells ONE lane at a time directly into continuous recycled variable-fill slices inside the
//!   block's staging buffer (`s.ll`), keeping only 1 write stream hot in L1d during spelling
//!   (eliminating L1d contention with `inline16`) and eliminating `lanes::walk`'s 4 KiB slab copy,
//!   chunk permutation, and backward tail shift.
//! - Consumes recorded cycle-ordered spans in a single streaming AVX2 `rle::unrle` + 64 KiB
//!   L2-tiled PCLMULQDQ CRC32 pass directly into the final output buffer (`out`), using the
//!   Exact RLE1 Synchronization Boundary theorem (`rem[k-2] != rem[k-1] && rem[k-1] != rem[k]`).
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::endpoint::affix_flat::{affix_base, AFFIX_LONG_BIT};
use super::{long_word, INLINE, LONG};
use crate::{ErrorKind, Kernels};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

/// Default number of anchors sampled per block.
pub(crate) const ANCHORS: usize = 64;
/// Active lanes walking in parallel (matches 8-lane absorbing-sentinel peak MLP).
const LANES: usize = 8;
/// Default stack-batch quantum (`8 * 64 * 2 B = 1,024 B`, 100% L1d-resident).
pub(crate) const DEFAULT_Q: usize = 64;
/// Default continuous bump-slice size inside `stage` (`8 KiB`; at most 8 open slices = 64 KiB slack).
pub(crate) const DEFAULT_SLICE: usize = 8 * 1024;
/// CRC32 L2 tiling stride (matches `src/rle.rs`).
const CRC_TILE: usize = 64 * 1024;

// Telemetry counters
static DS_TOURS: AtomicUsize = AtomicUsize::new(0);
static DS_VISITS: AtomicUsize = AtomicUsize::new(0);
static DS_SPANS: AtomicU64 = AtomicU64::new(0);
static DS_PEAK_STAGE_CAP: AtomicUsize = AtomicUsize::new(0);
static DS_PEAK_SLACK: AtomicUsize = AtomicUsize::new(0);
static DS_RLE_STRADDLES: AtomicU64 = AtomicU64::new(0);
static DS_FALLBACKS: AtomicUsize = AtomicUsize::new(0);

pub fn reset_stats() {
    DS_TOURS.store(0, Relaxed);
    DS_VISITS.store(0, Relaxed);
    DS_SPANS.store(0, Relaxed);
    DS_PEAK_STAGE_CAP.store(0, Relaxed);
    DS_PEAK_SLACK.store(0, Relaxed);
    DS_RLE_STRADDLES.store(0, Relaxed);
    DS_FALLBACKS.store(0, Relaxed);
}

pub fn stats() -> [u64; 7] {
    [
        DS_TOURS.load(Relaxed) as u64,
        DS_VISITS.load(Relaxed) as u64,
        DS_SPANS.load(Relaxed),
        DS_PEAK_STAGE_CAP.load(Relaxed) as u64,
        DS_PEAK_SLACK.load(Relaxed) as u64,
        DS_RLE_STRADDLES.load(Relaxed),
        DS_FALLBACKS.load(Relaxed) as u64,
    ]
}

const NO_SPAN: u32 = u32::MAX;

/// Compact per-worker span plan (`~3 KiB` retained; 0 B tour tape, 0 B lane slabs, 0 B tails).
#[derive(Default)]
pub(crate) struct SpanPlan {
    /// Linked list head/tail span index for each segment `0..N`.
    seg_head: Vec<u32>,
    seg_tail: Vec<u32>,
    /// Per-span byte range `[start, end)` inside `stage`, plus next span index in segment.
    starts: Vec<u32>,
    ends: Vec<u32>,
    nexts: Vec<u32>,
    /// Cycle order of segments (`order[0] == 0`).
    order: Vec<u16>,
    /// Whether the last `invert_runs` populated valid cycle-ordered spans in `stage`.
    pub(crate) active: bool,
}

impl SpanPlan {
    pub(crate) fn clear(&mut self) {
        self.active = false;
        self.starts.clear();
        self.ends.clear();
        self.nexts.clear();
        self.order.clear();
    }

    pub(crate) fn retained_bytes(&self) -> usize {
        (self.seg_head.capacity()
            + self.seg_tail.capacity()
            + self.starts.capacity()
            + self.ends.capacity()
            + self.nexts.capacity())
            * 4
            + self.order.capacity() * 2
    }

    #[inline(always)]
    fn push_span(&mut self, seg: usize, start: usize, end: usize) {
        if end <= start {
            return;
        }
        let idx = self.starts.len() as u32;
        self.starts.push(start as u32);
        self.ends.push(end as u32);
        self.nexts.push(NO_SPAN);
        let tail = self.seg_tail[seg];
        if tail == NO_SPAN {
            self.seg_head[seg] = idx;
        } else {
            self.nexts[tail as usize] = idx;
        }
        self.seg_tail[seg] = idx;
    }

    /// Execute the DirectSlice 8-lane absorbing-sentinel decoupled walk directly into `stage`.
    /// Returns `true` if the walk succeeded and populated `self` + `stage` with exact spans summing
    /// to `n` bytes; returns `false` on ineligible/malformed graphs so caller falls back cleanly.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_walk<
        const AFFIX: bool,
        const N: usize,
        const Q: usize,
        const SLICE: usize,
    >(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        stage: &mut Vec<u8>,
    ) -> bool {
        self.active = false;
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }

        self.starts.clear();
        self.ends.clear();
        self.nexts.clear();
        self.order.clear();
        if self.seg_head.len() != N {
            self.seg_head.resize(N, NO_SPAN);
            self.seg_tail.resize(N, NO_SPAN);
        } else {
            self.seg_head.fill(NO_SPAN);
            self.seg_tail.fill(NO_SPAN);
        }

        // Pre-size `stage` once to hold `n` bytes + at most `LANES` active open slices + guard.
        // On Wikidata `s.ll` is already ~900 KiB per worker; this adds <= 68 KiB peak slack.
        let init_need = n + LANES * SLICE + 4096 + INLINE;
        if stage.len() < init_need {
            stage.resize(init_need, 0);
        }

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        let ok = self.run::<AFFIX, N, Q, SLICE>(
            links, &initial, root, bits, stop, slots, widths, spelling, n, stage,
        );

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }

        if ok {
            self.active = true;
            DS_TOURS.fetch_add(1, Relaxed);
            DS_VISITS.fetch_add(m, Relaxed);
            DS_SPANS.fetch_add(self.starts.len() as u64, Relaxed);
            DS_PEAK_STAGE_CAP.fetch_max(stage.capacity(), Relaxed);
        } else {
            DS_FALLBACKS.fetch_add(1, Relaxed);
        }
        ok
    }

    #[cold]
    #[inline(never)]
    fn alloc_slice(
        &mut self,
        part: usize,
        seg_start: usize,
        cur: usize,
        bump: &mut usize,
        alloc: usize,
        max_stage: usize,
        stage: &mut Vec<u8>,
    ) -> Option<(usize, usize)> {
        self.push_span(part, seg_start, cur);
        let new_start = *bump;
        let new_lim = new_start + alloc;
        *bump = new_lim;
        if new_lim + INLINE > stage.len() {
            if new_lim + INLINE > max_stage {
                return None;
            }
            let target = new_lim + alloc + INLINE;
            if target > stage.capacity() {
                stage.reserve_exact(target - stage.len());
            }
            stage.resize(target, 0);
        }
        Some((new_start, new_lim))
    }

    /// DirectSlice v2 (Rescue B): padded L1-resident epoch batch (`Q=512..1024`, zero 4K-alias
    /// conflict misses), register-hoisted `&mut [u8]` inner spelling loop with cold outlined
    /// slice allocation, coarse slices (`16..32 KiB`), and `reserve_exact` stage sizing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_walk_v2<
        const N: usize,
        const Q: usize,
        const Q_PAD: usize,
        const SLICE: usize,
    >(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        stage: &mut Vec<u8>,
    ) -> bool {
        self.active = false;
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }

        self.starts.clear();
        self.ends.clear();
        self.nexts.clear();
        self.order.clear();
        if self.seg_head.len() != N {
            self.seg_head.resize(N, NO_SPAN);
            self.seg_tail.resize(N, NO_SPAN);
        } else {
            self.seg_head.fill(NO_SPAN);
            self.seg_tail.fill(NO_SPAN);
        }

        let init_need = n + LANES * SLICE + 16_384 + INLINE;
        if stage.len() < init_need {
            if init_need > stage.capacity() {
                stage.reserve_exact(init_need - stage.len());
            }
            stage.resize(init_need, 0);
        }

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        let ok = self.run_v2::<N, Q, Q_PAD, SLICE>(
            links, &initial, root, bits, stop, slots, widths, spelling, n, stage,
        );

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }

        if ok {
            self.active = true;
            DS_TOURS.fetch_add(1, Relaxed);
            DS_VISITS.fetch_add(m, Relaxed);
            DS_SPANS.fetch_add(self.starts.len() as u64, Relaxed);
            DS_PEAK_STAGE_CAP.fetch_max(stage.capacity(), Relaxed);
        } else {
            DS_FALLBACKS.fetch_add(1, Relaxed);
        }
        ok
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_v2<const N: usize, const Q: usize, const Q_PAD: usize, const SLICE: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        stage: &mut Vec<u8>,
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        let max_stage = n.saturating_mul(2).saturating_add(LANES * SLICE + 65536);

        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; Q_PAD]; LANES];

        let mut bump = 0usize;
        let mut lane_seg_start = [0usize; LANES];
        let mut lane_cur = [0usize; LANES];
        let mut lane_limit = [0usize; LANES];
        for k in 0..LANES {
            lane_seg_start[k] = bump;
            lane_cur[k] = bump;
            bump += SLICE;
            lane_limit[k] = bump;
        }

        let mut next = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut total_bytes = 0usize;

        while complete < N {
            // Sub-phase 1: Pure branchless 8-lane absorbing-sentinel chase (edges ONLY)
            // into padded stack epoch buffer (zero 4K-alias conflict misses, 0 B heap tape).
            for step in 0..Q {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let Some(&nxt) = links.get((x & mask) as usize) else {
                        return false;
                    };
                    state[lane] = nxt;
                }
            }

            // Sub-phase 2: Spell ONE lane at a time using a local `&mut [u8]` slice borrow
            // (eliminating per-word Vec ptr/len reloads and per-word total_bytes checks).
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let count = if done {
                    batch[lane][..Q]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(Q)
                } else {
                    Q
                };
                taken += count;
                if taken > m || count == 0 {
                    return false;
                }

                let mut seg_start = lane_seg_start[lane];
                let mut cur = lane_cur[lane];
                let mut lim = lane_limit[lane];
                let mut batch_start_cur = cur;
                let codes = &batch[lane][..count];
                let mut dst: &mut [u8] = &mut stage[..lim + INLINE];

                for &code in codes {
                    let w = code as usize;
                    let wl = widths[w];
                    if wl != LONG {
                        if cur + INLINE > lim {
                            total_bytes += cur - batch_start_cur;
                            if total_bytes > n {
                                return false;
                            }
                            let Some((ns, nl)) = self.alloc_slice(
                                part, seg_start, cur, &mut bump, SLICE, max_stage, stage,
                            ) else {
                                return false;
                            };
                            seg_start = ns;
                            cur = ns;
                            lim = nl;
                            batch_start_cur = cur;
                            dst = &mut stage[..lim + INLINE];
                        }
                        dst[cur..cur + INLINE].copy_from_slice(&slots[w]);
                        cur += usize::from(wl);
                    } else {
                        let word = long_word(&slots[w], spelling);
                        let wlen = word.len();
                        if total_bytes + (cur - batch_start_cur) + wlen > n {
                            return false;
                        }
                        if cur + wlen + INLINE > lim {
                            total_bytes += cur - batch_start_cur;
                            let alloc = SLICE.max(wlen + INLINE);
                            let Some((ns, nl)) = self.alloc_slice(
                                part, seg_start, cur, &mut bump, alloc, max_stage, stage,
                            ) else {
                                return false;
                            };
                            seg_start = ns;
                            cur = ns;
                            lim = nl;
                            batch_start_cur = cur;
                            dst = &mut stage[..lim + INLINE];
                        }
                        dst[cur..cur + wlen].copy_from_slice(word);
                        cur += wlen;
                    }
                }
                total_bytes += cur - batch_start_cur;
                if total_bytes > n {
                    return false;
                }

                if done {
                    self.push_span(part, seg_start, cur);
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return false;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                        lane_seg_start[lane] = cur;
                        lane_cur[lane] = cur;
                        lane_limit[lane] = lim;
                    } else {
                        owner[lane] = N;
                        lane_seg_start[lane] = cur;
                        lane_cur[lane] = cur;
                        lane_limit[lane] = lim;
                    }
                } else {
                    lane_seg_start[lane] = seg_start;
                    lane_cur[lane] = cur;
                    lane_limit[lane] = lim;
                }
            }
        }

        if taken != m || total_bytes != n {
            return false;
        }

        let mut visited = [false; N];
        let mut part = 0usize;
        self.order.reserve(N);
        for _ in 0..N {
            if part >= N || visited[part] {
                return false;
            }
            visited[part] = true;
            self.order.push(part as u16);
            part = follower[part];
        }
        if part != 0 {
            return false;
        }
        DS_PEAK_SLACK.fetch_max(bump.saturating_sub(n), Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run<const AFFIX: bool, const N: usize, const Q: usize, const SLICE: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        stage: &mut Vec<u8>,
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        let max_stage = n.saturating_mul(2).saturating_add(LANES * SLICE + 65536);

        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; Q]; LANES];

        // Each active lane owns one continuous slice `[seg_start .. cur .. limit]` directly in `stage`.
        let mut bump = 0usize;
        let mut lane_seg_start = [0usize; LANES];
        let mut lane_cur = [0usize; LANES];
        let mut lane_limit = [0usize; LANES];
        for k in 0..LANES {
            lane_seg_start[k] = bump;
            lane_cur[k] = bump;
            bump += SLICE;
            lane_limit[k] = bump;
        }

        let mut next = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut total_bytes = 0usize;

        while complete < N {
            // Sub-phase 1: Pure branchless 8-lane absorbing-sentinel chase (edges ONLY).
            for step in 0..Q {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let Some(&nxt) = links.get((x & mask) as usize) else {
                        return false;
                    };
                    state[lane] = nxt;
                }
            }

            // Sub-phase 2: Spell ONE lane at a time directly into `stage[cur..]`.
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let count = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(Q)
                } else {
                    Q
                };
                taken += count;
                if taken > m || count == 0 {
                    return false;
                }

                let mut cur = lane_cur[lane];
                let mut lim = lane_limit[lane];
                let mut seg_start = lane_seg_start[lane];
                let codes = &batch[lane][..count];

                for &code in codes {
                    let w = code as usize;
                    let wl = widths[w];
                    if AFFIX {
                        if wl < AFFIX_LONG_BIT {
                            let wlen = usize::from(wl);
                            if cur + INLINE > lim {
                                self.push_span(part, seg_start, cur);
                                let new_start = bump;
                                let new_lim = bump + SLICE;
                                bump = new_lim;
                                if new_lim + INLINE > stage.len() {
                                    if new_lim + INLINE > max_stage {
                                        return false;
                                    }
                                    stage.resize(new_lim + SLICE + INLINE, 0);
                                }
                                seg_start = new_start;
                                cur = new_start;
                                lim = new_lim;
                            }
                            stage[cur..cur + INLINE].copy_from_slice(&slots[w]);
                            cur += wlen;
                            total_bytes += wlen;
                        } else {
                            let base = affix_base(&slots[w], spelling);
                            let slen = usize::from(wl & 0x7F);
                            let wlen = base.len() + slen;
                            if total_bytes + wlen > n {
                                return false;
                            }
                            if cur + wlen + INLINE > lim {
                                self.push_span(part, seg_start, cur);
                                let alloc = SLICE.max(wlen + INLINE);
                                let new_start = bump;
                                let new_lim = bump + alloc;
                                bump = new_lim;
                                if new_lim + INLINE > stage.len() {
                                    if new_lim + INLINE > max_stage {
                                        return false;
                                    }
                                    stage.resize(new_lim + SLICE + INLINE, 0);
                                }
                                seg_start = new_start;
                                cur = new_start;
                                lim = new_lim;
                            }
                            stage[cur..cur + base.len()].copy_from_slice(base);
                            // Branchless 8-byte suffix copy (safe: INLINE == 16 guard bytes reserved).
                            stage[cur + base.len()..cur + base.len() + 8]
                                .copy_from_slice(&slots[w][8..16]);
                            cur += wlen;
                            total_bytes += wlen;
                        }
                    } else if wl != LONG {
                        let wlen = usize::from(wl);
                        if cur + INLINE > lim {
                            self.push_span(part, seg_start, cur);
                            let new_start = bump;
                            let new_lim = bump + SLICE;
                            bump = new_lim;
                            if new_lim + INLINE > stage.len() {
                                if new_lim + INLINE > max_stage {
                                    return false;
                                }
                                stage.resize(new_lim + SLICE + INLINE, 0);
                            }
                            seg_start = new_start;
                            cur = new_start;
                            lim = new_lim;
                        }
                        stage[cur..cur + INLINE].copy_from_slice(&slots[w]);
                        cur += wlen;
                        total_bytes += wlen;
                    } else {
                        let word = long_word(&slots[w], spelling);
                        let wlen = word.len();
                        if total_bytes + wlen > n {
                            return false;
                        }
                        if cur + wlen + INLINE > lim {
                            self.push_span(part, seg_start, cur);
                            let alloc = SLICE.max(wlen + INLINE);
                            let new_start = bump;
                            let new_lim = bump + alloc;
                            bump = new_lim;
                            if new_lim + INLINE > stage.len() {
                                if new_lim + INLINE > max_stage {
                                    return false;
                                }
                                stage.resize(new_lim + SLICE + INLINE, 0);
                            }
                            seg_start = new_start;
                            cur = new_start;
                            lim = new_lim;
                        }
                        stage[cur..cur + wlen].copy_from_slice(word);
                        cur += wlen;
                        total_bytes += wlen;
                    }
                    if total_bytes > n {
                        return false;
                    }
                }

                if done {
                    // Close segment `part`'s final span and REUSE remaining bytes of this slice
                    // continuously for the next segment assigned to this lane (zero tail slack!).
                    self.push_span(part, seg_start, cur);
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return false;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                        lane_seg_start[lane] = cur;
                        lane_cur[lane] = cur;
                        lane_limit[lane] = lim;
                    } else {
                        owner[lane] = N;
                        lane_seg_start[lane] = cur;
                        lane_cur[lane] = cur;
                        lane_limit[lane] = lim;
                    }
                } else {
                    lane_seg_start[lane] = seg_start;
                    lane_cur[lane] = cur;
                    lane_limit[lane] = lim;
                }
            }
        }

        if taken != m || total_bytes != n {
            return false;
        }

        // Recover exact cycle order of the N segments.
        let mut visited = [false; N];
        let mut part = 0usize;
        self.order.reserve(N);
        for _ in 0..N {
            if part >= N || visited[part] {
                return false;
            }
            visited[part] = true;
            self.order.push(part as u16);
            part = follower[part];
        }
        if part != 0 {
            return false;
        }
        DS_PEAK_SLACK.fetch_max(bump.saturating_sub(n), Relaxed);
        true
    }

    /// Materialize cycle-ordered spans into a contiguous `Vec<u8>` (only used by direct tests
    /// that call `invert_runs` without streaming RLE1).
    pub(crate) fn flatten_into(&self, stage: &[u8], out: &mut Vec<u8>, n: usize) {
        out.clear();
        out.reserve(n);
        for &seg in &self.order {
            let mut idx = self.seg_head[usize::from(seg)];
            while idx != NO_SPAN {
                let s = self.starts[idx as usize] as usize;
                let e = self.ends[idx as usize] as usize;
                out.extend_from_slice(&stage[s..e]);
                idx = self.nexts[idx as usize];
            }
        }
    }

    /// Single-pass streaming AVX2 RLE1 decode + 64 KiB L2-tiled PCLMULQDQ CRC32 over all
    /// cycle-ordered spans in `stage`, appending the final decoded bytes directly into `out`.
    /// Returns the block's exact bzip2 CRC32 (identical to `rle::unrle` + `crc::crc32`),
    /// preserving exact `ErrorKind::RunUnfinished` on truncated 4-byte runs at block end.
    pub(crate) fn unrle_append_with_crc(
        &self,
        stage: &[u8],
        out: &mut Vec<u8>,
        expected_n: usize,
        k: Kernels,
    ) -> Result<u32, ErrorKind> {
        let mut crc_state = !0u32;
        let mut crc_at = out.len();
        if out.capacity() - out.len() < expected_n {
            out.reserve(expected_n);
        }

        let mut carry = [0u8; 16];
        let mut clen = 0usize;

        #[inline(always)]
        fn flush_crc(out: &[u8], crc_state: &mut u32, crc_at: &mut usize, k: Kernels) {
            while out.len() - *crc_at >= CRC_TILE {
                *crc_state =
                    crate::crc::update_with(*crc_state, &out[*crc_at..*crc_at + CRC_TILE], k);
                *crc_at += CRC_TILE;
            }
        }

        // Exact scalar prefix drain while `i < stop_at && i + 4 < slice.len()`.
        #[inline(always)]
        fn drain_scalar(slice: &[u8], stop_at: usize, out: &mut Vec<u8>) -> usize {
            let mut i = 0usize;
            let n = slice.len();
            while i < stop_at && i + 4 < n {
                let c = slice[i];
                if slice[i + 1] == c && slice[i + 2] == c && slice[i + 3] == c {
                    let extra = slice[i + 4];
                    let run = 4 + usize::from(extra);
                    out.resize(out.len() + run, c);
                    i += 5;
                } else {
                    out.push(c);
                    i += 1;
                }
            }
            i
        }

        for &seg in &self.order {
            let mut idx = self.seg_head[usize::from(seg)];
            while idx != NO_SPAN {
                let s0 = self.starts[idx as usize] as usize;
                let s1 = self.ends[idx as usize] as usize;
                idx = self.nexts[idx as usize];
                let slice = &stage[s0..s1];
                if slice.is_empty() {
                    continue;
                }

                // 1. Resolve any `<= 4`-byte boundary carry from preceding span(s).
                let mut pos = 0usize;
                if clen > 0 {
                    let take = slice.len().min(8);
                    carry[clen..clen + take].copy_from_slice(&slice[..take]);
                    let blen = clen + take;
                    let i = drain_scalar(&carry[..blen], clen, out);
                    if i < clen {
                        // Entire `slice` was tiny and still unresolved (<= 4 bytes remain).
                        let rem = blen - i;
                        carry.copy_within(i..blen, 0);
                        clen = rem;
                        continue;
                    }
                    if i > clen {
                        DS_RLE_STRADDLES.fetch_add(1, Relaxed);
                    }
                    pos = i - clen;
                    clen = 0;
                    if pos >= slice.len() {
                        continue;
                    }
                }

                // 2. Process clean interior `rem = &slice[pos..]`.
                let rem = &slice[pos..];
                if rem.len() > 8 {
                    // Exact RLE1 Sync Point Theorem: any `cut` in `2..rem.len()` with
                    // `rem[cut-2] != rem[cut-1] && rem[cut-1] != rem[cut]` cannot be inside
                    // or at the count byte of any 5-byte RLE1 run starting `< cut`.
                    let min_k = rem.len().saturating_sub(32).max(2);
                    let mut cut = 0usize;
                    let mut j = rem.len() - 1;
                    while j >= min_k {
                        if rem[j - 2] != rem[j - 1] && rem[j - 1] != rem[j] {
                            cut = j;
                            break;
                        }
                        j -= 1;
                    }
                    if cut >= 2 {
                        if out.capacity() - out.len() >= cut + 64 {
                            crate::rle::unrle(&rem[..cut], out, k)?;
                        } else {
                            crate::rle::unrle_scalar(&rem[..cut], out, 0)?;
                        }
                        flush_crc(out, &mut crc_state, &mut crc_at, k);
                        let tail = &rem[cut..];
                        let ti = drain_scalar(tail, tail.len(), out);
                        let rlen = tail.len() - ti;
                        carry[..rlen].copy_from_slice(&tail[ti..]);
                        clen = rlen;
                        flush_crc(out, &mut crc_state, &mut crc_at, k);
                        continue;
                    }
                }

                // Short span or trailing long identical-byte run: exact scalar drain + carry.
                let ti = drain_scalar(rem, rem.len(), out);
                let rlen = rem.len() - ti;
                carry[..rlen].copy_from_slice(&rem[ti..]);
                clen = rlen;
                flush_crc(out, &mut crc_state, &mut crc_at, k);
            }
        }

        // 3. Flush final `<= 4` bytes at EOF (catches `ErrorKind::RunUnfinished` identically).
        if clen > 0 {
            crate::rle::unrle_scalar(&carry[..clen], out, 0)?;
        }
        crc_state = crate::crc::update_with(crc_state, &out[crc_at..], k);
        Ok(!crc_state)
    }
}
