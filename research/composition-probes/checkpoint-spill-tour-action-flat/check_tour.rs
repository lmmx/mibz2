//! Strictly-capped L2-resident paged absorbing-sentinel tour (`CheckTour`) with lazy-pressure
//! frontier-chain page recycling, 8-byte regenerable anchor-checkpoint spill, and collective
//! 8-lane counted direct-to-`out` re-evaluation, plus matched `Tour96` reference baseline.
//!
//! `#![forbid(unsafe_code)]`; compiled only inside the isolated scratch overlay tree.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 512; // 1 KiB per page of u16 codes
const REPLAY_Q: usize = 64;    // 64 * 8 * 2 B = 1 KiB stack micro-batch

// Induce mode codes
pub const INDUCE_STOCK: u8 = 0;
pub const INDUCE_NAIVE_FLAT: u8 = 1;
pub const INDUCE_SPLIT_DAG: u8 = 2;
pub const INDUCE_SPLIT_FLAT: u8 = 3;
pub const INDUCE_SPLIT_FLAT_NOPAIRS: u8 = 4;

// Walk mode codes
pub const WALK_LANES: u8 = 0;
pub const WALK_TOUR96: u8 = 1;
pub const WALK_CHECK_0K: u8 = 2;
pub const WALK_CHECK_64K: u8 = 3;
pub const WALK_CHECK_128K: u8 = 4;
pub const WALK_CHECK_256K: u8 = 5;

static INDUCE_MODE: AtomicU8 = AtomicU8::new(INDUCE_STOCK);
static WALK_MODE: AtomicU8 = AtomicU8::new(WALK_LANES);

// Exact engagement & physical-cost telemetry
static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_USED: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static SPILLED_SEGS: AtomicU64 = AtomicU64::new(0);
static SPILLED_VISITS: AtomicU64 = AtomicU64::new(0);
static FRONTIER_DRAINS: AtomicU64 = AtomicU64::new(0);
static TAPE_CODES_WRITTEN: AtomicU64 = AtomicU64::new(0);
static TAPE_CODES_READ: AtomicU64 = AtomicU64::new(0);

// Diagnostic-only accumulators (active under --cfg diag)
static DIAG_CONSTRUCT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_LONG_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SPELLING_LIVE: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING_LIVE: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SCRATCH_LIVE: AtomicUsize = AtomicUsize::new(0);

pub fn configure(induce: u8, walk: u8) {
    INDUCE_MODE.store(induce, Relaxed);
    WALK_MODE.store(walk, Relaxed);
    for v in [
        &CALLS,
        &FLAT_OVERFLOWS,
        &TOURS,
        &VISITS,
        &LANES_USED,
        &FALLBACK_USED,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_SCRATCH_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_SUM_LONG_CODES,
        &DIAG_MAX_SPELLING_LIVE,
        &DIAG_SUM_SPELLING_LIVE,
        &DIAG_MAX_SCRATCH_LIVE,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &SPILLED_SEGS,
        &SPILLED_VISITS,
        &FRONTIER_DRAINS,
        &TAPE_CODES_WRITTEN,
        &TAPE_CODES_READ,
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
pub fn induce_mode() -> u8 {
    INDUCE_MODE.load(Relaxed)
}

#[inline(always)]
pub fn walk_mode() -> u8 {
    WALK_MODE.load(Relaxed)
}

#[inline(always)]
pub fn record_open_entry() {
    CALLS.fetch_add(1, Relaxed);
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
pub fn record_capacities(
    spelling_cap: usize,
    scratch_cap: usize,
    edges_cap: usize,
    inline_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_SCRATCH_CAP.fetch_max(scratch_cap, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
    PEAK_INLINE_CAP.fetch_max(inline_cap, Relaxed);
}

pub fn stats() -> [u64; 16] {
    [
        CALLS.load(Relaxed) as u64,
        FLAT_OVERFLOWS.load(Relaxed) as u64,
        TOURS.load(Relaxed) as u64,
        VISITS.load(Relaxed) as u64,
        LANES_USED.load(Relaxed) as u64,
        FALLBACK_USED.load(Relaxed) as u64,
        PEAK_TOUR_CAP.load(Relaxed) as u64,
        PEAK_SPELLING_CAP.load(Relaxed) as u64,
        PEAK_SCRATCH_CAP.load(Relaxed) as u64,
        PEAK_EDGES_CAP.load(Relaxed) as u64,
        PEAK_INLINE_CAP.load(Relaxed) as u64,
        SPILLED_SEGS.load(Relaxed),
        SPILLED_VISITS.load(Relaxed),
        FRONTIER_DRAINS.load(Relaxed),
        TAPE_CODES_WRITTEN.load(Relaxed),
        TAPE_CODES_READ.load(Relaxed),
    ]
}

pub fn record_diag_stages(construct: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_CONSTRUCT_NS.fetch_add(construct, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_dict(
    codes: usize,
    long_codes: usize,
    spelling_live: usize,
    scratch_live: usize,
) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_SUM_LONG_CODES.fetch_add(long_codes, Relaxed);
    DIAG_MAX_SPELLING_LIVE.fetch_max(spelling_live, Relaxed);
    DIAG_SUM_SPELLING_LIVE.fetch_add(spelling_live, Relaxed);
    DIAG_MAX_SCRATCH_LIVE.fetch_max(scratch_live, Relaxed);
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

pub fn diag_stats() -> [u64; 15] {
    [
        DIAG_CONSTRUCT_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_SUM_LONG_CODES.load(Relaxed) as u64,
        DIAG_MAX_SPELLING_LIVE.load(Relaxed) as u64,
        DIAG_SUM_SPELLING_LIVE.load(Relaxed) as u64,
        DIAG_MAX_SCRATCH_LIVE.load(Relaxed) as u64,
    ]
}

// Segment states in CheckTour
const ST_UNSTARTED: u8 = 0;
const ST_ACTIVE_RES: u8 = 1;
const ST_ACTIVE_SPILLED: u8 = 2;
const ST_DONE_RES: u8 = 3;
const ST_DONE_SPILLED: u8 = 4;
const ST_EMITTED: u8 = 5;

#[derive(Clone, Copy)]
struct SpillJob {
    row: u32,
    dst: usize,
    end: usize,
    steps: u32,
}

/// Unified per-worker arena holding either the Tour96 baseline (`parts`) or the strictly
/// capped `CheckTour` paged pool (`pool`, `next_page`, `free_stack`, `word_len`).
#[derive(Default)]
pub(super) struct Arena {
    // Baseline Tour96 (untouched unless WALK_TOUR96 is active)
    parts: Vec<Vec<u16>>,
    // Bounded CheckTour state (untouched unless WALK_CHECK_* is active)
    pool: Vec<u16>,
    next_page: Vec<u16>,
    free_stack: Vec<u16>,
    word_len: Vec<u32>,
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
            WALK_CHECK_0K => self.try_check_tour::<FLAT_LONG, 0>(links, root, bits, slots, widths, long, size, out),
            WALK_CHECK_64K => self.try_check_tour::<FLAT_LONG, 64>(links, root, bits, slots, widths, long, size, out),
            WALK_CHECK_128K => self.try_check_tour::<FLAT_LONG, 128>(links, root, bits, slots, widths, long, size, out),
            WALK_CHECK_256K => self.try_check_tour::<FLAT_LONG, 256>(links, root, bits, slots, widths, long, size, out),
            _ => false,
        }
    }

    // =========================================================================
    // Baseline Tour96 (PR #3070/#3072 reference: 96 x Vec<u16>, 2.22 MB/worker)
    // =========================================================================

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
        let Some(order) = self.tour96_route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.tour96_spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        let m = links.len() as u64;
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        TAPE_CODES_WRITTEN.fetch_add(m, Relaxed);
        TAPE_CODES_READ.fetch_add(m, Relaxed);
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
    fn tour96_spell<const FLAT_LONG: bool>(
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

    // =========================================================================
    // Bounded Checkpoint-Spill Collective Tour (`CheckTour<CAP_PAGES>`)
    // =========================================================================

    #[inline(never)]
    fn build_word_len<const FLAT_LONG: bool>(
        word_len: &mut Vec<u32>,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
    ) {
        let nw = widths.len();
        word_len.clear();
        if word_len.capacity() < nw {
            word_len.reserve_exact(nw - word_len.capacity());
        }
        let extra = usize::from(FLAT_LONG);
        for w in 0..nw {
            let l = widths[w];
            let bl = if l == LONG {
                (long_word(&slots[w], long).len() + extra) as u32
            } else {
                u32::from(l)
            };
            word_len.push(bl);
        }
    }

    #[inline(always)]
    fn free_seg_pages(
        head_page: &mut [u16; N],
        tail_page: &mut [u16; N],
        tail_len: &mut [u16; N],
        seg_pages: &mut [u16; N],
        next_page: &[u16],
        free_stack: &mut Vec<u16>,
        seg: usize,
    ) {
        let mut p = head_page[seg];
        while p != u16::MAX {
            free_stack.push(p);
            p = next_page[p as usize];
        }
        head_page[seg] = u16::MAX;
        tail_page[seg] = u16::MAX;
        tail_len[seg] = 0;
        seg_pages[seg] = 0;
    }

    #[inline(never)]
    fn sum_seg_pages(
        pool: &[u16],
        next_page: &[u16],
        head: u16,
        tail: u16,
        t_len: u16,
        word_len: &[u32],
    ) -> u32 {
        let mut bytes = 0u32;
        let mut p = head;
        while p != u16::MAX {
            let count = if p == tail { t_len as usize } else { PAGE_CODES };
            let base = p as usize * PAGE_CODES;
            for &code in &pool[base..base + count] {
                bytes = bytes.saturating_add(word_len[code as usize]);
            }
            p = next_page[p as usize];
        }
        bytes
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_page_chain<const FLAT_LONG: bool>(
        pool: &[u16],
        next_page: &[u16],
        head: u16,
        tail: u16,
        t_len: u16,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        d: &mut usize,
    ) -> Option<u64> {
        let mut read_codes = 0u64;
        let mut p = head;
        let mut cur_d = *d;
        let extra = usize::from(FLAT_LONG);
        while p != u16::MAX {
            let count = if p == tail { t_len as usize } else { PAGE_CODES };
            let base = p as usize * PAGE_CODES;
            read_codes += count as u64;
            for &word in &pool[base..base + count] {
                let w = word as usize;
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if cur_d + value.len() + extra > n {
                        return None;
                    }
                    out[cur_d..cur_d + value.len()].copy_from_slice(value);
                    if FLAT_LONG {
                        out[cur_d + value.len()] = slots[w][8];
                    }
                    cur_d += value.len() + extra;
                } else {
                    if cur_d >= n {
                        return None;
                    }
                    out[cur_d..cur_d + INLINE].copy_from_slice(&slots[w]);
                    cur_d += usize::from(len);
                }
            }
            p = next_page[p as usize];
        }
        *d = cur_d;
        Some(read_codes)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn try_check_tour<const FLAT_LONG: bool, const CAP_PAGES: usize>(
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
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }

        // Prepare strictly capped paged pool (0 B when CAP_PAGES == 0).
        if CAP_PAGES > 0 {
            let need_u16 = CAP_PAGES * PAGE_CODES;
            if self.pool.len() < need_u16 {
                self.pool.reserve_exact(need_u16 - self.pool.len());
                self.pool.resize(need_u16, 0);
            }
            if self.next_page.len() < CAP_PAGES {
                self.next_page.reserve_exact(CAP_PAGES - self.next_page.len());
                self.next_page.resize(CAP_PAGES, u16::MAX);
            }
            self.free_stack.clear();
            if self.free_stack.capacity() < CAP_PAGES {
                self.free_stack.reserve_exact(CAP_PAGES - self.free_stack.capacity());
            }
            for p in (0..CAP_PAGES as u16).rev() {
                self.free_stack.push(p);
            }
        }

        let mut word_len_ready = false;
        if CAP_PAGES == 0 {
            Self::build_word_len::<FLAT_LONG>(&mut self.word_len, slots, widths, long);
            word_len_ready = true;
        }

        out.resize(size + INLINE, 0);

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        let ok = self.check_tour_exec::<FLAT_LONG, CAP_PAGES>(
            links,
            &at,
            &initial,
            root,
            bits,
            stop,
            slots,
            widths,
            long,
            size,
            out,
            word_len_ready,
        );

        // Always restore sentinels if Phase 1 failed before restoring them.
        if !ok {
            for (a, e) in at.into_iter().zip(initial) {
                links[a] = e;
            }
            return false;
        }

        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let cap_bytes = self.pool.capacity() * 2
            + self.next_page.capacity() * 2
            + self.free_stack.capacity() * 2
            + self.word_len.capacity() * 4;
        PEAK_TOUR_CAP.fetch_max(cap_bytes, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn check_tour_exec<const FLAT_LONG: bool, const CAP_PAGES: usize>(
        &mut self,
        links: &mut [u32],
        at: &[usize; N],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        mut word_len_ready: bool,
    ) -> bool {
        let mask = (1u32 << bits) - 1;
        let m = links.len();

        let mut seg_state = [ST_UNSTARTED; N];
        let mut follower = [N as u8; N];
        let mut head_page = [u16::MAX; N];
        let mut tail_page = [u16::MAX; N];
        let mut tail_len = [0u16; N];
        let mut seg_pages = [0u16; N];
        let mut seg_steps = [0u32; N];
        let mut seg_bytes = [0u32; N];

        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        for k in 0..LANES {
            seg_state[k] = if CAP_PAGES == 0 {
                ST_ACTIVE_SPILLED
            } else {
                ST_ACTIVE_RES
            };
        }
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut scan_next = LANES;
        let mut priority_seg: Option<usize> = None;
        let mut complete = 0usize;
        let mut taken = 0usize;

        let mut frontier = 0usize;
        let mut frontier_d = 0usize;
        let mut frontier_closed = false;

        let mut local_written = 0u64;
        let mut local_read = 0u64;
        let mut local_drains = 0u64;

        // =====================================================================
        // Phase 1: 8-lane absorbing-sentinel chase into strictly capped pool
        // =====================================================================
        while complete < N {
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
                seg_steps[part] += len as u32;

                if CAP_PAGES == 0 || seg_state[part] == ST_ACTIVE_SPILLED {
                    let wl = &self.word_len;
                    let mut b = seg_bytes[part];
                    for &code in &batch[lane][..len] {
                        b = b.saturating_add(wl[code as usize]);
                    }
                    seg_bytes[part] = b;
                } else {
                    // Resident segment: append `batch[lane][..len]` into 1 KiB pages.
                    let mut slice = &batch[lane][..len];
                    while !slice.is_empty() {
                        let tp = tail_page[part];
                        let tl = tail_len[part] as usize;
                        if tp == u16::MAX || tl == PAGE_CODES {
                            // Need a fresh page from free_stack.
                            let page = match self.free_stack.pop() {
                                Some(p) => Some(p),
                                None => {
                                    // 1) Lazy-pressure frontier drain: emit ready frontier chain & recycle pages.
                                    while !frontier_closed && seg_state[frontier] == ST_DONE_RES {
                                        let Some(rc) = Self::spell_page_chain::<FLAT_LONG>(
                                            &self.pool,
                                            &self.next_page,
                                            head_page[frontier],
                                            tail_page[frontier],
                                            tail_len[frontier],
                                            slots,
                                            widths,
                                            long,
                                            n,
                                            out,
                                            &mut frontier_d,
                                        ) else {
                                            return false;
                                        };
                                        local_read += rc;
                                        local_drains += 1;
                                        Self::free_seg_pages(
                                            &mut head_page,
                                            &mut tail_page,
                                            &mut tail_len,
                                            &mut seg_pages,
                                            &self.next_page,
                                            &mut self.free_stack,
                                            frontier,
                                        );
                                        seg_state[frontier] = ST_EMITTED;
                                        let nf = follower[frontier] as usize;
                                        if nf >= N || nf == 0 {
                                            frontier_closed = true;
                                            break;
                                        }
                                        frontier = nf;
                                    }

                                    // 2) If still empty and `part == frontier`, evict the largest non-frontier DoneResident.
                                    if self.free_stack.is_empty() && part == frontier {
                                        let mut best_v = N;
                                        let mut best_p = 0u16;
                                        for s in 0..N {
                                            if s != frontier
                                                && seg_state[s] == ST_DONE_RES
                                                && seg_pages[s] > best_p
                                            {
                                                best_p = seg_pages[s];
                                                best_v = s;
                                            }
                                        }
                                        if best_v < N {
                                            if !word_len_ready {
                                                Self::build_word_len::<FLAT_LONG>(
                                                    &mut self.word_len,
                                                    slots,
                                                    widths,
                                                    long,
                                                );
                                                word_len_ready = true;
                                            }
                                            seg_bytes[best_v] = Self::sum_seg_pages(
                                                &self.pool,
                                                &self.next_page,
                                                head_page[best_v],
                                                tail_page[best_v],
                                                tail_len[best_v],
                                                &self.word_len,
                                            );
                                            Self::free_seg_pages(
                                                &mut head_page,
                                                &mut tail_page,
                                                &mut tail_len,
                                                &mut seg_pages,
                                                &self.next_page,
                                                &mut self.free_stack,
                                                best_v,
                                            );
                                            seg_state[best_v] = ST_DONE_SPILLED;
                                        }
                                    }

                                    self.free_stack.pop()
                                }
                            };

                            match page {
                                Some(np) => {
                                    self.next_page[np as usize] = u16::MAX;
                                    if tp == u16::MAX {
                                        head_page[part] = np;
                                    } else {
                                        self.next_page[tp as usize] = np;
                                    }
                                    tail_page[part] = np;
                                    tail_len[part] = 0;
                                    seg_pages[part] += 1;
                                }
                                None => {
                                    // 3) Pool at hard CAP_PAGES: spill `part` cleanly to 8-byte checkpoint!
                                    if !word_len_ready {
                                        Self::build_word_len::<FLAT_LONG>(
                                            &mut self.word_len,
                                            slots,
                                            widths,
                                            long,
                                        );
                                        word_len_ready = true;
                                    }
                                    let mut b = Self::sum_seg_pages(
                                        &self.pool,
                                        &self.next_page,
                                        head_page[part],
                                        tail_page[part],
                                        tail_len[part],
                                        &self.word_len,
                                    );
                                    for &code in slice {
                                        b = b.saturating_add(self.word_len[code as usize]);
                                    }
                                    seg_bytes[part] = b;
                                    Self::free_seg_pages(
                                        &mut head_page,
                                        &mut tail_page,
                                        &mut tail_len,
                                        &mut seg_pages,
                                        &self.next_page,
                                        &mut self.free_stack,
                                        part,
                                    );
                                    seg_state[part] = ST_ACTIVE_SPILLED;
                                    break;
                                }
                            }
                        }
                        let cur_p = tail_page[part] as usize;
                        let cur_l = tail_len[part] as usize;
                        let take = slice.len().min(PAGE_CODES - cur_l);
                        let base = cur_p * PAGE_CODES + cur_l;
                        self.pool[base..base + take].copy_from_slice(&slice[..take]);
                        tail_len[part] = (cur_l + take) as u16;
                        local_written += take as u64;
                        slice = &slice[take..];
                    }
                }

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return false;
                    }
                    follower[part] = id as u8;
                    complete += 1;
                    seg_state[part] = if seg_state[part] == ST_ACTIVE_SPILLED {
                        ST_DONE_SPILLED
                    } else {
                        ST_DONE_RES
                    };

                    // Priority-schedule frontier's follower if unstarted.
                    if CAP_PAGES > 0 && part == frontier && seg_state[id] == ST_UNSTARTED {
                        priority_seg = Some(id);
                    }

                    // Assign next unstarted anchor to this lane.
                    let assign = if let Some(p_id) = priority_seg.take() {
                        if seg_state[p_id] == ST_UNSTARTED {
                            Some(p_id)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let assign = assign.or_else(|| {
                        while scan_next < N && seg_state[scan_next] != ST_UNSTARTED {
                            scan_next += 1;
                        }
                        if scan_next < N {
                            let s = scan_next;
                            scan_next += 1;
                            Some(s)
                        } else {
                            None
                        }
                    });
                    if let Some(nxt_seg) = assign {
                        owner[lane] = nxt_seg;
                        state[lane] = initial[nxt_seg];
                        seg_state[nxt_seg] = if CAP_PAGES == 0 {
                            ST_ACTIVE_SPILLED
                        } else {
                            ST_ACTIVE_RES
                        };
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }

        // Restore sentinels IMMEDIATELY so Phase 2b can chase clean edges with zero sentinel checks!
        for (a, e) in at.iter().copied().zip(initial.iter().copied()) {
            links[a] = e;
        }

        if taken != m {
            return false;
        }

        // Verify exact single-cycle bijection on all N anchors starting at 0.
        let mut path = [0usize; N];
        let mut visited = [false; N];
        let mut cur = 0usize;
        for slot in &mut path {
            if cur >= N || visited[cur] {
                return false;
            }
            visited[cur] = true;
            *slot = cur;
            cur = follower[cur] as usize;
        }
        if cur != 0 {
            return false;
        }

        // =====================================================================
        // Phase 2a: Walk cycle order: spell DoneResident straight to `out`,
        //           collect SpillJobs with exact final `[dst, end)` offsets!
        // =====================================================================
        let mut d = frontier_d;
        let mut spilled_jobs = [SpillJob {
            row: 0,
            dst: 0,
            end: 0,
            steps: 0,
        }; N];
        let mut n_spilled = 0usize;
        let mut spilled_visit_sum = 0u64;
        let mut seen_unemitted = false;

        for &seg in &path {
            match seg_state[seg] {
                ST_EMITTED => {
                    if seen_unemitted {
                        return false;
                    }
                }
                ST_DONE_RES => {
                    seen_unemitted = true;
                    let Some(rc) = Self::spell_page_chain::<FLAT_LONG>(
                        &self.pool,
                        &self.next_page,
                        head_page[seg],
                        tail_page[seg],
                        tail_len[seg],
                        slots,
                        widths,
                        long,
                        n,
                        out,
                        &mut d,
                    ) else {
                        return false;
                    };
                    local_read += rc;
                }
                ST_DONE_SPILLED => {
                    seen_unemitted = true;
                    let bytes = seg_bytes[seg] as usize;
                    if d + bytes > n {
                        return false;
                    }
                    spilled_jobs[n_spilled] = SpillJob {
                        row: at[seg] as u32,
                        dst: d,
                        end: d + bytes,
                        steps: seg_steps[seg],
                    };
                    n_spilled += 1;
                    spilled_visit_sum += seg_steps[seg] as u64;
                    d += bytes;
                }
                _ => return false,
            }
        }
        if d != n {
            return false;
        }

        // =====================================================================
        // Phase 2b: Collective 8-lane counted direct-to-`out` re-evaluation
        //           of spilled regions (ZERO slabs, ZERO permute, ZERO shift!)
        // =====================================================================
        if n_spilled > 0
            && !Self::collective_replay::<FLAT_LONG>(
                links,
                bits,
                mask,
                &spilled_jobs[..n_spilled],
                slots,
                widths,
                long,
                out,
            )
        {
            return false;
        }

        out.truncate(n);
        TAPE_CODES_WRITTEN.fetch_add(local_written, Relaxed);
        TAPE_CODES_READ.fetch_add(local_read, Relaxed);
        FRONTIER_DRAINS.fetch_add(local_drains, Relaxed);
        SPILLED_SEGS.fetch_add(n_spilled as u64, Relaxed);
        SPILLED_VISITS.fetch_add(spilled_visit_sum, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn collective_replay<const FLAT_LONG: bool>(
        links: &[u32],
        bits: u32,
        mask: u32,
        jobs: &[SpillJob],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        out: &mut [u8],
    ) -> bool {
        let nj = jobs.len();
        let mut next_job = 0usize;
        let mut active = nj.min(LANES);
        let mut cur_row = [0u32; LANES];
        let mut dst = [0usize; LANES];
        let mut end = [0usize; LANES];
        let mut rem = [0u32; LANES];
        for l in 0..active {
            let j = jobs[next_job];
            next_job += 1;
            cur_row[l] = j.row;
            dst[l] = j.dst;
            end[l] = j.end;
            rem[l] = j.steps;
        }

        let mut batch = [[0u16; REPLAY_Q]; LANES];
        let extra = usize::from(FLAT_LONG);

        // Fast 8-lane steady state (zero branch on active count, 8x MLP!)
        while active == LANES {
            let mut steps = REPLAY_Q as u32;
            for l in 0..LANES {
                steps = steps.min(rem[l]);
            }
            let steps_usize = steps as usize;
            for s in 0..steps_usize {
                for l in 0..LANES {
                    let e = links[cur_row[l] as usize];
                    batch[l][s] = (e >> bits) as u16;
                    cur_row[l] = e & mask;
                }
            }
            for l in 0..LANES {
                let seg_end = end[l];
                let mut o = dst[l];
                for &word in &batch[l][..steps_usize] {
                    let w = word as usize;
                    let len = widths[w];
                    if len != LONG && o + INLINE <= seg_end {
                        out[o..o + INLINE].copy_from_slice(&slots[w]);
                        o += usize::from(len);
                    } else if len == LONG {
                        let value = long_word(&slots[w], long);
                        if o + value.len() + extra > seg_end {
                            return false;
                        }
                        out[o..o + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[o + value.len()] = slots[w][8];
                        }
                        o += value.len() + extra;
                    } else {
                        let l_usize = usize::from(len);
                        if o + l_usize > seg_end {
                            return false;
                        }
                        out[o..o + l_usize].copy_from_slice(&slots[w][..l_usize]);
                        o += l_usize;
                    }
                }
                dst[l] = o;
                rem[l] -= steps;
            }
            let mut l = 0;
            while l < active {
                if rem[l] == 0 {
                    if dst[l] != end[l] {
                        return false;
                    }
                    if next_job < nj {
                        let j = jobs[next_job];
                        next_job += 1;
                        cur_row[l] = j.row;
                        dst[l] = j.dst;
                        end[l] = j.end;
                        rem[l] = j.steps;
                        l += 1;
                    } else {
                        active -= 1;
                        if l < active {
                            cur_row[l] = cur_row[active];
                            dst[l] = dst[active];
                            end[l] = end[active];
                            rem[l] = rem[active];
                        }
                    }
                } else {
                    l += 1;
                }
            }
        }

        // Drain final 1..7 remaining jobs
        while active > 0 {
            let mut steps = REPLAY_Q as u32;
            for l in 0..active {
                steps = steps.min(rem[l]);
            }
            let steps_usize = steps as usize;
            for s in 0..steps_usize {
                for l in 0..active {
                    let e = links[cur_row[l] as usize];
                    batch[l][s] = (e >> bits) as u16;
                    cur_row[l] = e & mask;
                }
            }
            for l in 0..active {
                let seg_end = end[l];
                let mut o = dst[l];
                for &word in &batch[l][..steps_usize] {
                    let w = word as usize;
                    let len = widths[w];
                    if len != LONG && o + INLINE <= seg_end {
                        out[o..o + INLINE].copy_from_slice(&slots[w]);
                        o += usize::from(len);
                    } else if len == LONG {
                        let value = long_word(&slots[w], long);
                        if o + value.len() + extra > seg_end {
                            return false;
                        }
                        out[o..o + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[o + value.len()] = slots[w][8];
                        }
                        o += value.len() + extra;
                    } else {
                        let l_usize = usize::from(len);
                        if o + l_usize > seg_end {
                            return false;
                        }
                        out[o..o + l_usize].copy_from_slice(&slots[w][..l_usize]);
                        o += l_usize;
                    }
                }
                dst[l] = o;
                rem[l] -= steps;
            }
            let mut l = 0;
            while l < active {
                if rem[l] == 0 {
                    if dst[l] != end[l] {
                        return false;
                    }
                    active -= 1;
                    if l < active {
                        cur_row[l] = cur_row[active];
                        dst[l] = dst[active];
                        end[l] = end[active];
                        rem[l] = rem[active];
                    }
                } else {
                    l += 1;
                }
            }
        }
        true
    }
}
