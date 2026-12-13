//! Priority-Follower Incremental-Retirement Absorbing-Sentinel Ring Tour (`PriorityRingTour`)
//! + Shared-Workspace & Reference `FT` telemetry.
//!
//! Strictly `#![forbid(unsafe_code)]`. Replaces `sentinel_tour.rs`'s `96 x Vec<u16>` (`2.22 MiB/worker`)
//! with a single strictly bounded L2-resident page ring (`ws: Vec<u8>`, shared mutually-exclusively
//! with `SplitFlat`'s `LONG`-only scratch tape during induction).
//!
//! Buffering law (proved in PROTOCOL.md): with `L` full-MLP lanes chasing an unknown anchor
//! permutation and 1 priority frontier (`head_seg` starting at `root = anchor 0`), peak unretired
//! tour fraction before prefix cascades catch up is `B_max(L) = (1 - 1/L) - ln(L)/L`:
//!   - `L = 4`: 40.3% of `m`
//!   - `L = 6`: 53.5% of `m`
//!   - `L = 8`: 61.5% of `m` (~140 KiB avg in u16, ~105 KiB avg in 12-bit packed on Wikidata).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

/// Runtime mode selector (zero-cost in dedicated single-arm builds via const cfg,
/// runtime-configurable in unified census/diag/edge builds).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkMode {
    /// Stock 4-lane bounded-slab `lanes::walk`
    StockLanes = 0,
    /// Reference PR #3070/#3072 96-Vec absorbing-sentinel tour (2.22 MiB/worker)
    RefVecTour = 1,
    /// PriorityRingTour: L=8, N=96, u16 (512 B pages), CAP=128 KiB, EvictRegen
    PrU16Cap128 = 2,
    /// PriorityRingTour: L=8, N=96, u16 (512 B pages), CAP=192 KiB, EvictRegen
    PrU16Cap192 = 3,
    /// PriorityRingTour: L=8, N=96, 12-bit packed (384 B pages), CAP=128 KiB, EvictRegen
    PrP12Cap128 = 4,
    /// PriorityRingTour: L=8, N=96, u16 (512 B pages), CAP=128 KiB, AdaptiveThrottle
    PrThrotCap128 = 5,
    /// PriorityRingTour: L=8, N=96, u16 (512 B pages), CAP=64 KiB, EvictRegen (tight-cap stress)
    PrU16Cap64 = 6,
    /// PriorityRingTour: L=6, N=96, u16 (512 B pages), CAP=128 KiB, EvictRegen (ODE B_max(6) test)
    PrL6Cap128 = 7,
    /// PriorityRingTour: L=4, N=64, u16 (512 B pages), CAP=128 KiB, EvictRegen (ODE B_max(4) test)
    PrL4Cap128 = 8,
    /// PriorityRingTour: L=8, N=96, u16 (512 B pages), CAP=256 KiB, EvictRegen
    PrU16Cap256 = 9,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InduceMode {
    /// Stock endpoint.rs Elim + full Dictionary
    StockElim = 0,
    /// Reference PR #3070/#3072 512 KiB naive Flat tape (no dedup)
    RefFlat512 = 1,
    /// SplitFlat: u128 short + LONG-only shared-workspace scratch + LONG-only dedup, NO short dedup
    SplitFlatNoShort = 2,
    /// SplitFlat: + fast 1-probe len<=4 short dedup
    SplitFlatShort4 = 3,
    /// SplitFlat: + fast 1-probe all-short (<16) dedup
    SplitFlatShortAll = 4,
}

static WALK_MODE: AtomicU8 = AtomicU8::new(0);
static INDUCE_MODE: AtomicU8 = AtomicU8::new(0);

// Telemetry counters
static OPEN_CALLS: AtomicUsize = AtomicUsize::new(0);
static TOUR_CALLS: AtomicUsize = AtomicUsize::new(0);
static TOUR_VISITS: AtomicUsize = AtomicUsize::new(0);
static LANES_CALLS: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_CALLS: AtomicUsize = AtomicUsize::new(0);
static INDUCE_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);

static PEAK_WS_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_REF_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);

// Ring census & eviction telemetry
static SUM_PEAK_LIVE_PAGES: AtomicU64 = AtomicU64::new(0);
static MAX_PEAK_LIVE_PAGES: AtomicUsize = AtomicUsize::new(0);
static SUM_EVICTED_SEGS: AtomicU64 = AtomicU64::new(0);
static SUM_REGEN_VISITS: AtomicU64 = AtomicU64::new(0);
static SUM_STREAM_FLUSHES: AtomicU64 = AtomicU64::new(0);
static SUM_PHASE_SWITCHES: AtomicU64 = AtomicU64::new(0);
static SUM_THROTTLE_QUANTA: AtomicU64 = AtomicU64::new(0);

// SplitFlat dictionary census telemetry
static SUM_CODES: AtomicU64 = AtomicU64::new(0);
static MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static SUM_LONG_CODES: AtomicU64 = AtomicU64::new(0);
static SUM_SPELLING_LIVE: AtomicU64 = AtomicU64::new(0);
static MAX_SPELLING_LIVE: AtomicUsize = AtomicUsize::new(0);
static SUM_LONG_SCRATCH_USED: AtomicU64 = AtomicU64::new(0);
static MAX_LONG_SCRATCH_USED: AtomicUsize = AtomicUsize::new(0);

// Stage & thread schedstat diagnostics
static DIAG_CONSTRUCT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

pub fn configure(induce: u8, walk: u8) {
    INDUCE_MODE.store(induce, Relaxed);
    WALK_MODE.store(walk, Relaxed);
    for v in [
        &OPEN_CALLS,
        &TOUR_CALLS,
        &TOUR_VISITS,
        &LANES_CALLS,
        &FALLBACK_CALLS,
        &INDUCE_OVERFLOWS,
        &PEAK_WS_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &PEAK_REF_TOUR_CAP,
        &MAX_PEAK_LIVE_PAGES,
        &MAX_CODES,
        &MAX_SPELLING_LIVE,
        &MAX_LONG_SCRATCH_USED,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &SUM_PEAK_LIVE_PAGES,
        &SUM_EVICTED_SEGS,
        &SUM_REGEN_VISITS,
        &SUM_STREAM_FLUSHES,
        &SUM_PHASE_SWITCHES,
        &SUM_THROTTLE_QUANTA,
        &SUM_CODES,
        &SUM_LONG_CODES,
        &SUM_SPELLING_LIVE,
        &SUM_LONG_SCRATCH_USED,
        &DIAG_CONSTRUCT_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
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
pub fn walk_mode() -> u8 {
    WALK_MODE.load(Relaxed)
}

#[inline(always)]
pub fn induce_mode() -> u8 {
    INDUCE_MODE.load(Relaxed)
}

#[inline(always)]
pub fn record_open_call() {
    OPEN_CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_lanes_call() {
    LANES_CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback_call() {
    FALLBACK_CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_induce_overflow() {
    INDUCE_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(ws_cap: usize, spelling_cap: usize, edges_cap: usize, inline_cap: usize) {
    PEAK_WS_CAP.fetch_max(ws_cap, Relaxed);
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
}

#[inline(always)]
pub fn record_dict_stats(codes: usize, long_codes: usize, spelling_live: usize, scratch_used: usize) {
    SUM_CODES.fetch_add(codes as u64, Relaxed);
    MAX_CODES.fetch_max(codes, Relaxed);
    SUM_LONG_CODES.fetch_add(long_codes as u64, Relaxed);
    SUM_SPELLING_LIVE.fetch_add(spelling_live as u64, Relaxed);
    MAX_SPELLING_LIVE.fetch_max(spelling_live, Relaxed);
    SUM_LONG_SCRATCH_USED.fetch_add(scratch_used as u64, Relaxed);
    MAX_LONG_SCRATCH_USED.fetch_max(scratch_used, Relaxed);
}

#[inline(always)]
pub fn record_diag_stages(construct: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_CONSTRUCT_NS.fetch_add(construct, Relaxed);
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

pub fn stats() -> [u64; 34] {
    [
        OPEN_CALLS.load(Relaxed) as u64,
        TOUR_CALLS.load(Relaxed) as u64,
        TOUR_VISITS.load(Relaxed) as u64,
        LANES_CALLS.load(Relaxed) as u64,
        FALLBACK_CALLS.load(Relaxed) as u64,
        INDUCE_OVERFLOWS.load(Relaxed) as u64,
        PEAK_WS_CAP.load(Relaxed) as u64,
        PEAK_SPELLING_CAP.load(Relaxed) as u64,
        PEAK_EDGES_CAP.load(Relaxed) as u64,
        PEAK_INLINE_CAP.load(Relaxed) as u64,
        PEAK_REF_TOUR_CAP.load(Relaxed) as u64,
        SUM_PEAK_LIVE_PAGES.load(Relaxed),
        MAX_PEAK_LIVE_PAGES.load(Relaxed) as u64,
        SUM_EVICTED_SEGS.load(Relaxed),
        SUM_REGEN_VISITS.load(Relaxed),
        SUM_STREAM_FLUSHES.load(Relaxed),
        SUM_PHASE_SWITCHES.load(Relaxed),
        SUM_THROTTLE_QUANTA.load(Relaxed),
        SUM_CODES.load(Relaxed),
        MAX_CODES.load(Relaxed) as u64,
        SUM_LONG_CODES.load(Relaxed),
        SUM_SPELLING_LIVE.load(Relaxed),
        MAX_SPELLING_LIVE.load(Relaxed) as u64,
        SUM_LONG_SCRATCH_USED.load(Relaxed),
        MAX_LONG_SCRATCH_USED.load(Relaxed) as u64,
        DIAG_CONSTRUCT_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
    ]
}

// ============================================================================
// Constants & Packed Helpers
// ============================================================================

const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256; // 8 * QUANTUM = 256 codes per page (zero quantum straddling)
const U16_PAGE_BYTES: usize = PAGE_CODES * 2; // 512 B (8 cache lines)
const P12_PAGE_BYTES: usize = (PAGE_CODES / 4) * 6; // 384 B (6 cache lines)
const NONE_PAGE: u16 = u16::MAX;
const MAX_RING_PAGES: usize = 512; // max 256 KiB (u16) or 192 KiB (12-bit)
const SPELL_BATCH_PAGES: usize = 16; // >= 8 KiB codes (~64 KiB output) per phase switch

const ST_UNSTARTED: u8 = 0;
const ST_ACTIVE: u8 = 1;
const ST_DONE: u8 = 2;
const ST_SPELLED: u8 = 3;
const ST_EVICTED: u8 = 4;

#[inline(always)]
fn write_u16_quantum(ws: &mut [u8], page: u16, code_off: usize, batch: &[u16; QUANTUM], len: usize) {
    let base = usize::from(page) * U16_PAGE_BYTES + code_off * 2;
    if len == QUANTUM {
        let dst = &mut ws[base..base + QUANTUM * 2];
        for (chunk, &code) in dst.chunks_exact_mut(2).zip(batch.iter()) {
            chunk.copy_from_slice(&code.to_ne_bytes());
        }
    } else {
        let dst = &mut ws[base..base + len * 2];
        for (chunk, &code) in dst.chunks_exact_mut(2).zip(&batch[..len]) {
            chunk.copy_from_slice(&code.to_ne_bytes());
        }
    }
}

#[inline(always)]
fn write_p12_quantum(ws: &mut [u8], page: u16, code_off: usize, batch: &[u16; QUANTUM], len: usize) {
    let group_off = (code_off / 4) * 6;
    let base = usize::from(page) * P12_PAGE_BYTES + group_off;
    let groups = len.div_ceil(4);
    for g in 0..groups {
        let i = 4 * g;
        let c0 = u64::from(batch[i]);
        let c1 = if i + 1 < len { u64::from(batch[i + 1]) } else { 0 };
        let c2 = if i + 2 < len { u64::from(batch[i + 2]) } else { 0 };
        let c3 = if i + 3 < len { u64::from(batch[i + 3]) } else { 0 };
        let packed = c0 | (c1 << 12) | (c2 << 24) | (c3 << 36);
        let b = packed.to_le_bytes();
        let at = base + 6 * g;
        ws[at..at + 6].copy_from_slice(&b[..6]);
    }
}

#[inline(always)]
fn spell_one<const FLAT_LONG: bool>(
    w: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
    d: &mut usize,
) -> bool {
    let len = widths[w];
    if len == LONG {
        let value = long_word(&slots[w], long);
        let extra = usize::from(FLAT_LONG);
        let cur = *d;
        if cur + value.len() + extra > n {
            return false;
        }
        out[cur..cur + value.len()].copy_from_slice(value);
        if FLAT_LONG {
            out[cur + value.len()] = slots[w][8];
        }
        *d = cur + value.len() + extra;
    } else {
        let cur = *d;
        if cur >= n {
            return false;
        }
        out[cur..cur + INLINE].copy_from_slice(&slots[w]);
        *d = cur + usize::from(len);
    }
    true
}

#[inline(never)]
fn spell_u16_page<const FLAT_LONG: bool>(
    ws: &[u8],
    page: u16,
    count: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
    d: &mut usize,
) -> bool {
    let base = usize::from(page) * U16_PAGE_BYTES;
    let src = &ws[base..base + count * 2];
    let mut cur = *d;
    for chunk in src.chunks_exact(2) {
        let w = u16::from_ne_bytes([chunk[0], chunk[1]]) as usize;
        let len = widths[w];
        if len != LONG {
            if cur >= n {
                return false;
            }
            out[cur..cur + INLINE].copy_from_slice(&slots[w]);
            cur += usize::from(len);
        } else {
            let value = long_word(&slots[w], long);
            let extra = usize::from(FLAT_LONG);
            if cur + value.len() + extra > n {
                return false;
            }
            out[cur..cur + value.len()].copy_from_slice(value);
            if FLAT_LONG {
                out[cur + value.len()] = slots[w][8];
            }
            cur += value.len() + extra;
        }
    }
    *d = cur;
    true
}

#[inline(never)]
fn spell_p12_page<const FLAT_LONG: bool>(
    ws: &[u8],
    page: u16,
    count: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
    d: &mut usize,
) -> bool {
    let base = usize::from(page) * P12_PAGE_BYTES;
    let full_groups = count / 4;
    let rem = count & 3;
    let mut cur = *d;
    for g in 0..full_groups {
        let at = base + 6 * g;
        let v = u64::from_le_bytes([
            ws[at],
            ws[at + 1],
            ws[at + 2],
            ws[at + 3],
            ws[at + 4],
            ws[at + 5],
            0,
            0,
        ]);
        let codes = [
            (v & 0xFFF) as usize,
            ((v >> 12) & 0xFFF) as usize,
            ((v >> 24) & 0xFFF) as usize,
            ((v >> 36) & 0xFFF) as usize,
        ];
        for w in codes {
            let len = widths[w];
            if len != LONG {
                if cur >= n {
                    return false;
                }
                out[cur..cur + INLINE].copy_from_slice(&slots[w]);
                cur += usize::from(len);
            } else {
                let value = long_word(&slots[w], long);
                let extra = usize::from(FLAT_LONG);
                if cur + value.len() + extra > n {
                    return false;
                }
                out[cur..cur + value.len()].copy_from_slice(value);
                if FLAT_LONG {
                    out[cur + value.len()] = slots[w][8];
                }
                cur += value.len() + extra;
            }
        }
    }
    if rem != 0 {
        let at = base + 6 * full_groups;
        let v = u64::from_le_bytes([
            ws[at],
            ws[at + 1],
            ws[at + 2],
            ws[at + 3],
            ws[at + 4],
            ws[at + 5],
            0,
            0,
        ]);
        for k in 0..rem {
            let w = ((v >> (12 * k)) & 0xFFF) as usize;
            if !spell_one::<FLAT_LONG>(w, slots, widths, long, n, out, &mut cur) {
                return false;
            }
        }
    }
    *d = cur;
    true
}

// ============================================================================
// Arena (holds shared L2 workspace + optional RefVecTour parts)
// ============================================================================

#[derive(Default)]
pub(super) struct Arena {
    /// Mutually-exclusive bounded L2 workspace:
    /// - Phase B (`SplitFlat`): `LONG`-only flat scratch tape
    /// - Phase D (`PriorityRingTour`): bounded code-page ring (`<= CAP` bytes)
    pub(super) ws: Vec<u8>,
    /// Used ONLY in `WalkMode::RefVecTour` (reference PR #3070/#3072 baseline)
    ref_parts: Vec<Vec<u16>>,
}

impl Arena {
    /// Prepare the shared workspace to at least `bytes` without uncontrolled Vec doubling.
    #[inline]
    pub(super) fn ensure_ws(&mut self, bytes: usize) {
        if self.ws.len() < bytes {
            if self.ws.capacity() < bytes {
                self.ws.reserve_exact(bytes - self.ws.len());
            }
            self.ws.resize(bytes, 0);
        }
    }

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
        let mode = WALK_MODE.load(Relaxed);
        if mode == WalkMode::StockLanes as u8 || !eligible {
            return false;
        }
        let ok = match mode {
            1 => self.run_ref_vec_tour::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            2 => self.run_priority_ring::<96, 8, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 256, // 128 KiB
            ),
            3 => self.run_priority_ring::<96, 8, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 384, // 192 KiB
            ),
            4 => self.run_priority_ring::<96, 8, true, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 341, // 127.9 KiB (341*384)
            ),
            5 => self.run_priority_ring::<96, 8, false, true, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 256, // 128 KiB throttle
            ),
            6 => self.run_priority_ring::<96, 8, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 128, // 64 KiB stress
            ),
            7 => self.run_priority_ring::<96, 6, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 256, // 128 KiB, L=6
            ),
            8 => self.run_priority_ring::<64, 4, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 256, // 128 KiB, L=4
            ),
            9 => self.run_priority_ring::<96, 8, false, false, FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out, 512, // 256 KiB
            ),
            _ => false,
        };
        if ok {
            TOUR_CALLS.fetch_add(1, Relaxed);
            TOUR_VISITS.fetch_add(links.len(), Relaxed);
        } else {
            out.clear();
        }
        ok
    }

    // ========================================================================
    // Priority-Follower Incremental-Retirement Ring Tour
    // ========================================================================

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_priority_ring<
        const N: usize,
        const LANES: usize,
        const PACK12: bool,
        const THROTTLE: bool,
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
        cap_pages: usize,
    ) -> bool {
        let m = links.len();
        let words = widths.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return false;
        }
        if PACK12 && words > 4096 {
            return false;
        }
        let cap_pages = cap_pages.min(MAX_RING_PAGES);
        let page_bytes = if PACK12 { P12_PAGE_BYTES } else { U16_PAGE_BYTES };
        self.ensure_ws(cap_pages * page_bytes);
        let ws = &mut self.ws[..cap_pages * page_bytes];

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let sentinel_state = (stop << bits) | at[0] as u32;

        let ok = priority_ring_core::<N, LANES, PACK12, THROTTLE, FLAT_LONG>(
            links,
            &at,
            &initial,
            sentinel_state,
            root,
            bits,
            stop,
            ws,
            cap_pages,
            slots,
            widths,
            long,
            n,
            out,
        );

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        ok
    }

    // ========================================================================
    // Reference PR #3070/#3072 96-Vec Tour (for exact same-host baseline)
    // ========================================================================

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_ref_vec_tour<const FLAT_LONG: bool>(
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
        const N: usize = 96;
        const LANES: usize = 8;
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        self.ref_parts.resize_with(N, Vec::new);
        for p in &mut self.ref_parts {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let order = self.ref_run::<N, LANES>(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some(path) = order else {
            return false;
        };
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in &path {
            for &word in &self.ref_parts[fragment] {
                if !spell_one::<FLAT_LONG>(word as usize, slots, widths, long, n, out, &mut d) {
                    return false;
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        let total = self.ref_parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.ref_parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_REF_TOUR_CAP.fetch_max(total, Relaxed);
        true
    }

    #[inline(never)]
    fn ref_run<const N: usize, const LANES: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; N]> {
        let mask = (1u32 << bits) - 1;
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
                self.ref_parts[part].extend_from_slice(&batch[lane][..len]);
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
}

// ============================================================================
// Core Priority-Follower Ring Engine
// ============================================================================

struct RingState<const N: usize> {
    next_page: [u16; MAX_RING_PAGES],
    free_stack: [u16; MAX_RING_PAGES],
    free_top: usize,
    cap_pages: usize,
    peak_live_pages: usize,

    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_tail_len: [u16; N],
    seg_pages: [u16; N],
    seg_state: [u8; N],
    follower: [u8; N],
    seg_steps: [u32; N],

    head_seg: usize,
    spelled_segs: usize,
    d: usize,

    evicted_segs: u64,
    regen_visits: u64,
    stream_flushes: u64,
    phase_switches: u64,
    throttle_quanta: u64,
}

impl<const N: usize> RingState<N> {
    fn new(cap_pages: usize) -> Self {
        let mut free_stack = [0u16; MAX_RING_PAGES];
        for i in 0..cap_pages {
            // LIFO pops from top: put page 0 at top so initial allocations use low addresses sequentially
            free_stack[i] = (cap_pages - 1 - i) as u16;
        }
        Self {
            next_page: [NONE_PAGE; MAX_RING_PAGES],
            free_stack,
            free_top: cap_pages,
            cap_pages,
            peak_live_pages: 0,
            seg_head: [NONE_PAGE; N],
            seg_tail: [NONE_PAGE; N],
            seg_tail_len: [0; N],
            seg_pages: [0; N],
            seg_state: [ST_UNSTARTED; N],
            follower: [N as u8; N],
            seg_steps: [0; N],
            head_seg: 0,
            spelled_segs: 0,
            d: 0,
            evicted_segs: 0,
            regen_visits: 0,
            stream_flushes: 0,
            phase_switches: 0,
            throttle_quanta: 0,
        }
    }

    #[inline(always)]
    fn alloc_page(&mut self) -> Option<u16> {
        if self.free_top == 0 {
            return None;
        }
        self.free_top -= 1;
        let p = self.free_stack[self.free_top];
        self.next_page[usize::from(p)] = NONE_PAGE;
        let live = self.cap_pages - self.free_top;
        if live > self.peak_live_pages {
            self.peak_live_pages = live;
        }
        Some(p)
    }

    #[inline(always)]
    fn free_page(&mut self, p: u16) {
        self.free_stack[self.free_top] = p;
        self.free_top += 1;
    }

    /// Free all pages owned by segment `seg` onto the LIFO free-list.
    fn release_seg_pages(&mut self, seg: usize) {
        let mut p = self.seg_head[seg];
        while p != NONE_PAGE {
            let nxt = self.next_page[usize::from(p)];
            self.free_page(p);
            p = nxt;
        }
        self.seg_head[seg] = NONE_PAGE;
        self.seg_tail[seg] = NONE_PAGE;
        self.seg_tail_len[seg] = 0;
        self.seg_pages[seg] = 0;
    }

    /// Spell all pages currently attached to segment `seg` linearly into `out[self.d..]`,
    /// freeing every page immediately back onto the LIFO free-list.
    fn spell_seg_pages<const PACK12: bool, const FLAT_LONG: bool>(
        &mut self,
        seg: usize,
        ws: &[u8],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> bool {
        let mut p = self.seg_head[seg];
        let tail = self.seg_tail[seg];
        let tail_len = usize::from(self.seg_tail_len[seg]);
        while p != NONE_PAGE {
            let nxt = self.next_page[usize::from(p)];
            let count = if p == tail { tail_len } else { PAGE_CODES };
            let ok = if PACK12 {
                spell_p12_page::<FLAT_LONG>(ws, p, count, slots, widths, long, n, out, &mut self.d)
            } else {
                spell_u16_page::<FLAT_LONG>(ws, p, count, slots, widths, long, n, out, &mut self.d)
            };
            self.free_page(p);
            if !ok {
                // Free remaining pages cleanly before returning false
                let mut q = nxt;
                while q != NONE_PAGE {
                    let qn = self.next_page[usize::from(q)];
                    self.free_page(q);
                    q = qn;
                }
                self.seg_head[seg] = NONE_PAGE;
                self.seg_tail[seg] = NONE_PAGE;
                self.seg_tail_len[seg] = 0;
                self.seg_pages[seg] = 0;
                return false;
            }
            p = nxt;
        }
        self.seg_head[seg] = NONE_PAGE;
        self.seg_tail[seg] = NONE_PAGE;
        self.seg_tail_len[seg] = 0;
        self.seg_pages[seg] = 0;
        true
    }

    /// Count ready contiguous `DONE` pages starting at `head_seg` and return `(ready_pages, prefix_tip)`.
    /// `prefix_tip` skips over both `DONE` and `EVICTED` segments to locate the first unfinished
    /// segment along the true cycle. Returns `None` if a premature cycle is detected.
    fn scan_prefix(&self) -> Option<(usize, usize)> {
        let mut p = self.head_seg;
        let mut ready_pages = 0usize;
        let mut in_done_prefix = true;
        let mut steps = 0usize;
        while steps < N {
            match self.seg_state[p] {
                ST_DONE => {
                    if in_done_prefix {
                        ready_pages += usize::from(self.seg_pages[p]);
                    }
                    let nxt = usize::from(self.follower[p]);
                    if nxt >= N {
                        return None;
                    }
                    p = nxt;
                    steps += 1;
                    if p == 0 && self.spelled_segs + steps < N {
                        return None; // premature cycle on malformed block
                    }
                    if p == 0 {
                        return Some((ready_pages, N));
                    }
                }
                ST_EVICTED => {
                    in_done_prefix = false;
                    let nxt = usize::from(self.follower[p]);
                    if nxt >= N {
                        return None;
                    }
                    p = nxt;
                    steps += 1;
                    if p == 0 && self.spelled_segs + steps < N {
                        return None;
                    }
                    if p == 0 {
                        return Some((ready_pages, N));
                    }
                }
                ST_SPELLED => {
                    return if self.spelled_segs == N {
                        Some((ready_pages, N))
                    } else {
                        None
                    };
                }
                _ => return Some((ready_pages, p)),
            }
        }
        None
    }

    /// Spell all contiguous `DONE` segments starting at `head_seg`.
    fn retire_ready_prefix<const PACK12: bool, const FLAT_LONG: bool>(
        &mut self,
        ws: &[u8],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> bool {
        let mut spelled_any = false;
        while self.spelled_segs < N && self.seg_state[self.head_seg] == ST_DONE {
            let seg = self.head_seg;
            if !self.spell_seg_pages::<PACK12, FLAT_LONG>(seg, ws, slots, widths, long, n, out) {
                return false;
            }
            self.seg_state[seg] = ST_SPELLED;
            self.spelled_segs += 1;
            spelled_any = true;
            let nxt = usize::from(self.follower[seg]);
            if nxt >= N {
                return false;
            }
            self.head_seg = nxt;
            if self.head_seg == 0 && self.spelled_segs < N {
                return false;
            }
        }
        if spelled_any {
            self.phase_switches += 1;
        }
        true
    }

    /// Evict the `DONE` non-`head_seg` segment holding the most pages, freeing them onto `free_stack`.
    /// Returns `true` if a victim was found and evicted.
    fn evict_largest_done(&mut self) -> bool {
        let mut best_seg = N;
        let mut best_pages = 0u16;
        for s in 0..N {
            if s != self.head_seg && self.seg_state[s] == ST_DONE && self.seg_pages[s] > best_pages {
                best_pages = self.seg_pages[s];
                best_seg = s;
            }
        }
        if best_seg == N {
            return false;
        }
        self.release_seg_pages(best_seg);
        self.seg_state[best_seg] = ST_EVICTED;
        self.evicted_segs += 1;
        true
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn priority_ring_core<
    const N: usize,
    const LANES: usize,
    const PACK12: bool,
    const THROTTLE: bool,
    const FLAT_LONG: bool,
>(
    links: &[u32],
    at: &[usize; N],
    initial: &[u32; N],
    sentinel_state: u32,
    root: u32,
    bits: u32,
    stop: u32,
    ws: &mut [u8],
    cap_pages: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    let mask = (1u32 << bits) - 1;
    let m = links.len();
    out.resize(n + INLINE, 0);

    let mut ring = RingState::<N>::new(cap_pages);
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    for k in 0..LANES {
        ring.seg_state[k] = ST_ACTIVE;
    }
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut unstarted_cursor = LANES;
    let mut complete = 0usize;
    let mut taken = 0usize;
    let throttle_reserve = LANES + 4;

    while complete < N {
        // 1. Branchless LANES x QUANTUM absorbing-sentinel edge chase (zero dictionary touches!)
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> bits) as u16;
                let Some(&nxt) = links.get((x & mask) as usize) else {
                    return false;
                };
                state[lane] = nxt;
            }
        }

        // 2. Commit each active lane's 32-code quantum into its bounded ring page chain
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
                return false;
            }
            ring.seg_steps[part] += len as u32;

            // Ensure current tail page has room (since QUANTUM divides PAGE_CODES,
            // a quantum fits cleanly into the current tail iff tail_len < PAGE_CODES).
            if ring.seg_tail[part] == NONE_PAGE || usize::from(ring.seg_tail_len[part]) == PAGE_CODES {
                let page = loop {
                    if let Some(p) = ring.alloc_page() {
                        break p;
                    }
                    // Step A: retire any ready contiguous prefix first (free!)
                    if ring.seg_state[ring.head_seg] == ST_DONE {
                        if !ring.retire_ready_prefix::<PACK12, FLAT_LONG>(
                            ws, slots, widths, long, n, out,
                        ) {
                            return false;
                        }
                        continue;
                    }
                    // Step B: under EvictRegen, evict the largest completed non-head segment
                    if !THROTTLE && ring.evict_largest_done() {
                        continue;
                    }
                    // Step C: if no DONE victim (or THROTTLE mode), reclaim a non-head active lane
                    // (rewind it to UNSTARTED, subtracting its steps from `taken`)
                    let mut best_lane = LANES;
                    let mut best_pages = 0u16;
                    for l2 in 0..LANES {
                        let s2 = owner[l2];
                        if s2 < N && s2 != ring.head_seg && s2 != part && ring.seg_pages[s2] > best_pages
                        {
                            best_pages = ring.seg_pages[s2];
                            best_lane = l2;
                        }
                    }
                    if best_lane < LANES {
                        let victim = owner[best_lane];
                        taken -= ring.seg_steps[victim] as usize;
                        ring.seg_steps[victim] = 0;
                        ring.release_seg_pages(victim);
                        ring.seg_state[victim] = ST_UNSTARTED;
                        if victim < unstarted_cursor {
                            unstarted_cursor = victim;
                        }
                        owner[best_lane] = N;
                        state[best_lane] = sentinel_state;
                        ring.throttle_quanta += 1;
                        continue;
                    }
                    // Step D: extreme corner case — `part == head_seg` itself filled the entire ring!
                    // Stream-spell `head_seg`'s already-accumulated pages directly into `out[d..]`!
                    if part == ring.head_seg && ring.seg_pages[part] > 0 {
                        if !ring.spell_seg_pages::<PACK12, FLAT_LONG>(
                            part, ws, slots, widths, long, n, out,
                        ) {
                            return false;
                        }
                        ring.stream_flushes += 1;
                        ring.phase_switches += 1;
                        continue;
                    }
                    // Step E: even under THROTTLE, if `head_seg` is EVICTED or all pages belong to DONE
                    // segments blocked behind an active `head_seg`, evict largest DONE to guarantee progress!
                    if ring.evict_largest_done() {
                        continue;
                    }
                    // Step F: `part` itself is non-head and holds the pages while `head_seg` is active/evicted
                    if part != ring.head_seg && ring.seg_pages[part] > 0 {
                        // Rewind `part` itself (Wait: we already incremented taken/seg_steps for this quantum)
                        taken -= ring.seg_steps[part] as usize;
                        ring.seg_steps[part] = 0;
                        ring.release_seg_pages(part);
                        ring.seg_state[part] = ST_UNSTARTED;
                        if part < unstarted_cursor {
                            unstarted_cursor = part;
                        }
                        owner[lane] = N;
                        state[lane] = sentinel_state;
                        break NONE_PAGE;
                    }
                    return false;
                };

                if page == NONE_PAGE {
                    continue;
                }
                if ring.seg_head[part] == NONE_PAGE {
                    ring.seg_head[part] = page;
                } else {
                    ring.next_page[usize::from(ring.seg_tail[part])] = page;
                }
                ring.seg_tail[part] = page;
                ring.seg_tail_len[part] = 0;
                ring.seg_pages[part] += 1;
            }

            let tail = ring.seg_tail[part];
            let off = usize::from(ring.seg_tail_len[part]);
            if PACK12 {
                write_p12_quantum(ws, tail, off, &batch[lane], len);
            } else {
                write_u16_quantum(ws, tail, off, &batch[lane], len);
            }
            ring.seg_tail_len[part] = (off + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    return false;
                }
                ring.follower[part] = id as u8;
                ring.seg_state[part] = ST_DONE;
                complete += 1;
                owner[lane] = N;
                state[lane] = sentinel_state;
            }
        }

        // 3. Batched prefix retirement + Priority-Follower lane assignment
        let Some((ready_pages, prefix_tip)) = ring.scan_prefix() else {
            return false;
        };
        if ready_pages >= SPELL_BATCH_PAGES
            || (ready_pages > 0 && ring.free_top < throttle_reserve)
        {
            if !ring.retire_ready_prefix::<PACK12, FLAT_LONG>(ws, slots, widths, long, n, out) {
                return false;
            }
        }

        // Assign idle lanes: Priority 1 = `prefix_tip`, Priority 2 = next UNSTARTED (unless throttled)
        let mut tip_assigned = false;
        for lane in 0..LANES {
            if owner[lane] != N {
                continue;
            }
            if !tip_assigned && prefix_tip < N && ring.seg_state[prefix_tip] == ST_UNSTARTED {
                ring.seg_state[prefix_tip] = ST_ACTIVE;
                owner[lane] = prefix_tip;
                state[lane] = initial[prefix_tip];
                tip_assigned = true;
                continue;
            }
            if THROTTLE && ring.free_top < throttle_reserve {
                ring.throttle_quanta += 1;
                continue;
            }
            while unstarted_cursor < N && ring.seg_state[unstarted_cursor] != ST_UNSTARTED {
                unstarted_cursor += 1;
            }
            if unstarted_cursor < N {
                let next_seg = unstarted_cursor;
                unstarted_cursor += 1;
                ring.seg_state[next_seg] = ST_ACTIVE;
                owner[lane] = next_seg;
                state[lane] = initial[next_seg];
            }
        }
    }

    // 4. Verify exact visit count and single full-cycle anchor permutation
    if taken != m {
        return false;
    }
    let mut visited = [false; N];
    let mut p = 0usize;
    for _ in 0..N {
        if visited[p] {
            return false;
        }
        visited[p] = true;
        let nxt = usize::from(ring.follower[p]);
        if nxt >= N {
            return false;
        }
        p = nxt;
    }
    if p != 0 {
        return false;
    }

    // 5. Retire remaining segments in exact cycle order, regenerating any EVICTED chains in 8-lane bursts!
    while ring.spelled_segs < N {
        if ring.seg_state[ring.head_seg] == ST_DONE {
            if !ring.retire_ready_prefix::<PACK12, FLAT_LONG>(ws, slots, widths, long, n, out) {
                return false;
            }
            continue;
        }
        if ring.seg_state[ring.head_seg] != ST_EVICTED {
            return false;
        }

        // Collect up to LANES consecutive EVICTED segments whose steps fit in the free ring
        let mut regen_list = [N; LANES];
        let mut regen_count = 0usize;
        let mut need_pages = 0usize;
        let mut cur = ring.head_seg;
        while regen_count < LANES && ring.seg_state[cur] == ST_EVICTED {
            let pages_needed = (ring.seg_steps[cur] as usize).div_ceil(PAGE_CODES).max(1);
            if regen_count > 0 && need_pages + pages_needed > ring.free_top {
                break;
            }
            regen_list[regen_count] = cur;
            regen_count += 1;
            need_pages += pages_needed;
            cur = usize::from(ring.follower[cur]);
            if cur == 0 {
                break;
            }
        }

        // Edge case: single evicted segment larger than currently free pages -> direct stream-spell it!
        if regen_count == 1 && need_pages > ring.free_top {
            let seg = regen_list[0];
            let mut st = initial[seg];
            let mut steps = 0u32;
            let mut qbuf = [0u16; QUANTUM];
            loop {
                for step in 0..QUANTUM {
                    qbuf[step] = (st >> bits) as u16;
                    let Some(&nxt) = links.get((st & mask) as usize) else {
                        return false;
                    };
                    st = nxt;
                }
                let done = (st >> bits) == stop;
                let len = if done {
                    qbuf.iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                steps += len as u32;
                ring.regen_visits += len as u64;
                for &code in &qbuf[..len] {
                    if !spell_one::<FLAT_LONG>(
                        code as usize,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                        &mut ring.d,
                    ) {
                        return false;
                    }
                }
                if done {
                    break;
                }
                if steps > ring.seg_steps[seg] {
                    return false;
                }
            }
            if steps != ring.seg_steps[seg] {
                return false;
            }
            ring.seg_state[seg] = ST_SPELLED;
            ring.spelled_segs += 1;
            ring.head_seg = usize::from(ring.follower[seg]);
            ring.stream_flushes += 1;
            ring.phase_switches += 1;
            continue;
        }

        // Parallel LANES-wide branchless regeneration of `regen_list[0..regen_count]`
        let mut r_owner = [N; LANES];
        let mut r_state = [sentinel_state; LANES];
        let mut r_left = regen_count;
        for k in 0..regen_count {
            let seg = regen_list[k];
            r_owner[k] = seg;
            r_state[k] = initial[seg];
        }
        while r_left > 0 {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = r_state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let Some(&nxt) = links.get((x & mask) as usize) else {
                        return false;
                    };
                    r_state[lane] = nxt;
                }
            }
            for lane in 0..LANES {
                let seg = r_owner[lane];
                if seg == N {
                    continue;
                }
                let done = (r_state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                if len == 0 {
                    return false;
                }
                ring.regen_visits += len as u64;
                if ring.seg_tail[seg] == NONE_PAGE
                    || usize::from(ring.seg_tail_len[seg]) == PAGE_CODES
                {
                    let Some(page) = ring.alloc_page() else {
                        return false;
                    };
                    if ring.seg_head[seg] == NONE_PAGE {
                        ring.seg_head[seg] = page;
                    } else {
                        ring.next_page[usize::from(ring.seg_tail[seg])] = page;
                    }
                    ring.seg_tail[seg] = page;
                    ring.seg_tail_len[seg] = 0;
                    ring.seg_pages[seg] += 1;
                }
                let tail = ring.seg_tail[seg];
                let off = usize::from(ring.seg_tail_len[seg]);
                if PACK12 {
                    write_p12_quantum(ws, tail, off, &batch[lane], len);
                } else {
                    write_u16_quantum(ws, tail, off, &batch[lane], len);
                }
                ring.seg_tail_len[seg] = (off + len) as u16;
                if done {
                    ring.seg_state[seg] = ST_DONE;
                    r_owner[lane] = N;
                    r_state[lane] = sentinel_state;
                    r_left -= 1;
                }
            }
        }
        // Immediately retire the regenerated chain (and any DONE segments behind it!)
        if !ring.retire_ready_prefix::<PACK12, FLAT_LONG>(ws, slots, widths, long, n, out) {
            return false;
        }
    }

    if ring.d != n {
        return false;
    }
    out.truncate(n);

    // Record telemetry
    let _ = at;
    SUM_PEAK_LIVE_PAGES.fetch_add(ring.peak_live_pages as u64, Relaxed);
    MAX_PEAK_LIVE_PAGES.fetch_max(ring.peak_live_pages, Relaxed);
    SUM_EVICTED_SEGS.fetch_add(ring.evicted_segs, Relaxed);
    SUM_REGEN_VISITS.fetch_add(ring.regen_visits, Relaxed);
    SUM_STREAM_FLUSHES.fetch_add(ring.stream_flushes, Relaxed);
    SUM_PHASE_SWITCHES.fetch_add(ring.phase_switches, Relaxed);
    SUM_THROTTLE_QUANTA.fetch_add(ring.throttle_quanta, Relaxed);
    true
}
