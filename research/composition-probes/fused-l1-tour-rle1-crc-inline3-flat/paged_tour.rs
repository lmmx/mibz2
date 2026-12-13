//! Zero-ratchet `fallback.tt`-backed paged absorbing-sentinel tour (`PagedArena`)
//! + L1-tiled direct-final fused `Spell -> RLE1 -> CRC32`
//! + baseline 96-`Vec<u16>` tour (`BaselineArena`) for matched comparison.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use crate::Kernels;
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;

/// Page size in `u16` codes: `512` codes = `256` `u32` words = `1 KiB`.
/// Because `512 = 16 * QUANTUM`, no full or final `<= 32`-code push ever splits across pages.
const PAGE_CODES: usize = 512;
const PAGE_U32: usize = PAGE_CODES / 2;
const NO_PAGE: u32 = u32::MAX;

/// L1-resident tile target for fused `Spell -> RLE1 -> CRC32` (16 KiB fits half of 32 KiB L1d).
const TILE_TARGET: usize = 16 * 1024;

// Mode IDs:
// 0 = C      (stock Open + stock 4-lane lanes::walk + stock RLE1/CRC)
// 1 = FT     (baseline 512 KiB Flat + 96-Vec<u16> Tour + stock RLE1/CRC)
// 2 = PT     (stock Open + fallback.tt-backed PagedTour + stock RLE1/CRC)
// 3 = T_L1   (stock Open + fallback.tt-backed PagedTour + L1-tiled fused RLE1+CRC)
// 4 = IF_PT  (Inline3-CompactFlat + fallback.tt-backed PagedTour + stock RLE1/CRC)
// 5 = IFT_L1 (Inline3-CompactFlat + fallback.tt-backed PagedTour + L1-tiled fused RLE1+CRC)
pub const MODE_C: u8 = 0;
pub const MODE_FT: u8 = 1;
pub const MODE_PT: u8 = 2;
pub const MODE_T_L1: u8 = 3;
pub const MODE_IF_PT: u8 = 4;
pub const MODE_IFT_L1: u8 = 5;

static MODE: AtomicU8 = AtomicU8::new(MODE_C);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static INLINE3_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static FUSED_TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_EXTRA_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_PAGED_LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_FLAT_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK_USED: AtomicUsize = AtomicUsize::new(0);

// Diagnostic-only accumulators (active under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_ROUTE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SPELL_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_RLE_CRC_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_MAX_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_SPELLING_USED: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_SPELLING_USED: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_SCRATCH_USED: AtomicU64 = AtomicU64::new(0);
static DIAG_PUTS_TOTAL: AtomicU64 = AtomicU64::new(0);
static DIAG_PUTS_INLINE3: AtomicU64 = AtomicU64::new(0);
static DIAG_LONG_SEALS: AtomicU64 = AtomicU64::new(0);
static DIAG_LONG_DEDUP_HITS: AtomicU64 = AtomicU64::new(0);
static DIAG_TILES_CLEAN: AtomicU64 = AtomicU64::new(0);
static DIAG_TILES_RLE_HIT: AtomicU64 = AtomicU64::new(0);
static DIAG_TILES_BOUNDARY_HIT: AtomicU64 = AtomicU64::new(0);

pub fn configure(mode: u8) {
    MODE.store(mode, Relaxed);
    for v in [
        &CALLS,
        &FLAT_USED,
        &INLINE3_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &FUSED_TOURS,
        &VISITS,
        &PEAK_TOUR_EXTRA_CAP,
        &PEAK_PAGED_LIVE_BYTES,
        &PEAK_FLAT_SCRATCH_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_ROUTE_NS,
        &DIAG_SPELL_NS,
        &DIAG_RLE_CRC_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_SPELLING_USED,
        &DIAG_SUM_SPELLING_USED,
        &DIAG_MAX_SCRATCH_USED,
        &DIAG_PUTS_TOTAL,
        &DIAG_PUTS_INLINE3,
        &DIAG_LONG_SEALS,
        &DIAG_LONG_DEDUP_HITS,
        &DIAG_TILES_CLEAN,
        &DIAG_TILES_RLE_HIT,
        &DIAG_TILES_BOUNDARY_HIT,
    ] {
        v.store(0, Relaxed);
    }
}

#[inline(always)]
pub fn mode() -> u8 {
    MODE.load(Relaxed)
}

#[inline(always)]
pub fn uses_baseline_flat() -> bool {
    mode() == MODE_FT
}

#[inline(always)]
pub fn uses_inline3_flat() -> bool {
    matches!(mode(), MODE_IF_PT | MODE_IFT_L1)
}

#[inline(always)]
pub fn uses_baseline_tour() -> bool {
    mode() == MODE_FT
}

#[inline(always)]
pub fn uses_paged_tour() -> bool {
    matches!(mode(), MODE_PT | MODE_T_L1 | MODE_IF_PT | MODE_IFT_L1)
}

#[inline(always)]
pub fn uses_fused_rle_crc() -> bool {
    matches!(mode(), MODE_T_L1 | MODE_IFT_L1)
}

#[inline(always)]
pub fn record_open_entry(m: u8) {
    CALLS.fetch_add(1, Relaxed);
    if m == MODE_FT {
        FLAT_USED.fetch_add(1, Relaxed);
    } else if matches!(m, MODE_IF_PT | MODE_IFT_L1) {
        INLINE3_USED.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(
    spelling_cap: usize,
    flat_scratch_cap: usize,
    edges_cap: usize,
    inline_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_FLAT_SCRATCH_CAP.fetch_max(flat_scratch_cap, Relaxed);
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

pub fn stats() -> [usize; 15] {
    [
        &CALLS,
        &FLAT_USED,
        &INLINE3_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &FUSED_TOURS,
        &VISITS,
        &PEAK_TOUR_EXTRA_CAP,
        &PEAK_PAGED_LIVE_BYTES,
        &PEAK_FLAT_SCRATCH_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, route: u64, spell: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_ROUTE_NS.fetch_add(route, Relaxed);
    DIAG_SPELL_NS.fetch_add(spell, Relaxed);
}

pub fn record_diag_rle_crc(ns: u64) {
    DIAG_RLE_CRC_NS.fetch_add(ns, Relaxed);
}

pub fn record_diag_dict(
    codes: usize,
    spelling_used: usize,
    scratch_used: usize,
    puts_total: u64,
    puts_inline3: u64,
    long_seals: u64,
    long_dedup_hits: u64,
) {
    DIAG_MAX_CODES.fetch_max(codes as u64, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes as u64, Relaxed);
    DIAG_MAX_SPELLING_USED.fetch_max(spelling_used as u64, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used as u64, Relaxed);
    DIAG_MAX_SCRATCH_USED.fetch_max(scratch_used as u64, Relaxed);
    DIAG_PUTS_TOTAL.fetch_add(puts_total, Relaxed);
    DIAG_PUTS_INLINE3.fetch_add(puts_inline3, Relaxed);
    DIAG_LONG_SEALS.fetch_add(long_seals, Relaxed);
    DIAG_LONG_DEDUP_HITS.fetch_add(long_dedup_hits, Relaxed);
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
        }
    }
}

pub fn diag_stats() -> [u64; 23] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_ROUTE_NS.load(Relaxed),
        DIAG_SPELL_NS.load(Relaxed),
        DIAG_RLE_CRC_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed),
        DIAG_SUM_CODES.load(Relaxed),
        DIAG_MAX_SPELLING_USED.load(Relaxed),
        DIAG_SUM_SPELLING_USED.load(Relaxed),
        DIAG_MAX_SCRATCH_USED.load(Relaxed),
        DIAG_PUTS_TOTAL.load(Relaxed),
        DIAG_PUTS_INLINE3.load(Relaxed),
        DIAG_LONG_SEALS.load(Relaxed),
        DIAG_LONG_DEDUP_HITS.load(Relaxed),
        DIAG_TILES_CLEAN.load(Relaxed),
        DIAG_TILES_RLE_HIT.load(Relaxed),
        DIAG_TILES_BOUNDARY_HIT.load(Relaxed),
    ]
}

/// Outcome of a fused `Tour + RLE1 + CRC32` walk.
pub(crate) enum FusedWalk {
    /// Block inverted, RLE1-expanded directly into `out[base_len..]`, and CRC computed.
    Done(u32),
    /// Block ended with an unfinished 4-byte RLE1 run (`ErrorKind::RunUnfinished`).
    RunUnfinished,
    /// Tour not eligible or edges malformed; caller falls back to ordinary walk + `unrle`.
    Fallback,
}

#[derive(Default)]
pub(super) struct Arena {
    // Baseline 96-Vec<u16> tour (only allocated when mode == MODE_FT)
    baseline_parts: Vec<Vec<u16>>,
    // Paged tour tiny metadata (`<= ~12 KiB` total; code pages live inside `fallback.tt`!)
    page_next: Vec<u32>,
    page_len: Vec<u16>,
    // Fallback pool used ONLY if called standalone without `fallback.tt` (tests)
    local_pool: Vec<u32>,
    // Tiny L1-hot tile scratch for RLE1-hit tiles ONLY (`<= ~16-32 KiB`)
    tile_buf: Vec<u8>,
    tile_runs: Vec<crate::rle::Run>,
}

impl Arena {
    /// Baseline 96-Vec<u16> tour (for matched `FT` arm).
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_baseline<const FLAT_LONG: bool>(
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
        let t_route = std::time::Instant::now();
        let Some(order) = self.route_baseline(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let route_ns = t_route.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_spell = std::time::Instant::now();
        if !self.spell_baseline::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            let spell_ns = t_spell.elapsed().as_nanos() as u64;
            record_diag_stages(0, 0, 0, route_ns, spell_ns);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self
            .baseline_parts
            .iter()
            .map(|v| v.capacity() * 2)
            .sum::<usize>()
            + self.baseline_parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_EXTRA_CAP.fetch_max(total, Relaxed);
        true
    }

    fn route_baseline(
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
        self.baseline_parts.resize_with(N, Vec::new);
        for p in &mut self.baseline_parts {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_baseline(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run_baseline(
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
                self.baseline_parts[part].extend_from_slice(&batch[lane][..len]);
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
    fn spell_baseline<const FLAT_LONG: bool>(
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
            for &word in &self.baseline_parts[fragment] {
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
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // Zero-ratchet `fallback.tt`-backed PagedTour (1 KiB fixed pages, 2 u16/u32)
    // -------------------------------------------------------------------------

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_paged(
        &mut self,
        pool: Option<&mut Vec<u32>>,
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
        let mut local_swap = Vec::new();
        let using_external = pool.is_some();
        let pool_ref = match pool {
            Some(p) => p,
            None => {
                std::mem::swap(&mut local_swap, &mut self.local_pool);
                &mut local_swap
            }
        };
        #[cfg(diag)]
        let t_route = std::time::Instant::now();
        let routed = self.route_paged(pool_ref, links, root, bits, widths.len());
        #[cfg(diag)]
        let route_ns = t_route.elapsed().as_nanos() as u64;
        let ok = if let Some((order, seg_head, pages_used)) = routed {
            #[cfg(diag)]
            let t_spell = std::time::Instant::now();
            let s_ok =
                self.spell_paged_plain(pool_ref, &order, &seg_head, slots, widths, long, size, out);
            #[cfg(diag)]
            {
                let spell_ns = t_spell.elapsed().as_nanos() as u64;
                record_diag_stages(0, 0, 0, route_ns, spell_ns);
            }
            if s_ok {
                TOURS.fetch_add(1, Relaxed);
                VISITS.fetch_add(links.len(), Relaxed);
                PEAK_PAGED_LIVE_BYTES.fetch_max(pages_used * PAGE_CODES * 2, Relaxed);
                let meta_cap = self.page_next.capacity() * 4
                    + self.page_len.capacity() * 2
                    + if using_external {
                        0
                    } else {
                        pool_ref.capacity() * 4
                    };
                PEAK_TOUR_EXTRA_CAP.fetch_max(meta_cap, Relaxed);
            }
            s_ok
        } else {
            false
        };
        if !using_external {
            std::mem::swap(&mut local_swap, &mut self.local_pool);
        }
        ok
    }

    /// Fused `PagedTour` + L1-Tiled Direct-Final `Spell -> RLE1 -> CRC32`.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_paged_fused(
        &mut self,
        pool: Option<&mut Vec<u32>>,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> FusedWalk {
        if !eligible {
            return FusedWalk::Fallback;
        }
        let mut local_swap = Vec::new();
        let using_external = pool.is_some();
        let pool_ref = match pool {
            Some(p) => p,
            None => {
                std::mem::swap(&mut local_swap, &mut self.local_pool);
                &mut local_swap
            }
        };
        #[cfg(diag)]
        let t_route = std::time::Instant::now();
        let routed = self.route_paged(pool_ref, links, root, bits, widths.len());
        #[cfg(diag)]
        let route_ns = t_route.elapsed().as_nanos() as u64;
        let outcome = if let Some((order, seg_head, pages_used)) = routed {
            #[cfg(diag)]
            let t_spell = std::time::Instant::now();
            let res = self.spell_paged_fused_rle_crc(
                pool_ref, &order, &seg_head, slots, widths, long, size, out, k,
            );
            #[cfg(diag)]
            {
                let spell_ns = t_spell.elapsed().as_nanos() as u64;
                record_diag_stages(0, 0, 0, route_ns, spell_ns);
            }
            if !matches!(res, FusedWalk::Fallback) {
                TOURS.fetch_add(1, Relaxed);
                FUSED_TOURS.fetch_add(1, Relaxed);
                VISITS.fetch_add(links.len(), Relaxed);
                PEAK_PAGED_LIVE_BYTES.fetch_max(pages_used * PAGE_CODES * 2, Relaxed);
                let meta_cap = self.page_next.capacity() * 4
                    + self.page_len.capacity() * 2
                    + self.tile_buf.capacity()
                    + self.tile_runs.capacity() * std::mem::size_of::<crate::rle::Run>()
                    + if using_external {
                        0
                    } else {
                        pool_ref.capacity() * 4
                    };
                PEAK_TOUR_EXTRA_CAP.fetch_max(meta_cap, Relaxed);
            }
            res
        } else {
            FusedWalk::Fallback
        };
        if !using_external {
            std::mem::swap(&mut local_swap, &mut self.local_pool);
        }
        outcome
    }

    fn route_paged(
        &mut self,
        pool: &mut Vec<u32>,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<([usize; N], [u32; N], usize)> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        // Upper bound on pages needed: ceil(m / 512) + N tail pages.
        // Pre-size `pool` ONCE so inner `append` has ZERO capacity checks / reallocations!
        let max_pages = m.div_ceil(PAGE_CODES) + N;
        let need_u32 = max_pages * PAGE_U32;
        if pool.len() < need_u32 {
            pool.resize(need_u32, 0);
        }
        self.page_next.clear();
        self.page_len.clear();
        if self.page_next.capacity() < max_pages {
            self.page_next.reserve(max_pages - self.page_next.len());
            self.page_len.reserve(max_pages - self.page_len.len());
        }

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_paged(pool, links, &initial, root, bits, stop, max_pages);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_paged(
        &mut self,
        pool: &mut [u32],
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
    ) -> Option<([usize; N], [u32; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut seg_head = [NO_PAGE; N];
        let mut seg_tail = [NO_PAGE; N];
        let mut seg_fill = [PAGE_CODES as u16; N]; // PAGE_CODES triggers fresh page on first push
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

                // Allocate a new 1 KiB page if segment has none or current page is full (512).
                let mut fill = usize::from(seg_fill[part]);
                let page_id = if fill == PAGE_CODES {
                    let pid = self.page_next.len();
                    if pid >= max_pages {
                        return None;
                    }
                    self.page_next.push(NO_PAGE);
                    self.page_len.push(0);
                    let pid32 = pid as u32;
                    let prev = seg_tail[part];
                    if prev == NO_PAGE {
                        seg_head[part] = pid32;
                    } else {
                        self.page_next[prev as usize] = pid32;
                    }
                    seg_tail[part] = pid32;
                    fill = 0;
                    pid
                } else {
                    seg_tail[part] as usize
                };

                // Pack `batch[lane][..len]` into `pool[page_id * PAGE_U32 + fill / 2 ..]`
                // Guaranteed `fill` is a multiple of 32 (`<= 480`), so `fill + len <= 512`.
                let base = page_id * PAGE_U32 + (fill >> 1);
                let b = &batch[lane];
                if len == QUANTUM {
                    let dst = &mut pool[base..base + QUANTUM / 2];
                    for k in 0..QUANTUM / 2 {
                        dst[k] = u32::from(b[2 * k]) | (u32::from(b[2 * k + 1]) << 16);
                    }
                } else {
                    let pairs = len >> 1;
                    let dst = &mut pool[base..base + pairs];
                    for k in 0..pairs {
                        dst[k] = u32::from(b[2 * k]) | (u32::from(b[2 * k + 1]) << 16);
                    }
                    if len & 1 == 1 {
                        pool[base + pairs] = u32::from(b[len - 1]);
                    }
                }
                let new_fill = (fill + len) as u16;
                seg_fill[part] = new_fill;
                self.page_len[page_id] = new_fill;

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
        (part == 0).then_some((path, seg_head, self.page_next.len()))
    }

    /// Plain paged spelling into `out` (separate RLE1+CRC, used by `PT` and `IF_PT`).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_paged_plain(
        &self,
        pool: &[u32],
        path: &[usize; N],
        seg_head: &[u32; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        for &fragment in path {
            let mut pid = seg_head[fragment];
            while pid != NO_PAGE {
                let p = pid as usize;
                let count = usize::from(self.page_len[p]);
                let pairs = count >> 1;
                let base = p * PAGE_U32;
                for &pair in &pool[base..base + pairs] {
                    let w0 = (pair & 0xFFFF) as usize;
                    let len0 = widths[w0];
                    if len0 != LONG {
                        if d >= n {
                            return false;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w0]);
                        d += usize::from(len0);
                    } else {
                        let value = long_word(&slots[w0], long);
                        if d + value.len() > n {
                            return false;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        d += value.len();
                    }

                    let w1 = (pair >> 16) as usize;
                    let len1 = widths[w1];
                    if len1 != LONG {
                        if d >= n {
                            return false;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w1]);
                        d += usize::from(len1);
                    } else {
                        let value = long_word(&slots[w1], long);
                        if d + value.len() > n {
                            return false;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        d += value.len();
                    }
                }
                if count & 1 == 1 {
                    let w = (pool[base + pairs] & 0xFFFF) as usize;
                    let len = widths[w];
                    if len != LONG {
                        if d >= n {
                            return false;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    } else {
                        let value = long_word(&slots[w], long);
                        if d + value.len() > n {
                            return false;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        d += value.len();
                    }
                }
                pid = self.page_next[p];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    /// L1-Tiled Direct-Final Fused `Spell -> RLE1 -> CRC32` (used by `T_L1` and `IFT_L1`).
    ///
    /// Appends final RLE1-expanded bytes straight into `out[base_len..]`, computes exact
    /// CRC-32/BZIP2 while each `16 KiB` tile is hot in L1d, and avoids whole-block `copy_within`
    /// shifts and L2/L3 re-reads of `out`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_paged_fused_rle_crc(
        &mut self,
        pool: &[u32],
        path: &[usize; N],
        seg_head: &[u32; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> FusedWalk {
        let base_len = out.len();
        // Single upfront capacity reservation (zero full-block upfront memset).
        let cap_want = base_len + n + 2 * INLINE + 64;
        if out.capacity() < cap_want {
            out.reserve(cap_want - out.len());
        }
        let mut crc = !0u32;
        let mut prev_byte = 0u8;
        let mut prev_run = 0u8;
        let mut emitted_pre = 0usize;
        let mut tile_start = base_len;
        let mut limit = n.min(TILE_TARGET);
        let init_end = tile_start + limit + 2 * INLINE;
        if out.len() < init_end {
            out.resize(init_end, 0);
        }
        let mut dst: &mut [u8] = &mut out[tile_start..init_end];
        let mut t = 0usize;

        macro_rules! flush_and_reslice {
            () => {{
                if emitted_pre + t > n {
                    out.truncate(base_len);
                    return FusedWalk::Fallback;
                }
                emitted_pre += t;
                tile_start = Self::flush_tile(
                    out,
                    tile_start,
                    tile_start + t,
                    &mut crc,
                    &mut prev_byte,
                    &mut prev_run,
                    &mut self.tile_buf,
                    &mut self.tile_runs,
                    k,
                );
                t = 0;
                let rem = n - emitted_pre;
                limit = rem.min(TILE_TARGET);
                let need = tile_start + limit + 2 * INLINE;
                if out.len() < need {
                    out.resize(need, 0);
                }
                dst = &mut out[tile_start..need];
            }};
        }

        macro_rules! emit_slow {
            ($w:expr) => {{
                let w = $w;
                let len = widths[w];
                if len != LONG {
                    dst[t..t + INLINE].copy_from_slice(&slots[w]);
                    t += usize::from(len);
                    if t >= limit {
                        flush_and_reslice!();
                    }
                } else {
                    let value = long_word(&slots[w], long);
                    let vlen = value.len();
                    if emitted_pre + t + vlen > n {
                        out.truncate(base_len);
                        return FusedWalk::Fallback;
                    }
                    if t + vlen <= dst.len() {
                        dst[t..t + vlen].copy_from_slice(value);
                        t += vlen;
                        if t >= limit {
                            flush_and_reslice!();
                        }
                    } else {
                        let write_at = tile_start + t;
                        if write_at + vlen > out.len() {
                            out.resize(write_at + vlen, 0);
                        }
                        out[write_at..write_at + vlen].copy_from_slice(value);
                        t += vlen;
                        flush_and_reslice!();
                    }
                }
            }};
        }

        for &fragment in path {
            let mut pid = seg_head[fragment];
            while pid != NO_PAGE {
                let p = pid as usize;
                let count = usize::from(self.page_len[p]);
                let pairs = count >> 1;
                let base = p * PAGE_U32;
                for &pair in &pool[base..base + pairs] {
                    let w0 = (pair & 0xFFFF) as usize;
                    let w1 = (pair >> 16) as usize;
                    let len0 = widths[w0];
                    let len1 = widths[w1];
                    if ((len0 | len1) as i8) >= 0 {
                        // Fast path (87.6% of pairs): both words inline <= 16 B.
                        // `t < limit` => `t + 2 * INLINE <= dst.len()`; single tile check per pair.
                        dst[t..t + INLINE].copy_from_slice(&slots[w0]);
                        t += usize::from(len0);
                        dst[t..t + INLINE].copy_from_slice(&slots[w1]);
                        t += usize::from(len1);
                        if t >= limit {
                            flush_and_reslice!();
                        }
                    } else {
                        emit_slow!(w0);
                        emit_slow!(w1);
                    }
                }
                if count & 1 == 1 {
                    emit_slow!((pool[base + pairs] & 0xFFFF) as usize);
                }
                pid = self.page_next[p];
            }
        }

        if emitted_pre + t != n {
            out.truncate(base_len);
            return FusedWalk::Fallback;
        }
        if t > 0 {
            tile_start = Self::flush_tile(
                out,
                tile_start,
                tile_start + t,
                &mut crc,
                &mut prev_byte,
                &mut prev_run,
                &mut self.tile_buf,
                &mut self.tile_runs,
                k,
            );
        }
        out.truncate(tile_start);
        if prev_run == 4 {
            out.truncate(base_len);
            return FusedWalk::RunUnfinished;
        }
        FusedWalk::Done(!crc)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn flush_tile(
        out: &mut Vec<u8>,
        tile_start: usize,
        raw_end: usize,
        crc: &mut u32,
        prev_byte: &mut u8,
        prev_run: &mut u8,
        tile_buf: &mut Vec<u8>,
        tile_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> usize {
        #[cfg(diag)]
        let t_rc = std::time::Instant::now();
        let raw_len = raw_end - tile_start;
        debug_assert!(raw_len > 0);

        // 1. Check whether the incoming `(prev_byte, prev_run)` completes a 4-byte run at seam.
        let boundary_hit = if *prev_run == 4 {
            true
        } else if *prev_run > 0 && out[tile_start] == *prev_byte {
            let mut r = usize::from(*prev_run);
            for &b in &out[tile_start..raw_end.min(tile_start + 4)] {
                if b == *prev_byte {
                    r += 1;
                } else {
                    break;
                }
            }
            r >= 4
        } else {
            false
        };

        if !boundary_hit {
            let fr = crate::rle::find_runs(&out[tile_start..raw_end], tile_runs, k);
            if fr.is_ok() && tile_runs.is_empty() {
                // ZERO-COPY FAST PATH: tile is clean; bytes already at final position in `out`!
                *crc = crate::crc::update_with(*crc, &out[tile_start..raw_end], k);
                let last = out[raw_end - 1];
                let mut run = 1u8;
                if raw_len >= 2 && out[raw_end - 2] == last {
                    run = 2;
                    if raw_len >= 3 && out[raw_end - 3] == last {
                        run = 3;
                    }
                }
                if usize::from(run) == raw_len && *prev_run > 0 && last == *prev_byte {
                    *prev_run += run;
                } else {
                    *prev_byte = last;
                    *prev_run = run;
                }
                #[cfg(diag)]
                {
                    DIAG_TILES_CLEAN.fetch_add(1, Relaxed);
                    record_diag_rle_crc(t_rc.elapsed().as_nanos() as u64);
                }
                return raw_end;
            }
            // Internal run(s) and/or trailing unfinished 4-run in this L1-hot tile.
            let trailing_unfinished = fr.is_err();
            tile_buf.clear();
            tile_buf.extend_from_slice(&out[tile_start..raw_end]);
            out.truncate(tile_start);
            let mut src = 0usize;
            for &(j, c, extra) in tile_runs.iter() {
                let j = j as usize;
                if j > src {
                    out.extend_from_slice(&tile_buf[src..j]);
                }
                let run_len = 4 + usize::from(extra);
                let cur = out.len();
                out.resize(cur + run_len, c);
                src = j + 5;
            }
            let tail = &tile_buf[src..];
            if !tail.is_empty() {
                out.extend_from_slice(tail);
            }
            let new_end = out.len();
            *crc = crate::crc::update_with(*crc, &out[tile_start..new_end], k);
            if trailing_unfinished {
                *prev_byte = tile_buf[raw_len - 1];
                *prev_run = 4;
            } else if tail.is_empty() {
                *prev_run = 0;
            } else {
                let last = tail[tail.len() - 1];
                let mut run = 1u8;
                if tail.len() >= 2 && tail[tail.len() - 2] == last {
                    run = 2;
                    if tail.len() >= 3 && tail[tail.len() - 3] == last {
                        run = 3;
                    }
                }
                *prev_byte = last;
                *prev_run = run;
            }
            #[cfg(diag)]
            {
                DIAG_TILES_RLE_HIT.fetch_add(1, Relaxed);
                record_diag_rle_crc(t_rc.elapsed().as_nanos() as u64);
            }
            return new_end;
        }

        // 2. Boundary-hit path (`prev_run == 4` or seam completes a 4-byte run).
        tile_buf.clear();
        tile_buf.extend_from_slice(&out[tile_start..raw_end]);
        out.truncate(tile_start);
        let mut pos;
        if *prev_run == 4 {
            let extra = usize::from(tile_buf[0]);
            let cur = out.len();
            out.resize(cur + extra, *prev_byte);
            *prev_run = 0;
            pos = 1;
        } else {
            let need = usize::from(4 - *prev_run);
            let cur = out.len();
            out.resize(cur + need, *prev_byte);
            pos = need;
            if pos < tile_buf.len() {
                let extra = usize::from(tile_buf[pos]);
                let cur = out.len();
                out.resize(cur + extra, *prev_byte);
                pos += 1;
                *prev_run = 0;
            } else {
                *prev_run = 4;
            }
        }
        if pos < tile_buf.len() {
            let rest = &tile_buf[pos..];
            let fr = crate::rle::find_runs(rest, tile_runs, k);
            let trailing_unfinished = fr.is_err();
            let mut src = 0usize;
            for &(j, c, extra) in tile_runs.iter() {
                let j = j as usize;
                if j > src {
                    out.extend_from_slice(&rest[src..j]);
                }
                let run_len = 4 + usize::from(extra);
                let cur = out.len();
                out.resize(cur + run_len, c);
                src = j + 5;
            }
            let tail = &rest[src..];
            if !tail.is_empty() {
                out.extend_from_slice(tail);
            }
            if trailing_unfinished {
                *prev_byte = rest[rest.len() - 1];
                *prev_run = 4;
            } else if tail.is_empty() {
                *prev_run = 0;
            } else {
                let last = tail[tail.len() - 1];
                let mut run = 1u8;
                if tail.len() >= 2 && tail[tail.len() - 2] == last {
                    run = 2;
                    if tail.len() >= 3 && tail[tail.len() - 3] == last {
                        run = 3;
                    }
                }
                *prev_byte = last;
                *prev_run = run;
            }
        }
        let new_end = out.len();
        *crc = crate::crc::update_with(*crc, &out[tile_start..new_end], k);
        #[cfg(diag)]
        {
            DIAG_TILES_BOUNDARY_HIT.fetch_add(1, Relaxed);
            record_diag_rle_crc(t_rc.elapsed().as_nanos() as u64);
        }
        new_end
    }
}
