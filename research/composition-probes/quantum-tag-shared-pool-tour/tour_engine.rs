//! Tour engines (`#![forbid(unsafe_code)]`) for `quantum-tag-shared-pool-tour`:
//! - `VecTour` (`arm_ft_ref`): PR #3072 96-`Vec<u16>` reference (`2,168 KiB/worker`)
//! - `PagedU16Tour` (`arm_pt_flat`): single-arena fixed-page `u16` pool (`<= 512 KiB`)
//! - `QuantumTagTour<SELF_DESC15>` (`arm_qt_flatcomp`, `arm_qt_split`, `arm_qt_selfdesc15`):
//!   bit-planed `wide_mask: u32` + `low_bytes[32]` + `hi_bytes[popcnt(wide_mask)]` in a single
//!   fixed-page pool (`<= 512 KiB`) sharing `self.pool` with ephemeral `Flat`, bypassing
//!   `inline16[0..256]` via direct `16 B`/`32 B` literal-span copies.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;

/// Strict static per-worker cap on the shared Tour/Flat pool (`512 KiB`).
pub(super) const POOL_CAP_BYTES: usize = 1 << 19; // 512 KiB

// QuantumTag page geometry: 512 B pages -> 1024 pages = 512 KiB cap.
const QT_PAGE_BYTES: usize = 512;
const QT_MAX_PAGES: usize = POOL_CAP_BYTES / QT_PAGE_BYTES; // 1024

// PagedU16 page geometry: 128 u16s = 256 B pages -> 2048 pages = 512 KiB cap.
const U16_PAGE_CODES: usize = 128;
const U16_PAGE_BYTES: usize = U16_PAGE_CODES * 2;
const U16_MAX_PAGES: usize = POOL_CAP_BYTES / U16_PAGE_BYTES; // 2048

const NO_PAGE: u16 = u16::MAX;

// Lightweight global telemetry (updated once per block, outside hot loops).
static OPEN_CALLS: AtomicUsize = AtomicUsize::new(0);
static TOUR_TAKEN: AtomicUsize = AtomicUsize::new(0);
static TOUR_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static LANES_FALLBACK: AtomicUsize = AtomicUsize::new(0);
static EMIT_FALLBACK: AtomicUsize = AtomicUsize::new(0);
static PEAK_POOL_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_POOL_USED: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static SUM_CODES: AtomicUsize = AtomicUsize::new(0);

// Optional Stage 0 census & Stage 2 diag counters.
static CENSUS_STEPS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LITERAL_STEPS: AtomicU64 = AtomicU64::new(0);
static CENSUS_WIDE_STEPS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_STEPS: AtomicU64 = AtomicU64::new(0);
static CENSUS_LEN16_STEPS: AtomicU64 = AtomicU64::new(0);
static CENSUS_FULL_QUANTA: AtomicU64 = AtomicU64::new(0);
static CENSUS_ZERO_MASK_QUANTA: AtomicU64 = AtomicU64::new(0);
static CENSUS_QT_BYTES: AtomicU64 = AtomicU64::new(0);
static CENSUS_LEN16_CODES: AtomicU64 = AtomicU64::new(0);

static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_ROUTE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SPELL_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

pub fn reset_stats() {
    for v in [
        &OPEN_CALLS,
        &TOUR_TAKEN,
        &TOUR_OVERFLOWS,
        &FLAT_OVERFLOWS,
        &LANES_FALLBACK,
        &EMIT_FALLBACK,
        &PEAK_POOL_CAP,
        &PEAK_POOL_USED,
        &PEAK_SPELLING_CAP,
        &PEAK_SPELLING_USED,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &MAX_CODES,
        &SUM_CODES,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &CENSUS_STEPS,
        &CENSUS_LITERAL_STEPS,
        &CENSUS_WIDE_STEPS,
        &CENSUS_LONG_STEPS,
        &CENSUS_LEN16_STEPS,
        &CENSUS_FULL_QUANTA,
        &CENSUS_ZERO_MASK_QUANTA,
        &CENSUS_QT_BYTES,
        &CENSUS_LEN16_CODES,
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_ROUTE_NS,
        &DIAG_SPELL_NS,
        &DIAG_WALK_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
    ] {
        v.store(0, Relaxed);
    }
}

#[inline(always)]
pub fn record_open_call() {
    OPEN_CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_lanes_fallback() {
    LANES_FALLBACK.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_emit_fallback() {
    EMIT_FALLBACK.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(
    spelling_cap: usize,
    spelling_used: usize,
    edges_cap: usize,
    inline_cap: usize,
    codes: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
    MAX_CODES.fetch_max(codes, Relaxed);
    SUM_CODES.fetch_add(codes, Relaxed);
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn read_thread_schedstat() -> (u64, u64) {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

pub fn record_thread_exit(role: u8, start: (u64, u64)) {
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
        }
    }
}

pub fn stats() -> [usize; 14] {
    [
        &OPEN_CALLS,
        &TOUR_TAKEN,
        &TOUR_OVERFLOWS,
        &FLAT_OVERFLOWS,
        &LANES_FALLBACK,
        &EMIT_FALLBACK,
        &PEAK_POOL_CAP,
        &PEAK_POOL_USED,
        &PEAK_SPELLING_CAP,
        &PEAK_SPELLING_USED,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &MAX_CODES,
        &SUM_CODES,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn census_stats() -> [u64; 9] {
    [
        &CENSUS_STEPS,
        &CENSUS_LITERAL_STEPS,
        &CENSUS_WIDE_STEPS,
        &CENSUS_LONG_STEPS,
        &CENSUS_LEN16_STEPS,
        &CENSUS_FULL_QUANTA,
        &CENSUS_ZERO_MASK_QUANTA,
        &CENSUS_QT_BYTES,
        &CENSUS_LEN16_CODES,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn diag_stats() -> [u64; 11] {
    [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_ROUTE_NS,
        &DIAG_SPELL_NS,
        &DIAG_WALK_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
    ]
    .map(|v| v.load(Relaxed))
}

/// Shared per-worker Tour/Flat arena.
/// - Under `arm_ft_ref`: uses `parts: Vec<Vec<u16>>` (PR #3072 baseline).
/// - Under `arm_pt_flat` / `arm_qt_*`: uses `pool: Vec<u8>` (capped `<= 512 KiB`) + tiny page links.
#[derive(Default)]
pub(super) struct Arena {
    /// Used ONLY by `FT_Ref` (96-Vec reference). Empty (0 B) on all paged/QuantumTag arms.
    parts: Vec<Vec<u16>>,
    /// Single statically bounded disjoint-lifetime pool (`<= 512 KiB + 32 B`).
    /// Shared by ephemeral `Flat` during `Induce` and `QuantumTag`/`PagedU16` during `walk`.
    pool: Vec<u8>,
    /// Page metadata (`<= 2048` entries = `<= 4 KiB`).
    next_page: Vec<u16>,
    page_used: Vec<u16>,
}

impl Arena {
    #[inline(always)]
    pub(super) fn shared_pool_mut(&mut self) -> &mut Vec<u8> {
        &mut self.pool
    }

    pub(super) fn pool_cap_bytes(&self) -> usize {
        let vec_parts = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        let paged = self.pool.capacity()
            + self.next_page.capacity() * 2
            + self.page_used.capacity() * 2;
        vec_parts + paged
    }

    // -------------------------------------------------------------------------
    // 1. Reference 96-Vec<u16> Tour (`FT_Ref`, PR #3072)
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_vec<const FLAT_LONG: bool>(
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
        #[cfg(diag)]
        let t0 = std::time::Instant::now();
        let Some(order) = self.route_vec(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        if !self.spell_vec::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            let t2 = std::time::Instant::now();
            DIAG_ROUTE_NS.fetch_add((t1 - t0).as_nanos() as u64, Relaxed);
            DIAG_SPELL_NS.fetch_add((t2 - t1).as_nanos() as u64, Relaxed);
        }
        TOUR_TAKEN.fetch_add(1, Relaxed);
        let cap = self.pool_cap_bytes();
        let used = self.parts.iter().map(|v| v.len() * 2).sum::<usize>();
        PEAK_POOL_CAP.fetch_max(cap, Relaxed);
        PEAK_POOL_USED.fetch_max(used, Relaxed);
        true
    }

    fn route_vec(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; N]> {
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
        let result = self.run_vec(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run_vec(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; N]> {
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
        trace_cycle(&follower)
    }

    #[inline(never)]
    fn spell_vec<const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            for &word in &self.parts[fragment] {
                let w = word as usize;
                let Some(&len) = widths.get(w) else {
                    return false;
                };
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
                    if d + usize::from(len) > n {
                        return false;
                    }
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // 2. Single-Arena Paged `u16` Tour (`PT_Flat`, <= 512 KiB static cap)
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_paged_u16<const FLAT_LONG: bool>(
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
        #[cfg(diag)]
        let t0 = std::time::Instant::now();
        let Some((order, heads, used_pages)) = self.route_paged_u16(links, root, bits, widths.len())
        else {
            return false;
        };
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        if !self.spell_paged_u16::<FLAT_LONG>(&order, &heads, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            let t2 = std::time::Instant::now();
            DIAG_ROUTE_NS.fetch_add((t1 - t0).as_nanos() as u64, Relaxed);
            DIAG_SPELL_NS.fetch_add((t2 - t1).as_nanos() as u64, Relaxed);
        }
        TOUR_TAKEN.fetch_add(1, Relaxed);
        PEAK_POOL_CAP.fetch_max(self.pool_cap_bytes(), Relaxed);
        PEAK_POOL_USED.fetch_max(used_pages * U16_PAGE_BYTES, Relaxed);
        true
    }

    fn ensure_u16_page(&mut self, page: usize) -> bool {
        if page >= U16_MAX_PAGES {
            TOUR_OVERFLOWS.fetch_add(1, Relaxed);
            return false;
        }
        let need_bytes = (page + 1) * U16_PAGE_BYTES;
        if self.pool.len() < need_bytes {
            let target = (self.pool.len().saturating_mul(2))
                .max(need_bytes)
                .max(64 * 1024)
                .min(POOL_CAP_BYTES);
            self.pool.reserve_exact(target.saturating_sub(self.pool.capacity()));
            self.pool.resize(target, 0);
        }
        if self.next_page.len() <= page {
            let target = (page + 1).max(self.next_page.len() * 2).min(U16_MAX_PAGES);
            self.next_page.resize(target, NO_PAGE);
            self.page_used.resize(target, 0);
        }
        self.next_page[page] = NO_PAGE;
        self.page_used[page] = 0;
        true
    }

    fn route_paged_u16(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<([usize; N], [u16; N], usize)> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_paged_u16(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run_paged_u16(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<([usize; N], [u16; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut heads = [NO_PAGE; N];
        let mut cur_page = [NO_PAGE; LANES];
        let mut cur_off = [0usize; LANES]; // in u16 codes (0..=U16_PAGE_CODES)
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut used_pages = 0usize;
        for lane in 0..LANES {
            if !self.ensure_u16_page(used_pages) {
                return None;
            }
            heads[lane] = used_pages as u16;
            cur_page[lane] = used_pages as u16;
            used_pages += 1;
        }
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
                // Write `len` u16 codes into the current page (always aligned to 32 for full quanta!).
                let mut rem = len;
                let mut src = 0usize;
                while rem > 0 {
                    if cur_off[lane] == U16_PAGE_CODES {
                        let prev = cur_page[lane] as usize;
                        self.page_used[prev] = U16_PAGE_CODES as u16;
                        if !self.ensure_u16_page(used_pages) {
                            return None;
                        }
                        self.next_page[prev] = used_pages as u16;
                        cur_page[lane] = used_pages as u16;
                        cur_off[lane] = 0;
                        used_pages += 1;
                    }
                    let take = rem.min(U16_PAGE_CODES - cur_off[lane]);
                    let pbase = (cur_page[lane] as usize) * U16_PAGE_BYTES + cur_off[lane] * 2;
                    let dst = &mut self.pool[pbase..pbase + take * 2];
                    for (k, &code) in batch[lane][src..src + take].iter().enumerate() {
                        let b = code.to_le_bytes();
                        dst[2 * k] = b[0];
                        dst[2 * k + 1] = b[1];
                    }
                    cur_off[lane] += take;
                    src += take;
                    rem -= take;
                }
                if done {
                    self.page_used[cur_page[lane] as usize] = cur_off[lane] as u16;
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        if !self.ensure_u16_page(used_pages) {
                            return None;
                        }
                        owner[lane] = next;
                        state[lane] = initial[next];
                        heads[next] = used_pages as u16;
                        cur_page[lane] = used_pages as u16;
                        cur_off[lane] = 0;
                        used_pages += 1;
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
        trace_cycle(&follower).map(|order| (order, heads, used_pages))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_paged_u16<const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        heads: &[u16; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            let mut p = heads[fragment];
            while p != NO_PAGE {
                let pi = p as usize;
                let count = usize::from(self.page_used[pi]);
                let base = pi * U16_PAGE_BYTES;
                let bytes = &self.pool[base..base + count * 2];
                for chunk in bytes.chunks_exact(2) {
                    let w = usize::from(u16::from_le_bytes([chunk[0], chunk[1]]));
                    let Some(&len) = widths.get(w) else {
                        return false;
                    };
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
                        if d + usize::from(len) > n {
                            return false;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                p = self.next_page[pi];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // 3. Bit-Planed `QuantumTag` Literal-Coalesced Paged Tour (<= 512 KiB)
    //    Reuses `self.pool` shared with ephemeral `Flat`!
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_quantum_tag<const SELF_DESC15: bool>(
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
        #[cfg(census)]
        {
            let len16_codes = widths.iter().skip(256).filter(|&&l| l == 16).count() as u64;
            CENSUS_LEN16_CODES.fetch_add(len16_codes, Relaxed);
        }
        #[cfg(diag)]
        let t0 = std::time::Instant::now();
        let mut tail_codes = [[0u16; QUANTUM]; N];
        let mut tail_len = [0u8; N];
        let Some((order, heads, used_pages)) =
            self.route_quantum_tag(links, root, bits, widths.len(), &mut tail_codes, &mut tail_len)
        else {
            return false;
        };
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        if !self.spell_quantum_tag::<SELF_DESC15>(
            &order,
            &heads,
            &tail_codes,
            &tail_len,
            slots,
            widths,
            long,
            size,
            out,
        ) {
            return false;
        }
        #[cfg(diag)]
        {
            let t2 = std::time::Instant::now();
            DIAG_ROUTE_NS.fetch_add((t1 - t0).as_nanos() as u64, Relaxed);
            DIAG_SPELL_NS.fetch_add((t2 - t1).as_nanos() as u64, Relaxed);
        }
        TOUR_TAKEN.fetch_add(1, Relaxed);
        PEAK_POOL_CAP.fetch_max(self.pool_cap_bytes(), Relaxed);
        PEAK_POOL_USED.fetch_max(used_pages * QT_PAGE_BYTES, Relaxed);
        true
    }

    #[inline(always)]
    fn ensure_qt_page(&mut self, page: usize) -> bool {
        if page >= QT_MAX_PAGES {
            TOUR_OVERFLOWS.fetch_add(1, Relaxed);
            return false;
        }
        let need_bytes = (page + 1) * QT_PAGE_BYTES;
        if self.pool.len() < need_bytes {
            let target = (self.pool.len().saturating_mul(2))
                .max(need_bytes)
                .max(64 * 1024)
                .min(POOL_CAP_BYTES);
            self.pool.reserve_exact(target.saturating_sub(self.pool.capacity()));
            self.pool.resize(target, 0);
        }
        if self.next_page.len() <= page {
            let target = (page + 1).max(self.next_page.len() * 2).min(QT_MAX_PAGES);
            self.next_page.resize(target, NO_PAGE);
            self.page_used.resize(target, 0);
        }
        self.next_page[page] = NO_PAGE;
        self.page_used[page] = 0;
        true
    }

    fn route_quantum_tag(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
        tail_codes: &mut [[u16; QUANTUM]; N],
        tail_len: &mut [u8; N],
    ) -> Option<([usize; N], [u16; N], usize)> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_quantum_tag(links, &initial, root, bits, stop, tail_codes, tail_len);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_quantum_tag(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        tail_codes: &mut [[u16; QUANTUM]; N],
        tail_len: &mut [u8; N],
    ) -> Option<([usize; N], [u16; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut heads = [NO_PAGE; N];
        let mut cur_page = [NO_PAGE; LANES];
        let mut cur_off = [0usize; LANES]; // byte offset in current 512 B page
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut used_pages = 0usize;
        for lane in 0..LANES {
            if !self.ensure_qt_page(used_pages) {
                return None;
            }
            heads[lane] = used_pages as u16;
            cur_page[lane] = used_pages as u16;
            used_pages += 1;
        }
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
                if len == QUANTUM {
                    // Branchless bit-plane packing of full 32-step quantum:
                    // wide_mask (4 B) + low_bytes (32 B) + compact hi_bytes (h B).
                    let b = &batch[lane];
                    let mut wmask = 0u32;
                    let mut low = [0u8; QUANTUM];
                    let mut hi = [0u8; QUANTUM + 1];
                    let mut h = 0usize;
                    for s in 0..QUANTUM {
                        let c = b[s];
                        low[s] = c as u8;
                        let high = (c >> 8) as u8;
                        let is_wide = usize::from(high != 0);
                        wmask |= (is_wide as u32) << s;
                        hi[h] = high;
                        h += is_wide;
                    }
                    let need = 36 + h;
                    #[cfg(census)]
                    {
                        CENSUS_FULL_QUANTA.fetch_add(1, Relaxed);
                        if wmask == 0 {
                            CENSUS_ZERO_MASK_QUANTA.fetch_add(1, Relaxed);
                        }
                        CENSUS_QT_BYTES.fetch_add(need as u64, Relaxed);
                    }
                    if cur_off[lane] + need > QT_PAGE_BYTES {
                        let prev = cur_page[lane] as usize;
                        self.page_used[prev] = cur_off[lane] as u16;
                        if !self.ensure_qt_page(used_pages) {
                            return None;
                        }
                        self.next_page[prev] = used_pages as u16;
                        cur_page[lane] = used_pages as u16;
                        cur_off[lane] = 0;
                        used_pages += 1;
                    }
                    let pbase = (cur_page[lane] as usize) * QT_PAGE_BYTES + cur_off[lane];
                    let dst = &mut self.pool[pbase..pbase + need];
                    dst[0..4].copy_from_slice(&wmask.to_le_bytes());
                    dst[4..36].copy_from_slice(&low);
                    dst[36..36 + h].copy_from_slice(&hi[..h]);
                    cur_off[lane] += need;
                } else {
                    // Partial final quantum (< 32 steps): stored directly in per-fragment stack tail.
                    tail_codes[part][..len].copy_from_slice(&batch[lane][..len]);
                    tail_len[part] = len as u8;
                }
                if done {
                    self.page_used[cur_page[lane] as usize] = cur_off[lane] as u16;
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        if !self.ensure_qt_page(used_pages) {
                            return None;
                        }
                        owner[lane] = next;
                        state[lane] = initial[next];
                        heads[next] = used_pages as u16;
                        cur_page[lane] = used_pages as u16;
                        cur_off[lane] = 0;
                        used_pages += 1;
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
        trace_cycle(&follower).map(|order| (order, heads, used_pages))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_quantum_tag<const SELF_DESC15: bool>(
        &self,
        path: &[usize; N],
        heads: &[u16; N],
        tail_codes: &[[u16; QUANTUM]; N],
        tail_len: &[u8; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + QUANTUM, 0);
        let mut d = 0usize;
        #[cfg(census)]
        let (mut c_steps, mut c_lit, mut c_wide, mut c_long, mut c_len16) =
            (0u64, 0u64, 0u64, 0u64, 0u64);

        for &fragment in path {
            let mut p = heads[fragment];
            while p != NO_PAGE {
                let pi = p as usize;
                let used = usize::from(self.page_used[pi]);
                let base = pi * QT_PAGE_BYTES;
                let slice = &self.pool[base..base + used];
                let mut off = 0usize;
                while off < used {
                    let wmask = u32::from_le_bytes(slice[off..off + 4].try_into().unwrap());
                    let low_slice = &slice[off + 4..off + 36];
                    let h = wmask.count_ones() as usize;
                    let hi = &slice[off + 36..off + 36 + h];
                    off += 36 + h;
                    #[cfg(census)]
                    {
                        c_steps += 32;
                        c_wide += h as u64;
                        c_lit += (32 - h) as u64;
                    }
                    if wmask == 0 {
                        if d + 32 > n {
                            return false;
                        }
                        out[d..d + 32].copy_from_slice(low_slice);
                        d += 32;
                        continue;
                    }
                    let mut low48 = [0u8; 48];
                    low48[..32].copy_from_slice(low_slice);
                    let mut prev = 0usize;
                    let mut m = wmask;
                    let mut hi_idx = 0usize;
                    while m != 0 {
                        let tz = m.trailing_zeros() as usize;
                        m &= m - 1;
                        let lit_len = tz - prev;
                        if d + lit_len > n {
                            return false;
                        }
                        if lit_len <= 16 {
                            out[d..d + 16].copy_from_slice(&low48[prev..prev + 16]);
                        } else {
                            out[d..d + 32].copy_from_slice(&low48[prev..prev + 32]);
                        }
                        d += lit_len;
                        let w = (usize::from(hi[hi_idx]) << 8) | usize::from(low48[tz]);
                        hi_idx += 1;
                        if SELF_DESC15 {
                            let Some(&slot) = slots.get(w) else {
                                return false;
                            };
                            let len = slot[INLINE - 1];
                            if len == LONG {
                                let value = long_word(&slot, long);
                                #[cfg(census)]
                                {
                                    c_long += 1;
                                    if value.len() == 16 {
                                        c_len16 += 1;
                                    }
                                }
                                if d + value.len() > n {
                                    return false;
                                }
                                out[d..d + value.len()].copy_from_slice(value);
                                d += value.len();
                            } else {
                                let l = usize::from(len);
                                if d + l > n {
                                    return false;
                                }
                                out[d..d + INLINE].copy_from_slice(&slot);
                                d += l;
                            }
                        } else {
                            let Some(&len) = widths.get(w) else {
                                return false;
                            };
                            if len == LONG {
                                #[cfg(census)]
                                {
                                    c_long += 1;
                                }
                                let value = long_word(&slots[w], long);
                                if d + value.len() > n {
                                    return false;
                                }
                                out[d..d + value.len()].copy_from_slice(value);
                                d += value.len();
                            } else {
                                #[cfg(census)]
                                if len == 16 {
                                    c_len16 += 1;
                                }
                                let l = usize::from(len);
                                if d + l > n {
                                    return false;
                                }
                                out[d..d + INLINE].copy_from_slice(&slots[w]);
                                d += l;
                            }
                        }
                        prev = tz + 1;
                    }
                    let tail_lit = 32 - prev;
                    if tail_lit != 0 {
                        if d + tail_lit > n {
                            return false;
                        }
                        if tail_lit <= 16 {
                            out[d..d + 16].copy_from_slice(&low48[prev..prev + 16]);
                        } else {
                            out[d..d + 32].copy_from_slice(&low48[prev..prev + 32]);
                        }
                        d += tail_lit;
                    }
                }
                p = self.next_page[pi];
            }
            // Spell the 0..31 tail codes for this fragment.
            let tlen = usize::from(tail_len[fragment]);
            for &word in &tail_codes[fragment][..tlen] {
                #[cfg(census)]
                {
                    c_steps += 1;
                    if word < 256 {
                        c_lit += 1;
                    } else {
                        c_wide += 1;
                    }
                }
                if word < 256 {
                    if d >= n {
                        return false;
                    }
                    out[d] = word as u8;
                    d += 1;
                } else {
                    let w = usize::from(word);
                    if SELF_DESC15 {
                        let Some(&slot) = slots.get(w) else {
                            return false;
                        };
                        let len = slot[INLINE - 1];
                        if len == LONG {
                            let value = long_word(&slot, long);
                            if d + value.len() > n {
                                return false;
                            }
                            out[d..d + value.len()].copy_from_slice(value);
                            d += value.len();
                        } else {
                            let l = usize::from(len);
                            if d + l > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&slot);
                            d += l;
                        }
                    } else {
                        let Some(&len) = widths.get(w) else {
                            return false;
                        };
                        if len == LONG {
                            let value = long_word(&slots[w], long);
                            if d + value.len() > n {
                                return false;
                            }
                            out[d..d + value.len()].copy_from_slice(value);
                            d += value.len();
                        } else {
                            let l = usize::from(len);
                            if d + l > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += l;
                        }
                    }
                }
            }
        }
        #[cfg(census)]
        {
            CENSUS_STEPS.fetch_add(c_steps, Relaxed);
            CENSUS_LITERAL_STEPS.fetch_add(c_lit, Relaxed);
            CENSUS_WIDE_STEPS.fetch_add(c_wide, Relaxed);
            CENSUS_LONG_STEPS.fetch_add(c_long, Relaxed);
            CENSUS_LEN16_STEPS.fetch_add(c_len16, Relaxed);
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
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
