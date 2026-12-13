//! Priority-Frontier Draining Bounded-Ring Absorbing-Sentinel Tour + Unbounded `FT` Reference
//! + Runtime Mode Configuration and Telemetry (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::fused_rle_crc::{compile_long_action, FusedEmitter, FusedScratch, LongAction};
use super::{long_word, INLINE, LONG};
use crate::{ErrorKind, Kernels};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

/// Arm selector for matched single-binary comparisons.
pub const MODE_C: usize = 0; // Stock control (lanes::walk + unrle_in_place/finish)
pub const MODE_FT: usize = 1; // PR #3072 reference (RawFlat 512 KiB + 96xVec<u16> Tour + RawOut)
pub const MODE_FD_64: usize = 2; // Stock dict + FrontierDrainTour 64 KiB + RawOut
pub const MODE_FD_128: usize = 3; // Stock dict + FrontierDrainTour 128 KiB + RawOut
pub const MODE_FD_SF: usize = 4; // Stock dict + FrontierDrainTour 128 KiB + StripeFused RLE1+CRC
pub const MODE_FD_AM: usize = 5; // Stock dict + FrontierDrainTour 128 KiB + ActionMonoid RLE1xCRC
pub const MODE_FD_SF_AF: usize = 6; // ActionFlat 384 KiB shared arena + FrontierDrain 128 KiB + StripeFused
pub const MODE_FD_AM_AF: usize = 7; // ActionFlat 384 KiB shared arena + FrontierDrain 128 KiB + ActionMonoid

static ACTIVE_MODE: AtomicUsize = AtomicUsize::new(MODE_C);

// Telemetry counters (Relaxed; zero hot-loop contention — updated once per block).
static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static FUSED_BLOCKS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SHARED_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_FUSED_CAP: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK_USED: AtomicUsize = AtomicUsize::new(0);
static DRAIN_EVENTS: AtomicUsize = AtomicUsize::new(0);
static DIRECT_RELIEFS: AtomicUsize = AtomicUsize::new(0);
static LONG_TOTAL: AtomicUsize = AtomicUsize::new(0);
static LONG_DEDUP_HITS: AtomicUsize = AtomicUsize::new(0);
static MONOID_HITS: AtomicUsize = AtomicUsize::new(0);
static MONOID_MISSES: AtomicUsize = AtomicUsize::new(0);
static CLEAN_STRIPES: AtomicUsize = AtomicUsize::new(0);
static DIRTY_STRIPES: AtomicUsize = AtomicUsize::new(0);

// Diagnostic stage timers (active only under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_RLE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);

pub fn configure(mode: usize) {
    ACTIVE_MODE.store(mode, Relaxed);
    for v in [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &FUSED_BLOCKS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_SHARED_CAP,
        &PEAK_FUSED_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
        &DRAIN_EVENTS,
        &DIRECT_RELIEFS,
        &LONG_TOTAL,
        &LONG_DEDUP_HITS,
        &MONOID_HITS,
        &MONOID_MISSES,
        &CLEAN_STRIPES,
        &DIRTY_STRIPES,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_SPELLING_USED,
        &DIAG_SUM_SPELLING_USED,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_RLE_NS,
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
pub fn active_mode() -> usize {
    ACTIVE_MODE.load(Relaxed)
}

#[inline(always)]
pub fn is_raw_flat(mode: usize) -> bool {
    mode == MODE_FT
}

#[inline(always)]
pub fn is_action_flat(mode: usize) -> bool {
    mode == MODE_FD_SF_AF || mode == MODE_FD_AM_AF
}

#[inline(always)]
pub fn is_fused_mode(mode: usize) -> bool {
    matches!(mode, MODE_FD_SF | MODE_FD_AM | MODE_FD_SF_AF | MODE_FD_AM_AF)
}

#[inline(always)]
pub fn is_monoid_mode(mode: usize) -> bool {
    matches!(mode, MODE_FD_AM | MODE_FD_AM_AF)
}

#[inline(always)]
pub fn record_open_entry(flat_used: bool) {
    CALLS.fetch_add(1, Relaxed);
    if flat_used {
        FLAT_USED.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_long_dedup(total: usize, hits: usize) {
    LONG_TOTAL.fetch_add(total, Relaxed);
    LONG_DEDUP_HITS.fetch_add(hits, Relaxed);
}

#[inline(always)]
pub fn record_capacities(spelling_cap: usize, edges_cap: usize, shared_cap: usize, fused_cap: usize) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_SHARED_CAP.fetch_max(shared_cap, Relaxed);
    PEAK_FUSED_CAP.fetch_max(fused_cap, Relaxed);
}

#[inline(always)]
pub fn record_lanes_walk() {
    LANES_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback_walk() {
    FALLBACK_WALK_USED.fetch_add(1, Relaxed);
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_rle(rle_ns: u64) {
    DIAG_RLE_NS.fetch_add(rle_ns, Relaxed);
}

pub fn record_diag_dict(codes: usize, spelling_used: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_MAX_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used, Relaxed);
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

pub fn stats() -> [usize; 21] {
    [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &FUSED_BLOCKS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_SHARED_CAP,
        &PEAK_FUSED_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
        &DRAIN_EVENTS,
        &DIRECT_RELIEFS,
        &LONG_TOTAL,
        &LONG_DEDUP_HITS,
        &MONOID_HITS,
        &MONOID_MISSES,
        &CLEAN_STRIPES,
        &DIRTY_STRIPES,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn diag_stats() -> [u64; 14] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_RLE_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_MAX_SPELLING_USED.load(Relaxed) as u64,
        DIAG_SUM_SPELLING_USED.load(Relaxed) as u64,
    ]
}

/// Populate `actions` from stock `inline16`/`lens`/`spelling` for `FD_AM` (stock dict + ActionMonoid).
pub fn compile_stock_actions(
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    actions: &mut Vec<LongAction>,
    kernels: Kernels,
) {
    actions.clear();
    actions.resize(widths.len(), LongAction::default());
    for (code, &len) in widths.iter().enumerate() {
        if len == LONG {
            let word = long_word(&slots[code], long);
            let (_, act) = compile_long_action(word, kernels, true);
            actions[code] = act;
        }
    }
}

/// Outcome of `try_walk_fused` / `OpenCellsOf::invert_runs_fused`.
pub enum FusedOutcome {
    /// Fused `Spell + RLE1 + CRC32` completed: `out` already holds final decoded bytes and CRC/error.
    Fused(Result<u32, ErrorKind>),
    /// Unfused raw BWT bytes were written into `out`; caller runs normal `unrle_in_place` / `finish`.
    RawDone,
    /// Failed run tiling (invariant failure, same as `invert_runs == false`).
    Failed,
}

// ================================================================================================
// 1. Unbounded 96-anchor 8-lane Tour Reference (`FT` arm from PR #3072)
// ================================================================================================

const REF_N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;

#[derive(Default)]
pub(super) struct UnboundedArena {
    parts: Vec<Vec<u16>>,
}

impl UnboundedArena {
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
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_CAP.fetch_max(total, Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; REF_N]> {
        let m = links.len();
        if !(REF_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(REF_N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; REF_N] = std::array::from_fn(|i| (root as usize + i * m / REF_N) % m);
        let initial: [u32; REF_N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run(
        &mut self,
        links: &[u32],
        initial: &[u32; REF_N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; REF_N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [REF_N; REF_N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < REF_N {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == REF_N {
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
                    let id = (offset * REF_N).div_ceil(m);
                    if id >= REF_N || id * m / REF_N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < REF_N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = REF_N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; REF_N];
        let mut visited = [false; REF_N];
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
    fn spell<const FLAT_LONG: bool>(
        &self,
        path: &[usize; REF_N],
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
}

// ================================================================================================
// 2. Priority-Frontier Draining Bounded-Ring Tour (`FD_*` arms)
// ================================================================================================

const FD_N: usize = 64;
const PAGE_WORDS: usize = 256; // 512 bytes per page
const PAGE_BYTES: usize = PAGE_WORDS * 2;
const MAX_PAGES: usize = 256; // Up to 128 KiB ring cap
const NONE_PAGE: u16 = u16::MAX;

const SEG_UNSTARTED: u8 = 0;
const SEG_ACTIVE: u8 = 1;
const SEG_FINISHED: u8 = 2;
const SEG_DRAINED: u8 = 3;

/// Consumer abstraction specialized at compile time for zero virtual-call overhead.
trait CodeConsumer {
    fn emit_word(&mut self, w: usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> bool;
}

/// Unfused raw BWT consumer writing into `out[0..n]`.
struct RawConsumer<'a> {
    out: &'a mut Vec<u8>,
    d: usize,
    n: usize,
}

impl<'a> RawConsumer<'a> {
    fn new(out: &'a mut Vec<u8>, n: usize) -> Self {
        out.resize(n + INLINE, 0);
        Self { out, d: 0, n }
    }

    fn finish(self) -> bool {
        if self.d != self.n {
            return false;
        }
        self.out.truncate(self.d);
        true
    }
}

impl CodeConsumer for RawConsumer<'_> {
    #[inline(always)]
    fn emit_word(&mut self, w: usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> bool {
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            if self.d + value.len() > self.n {
                return false;
            }
            self.out[self.d..self.d + value.len()].copy_from_slice(value);
            self.d += value.len();
        } else {
            if self.d >= self.n {
                return false;
            }
            self.out[self.d..self.d + INLINE].copy_from_slice(&slots[w]);
            self.d += usize::from(len);
        }
        true
    }
}

impl<const MONOID: bool> CodeConsumer for FusedEmitter<'_, MONOID> {
    #[inline(always)]
    fn emit_word(&mut self, w: usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> bool {
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            self.push_long(w, value, None);
        } else {
            self.push_short(&slots[w], usize::from(len));
        }
        !self.overflow
    }
}

/// Core bounded-ring priority-frontier tour runner operating over `pool: &mut [u8]`
/// (either a standalone `64/128 KiB` slice or the reclaimed `384 KiB` `ActionFlat` `shared_arena`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_frontier_drain<C: CodeConsumer>(
    links: &mut [u32],
    pool: &mut [u8],
    cap_pages: usize,
    root: u32,
    bits: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    consumer: &mut C,
) -> Option<(usize, usize)> {
    let m = links.len();
    if !(FD_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
        return None;
    }
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if widths.len() > stop as usize || m > (1usize << bits) {
        return None;
    }
    debug_assert!(cap_pages >= LANES && cap_pages <= MAX_PAGES);
    debug_assert!(pool.len() >= cap_pages * PAGE_BYTES);

    let at: [usize; FD_N] = std::array::from_fn(|i| (root as usize + i * m / FD_N) % m);
    let initial: [u32; FD_N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });

    let res = run_frontier_drain_inner(
        links,
        &initial,
        pool,
        cap_pages,
        root,
        bits,
        stop,
        slots,
        widths,
        long,
        consumer,
    );

    // ALWAYS restore every sentinel edge before returning (success or fallback).
    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    res
}

#[inline(always)]
fn append_to_page_chain(
    pool: &mut [u8],
    head_page: &mut [u16; FD_N],
    tail_page: &mut [u16; FD_N],
    next_page: &mut [u16; MAX_PAGES],
    page_len: &mut [u16; MAX_PAGES],
    free_stack: &mut [u16; MAX_PAGES],
    free_top: &mut usize,
    part: usize,
    slice: &[u16],
) {
    let mut rem = slice;
    let mut tp = tail_page[part];
    if tp != NONE_PAGE {
        let used = usize::from(page_len[tp as usize]);
        let space = PAGE_WORDS - used;
        if space > 0 {
            let take = rem.len().min(space);
            let base = (tp as usize) * PAGE_BYTES + used * 2;
            let dst = &mut pool[base..base + take * 2];
            for (k, &code) in rem[..take].iter().enumerate() {
                let b = code.to_le_bytes();
                dst[2 * k] = b[0];
                dst[2 * k + 1] = b[1];
            }
            page_len[tp as usize] = (used + take) as u16;
            rem = &rem[take..];
        }
    }
    if !rem.is_empty() {
        *free_top -= 1;
        let np = free_stack[*free_top];
        next_page[np as usize] = NONE_PAGE;
        page_len[np as usize] = rem.len() as u16;
        if tp == NONE_PAGE {
            head_page[part] = np;
        } else {
            next_page[tp as usize] = np;
        }
        tail_page[part] = np;
        tp = np;
        let base = (tp as usize) * PAGE_BYTES;
        let dst = &mut pool[base..base + rem.len() * 2];
        for (k, &code) in rem.iter().enumerate() {
            let b = code.to_le_bytes();
            dst[2 * k] = b[0];
            dst[2 * k + 1] = b[1];
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn drain_segment_pages<C: CodeConsumer>(
    pool: &[u8],
    head_page: &mut [u16; FD_N],
    tail_page: &mut [u16; FD_N],
    next_page: &[u16; MAX_PAGES],
    page_len: &[u16; MAX_PAGES],
    free_stack: &mut [u16; MAX_PAGES],
    free_top: &mut usize,
    seg: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    consumer: &mut C,
) -> bool {
    let mut p = head_page[seg];
    head_page[seg] = NONE_PAGE;
    tail_page[seg] = NONE_PAGE;
    while p != NONE_PAGE {
        let idx = p as usize;
        let len = usize::from(page_len[idx]);
        let next = next_page[idx];
        let bytes = &pool[idx * PAGE_BYTES..idx * PAGE_BYTES + len * 2];
        for pair in bytes.chunks_exact(2) {
            let w = u16::from_le_bytes([pair[0], pair[1]]) as usize;
            if !consumer.emit_word(w, slots, widths, long) {
                return false;
            }
        }
        free_stack[*free_top] = p;
        *free_top += 1;
        p = next;
    }
    true
}

#[inline(always)]
fn pick_next_segment(
    frontier_seg: usize,
    follower: &[u8; FD_N],
    seg_state: &[u8; FD_N],
    next_scan: &mut usize,
) -> Option<usize> {
    // Priority 1: advance along already-finished frontier prefix to start the next needed segment!
    let mut p = frontier_seg;
    for _ in 0..FD_N {
        match seg_state[p] {
            SEG_UNSTARTED => return Some(p),
            SEG_FINISHED | SEG_DRAINED => {
                let nxt = follower[p] as usize;
                if nxt >= FD_N || nxt == frontier_seg {
                    break;
                }
                p = nxt;
            }
            _ => break, // SEG_ACTIVE: frontier head is already being chased!
        }
    }
    // Priority 2: any remaining unstarted segment.
    while *next_scan < FD_N {
        let cand = *next_scan;
        *next_scan += 1;
        if seg_state[cand] == SEG_UNSTARTED {
            return Some(cand);
        }
    }
    None
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_frontier_drain_inner<C: CodeConsumer>(
    links: &[u32],
    initial: &[u32; FD_N],
    pool: &mut [u8],
    cap_pages: usize,
    root: u32,
    bits: u32,
    stop: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    consumer: &mut C,
) -> Option<(usize, usize)> {
    let mask = (1u32 << bits) - 1;
    let m = links.len();

    let mut head_page = [NONE_PAGE; FD_N];
    let mut tail_page = [NONE_PAGE; FD_N];
    let mut follower = [FD_N as u8; FD_N];
    let mut seg_state = [SEG_UNSTARTED; FD_N];
    let mut next_page = [NONE_PAGE; MAX_PAGES];
    let mut page_len = [0u16; MAX_PAGES];
    let mut free_stack = [0u16; MAX_PAGES];
    for i in 0..cap_pages {
        free_stack[i] = i as u16;
    }
    let mut free_top = cap_pages;

    let mut owner = [FD_N; LANES];
    let mut state = [0u32; LANES];
    for k in 0..LANES {
        owner[k] = k;
        state[k] = initial[k];
        seg_state[k] = SEG_ACTIVE;
    }
    let mut next_scan = LANES;
    let mut batch = [[0u16; QUANTUM]; LANES];

    let mut frontier_seg = 0usize;
    let mut drained_segs = 0usize;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let mut drains = 0usize;
    let mut direct_reliefs = 0usize;

    // Drain any contiguous finished prefix starting at `frontier_seg`.
    macro_rules! drain_prefix {
        () => {{
            let mut did_drain = false;
            while drained_segs < FD_N && seg_state[frontier_seg] == SEG_FINISHED {
                did_drain = true;
                if !drain_segment_pages(
                    pool,
                    &mut head_page,
                    &mut tail_page,
                    &next_page,
                    &page_len,
                    &mut free_stack,
                    &mut free_top,
                    frontier_seg,
                    slots,
                    widths,
                    long,
                    consumer,
                ) {
                    return None;
                }
                seg_state[frontier_seg] = SEG_DRAINED;
                drained_segs += 1;
                frontier_seg = follower[frontier_seg] as usize;
                if frontier_seg == 0 && drained_segs < FD_N {
                    // Multi-cycle / periodic block: fall back cleanly to stock walk.
                    return None;
                }
            }
            if did_drain {
                drains += 1;
            }
        }};
    }

    while complete < FD_N {
        // Check bounded ring capacity before launching an 8-lane batch.
        if free_top < LANES {
            drain_prefix!();
            while free_top < LANES && complete < FD_N {
                // Direct-frontier-lane relief: finish `frontier_seg` directly into `consumer`
                // with ZERO additional ring pages!
                direct_reliefs += 1;
                // First flush any pages already buffered for `frontier_seg` (frees them too!).
                if head_page[frontier_seg] != NONE_PAGE {
                    if !drain_segment_pages(
                        pool,
                        &mut head_page,
                        &mut tail_page,
                        &next_page,
                        &page_len,
                        &mut free_stack,
                        &mut free_top,
                        frontier_seg,
                        slots,
                        widths,
                        long,
                        consumer,
                    ) {
                        return None;
                    }
                }
                // Find which lane owns `frontier_seg`, if active; else start from `initial`.
                let active_lane = owner.iter().position(|&o| o == frontier_seg);
                let mut x = match active_lane {
                    Some(l) => state[l],
                    None => {
                        if seg_state[frontier_seg] != SEG_UNSTARTED {
                            return None;
                        }
                        seg_state[frontier_seg] = SEG_ACTIVE;
                        initial[frontier_seg]
                    }
                };
                // Chase single frontier lane directly into consumer in 32-word stack batches.
                let mut fbuf = [0u16; QUANTUM];
                let hit_id = loop {
                    for step in 0..QUANTUM {
                        fbuf[step] = (x >> bits) as u16;
                        x = *links.get((x & mask) as usize)?;
                    }
                    let done = (x >> bits) == stop;
                    let len = if done {
                        fbuf.iter().position(|&c| c == stop as u16).unwrap_or(QUANTUM)
                    } else {
                        QUANTUM
                    };
                    taken += len;
                    if taken > m || len == 0 {
                        return None;
                    }
                    for &c in &fbuf[..len] {
                        if !consumer.emit_word(c as usize, slots, widths, long) {
                            return None;
                        }
                    }
                    if done {
                        let pos = (x & mask) as usize;
                        let offset = (pos + m - root as usize) % m;
                        let id = (offset * FD_N).div_ceil(m);
                        if id >= FD_N || id * m / FD_N != offset {
                            return None;
                        }
                        break id;
                    }
                };
                if seg_state[hit_id] == SEG_DRAINED && !(hit_id == 0 && drained_segs + 1 == FD_N) {
                    return None;
                }
                follower[frontier_seg] = hit_id as u8;
                seg_state[frontier_seg] = SEG_DRAINED;
                complete += 1;
                drained_segs += 1;
                frontier_seg = hit_id;
                if frontier_seg == 0 && drained_segs < FD_N {
                    return None;
                }
                if let Some(l) = active_lane {
                    if let Some(nxt_seg) =
                        pick_next_segment(frontier_seg, &follower, &seg_state, &mut next_scan)
                    {
                        owner[l] = nxt_seg;
                        state[l] = initial[nxt_seg];
                        seg_state[nxt_seg] = SEG_ACTIVE;
                    } else {
                        state[l] = x;
                        owner[l] = FD_N;
                    }
                }
                drain_prefix!();
            }
            if complete >= FD_N {
                break;
            }
        }

        // Fast 8-lane absorbing-sentinel chase burst (zero branches, zero dictionary lookups!).
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                state[lane] = *links.get((x & mask) as usize)?;
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == FD_N {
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
            append_to_page_chain(
                pool,
                &mut head_page,
                &mut tail_page,
                &mut next_page,
                &mut page_len,
                &mut free_stack,
                &mut free_top,
                part,
                &batch[lane][..len],
            );
            if done {
                let pos = (state[lane] & mask) as usize;
                let offset = (pos + m - root as usize) % m;
                let id = (offset * FD_N).div_ceil(m);
                if id >= FD_N || id * m / FD_N != offset {
                    return None;
                }
                follower[part] = id as u8;
                seg_state[part] = SEG_FINISHED;
                complete += 1;
                if let Some(nxt_seg) =
                    pick_next_segment(frontier_seg, &follower, &seg_state, &mut next_scan)
                {
                    owner[lane] = nxt_seg;
                    state[lane] = initial[nxt_seg];
                    seg_state[nxt_seg] = SEG_ACTIVE;
                } else {
                    owner[lane] = FD_N;
                }
            }
        }
    }

    if taken != m {
        return None;
    }
    drain_prefix!();
    if drained_segs != FD_N || frontier_seg != 0 {
        return None;
    }
    Some((drains, direct_reliefs))
}

/// Entry point for unfused bounded `FrontierDrainTour` (`FD_64`, `FD_128`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn try_walk_bounded_raw(
    links: &mut [u32],
    shared_arena: &mut Vec<u8>,
    cap_pages: usize,
    eligible: bool,
    root: u32,
    bits: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    if !eligible {
        return false;
    }
    let need_bytes = cap_pages * PAGE_BYTES;
    if shared_arena.len() < need_bytes {
        shared_arena.resize(need_bytes, 0);
    }
    let mut consumer = RawConsumer::new(out, n);
    let Some((drains, reliefs)) = run_frontier_drain(
        links,
        shared_arena,
        cap_pages,
        root,
        bits,
        slots,
        widths,
        long,
        &mut consumer,
    ) else {
        return false;
    };
    if !consumer.finish() {
        return false;
    }
    TOURS.fetch_add(1, Relaxed);
    VISITS.fetch_add(links.len(), Relaxed);
    DRAIN_EVENTS.fetch_add(drains, Relaxed);
    DIRECT_RELIEFS.fetch_add(reliefs, Relaxed);
    PEAK_TOUR_CAP.fetch_max(need_bytes, Relaxed);
    true
}

/// Entry point for fused sequential `FrontierDrainTour + RLE1 + CRC32` (`FD_SF`, `FD_AM`, `FD_SF_AF`, `FD_AM_AF`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn try_walk_bounded_fused<const MONOID: bool>(
    links: &mut [u32],
    shared_arena: &mut Vec<u8>,
    fused: &mut FusedScratch,
    cap_pages: usize,
    eligible: bool,
    root: u32,
    bits: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Option<Result<u32, ErrorKind>> {
    if !eligible {
        return None;
    }
    let need_bytes = cap_pages * PAGE_BYTES;
    if shared_arena.len() < need_bytes {
        shared_arena.resize(need_bytes, 0);
    }
    let mut emitter = FusedEmitter::<MONOID>::new(out, fused, n, kernels);
    let Some((drains, reliefs)) = run_frontier_drain(
        links,
        shared_arena,
        cap_pages,
        root,
        bits,
        slots,
        widths,
        long,
        &mut emitter,
    ) else {
        emitter.abort();
        return None;
    };
    let res = emitter.finish()?;
    TOURS.fetch_add(1, Relaxed);
    FUSED_BLOCKS.fetch_add(1, Relaxed);
    VISITS.fetch_add(links.len(), Relaxed);
    DRAIN_EVENTS.fetch_add(drains, Relaxed);
    DIRECT_RELIEFS.fetch_add(reliefs, Relaxed);
    MONOID_HITS.fetch_add(fused.monoid_hits, Relaxed);
    MONOID_MISSES.fetch_add(fused.monoid_misses, Relaxed);
    CLEAN_STRIPES.fetch_add(fused.clean_stripes, Relaxed);
    DIRTY_STRIPES.fetch_add(fused.dirty_stripes, Relaxed);
    PEAK_TOUR_CAP.fetch_max(need_bytes, Relaxed);
    Some(res)
}
