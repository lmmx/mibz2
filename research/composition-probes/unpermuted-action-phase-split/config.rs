//! Runtime arm configuration, engagement counters, memory capacity gauges, and
//! `--cfg diag` per-stage / per-thread `schedstat` telemetry for
//! `decoder-composition--unpermuted-action-phase-split`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

/// Experimental arm selector:
/// - 0: `C`     — Stock OpenCells (control)
/// - 1: `FT`    — Reference PR #3072 Flat (512 KiB) + 96-Vec Tour (2.22 MB)
/// - 2: `WB_L`  — Width-Bucketed Shared-Base Split-Flat (`WB_Flat`) on 4-lane `lanes::walk`
/// - 3: `UPW_4` — `WB_Flat` + 4-lane absorbing-sentinel unpermuted linked-slab phase split + 1-pass AVX2 RLE1/CRC
/// - 4: `UPW_8` — `WB_Flat` + 8-lane absorbing-sentinel unpermuted linked-slab phase split + 1-pass AVX2 RLE1/CRC
/// - 5: `HYB`   — `WB_Flat` + L2-capped (`m <= M_CUT`, `<= 128 KiB`) flat-arena tour / `UPW_8` hybrid
static ARM: AtomicU8 = AtomicU8::new(0);
/// Runtime-configurable slab size for UPW screening (`2048` or `4096`, default `2048`).
static UPW_SLAB_BYTES: AtomicUsize = AtomicUsize::new(2048);
/// Runtime-configurable wavefront quantum for UPW screening (`32` or `64`, default `64`).
static UPW_QUANTUM: AtomicUsize = AtomicUsize::new(64);
/// Runtime-configurable hybrid `m` threshold (`65536` or `98304`, default `65536`).
static HYB_M_CUT: AtomicUsize = AtomicUsize::new(65_536);

pub const ARM_C: u8 = 0;
pub const ARM_FT: u8 = 1;
pub const ARM_WB_L: u8 = 2;
pub const ARM_UPW_4: u8 = 3;
pub const ARM_UPW_8: u8 = 4;
pub const ARM_HYB: u8 = 5;

// Engagement & capacity counters (updated once per block, outside hot loops)
static OPEN_CALLS: AtomicUsize = AtomicUsize::new(0);
static WB_USED: AtomicUsize = AtomicUsize::new(0);
static WB_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static WB_LANES_USED: AtomicUsize = AtomicUsize::new(0);
static UPW_USED: AtomicUsize = AtomicUsize::new(0);
static HYB_TOUR_USED: AtomicUsize = AtomicUsize::new(0);
static FT_TOUR_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_USED: AtomicUsize = AtomicUsize::new(0);
static TOTAL_VISITS: AtomicUsize = AtomicUsize::new(0);

static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_LONG_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SHORT16_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_ACTION_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_UPW_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);

// Census / diag counters
static SUM_CODES: AtomicU64 = AtomicU64::new(0);
static MAX_CODES: AtomicU64 = AtomicU64::new(0);
static SUM_ACT2: AtomicU64 = AtomicU64::new(0);
static SUM_ACT3: AtomicU64 = AtomicU64::new(0);
static SUM_ACT4: AtomicU64 = AtomicU64::new(0);
static SUM_ACT8: AtomicU64 = AtomicU64::new(0);
static SUM_ACT16: AtomicU64 = AtomicU64::new(0);
static SUM_ACT_LONG: AtomicU64 = AtomicU64::new(0);
static SUM_LONG_DEDUP_HITS: AtomicU64 = AtomicU64::new(0);
static SUM_LONG_SAME_NODE_HITS: AtomicU64 = AtomicU64::new(0);
static SUM_SPELLING_LIVE: AtomicU64 = AtomicU64::new(0);
static MAX_SPELLING_LIVE: AtomicU64 = AtomicU64::new(0);
static SUM_ACTION_BYTES: AtomicU64 = AtomicU64::new(0);
static BLOCKS_M_LE_64K: AtomicU64 = AtomicU64::new(0);
static BLOCKS_M_LE_96K: AtomicU64 = AtomicU64::new(0);

// Diagnostic stage timings (active under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_RLE_CRC_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_WAIT_NS: AtomicU64 = AtomicU64::new(0);

pub fn configure(arm: u8, slab_bytes: usize, quantum: usize, m_cut: usize) {
    ARM.store(arm, Relaxed);
    UPW_SLAB_BYTES.store(slab_bytes, Relaxed);
    UPW_QUANTUM.store(quantum, Relaxed);
    HYB_M_CUT.store(m_cut, Relaxed);
    for v in [
        &OPEN_CALLS,
        &WB_USED,
        &WB_OVERFLOWS,
        &WB_LANES_USED,
        &UPW_USED,
        &HYB_TOUR_USED,
        &FT_TOUR_USED,
        &FALLBACK_USED,
        &TOTAL_VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_LONG_SCRATCH_CAP,
        &PEAK_SHORT16_CAP,
        &PEAK_ACTION_BYTES,
        &PEAK_EDGES_CAP,
        &PEAK_UPW_SCRATCH_CAP,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &SUM_CODES,
        &MAX_CODES,
        &SUM_ACT2,
        &SUM_ACT3,
        &SUM_ACT4,
        &SUM_ACT8,
        &SUM_ACT16,
        &SUM_ACT_LONG,
        &SUM_LONG_DEDUP_HITS,
        &SUM_LONG_SAME_NODE_HITS,
        &SUM_SPELLING_LIVE,
        &MAX_SPELLING_LIVE,
        &SUM_ACTION_BYTES,
        &BLOCKS_M_LE_64K,
        &BLOCKS_M_LE_96K,
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_RLE_CRC_NS,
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
pub fn arm() -> u8 {
    ARM.load(Relaxed)
}

#[inline(always)]
pub fn upw_slab_bytes() -> usize {
    UPW_SLAB_BYTES.load(Relaxed)
}

#[inline(always)]
pub fn upw_quantum() -> usize {
    UPW_QUANTUM.load(Relaxed)
}

#[inline(always)]
pub fn hyb_m_cut() -> usize {
    HYB_M_CUT.load(Relaxed)
}

#[inline(always)]
pub fn uses_wb_flat() -> bool {
    arm() >= ARM_WB_L
}

#[inline(always)]
pub fn uses_direct_rle() -> bool {
    arm() >= ARM_UPW_4
}

#[inline(always)]
pub fn record_open_entry(wb: bool, m: usize) {
    OPEN_CALLS.fetch_add(1, Relaxed);
    if wb {
        WB_USED.fetch_add(1, Relaxed);
    }
    if m <= 65_536 {
        BLOCKS_M_LE_64K.fetch_add(1, Relaxed);
    }
    if m <= 98_304 {
        BLOCKS_M_LE_96K.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_wb_overflow() {
    WB_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_wb_lanes(visits: usize) {
    WB_LANES_USED.fetch_add(1, Relaxed);
    TOTAL_VISITS.fetch_add(visits, Relaxed);
}

#[inline(always)]
pub fn record_upw(visits: usize, scratch_cap: usize) {
    UPW_USED.fetch_add(1, Relaxed);
    TOTAL_VISITS.fetch_add(visits, Relaxed);
    PEAK_UPW_SCRATCH_CAP.fetch_max(scratch_cap, Relaxed);
}

#[inline(always)]
pub fn record_hyb_tour(visits: usize, tour_cap: usize) {
    HYB_TOUR_USED.fetch_add(1, Relaxed);
    TOTAL_VISITS.fetch_add(visits, Relaxed);
    PEAK_TOUR_CAP.fetch_max(tour_cap, Relaxed);
}

#[inline(always)]
pub fn record_ft_tour(visits: usize, tour_cap: usize) {
    FT_TOUR_USED.fetch_add(1, Relaxed);
    TOTAL_VISITS.fetch_add(visits, Relaxed);
    PEAK_TOUR_CAP.fetch_max(tour_cap, Relaxed);
}

#[inline(always)]
pub fn record_fallback() {
    FALLBACK_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(
    spelling_cap: usize,
    long_scratch_cap: usize,
    short16_cap: usize,
    action_bytes: usize,
    edges_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_LONG_SCRATCH_CAP.fetch_max(long_scratch_cap, Relaxed);
    PEAK_SHORT16_CAP.fetch_max(short16_cap, Relaxed);
    PEAK_ACTION_BYTES.fetch_max(action_bytes, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
}

#[allow(clippy::too_many_arguments)]
pub fn record_wb_census(
    total_codes: usize,
    n2: usize,
    n3: usize,
    n4: usize,
    n8: usize,
    n16: usize,
    nlong: usize,
    dedup_hits: usize,
    same_node_hits: usize,
    spelling_live: usize,
    action_bytes: usize,
) {
    SUM_CODES.fetch_add(total_codes as u64, Relaxed);
    MAX_CODES.fetch_max(total_codes as u64, Relaxed);
    SUM_ACT2.fetch_add(n2 as u64, Relaxed);
    SUM_ACT3.fetch_add(n3 as u64, Relaxed);
    SUM_ACT4.fetch_add(n4 as u64, Relaxed);
    SUM_ACT8.fetch_add(n8 as u64, Relaxed);
    SUM_ACT16.fetch_add(n16 as u64, Relaxed);
    SUM_ACT_LONG.fetch_add(nlong as u64, Relaxed);
    SUM_LONG_DEDUP_HITS.fetch_add(dedup_hits as u64, Relaxed);
    SUM_LONG_SAME_NODE_HITS.fetch_add(same_node_hits as u64, Relaxed);
    SUM_SPELLING_LIVE.fetch_add(spelling_live as u64, Relaxed);
    MAX_SPELLING_LIVE.fetch_max(spelling_live as u64, Relaxed);
    SUM_ACTION_BYTES.fetch_add(action_bytes as u64, Relaxed);
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64, rle_crc: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
    DIAG_RLE_CRC_NS.fetch_add(rle_crc, Relaxed);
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
            DIAG_MAGIC_WAIT_NS.fetch_add(dw, Relaxed);
        }
    }
}

pub fn stats() -> [usize; 16] {
    [
        OPEN_CALLS.load(Relaxed),
        WB_USED.load(Relaxed),
        WB_OVERFLOWS.load(Relaxed),
        WB_LANES_USED.load(Relaxed),
        UPW_USED.load(Relaxed),
        HYB_TOUR_USED.load(Relaxed),
        FT_TOUR_USED.load(Relaxed),
        FALLBACK_USED.load(Relaxed),
        TOTAL_VISITS.load(Relaxed),
        PEAK_TOUR_CAP.load(Relaxed),
        PEAK_SPELLING_CAP.load(Relaxed),
        PEAK_LONG_SCRATCH_CAP.load(Relaxed),
        PEAK_SHORT16_CAP.load(Relaxed),
        PEAK_ACTION_BYTES.load(Relaxed),
        PEAK_EDGES_CAP.load(Relaxed),
        PEAK_UPW_SCRATCH_CAP.load(Relaxed),
    ]
}

pub fn census_and_diag() -> [u64; 26] {
    [
        SUM_CODES.load(Relaxed),
        MAX_CODES.load(Relaxed),
        SUM_ACT2.load(Relaxed),
        SUM_ACT3.load(Relaxed),
        SUM_ACT4.load(Relaxed),
        SUM_ACT8.load(Relaxed),
        SUM_ACT16.load(Relaxed),
        SUM_ACT_LONG.load(Relaxed),
        SUM_LONG_DEDUP_HITS.load(Relaxed),
        SUM_LONG_SAME_NODE_HITS.load(Relaxed),
        SUM_SPELLING_LIVE.load(Relaxed),
        MAX_SPELLING_LIVE.load(Relaxed),
        SUM_ACTION_BYTES.load(Relaxed),
        BLOCKS_M_LE_64K.load(Relaxed),
        BLOCKS_M_LE_96K.load(Relaxed),
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_RLE_CRC_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAGIC_WAIT_NS.load(Relaxed),
    ]
}
