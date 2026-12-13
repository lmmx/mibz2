//! Action64 emitters (`lanes_a64`, `MacroWindow`, `Tour`, scalar/XOR fallbacks) +
//! matched runtime configuration, census, and telemetry.
//! All code is strictly `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, repeat, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

// Dictionary modes
pub const DICT_STOCK: u8 = 0;
pub const DICT_FLAT: u8 = 1;
pub const DICT_REGFLAT0: u8 = 2; // RegFlat7 (<=7B no dedup, >=8B dedup/compact -> Action64)
pub const DICT_REGFLAT1: u8 = 3; // RegFlat7 (<=7B 1-mul u64 dedup, >=8B dedup/compact -> Action64)
pub const DICT_STOCK_A64: u8 = 4; // Stock dict converted to Action64 (isolates Action64 walk)

// Walk modes
pub const WALK_LANES: u8 = 0; // Stock 4-lane bounded-slab (or lanes_a64 for Action64)
pub const WALK_MW512: u8 = 1; // MacroWindow(W=512, A=16, SLAB=4096)
pub const WALK_MW1024: u8 = 2; // MacroWindow(W=1024, A=16, SLAB=4096)
pub const WALK_MW2048: u8 = 3; // MacroWindow(W=2048, A=16, SLAB=4096)
pub const WALK_MW4096: u8 = 4; // MacroWindow(W=4096, A=16, SLAB=4096)
pub const WALK_MW1024_A32: u8 = 5; // MacroWindow(W=1024, A=32, SLAB=4096)
pub const WALK_MW2048_A32: u8 = 6; // MacroWindow(W=2048, A=32, SLAB=4096)
pub const WALK_TOUR: u8 = 7; // 96-anchor 8-lane absorbing-sentinel Tour (reference)
pub const WALK_MW1024_A32_S2K: u8 = 8; // MacroWindow(W=1024, A=32, SLAB=2048)

static DICT_MODE: AtomicU8 = AtomicU8::new(DICT_STOCK);
static WALK_MODE: AtomicU8 = AtomicU8::new(WALK_LANES);

// Engagement & capacity counters
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REGFLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static MW_CALLS: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_USED: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_WALK_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_DICT_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);

// Diagnostic stage & thread schedstat counters (active under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_SLICES: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_SLICES: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_SLICES: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SCRATCH_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SCRATCH_USED: AtomicUsize = AtomicUsize::new(0);

// Census counters (active under --cfg census)
static CEN_CODES_1: AtomicU64 = AtomicU64::new(0);
static CEN_CODES_2_7: AtomicU64 = AtomicU64::new(0);
static CEN_CODES_8_16: AtomicU64 = AtomicU64::new(0);
static CEN_CODES_17P: AtomicU64 = AtomicU64::new(0);
static CEN_VISITS_1: AtomicU64 = AtomicU64::new(0);
static CEN_VISITS_2_7: AtomicU64 = AtomicU64::new(0);
static CEN_VISITS_8_16: AtomicU64 = AtomicU64::new(0);
static CEN_VISITS_17P: AtomicU64 = AtomicU64::new(0);
static CEN_BYTES_1: AtomicU64 = AtomicU64::new(0);
static CEN_BYTES_2_7: AtomicU64 = AtomicU64::new(0);
static CEN_BYTES_8_16: AtomicU64 = AtomicU64::new(0);
static CEN_BYTES_17P: AtomicU64 = AtomicU64::new(0);

pub fn configure(dict: u8, walk: u8) {
    DICT_MODE.store(dict, Relaxed);
    WALK_MODE.store(walk, Relaxed);
    for v in [
        &CALLS,
        &REGFLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &MW_CALLS,
        &LANES_USED,
        &FALLBACK_USED,
        &VISITS,
        &PEAK_WALK_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_SCRATCH_CAP,
        &PEAK_DICT_CAP,
        &PEAK_EDGES_CAP,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_SPELLING_USED,
        &DIAG_SUM_SPELLING_USED,
        &DIAG_MAX_SCRATCH_USED,
        &DIAG_SUM_SCRATCH_USED,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_SCANNER_SLICES,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_WORKER_SLICES,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_MAGIC_WAIT_NS,
        &DIAG_MAGIC_SLICES,
        &CEN_CODES_1,
        &CEN_CODES_2_7,
        &CEN_CODES_8_16,
        &CEN_CODES_17P,
        &CEN_VISITS_1,
        &CEN_VISITS_2_7,
        &CEN_VISITS_8_16,
        &CEN_VISITS_17P,
        &CEN_BYTES_1,
        &CEN_BYTES_2_7,
        &CEN_BYTES_8_16,
        &CEN_BYTES_17P,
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
pub fn uses_action64(dict: u8) -> bool {
    matches!(dict, DICT_REGFLAT0 | DICT_REGFLAT1 | DICT_STOCK_A64)
}

#[inline(always)]
pub fn record_open_entry(is_regflat: bool) {
    CALLS.fetch_add(1, Relaxed);
    if is_regflat {
        REGFLAT_USED.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_lanes() {
    LANES_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback() {
    FALLBACK_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(
    spelling_cap: usize,
    scratch_cap: usize,
    dict_cap: usize,
    edges_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_SCRATCH_CAP.fetch_max(scratch_cap, Relaxed);
    PEAK_DICT_CAP.fetch_max(dict_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
}

pub fn stats() -> [usize; 13] {
    [
        &CALLS,
        &REGFLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &MW_CALLS,
        &LANES_USED,
        &FALLBACK_USED,
        &VISITS,
        &PEAK_WALK_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_SCRATCH_CAP,
        &PEAK_DICT_CAP,
        &PEAK_EDGES_CAP,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_dict(codes: usize, spelling_used: usize, scratch_used: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_MAX_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used, Relaxed);
    DIAG_MAX_SCRATCH_USED.fetch_max(scratch_used, Relaxed);
    DIAG_SUM_SCRATCH_USED.fetch_add(scratch_used, Relaxed);
}

pub fn record_census_actions(actions: &[u64]) {
    let (mut c1, mut c2, mut c8, mut c17) = (0u64, 0u64, 0u64, 0u64);
    for &act in actions {
        let len = if (act as i64) >= 0 {
            (act >> 56) as usize
        } else {
            ((act >> 32) & 0x7FFF_FFFF) as usize
        };
        if len == 1 {
            c1 += 1;
        } else if len <= 7 {
            c2 += 1;
        } else if len <= 16 {
            c8 += 1;
        } else {
            c17 += 1;
        }
    }
    CEN_CODES_1.fetch_add(c1, Relaxed);
    CEN_CODES_2_7.fetch_add(c2, Relaxed);
    CEN_CODES_8_16.fetch_add(c8, Relaxed);
    CEN_CODES_17P.fetch_add(c17, Relaxed);
}

pub fn record_census_visits_a64(edges: &[u32], bits: u32, actions: &[u64]) {
    let (mut v1, mut v2, mut v8, mut v17) = (0u64, 0u64, 0u64, 0u64);
    let (mut b1, mut b2, mut b8, mut b17) = (0u64, 0u64, 0u64, 0u64);
    for &e in edges {
        let code = (e >> bits) as usize;
        let act = actions[code];
        let len = if (act as i64) >= 0 {
            (act >> 56) as usize
        } else {
            ((act >> 32) & 0x7FFF_FFFF) as usize
        };
        if len == 1 {
            v1 += 1;
            b1 += 1;
        } else if len <= 7 {
            v2 += 1;
            b2 += len as u64;
        } else if len <= 16 {
            v8 += 1;
            b8 += len as u64;
        } else {
            v17 += 1;
            b17 += len as u64;
        }
    }
    CEN_VISITS_1.fetch_add(v1, Relaxed);
    CEN_VISITS_2_7.fetch_add(v2, Relaxed);
    CEN_VISITS_8_16.fetch_add(v8, Relaxed);
    CEN_VISITS_17P.fetch_add(v17, Relaxed);
    CEN_BYTES_1.fetch_add(b1, Relaxed);
    CEN_BYTES_2_7.fetch_add(b2, Relaxed);
    CEN_BYTES_8_16.fetch_add(b8, Relaxed);
    CEN_BYTES_17P.fetch_add(b17, Relaxed);
}

pub fn census_stats() -> [u64; 12] {
    [
        &CEN_CODES_1,
        &CEN_CODES_2_7,
        &CEN_CODES_8_16,
        &CEN_CODES_17P,
        &CEN_VISITS_1,
        &CEN_VISITS_2_7,
        &CEN_VISITS_8_16,
        &CEN_VISITS_17P,
        &CEN_BYTES_1,
        &CEN_BYTES_2_7,
        &CEN_BYTES_8_16,
        &CEN_BYTES_17P,
    ]
    .map(|v| v.load(Relaxed))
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
    let ds = end.2.saturating_sub(start.2);
    match role {
        0 => {
            DIAG_SCANNER_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_SCANNER_WAIT_NS.fetch_add(dw, Relaxed);
            DIAG_SCANNER_SLICES.fetch_add(ds, Relaxed);
        }
        1 => {
            DIAG_WORKER_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_WORKER_WAIT_NS.fetch_add(dw, Relaxed);
            DIAG_WORKER_SLICES.fetch_add(ds, Relaxed);
        }
        _ => {
            DIAG_MAGIC_RUN_NS.fetch_add(dr, Relaxed);
            DIAG_MAGIC_WAIT_NS.fetch_add(dw, Relaxed);
            DIAG_MAGIC_SLICES.fetch_add(ds, Relaxed);
        }
    }
}

pub fn diag_stats() -> [u64; 19] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_SCANNER_SLICES.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_SLICES.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAGIC_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_SLICES.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_MAX_SPELLING_USED.load(Relaxed) as u64,
        DIAG_SUM_SPELLING_USED.load(Relaxed) as u64,
        DIAG_MAX_SCRATCH_USED.load(Relaxed) as u64,
        DIAG_SUM_SCRATCH_USED.load(Relaxed) as u64,
    ]
}

// ============================================================================
// 1. Scalar & Bidirectional Fallback Emitters for Action64
// ============================================================================

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_a64(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    actions: &[u64],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let act = actions[code];
        if (act as i64) >= 0 {
            out[at..at + 8].copy_from_slice(&act.to_le_bytes());
            at += (act >> 56) as usize;
        } else {
            let start = act as u32 as usize;
            let wlen = ((act >> 32) & 0x7FFF_FFFF) as usize;
            let take = wlen.min(n - at);
            out[at..at + take].copy_from_slice(&spelling[start..start + take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_bidirectional_a64(
    edges: &[u32],
    spelling: &[u8],
    actions: &[u64],
    n: usize,
    mark: u32,
    before: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mask = (1 << bits) - 1;
    let (mut prev, mut front) = (before, mark);
    let (mut back, mut next) = (before, mark);
    let (mut lo, mut hi) = (0, n);
    for pair in 0..=edges.len() / 2 {
        if lo == hi || (pair != 0 && front == next) {
            break;
        }
        let ef = edges[front as usize];
        let cf = (ef >> bits) as usize;
        let single = front == back;
        let af = actions[cf];
        if (af as i64) >= 0 {
            let lf = (af >> 56) as usize;
            let take = lf.min(hi - lo);
            let bytes = af.to_le_bytes();
            out[lo..lo + take].copy_from_slice(&bytes[..take]);
            lo += take;
        } else {
            let start = af as u32 as usize;
            let wlen = ((af >> 32) & 0x7FFF_FFFF) as usize;
            let take = wlen.min(hi - lo);
            out[lo..lo + take].copy_from_slice(&spelling[start..start + take]);
            lo += take;
        }
        if single {
            break;
        }
        let eb = edges[back as usize];
        let cb = (eb >> bits) as usize;
        let ab = actions[cb];
        if (ab as i64) >= 0 {
            let lb = (ab >> 56) as usize;
            let take = lb.min(hi - lo);
            let bytes = ab.to_le_bytes();
            out[hi - take..hi].copy_from_slice(&bytes[lb - take..lb]);
            hi -= take;
        } else {
            let start = ab as u32 as usize;
            let wlen = ((ab >> 32) & 0x7FFF_FFFF) as usize;
            let take = wlen.min(hi - lo);
            out[hi - take..hi].copy_from_slice(&spelling[start + wlen - take..start + wlen]);
            hi -= take;
        }
        (prev, front) = (front, (ef & mask) ^ prev);
        (next, back) = (back, (eb & mask) ^ next);
    }
    if lo < hi {
        out.copy_within(hi..n, lo);
        out.truncate(lo + (n - hi));
        repeat(n, out);
    } else {
        out.truncate(n);
    }
}

// ============================================================================
// 2. Action64 4-Lane Bounded-Slab Walk (`lanes_a64`, 0 B tour tape!)
// ============================================================================

const L4_ANCHORS: usize = 16;
const L4_SLAB: usize = 4 * 1024;
const L4_LANES: usize = 4;
const L4_MAX_TAILS: usize = L4_ANCHORS * L4_SLAB;
const TAG: u32 = 1 << 31;

#[derive(Default)]
pub(super) struct LanesA64Arena {
    slabs: Vec<Box<[u8; L4_SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl LanesA64Arena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }
    fn take_slab(&mut self) -> Box<[u8; L4_SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; L4_SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }
    fn return_slab(&mut self, slab: Box<[u8; L4_SLAB]>) {
        self.slabs.push(slab);
    }
    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > L4_MAX_TAILS {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(L4_MAX_TAILS);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
    fn cap_bytes(&self) -> usize {
        self.slabs.len() * L4_SLAB
            + self.tails.capacity()
            + self.chunk_seg.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }
}

struct Lane4 {
    slab: Box<[u8; L4_SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct WalkA64<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    actions: &'a [u64],
    bits: u32,
    mask: u32,
    arena: &'a mut LanesA64Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; L4_ANCHORS],
    ends: [u32; L4_ANCHORS],
    tail_span: [(u32, u16); L4_ANCHORS],
    next: usize,
    bad: bool,
}

impl WalkA64<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane4) -> bool {
        if self.out.len() + L4_SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut Lane4, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let act = self.actions[code];
        let o = usize::from(lane.off);
        if (act as i64) >= 0 && o <= L4_SLAB - 8 {
            lane.slab[o..o + 8].copy_from_slice(&act.to_le_bytes());
            lane.off = (o + (act >> 56) as usize) as u16;
        } else {
            self.spill_word(lane, act);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane4, act: u64) {
        let inline_buf;
        let mut word: &[u8] = if (act as i64) >= 0 {
            inline_buf = act.to_le_bytes();
            &inline_buf[..(act >> 56) as usize]
        } else {
            let start = act as u32 as usize;
            let wlen = ((act >> 32) & 0x7FFF_FFFF) as usize;
            &self.spelling[start..start + wlen]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(L4_SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == L4_SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut Lane4) -> bool {
        loop {
            if self.next == L4_ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < L4_ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane4) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == L4_SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [Lane4]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let actions = self.actions;
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let act = actions[code];
                let o = off[i];
                if (act as i64) >= 0 && o <= L4_SLAB - 8 {
                    lanes[i].slab[o..o + 8].copy_from_slice(&act.to_le_bytes());
                    off[i] = o + (act >> 56) as usize;
                } else if (act as i64) < 0 {
                    let start = act as u32 as usize;
                    let wlen = ((act >> 32) & 0x7FFF_FFFF) as usize;
                    if wlen <= 16 && o <= L4_SLAB - 16 {
                        lanes[i].slab[o..o + 16].copy_from_slice(&spelling[start..start + 16]);
                        off[i] = o + wlen;
                    } else if wlen <= L4_SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(&spelling[start..start + wlen]);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], act);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], act);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_lanes_a64(
    edges: &mut [u32],
    spelling: &[u8],
    actions: &[u64],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut LanesA64Arena,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let anchors: [u32; L4_ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / L4_ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let mut w = WalkA64 {
        edges,
        spelling,
        actions,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; L4_ANCHORS],
        tail_span: [(0, 0); L4_ANCHORS],
        next: 0,
        bad: false,
    };
    let mut lanes: Vec<Lane4> = Vec::with_capacity(L4_LANES);
    for _ in 0..L4_LANES {
        let slab = w.arena.take_slab();
        let mut lane = Lane4 {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4>(&mut lanes),
            3 => w.run::<3>(&mut lanes),
            2 => w.run::<2>(&mut lanes),
            _ => w.run::<1>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        emit_a64(edges, &[], spelling, actions, n, mark, bits, out);
        return;
    }
    let mut cycle_segs = [0u8; L4_ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; L4_ANCHORS];
    let mut seg = 0usize;
    for _ in 0..L4_ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let f = arena.chunk_seg.len();
    let mut seg_chunks = [0usize; L4_ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.order.len();
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        if !in_cycle[usize::from(owner)] {
            arena.order.push(chunk_id as u16);
        }
    }
    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = arena.slabs[0].as_mut_slice();
        for start in 0..f {
            if arena.visited[start] || usize::from(arena.order[start]) == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * L4_SLAB..(start + 1) * L4_SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    out[cur * L4_SLAB..(cur + 1) * L4_SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(next * L4_SLAB..(next + 1) * L4_SLAB, cur * L4_SLAB);
                cur = next;
            }
        }
    }
    let mut cycle_bytes = on_cycle_chunks * L4_SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit_a64(edges, &[], spelling, actions, n, mark, bits, out);
        return;
    }
    let mut src = on_cycle_chunks * L4_SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
        let full_bytes = seg_chunks[usize::from(s)] * L4_SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
    }
    repeat(n, out);
    LANES_USED.fetch_add(1, Relaxed);
    VISITS.fetch_add(m, Relaxed);
    PEAK_WALK_CAP.fetch_max(arena.cap_bytes(), Relaxed);
}

// ============================================================================
// 3. MacroWindow<W, A, SLAB>: Phase-Boundary Decoupled 8-Lane Walk
//    Fixed `8 * W * 2 B` window buffer + lane-serialized 1-slab-at-a-time spelling
// ============================================================================

const MW_LANES: usize = 8;
const MW_Q: usize = 32;
const MW_MAX_EV: usize = 16;

#[derive(Default)]
pub(super) struct MacroArena {
    win: Vec<u16>,
    slabs: Vec<u8>,
    tails: Vec<u8>,
    chunk_seg: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl MacroArena {
    fn prepare(&mut self, w: usize, slab: usize) {
        let need_win = MW_LANES * w;
        if self.win.len() < need_win {
            self.win.resize(need_win, 0);
        }
        let need_slabs = MW_LANES * slab;
        if self.slabs.len() < need_slabs {
            self.slabs.resize(need_slabs, 0);
        }
        self.tails.clear();
        self.chunk_seg.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn cap_bytes(&self) -> usize {
        self.win.capacity() * 2
            + self.slabs.capacity()
            + self.tails.capacity()
            + self.chunk_seg.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    #[inline(always)]
    fn push_tail_vec(tails: &mut Vec<u8>, bytes: &[u8], max_tails: usize) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = tails.len();
        let need = start.checked_add(len)?;
        if need > max_tails {
            return None;
        }
        if tails.capacity() < need {
            let target = (tails.capacity().saturating_mul(2))
                .max(need)
                .min(max_tails);
            tails.reserve_exact(target - tails.len());
        }
        tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_a64<const W: usize, const A: usize, const SLAB: usize>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        actions: &[u64],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(A..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if actions.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        self.prepare(W, SLAB);
        out.clear();
        if out.capacity() < n {
            out.reserve_exact(n);
        }

        let at: [usize; A] = std::array::from_fn(|i| (root as usize + i * m / A) % m);
        let initial: [u32; A] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let ok = self.run_a64::<W, A, SLAB>(links, &initial, root, bits, stop, actions, spelling, n, out);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if ok {
            MW_CALLS.fetch_add(1, Relaxed);
            VISITS.fetch_add(m, Relaxed);
            PEAK_WALK_CAP.fetch_max(self.cap_bytes(), Relaxed);
        }
        ok
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_a64<const W: usize, const A: usize, const SLAB: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; A],
        root: u32,
        bits: u32,
        stop: u32,
        actions: &[u64],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let max_tails = A * SLAB;

        let mut follower = [A; A];
        let mut owner: [usize; MW_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; MW_LANES] = std::array::from_fn(|k| initial[k]);
        let mut active_seg: [u8; MW_LANES] = std::array::from_fn(|k| k as u8);
        let mut slab_off: [usize; MW_LANES] = [0; MW_LANES];
        let mut tail_span: [(u32, u16); A] = [(0, 0); A];
        let mut next = MW_LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut batch = [[0u16; MW_Q]; MW_LANES];

        while complete < A {
            let mut pos = [0usize; MW_LANES];
            let mut ev_len = [0usize; MW_LANES];
            let mut ev = [[(0u16, 0u8, 0u8); MW_MAX_EV]; MW_LANES];
            let mut full = false;

            // MACRO-PHASE 1: Pure 8-lane branchless chase into fixed `win` buffer
            while complete < A && !full {
                for step in 0..MW_Q {
                    for lane in 0..MW_LANES {
                        let x = state[lane];
                        batch[lane][step] = (x >> bits) as u16;
                        let Some(&nx) = links.get((x & mask) as usize) else {
                            return false;
                        };
                        state[lane] = nx;
                    }
                }
                for lane in 0..MW_LANES {
                    let part = owner[lane];
                    if part == A {
                        continue;
                    }
                    let done = (state[lane] >> bits) == stop;
                    let len = if done {
                        batch[lane]
                            .iter()
                            .position(|&x| x == stop as u16)
                            .unwrap_or(MW_Q)
                    } else {
                        MW_Q
                    };
                    taken += len;
                    if taken > m || len == 0 {
                        return false;
                    }
                    let base = lane * W + pos[lane];
                    self.win[base..base + len].copy_from_slice(&batch[lane][..len]);
                    let p1 = pos[lane] + len;
                    pos[lane] = p1;
                    if done {
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * A).div_ceil(m);
                        if id >= A || id * m / A != offset {
                            return false;
                        }
                        follower[part] = id;
                        complete += 1;
                        let next_part = if next < A {
                            let np = next;
                            next += 1;
                            owner[lane] = np;
                            state[lane] = initial[np];
                            np
                        } else {
                            owner[lane] = A;
                            A
                        };
                        let ei = ev_len[lane];
                        ev[lane][ei] = (p1 as u16, part as u8, next_part as u8);
                        ev_len[lane] = ei + 1;
                        if ei + 1 == MW_MAX_EV {
                            full = true;
                        }
                    }
                    if p1 + MW_Q > W {
                        full = true;
                    }
                }
            }

            // MACRO-PHASE 2: Lane-serialized 1-slab-at-a-time sequential Action64 spelling
            for lane in 0..MW_LANES {
                let total_lane = pos[lane];
                if total_lane == 0 {
                    continue;
                }
                let win_base = lane * W;
                let slab_base = lane * SLAB;
                let mut o = slab_off[lane];
                let mut seg = active_seg[lane];
                let mut cursor = 0usize;

                for ei in 0..ev_len[lane] {
                    let (end_pos, fin_seg, next_seg) = ev[lane][ei];
                    debug_assert_eq!(seg, fin_seg);
                    let end = end_pos as usize;
                    if !spell_slice_a64::<SLAB>(
                        &self.win[win_base + cursor..win_base + end],
                        actions,
                        spelling,
                        &mut self.slabs[slab_base..slab_base + SLAB],
                        &mut o,
                        seg,
                        &mut self.chunk_seg,
                        out,
                        n,
                    ) {
                        return false;
                    }
                    // Finalize finished segment's `< SLAB` tail
                    if o == SLAB {
                        if out.len() + SLAB > n || self.chunk_seg.len() >= u16::MAX as usize {
                            return false;
                        }
                        out.extend_from_slice(&self.slabs[slab_base..slab_base + SLAB]);
                        self.chunk_seg.push(fin_seg);
                        o = 0;
                    } else if o > 0 {
                        let Some(span) =
                            Self::push_tail_vec(&mut self.tails, &self.slabs[slab_base..slab_base + o], max_tails)
                        else {
                            return false;
                        };
                        tail_span[usize::from(fin_seg)] = span;
                        o = 0;
                    }
                    seg = next_seg;
                    cursor = end;
                }
                if cursor < total_lane {
                    if !spell_slice_a64::<SLAB>(
                        &self.win[win_base + cursor..win_base + total_lane],
                        actions,
                        spelling,
                        &mut self.slabs[slab_base..slab_base + SLAB],
                        &mut o,
                        seg,
                        &mut self.chunk_seg,
                        out,
                        n,
                    ) {
                        return false;
                    }
                }
                slab_off[lane] = o;
                active_seg[lane] = seg;
            }
        }

        if taken != m {
            return false;
        }
        // Verify single A-anchor cycle
        let mut path = [0usize; A];
        let mut seen = [false; A];
        let mut part = 0usize;
        for slot in &mut path {
            if *seen.get(part).unwrap_or(&true) {
                return false;
            }
            seen[part] = true;
            *slot = part;
            part = follower[part];
        }
        if part != 0 {
            return false;
        }
        self.assemble_chunks::<A, SLAB>(&path, &tail_span, n, out)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_stock<const W: usize, const A: usize, const SLAB: usize>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(A..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        self.prepare(W, SLAB);
        out.clear();
        if out.capacity() < n {
            out.reserve_exact(n);
        }
        let at: [usize; A] = std::array::from_fn(|i| (root as usize + i * m / A) % m);
        let initial: [u32; A] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let ok = self.run_stock::<W, A, SLAB>(
            links, &initial, root, bits, stop, slots, widths, spelling, n, out,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if ok {
            MW_CALLS.fetch_add(1, Relaxed);
            VISITS.fetch_add(m, Relaxed);
            PEAK_WALK_CAP.fetch_max(self.cap_bytes(), Relaxed);
        }
        ok
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_stock<const W: usize, const A: usize, const SLAB: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; A],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let max_tails = A * SLAB;

        let mut follower = [A; A];
        let mut owner: [usize; MW_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; MW_LANES] = std::array::from_fn(|k| initial[k]);
        let mut active_seg: [u8; MW_LANES] = std::array::from_fn(|k| k as u8);
        let mut slab_off: [usize; MW_LANES] = [0; MW_LANES];
        let mut tail_span: [(u32, u16); A] = [(0, 0); A];
        let mut next = MW_LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut batch = [[0u16; MW_Q]; MW_LANES];

        while complete < A {
            let mut pos = [0usize; MW_LANES];
            let mut ev_len = [0usize; MW_LANES];
            let mut ev = [[(0u16, 0u8, 0u8); MW_MAX_EV]; MW_LANES];
            let mut full = false;

            while complete < A && !full {
                for step in 0..MW_Q {
                    for lane in 0..MW_LANES {
                        let x = state[lane];
                        batch[lane][step] = (x >> bits) as u16;
                        let Some(&nx) = links.get((x & mask) as usize) else {
                            return false;
                        };
                        state[lane] = nx;
                    }
                }
                for lane in 0..MW_LANES {
                    let part = owner[lane];
                    if part == A {
                        continue;
                    }
                    let done = (state[lane] >> bits) == stop;
                    let len = if done {
                        batch[lane]
                            .iter()
                            .position(|&x| x == stop as u16)
                            .unwrap_or(MW_Q)
                    } else {
                        MW_Q
                    };
                    taken += len;
                    if taken > m || len == 0 {
                        return false;
                    }
                    let base = lane * W + pos[lane];
                    self.win[base..base + len].copy_from_slice(&batch[lane][..len]);
                    let p1 = pos[lane] + len;
                    pos[lane] = p1;
                    if done {
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * A).div_ceil(m);
                        if id >= A || id * m / A != offset {
                            return false;
                        }
                        follower[part] = id;
                        complete += 1;
                        let next_part = if next < A {
                            let np = next;
                            next += 1;
                            owner[lane] = np;
                            state[lane] = initial[np];
                            np
                        } else {
                            owner[lane] = A;
                            A
                        };
                        let ei = ev_len[lane];
                        ev[lane][ei] = (p1 as u16, part as u8, next_part as u8);
                        ev_len[lane] = ei + 1;
                        if ei + 1 == MW_MAX_EV {
                            full = true;
                        }
                    }
                    if p1 + MW_Q > W {
                        full = true;
                    }
                }
            }

            for lane in 0..MW_LANES {
                let total_lane = pos[lane];
                if total_lane == 0 {
                    continue;
                }
                let win_base = lane * W;
                let slab_base = lane * SLAB;
                let mut o = slab_off[lane];
                let mut seg = active_seg[lane];
                let mut cursor = 0usize;

                for ei in 0..ev_len[lane] {
                    let (end_pos, fin_seg, next_seg) = ev[lane][ei];
                    let end = end_pos as usize;
                    if !spell_slice_stock::<SLAB>(
                        &self.win[win_base + cursor..win_base + end],
                        slots,
                        widths,
                        spelling,
                        &mut self.slabs[slab_base..slab_base + SLAB],
                        &mut o,
                        seg,
                        &mut self.chunk_seg,
                        out,
                        n,
                    ) {
                        return false;
                    }
                    if o == SLAB {
                        if out.len() + SLAB > n || self.chunk_seg.len() >= u16::MAX as usize {
                            return false;
                        }
                        out.extend_from_slice(&self.slabs[slab_base..slab_base + SLAB]);
                        self.chunk_seg.push(fin_seg);
                        o = 0;
                    } else if o > 0 {
                        let Some(span) =
                            Self::push_tail_vec(&mut self.tails, &self.slabs[slab_base..slab_base + o], max_tails)
                        else {
                            return false;
                        };
                        tail_span[usize::from(fin_seg)] = span;
                        o = 0;
                    }
                    seg = next_seg;
                    cursor = end;
                }
                if cursor < total_lane {
                    if !spell_slice_stock::<SLAB>(
                        &self.win[win_base + cursor..win_base + total_lane],
                        slots,
                        widths,
                        spelling,
                        &mut self.slabs[slab_base..slab_base + SLAB],
                        &mut o,
                        seg,
                        &mut self.chunk_seg,
                        out,
                        n,
                    ) {
                        return false;
                    }
                }
                slab_off[lane] = o;
                active_seg[lane] = seg;
            }
        }

        if taken != m {
            return false;
        }
        let mut path = [0usize; A];
        let mut seen = [false; A];
        let mut part = 0usize;
        for slot in &mut path {
            if *seen.get(part).unwrap_or(&true) {
                return false;
            }
            seen[part] = true;
            *slot = part;
            part = follower[part];
        }
        if part != 0 {
            return false;
        }
        self.assemble_chunks::<A, SLAB>(&path, &tail_span, n, out)
    }

    fn assemble_chunks<const A: usize, const SLAB: usize>(
        &mut self,
        path: &[usize; A],
        tail_span: &[(u32, u16); A],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let f = self.chunk_seg.len();
        debug_assert_eq!(out.len(), f * SLAB);
        let mut seg_chunks = [0usize; A];
        self.order.clear();
        self.order.reserve(f);
        for &s in path {
            let sb = s as u8;
            let mut count = 0usize;
            for (chunk_id, &owner) in self.chunk_seg.iter().enumerate() {
                if owner == sb {
                    self.order.push(chunk_id as u16);
                    count += 1;
                }
            }
            seg_chunks[s] = count;
        }
        if self.order.len() != f {
            return false;
        }
        let mut total_bytes = f * SLAB;
        for &s in path {
            total_bytes = total_bytes.saturating_add(usize::from(tail_span[s].1));
        }
        if total_bytes != n {
            return false;
        }
        if f > 1 {
            self.visited.clear();
            self.visited.resize(f, false);
            let tmp = &mut self.slabs[0..SLAB];
            for start in 0..f {
                if self.visited[start] || usize::from(self.order[start]) == start {
                    self.visited[start] = true;
                    continue;
                }
                tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
                let mut cur = start;
                loop {
                    self.visited[cur] = true;
                    let next = usize::from(self.order[cur]);
                    if next == start {
                        out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                        break;
                    }
                    out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                    cur = next;
                }
            }
        }
        let mut src = f * SLAB;
        out.resize(total_bytes, 0);
        let mut dst = total_bytes;
        for &s in path.iter().rev() {
            let (t_off, t_len_u16) = tail_span[s];
            let t_len = usize::from(t_len_u16);
            if t_len > 0 {
                dst -= t_len;
                let t_start = t_off as usize;
                out[dst..dst + t_len].copy_from_slice(&self.tails[t_start..t_start + t_len]);
            }
            let full_bytes = seg_chunks[s] * SLAB;
            if full_bytes > 0 {
                src -= full_bytes;
                dst -= full_bytes;
                if dst != src {
                    out.copy_within(src..src + full_bytes, dst);
                }
            }
        }
        debug_assert_eq!(src, 0);
        debug_assert_eq!(dst, 0);
        true
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_a64<const SLAB: usize>(
    codes: &[u16],
    actions: &[u64],
    spelling: &[u8],
    slab: &mut [u8],
    off: &mut usize,
    seg: u8,
    chunk_seg: &mut Vec<u8>,
    out: &mut Vec<u8>,
    n: usize,
) -> bool {
    let mut o = *off;
    for &c in codes {
        let act = actions[c as usize];
        if (act as i64) >= 0 && o <= SLAB - 8 {
            slab[o..o + 8].copy_from_slice(&act.to_le_bytes());
            o += (act >> 56) as usize;
        } else if (act as i64) < 0 {
            let start = act as u32 as usize;
            let wlen = ((act >> 32) & 0x7FFF_FFFF) as usize;
            if wlen <= 16 && o <= SLAB - 16 {
                slab[o..o + 16].copy_from_slice(&spelling[start..start + 16]);
                o += wlen;
            } else if wlen <= SLAB - o {
                slab[o..o + wlen].copy_from_slice(&spelling[start..start + wlen]);
                o += wlen;
            } else {
                let mut word = &spelling[start..start + wlen];
                while !word.is_empty() {
                    let take = word.len().min(SLAB - o);
                    slab[o..o + take].copy_from_slice(&word[..take]);
                    o += take;
                    word = &word[take..];
                    if o == SLAB {
                        if out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
                            return false;
                        }
                        out.extend_from_slice(slab);
                        chunk_seg.push(seg);
                        o = 0;
                    }
                }
            }
        } else {
            let bytes = act.to_le_bytes();
            let mut word = &bytes[..(act >> 56) as usize];
            while !word.is_empty() {
                let take = word.len().min(SLAB - o);
                slab[o..o + take].copy_from_slice(&word[..take]);
                o += take;
                word = &word[take..];
                if o == SLAB {
                    if out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
                        return false;
                    }
                    out.extend_from_slice(slab);
                    chunk_seg.push(seg);
                    o = 0;
                }
            }
        }
    }
    *off = o;
    true
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_stock<const SLAB: usize>(
    codes: &[u16],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    spelling: &[u8],
    slab: &mut [u8],
    off: &mut usize,
    seg: u8,
    chunk_seg: &mut Vec<u8>,
    out: &mut Vec<u8>,
    n: usize,
) -> bool {
    let mut o = *off;
    for &c in codes {
        let w = c as usize;
        let len = widths[w];
        if len != LONG && o <= SLAB - INLINE {
            slab[o..o + INLINE].copy_from_slice(&slots[w]);
            o += usize::from(len);
        } else {
            let mut word = if len == LONG {
                long_word(&slots[w], spelling)
            } else {
                &slots[w][..usize::from(len)]
            };
            while !word.is_empty() {
                let take = word.len().min(SLAB - o);
                slab[o..o + take].copy_from_slice(&word[..take]);
                o += take;
                word = &word[take..];
                if o == SLAB {
                    if out.len() + SLAB > n || chunk_seg.len() >= u16::MAX as usize {
                        return false;
                    }
                    out.extend_from_slice(slab);
                    chunk_seg.push(seg);
                    o = 0;
                }
            }
        }
    }
    *off = o;
    true
}

// ============================================================================
// 4. Reference 96-Anchor Tour (supports both Action64 and Stock/Flat)
// ============================================================================

const T_N: usize = 96;
const T_LANES: usize = 8;
const T_Q: usize = 32;

#[derive(Default)]
pub(super) struct TourArena {
    parts: Vec<Vec<u16>>,
}

impl TourArena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_a64(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        actions: &[u64],
        spelling: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some(order) = self.route(links, root, bits, actions.len()) else {
            return false;
        };
        if !self.spell_a64(&order, actions, spelling, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_WALK_CAP.fetch_max(total, Relaxed);
        true
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_legacy<const FLAT_LONG: bool>(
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
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.spell_legacy::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_WALK_CAP.fetch_max(total, Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; T_N]> {
        let m = links.len();
        if !(T_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(T_N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; T_N] = std::array::from_fn(|i| (root as usize + i * m / T_N) % m);
        let initial: [u32; T_N] = std::array::from_fn(|i| {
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
        initial: &[u32; T_N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; T_N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [T_N; T_N];
        let mut owner: [usize; T_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; T_LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; T_Q]; T_LANES];
        let mut next = T_LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < T_N {
            for step in 0..T_Q {
                for lane in 0..T_LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..T_LANES {
                let part = owner[lane];
                if part == T_N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(T_Q)
                } else {
                    T_Q
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * T_N).div_ceil(m);
                    if id >= T_N || id * m / T_N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < T_N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = T_N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; T_N];
        let mut visited = [false; T_N];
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
    fn spell_a64(
        &self,
        path: &[usize; T_N],
        actions: &[u64],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        for &fragment in path {
            for &word in &self.parts[fragment] {
                let act = actions[word as usize];
                if (act as i64) >= 0 {
                    if d >= n {
                        return false;
                    }
                    out[d..d + 8].copy_from_slice(&act.to_le_bytes());
                    d += (act >> 56) as usize;
                } else {
                    let start = act as u32 as usize;
                    let wlen = ((act >> 32) & 0x7FFF_FFFF) as usize;
                    if d + wlen > n {
                        return false;
                    }
                    if wlen <= 16 {
                        out[d..d + 16].copy_from_slice(&spelling[start..start + 16]);
                    } else {
                        out[d..d + wlen].copy_from_slice(&spelling[start..start + wlen]);
                    }
                    d += wlen;
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    #[inline(never)]
    fn spell_legacy<const FLAT_LONG: bool>(
        &self,
        path: &[usize; T_N],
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
