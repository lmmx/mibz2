//! Two-Level Exact-Offset Skeleton & Collective Bounded-Region Touring (`SK_Direct`, `SK_Window`),
//! plus reference absorbing-sentinel `Tour` and Residency-Hybrid router (`HYB`), all `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const W_CHUNK: usize = 2048; // 8 * 2048 * 2 B = 32 KiB L1/L2 wave buffer
const MAX_SPANS: usize = 32;

static CFG_FLAT_MODE: AtomicU8 = AtomicU8::new(0);
static CFG_WALK_MODE: AtomicU8 = AtomicU8::new(0);
static CFG_HYB_M_CUT: AtomicUsize = AtomicUsize::new(65536);

pub fn configure(flat_mode: u8, walk_mode: u8, hyb_m_cut: usize) {
    CFG_FLAT_MODE.store(flat_mode, Relaxed);
    CFG_WALK_MODE.store(walk_mode, Relaxed);
    CFG_HYB_M_CUT.store(hyb_m_cut, Relaxed);
    reset_stats();
}

#[inline(always)]
pub fn flat_mode() -> u8 {
    CFG_FLAT_MODE.load(Relaxed)
}

#[inline(always)]
pub fn walk_mode() -> u8 {
    CFG_WALK_MODE.load(Relaxed)
}

#[inline(always)]
pub fn hyb_m_cut() -> usize {
    CFG_HYB_M_CUT.load(Relaxed)
}

static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static SKEL_USED: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_USED: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);

// Diagnostic-only accumulators (--cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_P1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_P2_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_WAIT_NS: AtomicU64 = AtomicU64::new(0);

// IPF & L2-residency census accumulators (--cfg diag)
static DIAG_SUM_TAPE_STOP: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_TAPE_PEAK: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_FINAL_SPELLING: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_FINAL_SPELLING: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_TAIL_EXTENDS: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_TAIL_RECLAIMS: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_BYTES_SAVED: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_LONG_BANDS: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_LONG_DEDUP: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_LONG_SHARES: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_WAVE_COUNT: AtomicU64 = AtomicU64::new(0);

// Per-L2-bin walk timings (bin0: edges<=128K, bin1: <=256K, bin2: <=512K, bin3: >512K)
static DIAG_BIN_CNT: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static DIAG_BIN_NS: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static DIAG_BIN_M: [AtomicU64; 4] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

pub fn reset_stats() {
    for v in [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &SKEL_USED,
        &LANES_USED,
        &FALLBACK_USED,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_SCRATCH_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_WALK_P1_NS,
        &DIAG_WALK_P2_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_MAGIC_WAIT_NS,
        &DIAG_SUM_TAPE_STOP,
        &DIAG_MAX_TAPE_PEAK,
        &DIAG_SUM_FINAL_SPELLING,
        &DIAG_MAX_FINAL_SPELLING,
        &DIAG_SUM_TAIL_EXTENDS,
        &DIAG_SUM_TAIL_RECLAIMS,
        &DIAG_SUM_BYTES_SAVED,
        &DIAG_SUM_LONG_BANDS,
        &DIAG_SUM_LONG_DEDUP,
        &DIAG_SUM_LONG_SHARES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_CODES,
        &DIAG_WAVE_COUNT,
    ] {
        v.store(0, Relaxed);
    }
    for i in 0..4 {
        DIAG_BIN_CNT[i].store(0, Relaxed);
        DIAG_BIN_NS[i].store(0, Relaxed);
        DIAG_BIN_M[i].store(0, Relaxed);
    }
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
pub fn record_lanes_walk() {
    LANES_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback_walk() {
    FALLBACK_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_capacities(spelling_cap: usize, scratch_cap: usize, edges_cap: usize, inline_cap: usize) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_SCRATCH_CAP.fetch_max(scratch_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_walk_bin(m: usize, ns: u64) {
    let eb = m * 4;
    let b = if eb <= 128 * 1024 {
        0
    } else if eb <= 256 * 1024 {
        1
    } else if eb <= 512 * 1024 {
        2
    } else {
        3
    };
    DIAG_BIN_CNT[b].fetch_add(1, Relaxed);
    DIAG_BIN_NS[b].fetch_add(ns, Relaxed);
    DIAG_BIN_M[b].fetch_add(m as u64, Relaxed);
}

#[allow(clippy::too_many_arguments)]
pub fn record_ipf_diag(
    tape_stop: usize,
    peak_stop: usize,
    final_spelling: usize,
    tail_extends: usize,
    tail_reclaims: usize,
    bytes_saved: usize,
    long_bands: usize,
    long_dedup: usize,
    long_shares: usize,
    codes: usize,
) {
    DIAG_SUM_TAPE_STOP.fetch_add(tape_stop as u64, Relaxed);
    DIAG_MAX_TAPE_PEAK.fetch_max(peak_stop as u64, Relaxed);
    DIAG_SUM_FINAL_SPELLING.fetch_add(final_spelling as u64, Relaxed);
    DIAG_MAX_FINAL_SPELLING.fetch_max(final_spelling as u64, Relaxed);
    DIAG_SUM_TAIL_EXTENDS.fetch_add(tail_extends as u64, Relaxed);
    DIAG_SUM_TAIL_RECLAIMS.fetch_add(tail_reclaims as u64, Relaxed);
    DIAG_SUM_BYTES_SAVED.fetch_add(bytes_saved as u64, Relaxed);
    DIAG_SUM_LONG_BANDS.fetch_add(long_bands as u64, Relaxed);
    DIAG_SUM_LONG_DEDUP.fetch_add(long_dedup as u64, Relaxed);
    DIAG_SUM_LONG_SHARES.fetch_add(long_shares as u64, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes as u64, Relaxed);
    DIAG_MAX_CODES.fetch_max(codes as u64, Relaxed);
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

pub fn stats() -> [usize; 13] {
    [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &SKEL_USED,
        &LANES_USED,
        &FALLBACK_USED,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_SCRATCH_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn diag_stats() -> [u64; 37] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_WALK_P1_NS.load(Relaxed),
        DIAG_WALK_P2_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAGIC_WAIT_NS.load(Relaxed),
        DIAG_SUM_TAPE_STOP.load(Relaxed),
        DIAG_MAX_TAPE_PEAK.load(Relaxed),
        DIAG_SUM_FINAL_SPELLING.load(Relaxed),
        DIAG_MAX_FINAL_SPELLING.load(Relaxed),
        DIAG_SUM_TAIL_EXTENDS.load(Relaxed),
        DIAG_SUM_TAIL_RECLAIMS.load(Relaxed),
        DIAG_SUM_BYTES_SAVED.load(Relaxed),
        DIAG_SUM_LONG_BANDS.load(Relaxed),
        DIAG_SUM_LONG_DEDUP.load(Relaxed),
        DIAG_SUM_LONG_SHARES.load(Relaxed),
        DIAG_SUM_CODES.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed),
        DIAG_WAVE_COUNT.load(Relaxed),
        DIAG_BIN_CNT[0].load(Relaxed),
        DIAG_BIN_NS[0].load(Relaxed),
        DIAG_BIN_M[0].load(Relaxed),
        DIAG_BIN_CNT[1].load(Relaxed),
        DIAG_BIN_NS[1].load(Relaxed),
        DIAG_BIN_M[1].load(Relaxed),
        DIAG_BIN_CNT[2].load(Relaxed),
        DIAG_BIN_NS[2].load(Relaxed),
        DIAG_BIN_M[2].load(Relaxed),
        DIAG_BIN_CNT[3].load(Relaxed),
        DIAG_BIN_NS[3].load(Relaxed),
        DIAG_BIN_M[3].load(Relaxed),
    ]
}

#[derive(Clone, Copy, Default)]
struct SkelFrag {
    start_row: u32,
    steps: u32,
    out_off: u32,
    out_end: u32,
}

#[derive(Clone, Copy, Default)]
struct WaveSpan {
    dst: usize,
    end: usize,
    w_start: u16,
    w_len: u16,
    completes: bool,
}

#[derive(Default)]
pub(super) struct Arena {
    // Only allocated for reference Tour (WALK_MODE == 1)
    parts: Vec<Vec<u16>>,
    // Only allocated for SK_Direct / SK_Window (~4-7 KiB L1d)
    word_bytes: Vec<u32>,
    // Only allocated for SK_Window (fixed 32 KiB: 8 * 2048 * u16)
    wave: Option<Box<[[u16; W_CHUNK]; LANES]>>,
}

impl Arena {
    #[inline(always)]
    fn build_word_bytes<const FLAT_LONG: bool>(&mut self, slots: &[[u8; INLINE]], widths: &[u8]) {
        self.word_bytes.clear();
        self.word_bytes.reserve(widths.len());
        let extra = u32::from(FLAT_LONG);
        for (w, &len) in widths.iter().enumerate() {
            let b = if len == LONG {
                let s = &slots[w];
                let lo = u32::from_le_bytes(s[0..4].try_into().unwrap());
                let hi = u32::from_le_bytes(s[4..8].try_into().unwrap());
                (hi - lo) + extra
            } else {
                u32::from(len)
            };
            self.word_bytes.push(b);
        }
    }

    // ------------------------------------------------------------------------
    // Reference Tour (WALK_MODE == 1): exact 96-anchor 8-lane Vec<Vec<u16>>
    // ------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_ref_tour<const FLAT_LONG: bool>(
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
        let t1 = std::time::Instant::now();
        let Some(order) = self.ref_route(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.ref_spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_WALK_P1_NS.fetch_add(p1, Relaxed);
            DIAG_WALK_P2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_CAP.fetch_max(total, Relaxed);
        true
    }

    fn ref_route(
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
        let result = self.ref_run(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn ref_run(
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
    fn ref_spell<const FLAT_LONG: bool>(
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

    // ------------------------------------------------------------------------
    // Two-Level Exact-Offset Skeleton Pass 1 (ZERO tour tape written!)
    // ------------------------------------------------------------------------
    #[inline(never)]
    fn build_skeleton<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        n: usize,
    ) -> Option<[SkelFrag; N]> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.build_word_bytes::<FLAT_LONG>(slots, widths);
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let res = self.skeleton_pass1(links, &initial, &at, root, bits, stop, n);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        res
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn skeleton_pass1(
        &self,
        links: &[u32],
        initial: &[u32; N],
        at: &[usize; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
    ) -> Option<[SkelFrag; N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let wb = &self.word_bytes;
        let mut follower = [N; N];
        let mut frag_steps = [0u32; N];
        let mut frag_bytes = [0u32; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0usize;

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
                let mut sum_b = 0u32;
                for &code in &batch[lane][..len] {
                    sum_b = sum_b.wrapping_add(*wb.get(code as usize)?);
                }
                frag_steps[part] += len as u32;
                frag_bytes[part] = frag_bytes[part].checked_add(sum_b)?;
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
        let mut skel = [SkelFrag::default(); N];
        let mut visited = [false; N];
        let mut part = 0usize;
        let mut cur_off = 0u32;
        for slot in &mut skel {
            if *visited.get(part)? {
                return None;
            }
            visited[part] = true;
            let bytes = frag_bytes[part];
            let next_off = cur_off.checked_add(bytes)?;
            *slot = SkelFrag {
                start_row: at[part] as u32,
                steps: frag_steps[part],
                out_off: cur_off,
                out_end: next_off,
            };
            cur_off = next_off;
            part = follower[part];
        }
        if part != 0 || cur_off as usize != n {
            return None;
        }
        Some(skel)
    }

    #[inline(always)]
    fn emit_slice_bounded<const FLAT_LONG: bool>(
        codes: &[u16],
        mut d: usize,
        end: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        out: &mut [u8],
    ) -> Option<usize> {
        let safe_end = end.saturating_sub(INLINE);
        for &word in codes {
            let w = word as usize;
            let len = widths[w];
            if len == LONG {
                let value = long_word(&slots[w], long);
                let extra = usize::from(FLAT_LONG);
                let total = value.len() + extra;
                if d + total > end {
                    return None;
                }
                out[d..d + value.len()].copy_from_slice(value);
                if FLAT_LONG {
                    out[d + value.len()] = slots[w][8];
                }
                d += total;
            } else {
                let l = usize::from(len);
                if d <= safe_end {
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += l;
                } else {
                    if d + l > end {
                        return None;
                    }
                    out[d..d + l].copy_from_slice(&slots[w][..l]);
                    d += l;
                }
            }
        }
        Some(d)
    }

    // ------------------------------------------------------------------------
    // SK_Direct (WALK_MODE == 2): 0-Byte Tape Collective Counted Direct-to-Out
    // ------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_sk_direct<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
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
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        let Some(skel) = self.build_skeleton::<FLAT_LONG>(links, root, bits, slots, widths, n)
        else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();

        out.resize(n + INLINE, 0);
        if !Self::run_sk_direct::<FLAT_LONG>(links, &skel, bits, slots, widths, long, out) {
            return false;
        }
        out.truncate(n);

        #[cfg(diag)]
        {
            DIAG_WALK_P1_NS.fetch_add(p1, Relaxed);
            DIAG_WALK_P2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        SKEL_USED.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        PEAK_TOUR_CAP.fetch_max(self.word_bytes.capacity() * 4, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_sk_direct<const FLAT_LONG: bool>(
        links: &[u32],
        skel: &[SkelFrag; N],
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        out: &mut [u8],
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let mut row = [0u32; LANES];
        let mut rem = [0u32; LANES];
        let mut dst = [0usize; LANES];
        let mut end = [0usize; LANES];
        let mut next = 0usize;
        for lane in 0..LANES {
            let f = skel[next];
            next += 1;
            row[lane] = f.start_row;
            rem[lane] = f.steps;
            dst[lane] = f.out_off as usize;
            end[lane] = f.out_end as usize;
        }
        let mut batch = [[0u16; QUANTUM]; LANES];

        loop {
            let mut min_rem = u32::MAX;
            let mut active = 0usize;
            for lane in 0..LANES {
                if rem[lane] > 0 {
                    active += 1;
                    if rem[lane] < min_rem {
                        min_rem = rem[lane];
                    }
                }
            }
            if active == 0 {
                return true;
            }
            if active == LANES && min_rem >= QUANTUM as u32 {
                // Constant-count 8-lane full-MLP burst (zero sentinels, zero branches)
                for step in 0..QUANTUM {
                    for lane in 0..LANES {
                        let x = links[row[lane] as usize];
                        batch[lane][step] = (x >> bits) as u16;
                        row[lane] = x & mask;
                    }
                }
                for lane in 0..LANES {
                    let Some(new_d) = Self::emit_slice_bounded::<FLAT_LONG>(
                        &batch[lane],
                        dst[lane],
                        end[lane],
                        slots,
                        widths,
                        long,
                        out,
                    ) else {
                        return false;
                    };
                    dst[lane] = new_d;
                    rem[lane] -= QUANTUM as u32;
                    if rem[lane] == 0 {
                        if dst[lane] != end[lane] {
                            return false;
                        }
                        if next < N {
                            let f = skel[next];
                            next += 1;
                            row[lane] = f.start_row;
                            rem[lane] = f.steps;
                            dst[lane] = f.out_off as usize;
                            end[lane] = f.out_end as usize;
                        }
                    }
                }
            } else {
                let steps = (min_rem as usize).min(QUANTUM);
                for step in 0..steps {
                    for lane in 0..LANES {
                        if rem[lane] > 0 {
                            let x = links[row[lane] as usize];
                            batch[lane][step] = (x >> bits) as u16;
                            row[lane] = x & mask;
                        }
                    }
                }
                for lane in 0..LANES {
                    if rem[lane] == 0 {
                        continue;
                    }
                    let Some(new_d) = Self::emit_slice_bounded::<FLAT_LONG>(
                        &batch[lane][..steps],
                        dst[lane],
                        end[lane],
                        slots,
                        widths,
                        long,
                        out,
                    ) else {
                        return false;
                    };
                    dst[lane] = new_d;
                    rem[lane] -= steps as u32;
                    if rem[lane] == 0 {
                        if dst[lane] != end[lane] {
                            return false;
                        }
                        if next < N {
                            let f = skel[next];
                            next += 1;
                            row[lane] = f.start_row;
                            rem[lane] = f.steps;
                            dst[lane] = f.out_off as usize;
                            end[lane] = f.out_end as usize;
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // SK_Window (WALK_MODE == 3): Fixed 32 KiB L1/L2 Wave-Decoupled Collective Skeleton
    // ------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_sk_window<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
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
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        let Some(skel) = self.build_skeleton::<FLAT_LONG>(links, root, bits, slots, widths, n)
        else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();

        let wave = self
            .wave
            .get_or_insert_with(|| Box::new([[0u16; W_CHUNK]; LANES]));
        out.resize(n + INLINE, 0);
        if !Self::run_sk_window::<FLAT_LONG>(links, &skel, bits, slots, widths, long, wave, out) {
            return false;
        }
        out.truncate(n);

        #[cfg(diag)]
        {
            DIAG_WALK_P1_NS.fetch_add(p1, Relaxed);
            DIAG_WALK_P2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        SKEL_USED.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let cap = std::mem::size_of::<[[u16; W_CHUNK]; LANES]>() + self.word_bytes.capacity() * 4;
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_sk_window<const FLAT_LONG: bool>(
        links: &[u32],
        skel: &[SkelFrag; N],
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        wave: &mut [[u16; W_CHUNK]; LANES],
        out: &mut [u8],
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let mut row = [0u32; LANES];
        let mut rem = [0u32; LANES];
        let mut dst = [0usize; LANES];
        let mut end = [0usize; LANES];
        let mut next = 0usize;

        for lane in 0..LANES {
            let f = skel[next];
            next += 1;
            row[lane] = f.start_row;
            rem[lane] = f.steps;
            dst[lane] = f.out_off as usize;
            end[lane] = f.out_end as usize;
        }

        loop {
            // Check if any work remains
            let mut any_left = false;
            for lane in 0..LANES {
                if rem[lane] == 0 && next < N {
                    let f = skel[next];
                    next += 1;
                    row[lane] = f.start_row;
                    rem[lane] = f.steps;
                    dst[lane] = f.out_off as usize;
                    end[lane] = f.out_end as usize;
                }
                if rem[lane] > 0 {
                    any_left = true;
                }
            }
            if !any_left {
                return true;
            }

            #[cfg(diag)]
            DIAG_WAVE_COUNT.fetch_add(1, Relaxed);

            // Sub-phase 2a: Pure `edges` chase into fixed 32 KiB L2 wave buffer (ZERO dictionary/out reads!)
            let mut written = [0usize; LANES];
            let mut span_start = [0u16; LANES];
            let mut spans = [[WaveSpan::default(); MAX_SPANS]; LANES];
            let mut n_spans = [0usize; LANES];
            let mut lane_open = [false; LANES];
            for lane in 0..LANES {
                if rem[lane] > 0 {
                    lane_open[lane] = true;
                }
            }

            loop {
                let mut min_room = usize::MAX;
                let mut active = 0usize;
                for lane in 0..LANES {
                    if lane_open[lane] {
                        let room = (W_CHUNK - written[lane]).min(rem[lane] as usize);
                        if room > 0 {
                            active += 1;
                            if room < min_room {
                                min_room = room;
                            }
                        }
                    }
                }
                if active == 0 {
                    break;
                }

                if active == LANES && min_room >= QUANTUM {
                    let mut pos = written;
                    for s in 0..QUANTUM {
                        for lane in 0..LANES {
                            let x = links[row[lane] as usize];
                            wave[lane][pos[lane] + s] = (x >> bits) as u16;
                            row[lane] = x & mask;
                        }
                    }
                    for lane in 0..LANES {
                        written[lane] += QUANTUM;
                        rem[lane] -= QUANTUM as u32;
                        pos[lane] = written[lane];
                        let done_frag = rem[lane] == 0;
                        let full_lane = written[lane] == W_CHUNK;
                        if done_frag || full_lane {
                            let count = written[lane] as u16 - span_start[lane];
                            spans[lane][n_spans[lane]] = WaveSpan {
                                dst: dst[lane],
                                end: end[lane],
                                w_start: span_start[lane],
                                w_len: count,
                                completes: done_frag,
                            };
                            n_spans[lane] += 1;
                            if done_frag && !full_lane && next < N && n_spans[lane] < MAX_SPANS {
                                let f = skel[next];
                                next += 1;
                                row[lane] = f.start_row;
                                rem[lane] = f.steps;
                                dst[lane] = f.out_off as usize;
                                end[lane] = f.out_end as usize;
                                span_start[lane] = written[lane] as u16;
                            } else {
                                lane_open[lane] = false;
                            }
                        }
                    }
                } else {
                    let steps = min_room.min(QUANTUM);
                    for s in 0..steps {
                        for lane in 0..LANES {
                            if lane_open[lane] {
                                let x = links[row[lane] as usize];
                                wave[lane][written[lane] + s] = (x >> bits) as u16;
                                row[lane] = x & mask;
                            }
                        }
                    }
                    for lane in 0..LANES {
                        if !lane_open[lane] {
                            continue;
                        }
                        written[lane] += steps;
                        rem[lane] -= steps as u32;
                        let done_frag = rem[lane] == 0;
                        let full_lane = written[lane] == W_CHUNK;
                        if done_frag || full_lane {
                            let count = written[lane] as u16 - span_start[lane];
                            spans[lane][n_spans[lane]] = WaveSpan {
                                dst: dst[lane],
                                end: end[lane],
                                w_start: span_start[lane],
                                w_len: count,
                                completes: done_frag,
                            };
                            n_spans[lane] += 1;
                            if done_frag && !full_lane && next < N && n_spans[lane] < MAX_SPANS {
                                let f = skel[next];
                                next += 1;
                                row[lane] = f.start_row;
                                rem[lane] = f.steps;
                                dst[lane] = f.out_off as usize;
                                end[lane] = f.out_end as usize;
                                span_start[lane] = written[lane] as u16;
                            } else {
                                lane_open[lane] = false;
                            }
                        }
                    }
                }
            }

            // Sub-phase 2b: Pure sequential emission from 32 KiB L2 wave buffer (ZERO `edges` reads!)
            for lane in 0..LANES {
                let count = n_spans[lane];
                for s_idx in 0..count {
                    let sp = spans[lane][s_idx];
                    let ws = sp.w_start as usize;
                    let we = ws + sp.w_len as usize;
                    let Some(new_d) = Self::emit_slice_bounded::<FLAT_LONG>(
                        &wave[lane][ws..we],
                        sp.dst,
                        sp.end,
                        slots,
                        widths,
                        long,
                        out,
                    ) else {
                        return false;
                    };
                    if sp.completes {
                        if new_d != sp.end {
                            return false;
                        }
                    } else {
                        // Last span on this lane continues into the next wave!
                        dst[lane] = new_d;
                    }
                }
            }
        }
    }
}
