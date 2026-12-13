//! Runtime arm configuration, telemetry, census counters, and PR #3072 reference `Tour` arena.
//! `#![forbid(unsafe_code)]`; scratch-overlay module only.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

pub const MODE_C: u8 = 0; // Stock endpoint + stock u32 lanes
pub const MODE_FT: u8 = 1; // PR #3072 reference: Flat (512 KiB) + 96-anchor 8-lane Tour (2.22 MB)
pub const MODE_CF: u8 = 2; // CompactLongFlat (no short dedup) + stock u32 lanes
pub const MODE_CF_SD: u8 = 3; // CompactLongFlat (1-probe u128 short dedup) + stock u32 lanes
pub const MODE_E64_4: u8 = 4; // CompactLongFlat + Edge64 4-lane bounded-slab (16A, 4 KiB)
pub const MODE_E64_QD4: u8 = 5; // CompactLongFlat + Edge64 4-lane sentinel micro-batch (Q=16, 32A, 4 KiB)
pub const MODE_E64_QD8: u8 = 6; // CompactLongFlat + Edge64 8-lane sentinel micro-batch (Q=16, 64A, 2 KiB)

static MODE: AtomicU8 = AtomicU8::new(MODE_C);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static COMPACT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static E64_USED: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);

static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES64_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);

// Diagnostic / census accumulators (active under --cfg diag)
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

static CENSUS_VISITS_1: AtomicU64 = AtomicU64::new(0);
static CENSUS_VISITS_2_5: AtomicU64 = AtomicU64::new(0);
static CENSUS_VISITS_6_16: AtomicU64 = AtomicU64::new(0);
static CENSUS_VISITS_LONG: AtomicU64 = AtomicU64::new(0);
static CENSUS_BYTES_1: AtomicU64 = AtomicU64::new(0);
static CENSUS_BYTES_2_5: AtomicU64 = AtomicU64::new(0);
static CENSUS_BYTES_6_16: AtomicU64 = AtomicU64::new(0);
static CENSUS_BYTES_LONG: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_CODES: AtomicU64 = AtomicU64::new(0);
static CENSUS_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_INLINE6: AtomicU64 = AtomicU64::new(0);
static CENSUS_SUM_INLINE6: AtomicU64 = AtomicU64::new(0);
static CENSUS_MAX_SPELLING: AtomicU64 = AtomicU64::new(0);
static CENSUS_SUM_SPELLING: AtomicU64 = AtomicU64::new(0);
static CENSUS_LONG_RULES: AtomicU64 = AtomicU64::new(0);
static CENSUS_SHORT_JOINS: AtomicU64 = AtomicU64::new(0);

pub fn configure(mode: u8) {
    MODE.store(mode, Relaxed);
    for v in [
        &CALLS,
        &COMPACT_USED,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &E64_USED,
        &TOURS,
        &LANES_USED,
        &FALLBACK_WALK,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_EDGES64_CAP,
        &PEAK_INLINE_CAP,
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
        &CENSUS_VISITS_1,
        &CENSUS_VISITS_2_5,
        &CENSUS_VISITS_6_16,
        &CENSUS_VISITS_LONG,
        &CENSUS_BYTES_1,
        &CENSUS_BYTES_2_5,
        &CENSUS_BYTES_6_16,
        &CENSUS_BYTES_LONG,
        &CENSUS_MAX_CODES,
        &CENSUS_SUM_CODES,
        &CENSUS_MAX_INLINE6,
        &CENSUS_SUM_INLINE6,
        &CENSUS_MAX_SPELLING,
        &CENSUS_SUM_SPELLING,
        &CENSUS_LONG_RULES,
        &CENSUS_SHORT_JOINS,
    ] {
        v.store(0, Relaxed);
    }
}

pub fn parse_mode(s: &str) -> u8 {
    match s {
        "C" | "U" => MODE_C,
        "FT" => MODE_FT,
        "CF" => MODE_CF,
        "CF_SD" => MODE_CF_SD,
        "E64_4" => MODE_E64_4,
        "E64_QD4" => MODE_E64_QD4,
        "E64_QD8" => MODE_E64_QD8,
        other => panic!("unknown mode: {other}"),
    }
}

#[inline(always)]
pub fn mode() -> u8 {
    MODE.load(Relaxed)
}

#[inline(always)]
pub fn is_e64(m: u8) -> bool {
    m >= MODE_E64_4
}

#[inline(always)]
pub fn record_call() {
    CALLS.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_compact() {
    COMPACT_USED.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_flat() {
    FLAT_USED.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_e64(visits: usize) {
    E64_USED.fetch_add(1, Relaxed);
    VISITS.fetch_add(visits, Relaxed);
}
#[inline(always)]
pub fn record_lanes(visits: usize) {
    LANES_USED.fetch_add(1, Relaxed);
    VISITS.fetch_add(visits, Relaxed);
}
#[inline(always)]
pub fn record_fallback() {
    FALLBACK_WALK.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_caps(
    spelling_cap: usize,
    edges_cap: usize,
    edges64_cap: usize,
    inline_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_EDGES64_CAP.fetch_max(edges64_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
}

pub fn stats() -> [usize; 14] {
    [
        &CALLS,
        &COMPACT_USED,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &E64_USED,
        &TOURS,
        &LANES_USED,
        &FALLBACK_WALK,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_EDGES64_CAP,
        &PEAK_INLINE_CAP,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_census_dict(
    codes: usize,
    inline6: usize,
    spelling_used: usize,
    long_rules: usize,
    short_joins: usize,
) {
    CENSUS_MAX_CODES.fetch_max(codes as u64, Relaxed);
    CENSUS_SUM_CODES.fetch_add(codes as u64, Relaxed);
    CENSUS_MAX_INLINE6.fetch_max(inline6 as u64, Relaxed);
    CENSUS_SUM_INLINE6.fetch_add(inline6 as u64, Relaxed);
    CENSUS_MAX_SPELLING.fetch_max(spelling_used as u64, Relaxed);
    CENSUS_SUM_SPELLING.fetch_add(spelling_used as u64, Relaxed);
    CENSUS_LONG_RULES.fetch_add(long_rules as u64, Relaxed);
    CENSUS_SHORT_JOINS.fetch_add(short_joins as u64, Relaxed);
}

#[allow(clippy::too_many_arguments)]
pub fn record_census_visits(
    v1: u64,
    v25: u64,
    v616: u64,
    vlong: u64,
    b1: u64,
    b25: u64,
    b616: u64,
    blong: u64,
) {
    CENSUS_VISITS_1.fetch_add(v1, Relaxed);
    CENSUS_VISITS_2_5.fetch_add(v25, Relaxed);
    CENSUS_VISITS_6_16.fetch_add(v616, Relaxed);
    CENSUS_VISITS_LONG.fetch_add(vlong, Relaxed);
    CENSUS_BYTES_1.fetch_add(b1, Relaxed);
    CENSUS_BYTES_2_5.fetch_add(b25, Relaxed);
    CENSUS_BYTES_6_16.fetch_add(b616, Relaxed);
    CENSUS_BYTES_LONG.fetch_add(blong, Relaxed);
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

pub fn diag_stats() -> [u64; 29] {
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
        CENSUS_VISITS_1.load(Relaxed),
        CENSUS_VISITS_2_5.load(Relaxed),
        CENSUS_VISITS_6_16.load(Relaxed),
        CENSUS_VISITS_LONG.load(Relaxed),
        CENSUS_BYTES_1.load(Relaxed),
        CENSUS_BYTES_2_5.load(Relaxed),
        CENSUS_BYTES_6_16.load(Relaxed),
        CENSUS_BYTES_LONG.load(Relaxed),
        CENSUS_MAX_CODES.load(Relaxed),
        CENSUS_SUM_CODES.load(Relaxed),
        CENSUS_MAX_INLINE6.load(Relaxed),
        CENSUS_SUM_INLINE6.load(Relaxed),
        CENSUS_MAX_SPELLING.load(Relaxed),
        CENSUS_SUM_SPELLING.load(Relaxed),
        CENSUS_LONG_RULES.load(Relaxed),
        CENSUS_SHORT_JOINS.load(Relaxed),
    ]
}

// --- PR #3072 reference 96-anchor 8-lane absorbing-sentinel Tour Arena (for FT arm) ---

const TOUR_N: usize = 96;
const TOUR_LANES: usize = 8;
const TOUR_QUANTUM: usize = 32;

#[derive(Default)]
pub(super) struct RefTourArena {
    parts: Vec<Vec<u16>>,
}

impl RefTourArena {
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
    ) -> Option<[usize; TOUR_N]> {
        let m = links.len();
        if !(TOUR_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(TOUR_N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; TOUR_N] = std::array::from_fn(|i| (root as usize + i * m / TOUR_N) % m);
        let initial: [u32; TOUR_N] = std::array::from_fn(|i| {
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
        initial: &[u32; TOUR_N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; TOUR_N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [TOUR_N; TOUR_N];
        let mut owner: [usize; TOUR_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; TOUR_LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; TOUR_QUANTUM]; TOUR_LANES];
        let mut next = TOUR_LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < TOUR_N {
            for step in 0..TOUR_QUANTUM {
                for lane in 0..TOUR_LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..TOUR_LANES {
                let part = owner[lane];
                if part == TOUR_N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(TOUR_QUANTUM)
                } else {
                    TOUR_QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * TOUR_N).div_ceil(m);
                    if id >= TOUR_N || id * m / TOUR_N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < TOUR_N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = TOUR_N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; TOUR_N];
        let mut visited = [false; TOUR_N];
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
        path: &[usize; TOUR_N],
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
