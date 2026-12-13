//! Sparse-checkpoint regenerable collective tour (`CpTour`) + reference 96-anchor `Tour`
//! + runtime configuration & per-stage diagnostic telemetry.
//!
//! `#![forbid(unsafe_code)]`; exact byte-for-byte parity on valid and malformed blocks.
//!
//! ## Mechanism (`sparse-checkpoint-regenerable-collective-tour`)
//! - **Pass A (high-MLP zero-tape pure-chase routing):** `KA` lanes (`8` or `12`) chase `N`
//!   absorbing-sentinel anchors over `links` in `Q`-step quantums (`Q in {32, 64, 128}`),
//!   recording ONLY one `u32` edge checkpoint per quantum (~4–40 KiB total vs 2,168 KiB in
//!   96-Vec `Tour`), with zero code-tape writes, zero byte-length table lookups, and zero
//!   per-step branches.
//! - **Pass B (collective cycle-order sequential evaluation):** Linearizes the checkpoints into
//!   exact cycle order (`cp_order: Vec<u32>`) and evaluates `KB = 8` consecutive cycle-order
//!   micro-regions collectively into an L1d stack buffer `batch: [[u16; Q]; 8]` (512 B–2 KiB),
//!   then spells lanes `0..8` back-to-back through ONE monotonic cursor `out[d..]` — zero
//!   4 KiB slabs, zero chunk permutation, zero backward tail shift, and zero `split_at_mut`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

/// Walk modes:
/// 0 = stock `lanes::walk`
/// 1 = reference 96-anchor `Tour` (`parts: Vec<Vec<u16>>`)
/// 2 = `CpTour<64, 8, 8, 64>`
/// 3 = `CpTour<64, 12, 8, 64>`
/// 4 = `CpTour<64, 12, 8, 128>`
/// 5 = `CpTour<96, 12, 8, 32>`
/// 6 = `CpTour<64, 8, 8, 32>`
/// 7 = `CpTour<32, 8, 8, 64>`
pub const WALK_LANES: u8 = 0;
pub const WALK_TOUR96: u8 = 1;
pub const WALK_CP_64_8_64: u8 = 2;
pub const WALK_CP_64_12_64: u8 = 3;
pub const WALK_CP_64_12_128: u8 = 4;
pub const WALK_CP_96_12_32: u8 = 5;
pub const WALK_CP_64_8_32: u8 = 6;
pub const WALK_CP_32_8_64: u8 = 7;

/// Dict / induction modes:
/// 0 = stock `endpoint.rs` (`pairs` + `contents` on short & LONG)
/// 1 = `Flat` (`512 KiB` immediate flat arena)
/// 2 = `ShortNoDedup` (`SD0`: keep LONG DAG + LONG `contents`; skip `pairs`/`contents` on short)
/// 3 = `ShortPairsOnly` (`SD1`: keep LONG DAG + LONG `contents`; keep `pairs` on short, skip `contents`)
pub const DICT_STOCK: u8 = 0;
pub const DICT_FLAT: u8 = 1;
pub const DICT_SHORT_NODEDUP: u8 = 2;
pub const DICT_SHORT_PAIRS: u8 = 3;

static WALK_MODE: AtomicU8 = AtomicU8::new(WALK_LANES);
static DICT_MODE: AtomicU8 = AtomicU8::new(DICT_STOCK);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK_USED: AtomicUsize = AtomicUsize::new(0);

// Diagnostic accumulators (populated only under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PASSA_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PASSB_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_WAIT_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CHECKPOINTS: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_CHECKPOINTS: AtomicUsize = AtomicUsize::new(0);

pub fn configure(dict_mode: u8, walk_mode: u8) {
    DICT_MODE.store(dict_mode, Relaxed);
    WALK_MODE.store(walk_mode, Relaxed);
    for v in [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_SPELLING_USED,
        &DIAG_SUM_SPELLING_USED,
        &DIAG_SUM_CHECKPOINTS,
        &DIAG_MAX_CHECKPOINTS,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_PASSA_NS,
        &DIAG_PASSB_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_MAGIC_WAIT_NS,
    ] {
        v.store(0, Relaxed);
    }
}

#[inline(always)]
pub fn dict_mode() -> u8 {
    DICT_MODE.load(Relaxed)
}

#[inline(always)]
pub fn walk_mode() -> u8 {
    WALK_MODE.load(Relaxed)
}

#[inline(always)]
pub fn record_open_entry(is_flat: bool) {
    CALLS.fetch_add(1, Relaxed);
    if is_flat {
        FLAT_USED.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(spelling_cap: usize, edges_cap: usize, inline_cap: usize) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
}

#[inline(always)]
pub fn record_lanes_walk() {
    LANES_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback_walk() {
    FALLBACK_WALK_USED.fetch_add(1, Relaxed);
}

pub fn stats() -> [usize; 11] {
    [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_dict(codes: usize, spelling_used: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_MAX_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used, Relaxed);
}

pub fn read_thread_schedstat() -> (u64, u64, u64) {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let slices = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait, slices)
}

pub fn record_thread_exit(role: u8, start: (u64, u64, u64)) {
    let end = read_thread_schedstat();
    let dr = end.0.saturating_sub(start.0);
    let dw = end.1.saturating_sub(start.1);
    match role {
        0 => {
            DIAG_SCANNER_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_SCANNER_WAIT_NS.fetch_add(dw, Relaxed);
        }
        1 => {
            DIAG_WORKER_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_WORKER_WAIT_NS.fetch_add(dw, Relaxed);
        }
        _ => {
            DIAG_MAGIC_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_MAGIC_WAIT_NS.fetch_add(dw, Relaxed);
        }
    }
}

pub fn diag_stats() -> [u64; 18] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_PASSA_NS.load(Relaxed),
        DIAG_PASSB_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAGIC_WAIT_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_MAX_SPELLING_USED.load(Relaxed) as u64,
        DIAG_SUM_SPELLING_USED.load(Relaxed) as u64,
        DIAG_SUM_CHECKPOINTS.load(Relaxed) as u64,
        DIAG_MAX_CHECKPOINTS.load(Relaxed) as u64,
    ]
}

#[derive(Default)]
pub(super) struct Arena {
    // Used ONLY by reference WALK_TOUR96
    parts: Vec<Vec<u16>>,
    // Used ONLY by WALK_CP_* (strictly L1d-sized sparse checkpoints)
    cp_states: Vec<u32>,
    cp_next: Vec<u16>,
    cp_order: Vec<u32>,
    cp_is_tail: Vec<u8>,
}

impl Arena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        match WALK_MODE.load(Relaxed) {
            WALK_LANES => false,
            WALK_TOUR96 => self.try_tour96::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            WALK_CP_64_8_64 => {
                self.try_cp::<64, 8, 8, 64, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            WALK_CP_64_12_64 => {
                self.try_cp::<64, 12, 8, 64, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            WALK_CP_64_12_128 => {
                self.try_cp::<64, 12, 8, 128, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            WALK_CP_96_12_32 => {
                self.try_cp::<96, 12, 8, 32, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            WALK_CP_64_8_32 => {
                self.try_cp::<64, 8, 8, 32, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            WALK_CP_32_8_64 => {
                self.try_cp::<32, 8, 8, 64, FLAT_LONG>(links, root, bits, slots, widths, long, size, out)
            }
            _ => false,
        }
    }

    // -----------------------------------------------------------------------
    // Invention 1: Sparse-Checkpoint Regenerable Collective Tour (`CpTour`)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn try_cp<
        const N: usize,
        const KA: usize,
        const KB: usize,
        const Q: usize,
        const FLAT_LONG: bool,
    >(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        // Max checkpoints must fit in u16 linked-list indices
        if m / Q + N + 2 >= u16::MAX as usize {
            return false;
        }

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        #[cfg(diag)]
        let ta = std::time::Instant::now();
        let routed = self.cp_pass_a::<N, KA, Q>(links, &initial, root, bits, stop);
        #[cfg(diag)]
        let pa_ns = ta.elapsed().as_nanos() as u64;

        let ok = if routed {
            #[cfg(diag)]
            let tb = std::time::Instant::now();
            let spelled =
                self.cp_pass_b::<KB, Q, FLAT_LONG>(links, bits, stop, slots, widths, long, n, out);
            #[cfg(diag)]
            {
                DIAG_PASSA_NS.fetch_add(pa_ns, Relaxed);
                DIAG_PASSB_NS.fetch_add(tb.elapsed().as_nanos() as u64, Relaxed);
                let ncp = self.cp_order.len();
                DIAG_SUM_CHECKPOINTS.fetch_add(ncp, Relaxed);
                DIAG_MAX_CHECKPOINTS.fetch_max(ncp, Relaxed);
            }
            spelled
        } else {
            false
        };

        // Always restore links before returning (exactness on fallback).
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if !ok {
            out.clear();
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let cap_bytes = self.cp_states.capacity() * 4
            + self.cp_next.capacity() * 2
            + self.cp_order.capacity() * 4
            + self.cp_is_tail.capacity();
        PEAK_TOUR_CAP.fetch_max(cap_bytes, Relaxed);
        true
    }

    #[inline(never)]
    fn cp_pass_a<const N: usize, const KA: usize, const Q: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        self.cp_states.clear();
        self.cp_next.clear();

        let mut head = [u16::MAX; N];
        let mut tail = [u16::MAX; N];
        let mut follower = [N; N];
        let mut owner: [usize; KA] = std::array::from_fn(|k| k);
        let mut state: [u32; KA] = std::array::from_fn(|k| initial[k]);
        let mut next_seg = KA;
        let mut complete = 0usize;
        let mut full_steps = 0usize;
        let max_nodes = m / Q + N + 2;

        while complete < N {
            // Record starting edge for every active lane (1 u32 per Q steps)
            for lane in 0..KA {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let idx = self.cp_states.len();
                if idx >= max_nodes {
                    return false;
                }
                self.cp_states.push(state[lane]);
                self.cp_next.push(u16::MAX);
                let idx16 = idx as u16;
                if head[part] == u16::MAX {
                    head[part] = idx16;
                } else {
                    self.cp_next[tail[part] as usize] = idx16;
                }
                tail[part] = idx16;
            }

            // Pure high-MLP branch-free chase: ZERO batch writes, ZERO dict/table loads
            for _ in 0..Q {
                for lane in 0..KA {
                    let Some(&nxt) = links.get((state[lane] & mask) as usize) else {
                        return false;
                    };
                    state[lane] = nxt;
                }
            }

            // Inspect endpoints
            for lane in 0..KA {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                if (state[lane] >> bits) == stop {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return false;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next_seg < N {
                        owner[lane] = next_seg;
                        state[lane] = initial[next_seg];
                        next_seg += 1;
                    } else {
                        owner[lane] = N;
                    }
                } else {
                    full_steps += Q;
                    if full_steps > m {
                        return false;
                    }
                }
            }
        }

        // Verify single N-cycle and linearize checkpoints in exact cycle order
        let mut path = [0usize; N];
        let mut visited = [false; N];
        let mut part = 0usize;
        for slot in &mut path {
            if part >= N || visited[part] {
                return false;
            }
            visited[part] = true;
            *slot = part;
            part = follower[part];
        }
        if part != 0 {
            return false;
        }

        self.cp_order.clear();
        self.cp_is_tail.clear();
        self.cp_order.reserve(self.cp_states.len());
        self.cp_is_tail.reserve(self.cp_states.len());
        for &seg in &path {
            let mut cur = head[seg];
            while cur != u16::MAX {
                let c = cur as usize;
                let nxt = self.cp_next[c];
                self.cp_order.push(self.cp_states[c]);
                self.cp_is_tail.push(u8::from(nxt == u16::MAX));
                cur = nxt;
            }
        }
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn cp_pass_b<const KB: usize, const Q: usize, const FLAT_LONG: bool>(
        &self,
        links: &[u32],
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        let stop16 = stop as u16;
        let total_cp = self.cp_order.len();

        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let mut total_steps = 0usize;
        let mut batch = [[0u16; Q]; KB];

        let mut g = 0usize;
        while g + KB <= total_cp {
            let mut s: [u32; KB] = std::array::from_fn(|k| self.cp_order[g + k]);
            for step in 0..Q {
                for lane in 0..KB {
                    let x = s[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let Some(&nxt) = links.get((x & mask) as usize) else {
                        return false;
                    };
                    s[lane] = nxt;
                }
            }
            for lane in 0..KB {
                let slice: &[u16] = if self.cp_is_tail[g + lane] == 0 {
                    &batch[lane]
                } else {
                    let len = batch[lane]
                        .iter()
                        .position(|&c| c == stop16)
                        .unwrap_or(Q);
                    &batch[lane][..len]
                };
                total_steps += slice.len();
                if total_steps > m {
                    return false;
                }
                if !spell_slice::<FLAT_LONG>(slice, slots, widths, long, n, out, &mut d) {
                    return false;
                }
            }
            g += KB;
        }

        // Remaining < KB checkpoints at the very end of the block
        for idx in g..total_cp {
            let mut x = self.cp_order[idx];
            let is_tail = self.cp_is_tail[idx] != 0;
            let mut len = 0usize;
            for step in 0..Q {
                let code = (x >> bits) as u16;
                if is_tail && code == stop16 {
                    break;
                }
                batch[0][step] = code;
                len = step + 1;
                let Some(&nxt) = links.get((x & mask) as usize) else {
                    return false;
                };
                x = nxt;
            }
            total_steps += len;
            if total_steps > m {
                return false;
            }
            if !spell_slice::<FLAT_LONG>(&batch[0][..len], slots, widths, long, n, out, &mut d) {
                return false;
            }
        }

        if total_steps != m || d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -----------------------------------------------------------------------
    // Reference 96-anchor 8-lane Tour (`WALK_TOUR96`, PR #3072 baseline)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn try_tour96<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        #[cfg(diag)]
        let ta = std::time::Instant::now();
        let Some(order) = self.tour96_route(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let pa_ns = ta.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let tb = std::time::Instant::now();
        if !self.tour96_spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PASSA_NS.fetch_add(pa_ns, Relaxed);
            DIAG_PASSB_NS.fetch_add(tb.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_CAP.fetch_max(total, Relaxed);
        true
    }

    fn tour96_route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; 96]> {
        const N: usize = 96;
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.tour96_run(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn tour96_run(
        &mut self,
        links: &[u32],
        initial: &[u32; 96],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; 96]> {
        const N: usize = 96;
        const LANES: usize = 8;
        const QUANTUM: usize = 32;
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; N];
        let mut visited = [false; N];
        let mut part = 0;
        for x in &mut path {
            if *visited.get(part)? {
                return None;
            }
            visited[part] = true;
            *x = part;
            part = follower[part];
        }
        (part == 0).then_some(path)
    }

    #[inline(never)]
    fn tour96_spell<const FLAT_LONG: bool>(
        &self,
        path: &[usize; 96],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            if !spell_slice::<FLAT_LONG>(&self.parts[fragment], slots, widths, long, n, out, &mut d)
            {
                return false;
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}

#[inline(always)]
fn spell_slice<const FLAT_LONG: bool>(
    words: &[u16],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
    d_ref: &mut usize,
) -> bool {
    let mut d = *d_ref;
    for &word in words {
        let w = word as usize;
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            let extra = usize::from(FLAT_LONG);
            if d + value.len() + extra > n {
                return false;
            }
            out[d..d + value.len()].copy_from_slice(value);
            if FLAT_LONG {
                out[d + value.len()] = slots[w][8];
            }
            d += value.len() + extra;
        } else {
            if d >= n {
                return false;
            }
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    *d_ref = d;
    true
}
