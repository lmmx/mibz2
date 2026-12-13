//! Walk engines for `FT` (baseline 96-Vec Tour), `PA_MS` (Zero-Tape L1 Micro-Slab QD),
//! `PA_PT` (Flat-Paged u16 Action Tour), and `PA_FB` (L2-Resident Frequency-Ranked 1B/2B
//! Packed Paged Tour), plus unified runtime arm configuration and diagnostic telemetry.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::endpoint::pa_flat::{PaDict, HOT_CODES};
use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

/// Runtime arm selector:
/// - 0: `C` (stock control)
/// - 1: `FT` (raw Flat + 96-Vec Tour baseline)
/// - 2: `PA_MS1` (Inline3+PrefixAction + Zero-Tape MicroSlabQD 8x1KiB)
/// - 3: `PA_MS2` (Inline3+PrefixAction + Zero-Tape MicroSlabQD 8x2KiB)
/// - 4: `PA_PT` (Inline3+PrefixAction + Flat-Paged u16 Action Tour)
/// - 5: `PA_FB` (Inline3+PrefixAction+FreqRank + L2-Resident 1B/2B Packed Paged Tour)
pub const ARM_C: u8 = 0;
pub const ARM_FT: u8 = 1;
pub const ARM_PA_MS1: u8 = 2;
pub const ARM_PA_MS2: u8 = 3;
pub const ARM_PA_PT: u8 = 4;
pub const ARM_PA_FB: u8 = 5;

static ACTIVE_ARM: AtomicU8 = AtomicU8::new(ARM_C);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static ENGAGED: AtomicUsize = AtomicUsize::new(0);
static OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_TAPE_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_LONG_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SLOTS_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static FALLBACKS: AtomicUsize = AtomicUsize::new(0);
static TOUR_LIVE_BYTES_SUM: AtomicU64 = AtomicU64::new(0);
static TOUR_LIVE_BYTES_MAX: AtomicUsize = AtomicUsize::new(0);

// Diagnostic-only nanosecond accumulators (only populated under --cfg diag)
static DIAG_CONSTRUCT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_FINALIZE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE2_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

pub fn configure(arm: u8) {
    ACTIVE_ARM.store(arm, Relaxed);
    for v in [
        &CALLS,
        &ENGAGED,
        &OVERFLOWS,
        &TOURS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_TAPE_CAP,
        &PEAK_LONG_CAP,
        &PEAK_SLOTS_CAP,
        &PEAK_EDGES_CAP,
        &FALLBACKS,
        &TOUR_LIVE_BYTES_MAX,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &TOUR_LIVE_BYTES_SUM,
        &DIAG_CONSTRUCT_NS,
        &DIAG_INDUCE_NS,
        &DIAG_FINALIZE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_PHASE1_NS,
        &DIAG_PHASE2_NS,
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
pub fn active_arm() -> u8 {
    ACTIVE_ARM.load(Relaxed)
}

#[inline(always)]
pub fn record_entry(engaged: bool) {
    CALLS.fetch_add(1, Relaxed);
    if engaged {
        ENGAGED.fetch_add(1, Relaxed);
    }
}

#[inline(always)]
pub fn record_overflow() {
    OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback() {
    FALLBACKS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_caps(tape: usize, long: usize, slots: usize, edges: usize) {
    PEAK_TAPE_CAP.fetch_max(tape, Relaxed);
    PEAK_LONG_CAP.fetch_max(long, Relaxed);
    PEAK_SLOTS_CAP.fetch_max(slots, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges, Relaxed);
}

pub fn stats() -> [usize; 13] {
    [
        CALLS.load(Relaxed),
        ENGAGED.load(Relaxed),
        OVERFLOWS.load(Relaxed),
        TOURS.load(Relaxed),
        VISITS.load(Relaxed),
        PEAK_TOUR_CAP.load(Relaxed),
        PEAK_TAPE_CAP.load(Relaxed),
        PEAK_LONG_CAP.load(Relaxed),
        PEAK_SLOTS_CAP.load(Relaxed),
        PEAK_EDGES_CAP.load(Relaxed),
        FALLBACKS.load(Relaxed),
        TOUR_LIVE_BYTES_MAX.load(Relaxed),
        (TOUR_LIVE_BYTES_SUM.load(Relaxed) as usize),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn record_diag(
    construct: u64,
    induce: u64,
    finalize: u64,
    wire: u64,
    walk: u64,
    phase1: u64,
    phase2: u64,
) {
    DIAG_CONSTRUCT_NS.fetch_add(construct, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_FINALIZE_NS.fetch_add(finalize, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
    DIAG_PHASE1_NS.fetch_add(phase1, Relaxed);
    DIAG_PHASE2_NS.fetch_add(phase2, Relaxed);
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

pub fn diag_stats() -> [u64; 12] {
    [
        DIAG_CONSTRUCT_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_FINALIZE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_PHASE1_NS.load(Relaxed),
        DIAG_PHASE2_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
    ]
}

// ============================================================================
// Baseline `FT` Arena (96 Vec<u16>, identical to PR #3072 sentinel_tour.rs)
// ============================================================================

const TOUR_N: usize = 96;
const TOUR_LANES: usize = 8;
const TOUR_Q: usize = 32;

#[derive(Default)]
pub(super) struct BaselineTour {
    parts: Vec<Vec<u16>>,
}

impl BaselineTour {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_flat(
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
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_flat(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        record_diag(0, 0, 0, 0, 0, p1, t2.elapsed().as_nanos() as u64);
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let cap = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        let live = links.len() * 2;
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        TOUR_LIVE_BYTES_MAX.fetch_max(live, Relaxed);
        TOUR_LIVE_BYTES_SUM.fetch_add(live as u64, Relaxed);
        true
    }

    fn route(&mut self, links: &mut [u32], root: u32, bits: u32, words: usize) -> Option<[usize; TOUR_N]> {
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
        let mut batch = [[0u16; TOUR_Q]; TOUR_LANES];
        let mut next = TOUR_LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < TOUR_N {
            for step in 0..TOUR_Q {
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
                    batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(TOUR_Q)
                } else {
                    TOUR_Q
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
    fn spell_flat(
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
                    if d + value.len() + 1 > n {
                        return false;
                    }
                    out[d..d + value.len()].copy_from_slice(value);
                    out[d + value.len()] = slots[w][8];
                    d += value.len() + 1;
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

// ============================================================================
// Arm `PA_PT`: Flat-Paged `u16` Action Tour (`(slot_id << 4) | len`, zero `widths[]`)
// ============================================================================

const PT_PAGE_CODES: usize = 256; // 512 bytes per page (8 cache lines)
const NO_PAGE: u16 = u16::MAX;

#[derive(Default)]
pub(super) struct PagedActionTour {
    pages: Vec<[u16; PT_PAGE_CODES]>,
    next_page: Vec<u16>,
    page_len: Vec<u16>,
}

impl PagedActionTour {
    fn alloc_page(&mut self) -> Option<u16> {
        let idx = self.next_page.len();
        if idx >= NO_PAGE as usize {
            return None;
        }
        if idx == self.pages.len() {
            self.pages.push([0u16; PT_PAGE_CODES]);
        }
        self.next_page.push(NO_PAGE);
        self.page_len.push(0);
        Some(idx as u16)
    }

    pub(super) fn try_walk(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        max_codes: usize,
        dict: &PaDict,
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(TOUR_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if max_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        self.next_page.clear();
        self.page_len.clear();

        let at: [usize; TOUR_N] = std::array::from_fn(|i| (root as usize + i * m / TOUR_N) % m);
        let initial: [u32; TOUR_N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let res = self.route_paged(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, heads)) = res else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();

        if !self.spell_paged(&path, &heads, dict, size, out) {
            return false;
        }
        #[cfg(diag)]
        record_diag(0, 0, 0, 0, 0, p1, t2.elapsed().as_nanos() as u64);

        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let cap = self.pages.capacity() * (PT_PAGE_CODES * 2)
            + self.next_page.capacity() * 2
            + self.page_len.capacity() * 2;
        let live = self.next_page.len() * (PT_PAGE_CODES * 2);
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        TOUR_LIVE_BYTES_MAX.fetch_max(live, Relaxed);
        TOUR_LIVE_BYTES_SUM.fetch_add(live as u64, Relaxed);
        true
    }

    #[inline(never)]
    fn route_paged(
        &mut self,
        links: &[u32],
        initial: &[u32; TOUR_N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<([usize; TOUR_N], [u16; TOUR_N])> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [TOUR_N; TOUR_N];
        let mut heads = [NO_PAGE; TOUR_N];
        let mut owner: [usize; TOUR_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; TOUR_LANES] = std::array::from_fn(|k| initial[k]);
        let mut cur_page = [NO_PAGE; TOUR_LANES];
        let mut cur_pos = [0usize; TOUR_LANES];
        for lane in 0..TOUR_LANES {
            let p = self.alloc_page()?;
            heads[lane] = p;
            cur_page[lane] = p;
        }
        let mut batch = [[0u16; TOUR_Q]; TOUR_LANES];
        let mut next = TOUR_LANES;
        let mut complete = 0;
        let mut taken = 0;

        while complete < TOUR_N {
            for step in 0..TOUR_Q {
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
                    batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(TOUR_Q)
                } else {
                    TOUR_Q
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut pos = cur_pos[lane];
                let mut pg = cur_page[lane] as usize;
                let rem = PT_PAGE_CODES - pos;
                if len <= rem {
                    self.pages[pg][pos..pos + len].copy_from_slice(&batch[lane][..len]);
                    pos += len;
                } else {
                    self.pages[pg][pos..PT_PAGE_CODES].copy_from_slice(&batch[lane][..rem]);
                    self.page_len[pg] = PT_PAGE_CODES as u16;
                    let np = self.alloc_page()?;
                    self.next_page[pg] = np;
                    pg = np as usize;
                    let tail = len - rem;
                    self.pages[pg][..tail].copy_from_slice(&batch[lane][rem..len]);
                    cur_page[lane] = np;
                    pos = tail;
                }
                cur_pos[lane] = pos;

                if done {
                    self.page_len[pg] = pos as u16;
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * TOUR_N).div_ceil(m);
                    if id >= TOUR_N || id * m / TOUR_N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < TOUR_N {
                        let p = self.alloc_page()?;
                        heads[next] = p;
                        cur_page[lane] = p;
                        cur_pos[lane] = 0;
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
        (part == 0).then_some((path, heads))
    }

    #[inline(never)]
    fn spell_paged(
        &self,
        path: &[usize; TOUR_N],
        heads: &[u16; TOUR_N],
        dict: &PaDict,
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let prefix_slots = dict.prefix_slots.as_slice();
        let long_spans = dict.long_spans.as_slice();
        let long_spelling = dict.long_spelling.as_slice();
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        for &frag in path {
            let mut pg = heads[frag];
            while pg != NO_PAGE {
                let p = pg as usize;
                let plen = self.page_len[p] as usize;
                let codes = &self.pages[p][..plen];
                for &act in codes {
                    let len = usize::from(act & 0xF);
                    let slot = usize::from(act >> 4);
                    if len != 0 {
                        if d >= n {
                            return false;
                        }
                        out[d..d + INLINE].copy_from_slice(&prefix_slots[slot]);
                        d += len;
                    } else {
                        let (s, e) = long_spans[slot];
                        let val = &long_spelling[s as usize..e as usize];
                        if d + val.len() > n {
                            return false;
                        }
                        out[d..d + val.len()].copy_from_slice(val);
                        d += val.len();
                    }
                }
                pg = self.next_page[p];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}

// ============================================================================
// Arm `PA_FB`: L2-Resident Frequency-Ranked 1B/2B Packed Paged Byte Tour
// ============================================================================

const FB_PAGE_BYTES: usize = 512;
const FB_PAGE_GUARD: usize = 2 * TOUR_Q + 1; // 65 bytes slack so 32-step branchless packer has 0 inner checks

#[derive(Default)]
pub(super) struct FreqByteTour {
    pages: Vec<[u8; FB_PAGE_BYTES]>,
    next_page: Vec<u16>,
    page_len: Vec<u16>,
}

impl FreqByteTour {
    fn alloc_page(&mut self) -> Option<u16> {
        let idx = self.next_page.len();
        if idx >= NO_PAGE as usize {
            return None;
        }
        if idx == self.pages.len() {
            self.pages.push([0u8; FB_PAGE_BYTES]);
        }
        self.next_page.push(NO_PAGE);
        self.page_len.push(0);
        Some(idx as u16)
    }

    pub(super) fn try_walk(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        total_codes: usize,
        dict: &PaDict,
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(TOUR_N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if total_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        self.next_page.clear();
        self.page_len.clear();

        let at: [usize; TOUR_N] = std::array::from_fn(|i| (root as usize + i * m / TOUR_N) % m);
        let initial: [u32; TOUR_N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let res = self.route_packed(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, heads, live_bytes)) = res else {
            return false;
        };
        #[cfg(diag)]
        let p1 = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();

        if !self.spell_packed(&path, &heads, dict, size, out) {
            return false;
        }
        #[cfg(diag)]
        record_diag(0, 0, 0, 0, 0, p1, t2.elapsed().as_nanos() as u64);

        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let cap = self.pages.capacity() * FB_PAGE_BYTES
            + self.next_page.capacity() * 2
            + self.page_len.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        TOUR_LIVE_BYTES_MAX.fetch_max(live_bytes, Relaxed);
        TOUR_LIVE_BYTES_SUM.fetch_add(live_bytes as u64, Relaxed);
        true
    }

    #[inline(never)]
    fn route_packed(
        &mut self,
        links: &[u32],
        initial: &[u32; TOUR_N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<([usize; TOUR_N], [u16; TOUR_N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [TOUR_N; TOUR_N];
        let mut heads = [NO_PAGE; TOUR_N];
        let mut owner: [usize; TOUR_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; TOUR_LANES] = std::array::from_fn(|k| initial[k]);
        let mut cur_page = [NO_PAGE; TOUR_LANES];
        let mut cur_pos = [0usize; TOUR_LANES];
        for lane in 0..TOUR_LANES {
            let p = self.alloc_page()?;
            heads[lane] = p;
            cur_page[lane] = p;
        }
        let mut batch = [[0u16; TOUR_Q]; TOUR_LANES];
        let mut next = TOUR_LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut live_bytes = 0usize;

        while complete < TOUR_N {
            for step in 0..TOUR_Q {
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
                    batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(TOUR_Q)
                } else {
                    TOUR_Q
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut pos = cur_pos[lane];
                let mut pg = cur_page[lane] as usize;
                if pos + FB_PAGE_GUARD > FB_PAGE_BYTES {
                    self.page_len[pg] = pos as u16;
                    live_bytes += pos;
                    let np = self.alloc_page()?;
                    self.next_page[pg] = np;
                    pg = np as usize;
                    cur_page[lane] = np;
                    pos = 0;
                }
                // 100% branchless 1B/2B packer: writes (b0, speculative b1), advances 1 + (code >= 240)!
                let page = &mut self.pages[pg];
                for &code in &batch[lane][..len] {
                    let cold = code >= HOT_CODES as u16;
                    let adj = code.wrapping_sub(HOT_CODES as u16);
                    let b0 = if cold {
                        (HOT_CODES as u16) + (adj >> 8)
                    } else {
                        code
                    } as u8;
                    let b1 = (adj & 0xFF) as u8;
                    page[pos] = b0;
                    page[pos + 1] = b1;
                    pos += 1 + usize::from(cold);
                }
                cur_pos[lane] = pos;

                if done {
                    self.page_len[pg] = pos as u16;
                    live_bytes += pos;
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * TOUR_N).div_ceil(m);
                    if id >= TOUR_N || id * m / TOUR_N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < TOUR_N {
                        let p = self.alloc_page()?;
                        heads[next] = p;
                        cur_page[lane] = p;
                        cur_pos[lane] = 0;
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
        (part == 0).then_some((path, heads, live_bytes))
    }

    #[inline(never)]
    fn spell_packed(
        &self,
        path: &[usize; TOUR_N],
        heads: &[u16; TOUR_N],
        dict: &PaDict,
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let hot = dict.hot_slots.as_slice();
        let cold_actions = dict.cold_actions.as_slice();
        let prefix_slots = dict.prefix_slots.as_slice();
        let long_spans = dict.long_spans.as_slice();
        let long_spelling = dict.long_spelling.as_slice();
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        for &frag in path {
            let mut pg = heads[frag];
            while pg != NO_PAGE {
                let p = pg as usize;
                let plen = self.page_len[p] as usize;
                let bytes = &self.pages[p][..plen];
                let mut i = 0usize;
                while i < plen {
                    let b0 = bytes[i];
                    i += 1;
                    if b0 < HOT_CODES as u8 {
                        if d >= n {
                            return false;
                        }
                        let slot = &hot[usize::from(b0)];
                        out[d..d + INLINE].copy_from_slice(slot);
                        d += usize::from(slot[15]);
                    } else {
                        if i >= plen {
                            return false;
                        }
                        let b1 = bytes[i];
                        i += 1;
                        let cidx = ((usize::from(b0) - HOT_CODES) << 8) | usize::from(b1);
                        let act = cold_actions[cidx];
                        let len = usize::from(act & 0xF);
                        let slot = usize::from(act >> 4);
                        if len != 0 {
                            if d >= n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&prefix_slots[slot]);
                            d += len;
                        } else {
                            let (s, e) = long_spans[slot];
                            let val = &long_spelling[s as usize..e as usize];
                            if d + val.len() > n {
                                return false;
                            }
                            out[d..d + val.len()].copy_from_slice(val);
                            d += val.len();
                        }
                    }
                }
                pg = self.next_page[p];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}

// ============================================================================
// Arm `PA_MS`: Zero-Tape L1-Resident Micro-Slab Quantum-Decoupled 8-Lane Walk
// ============================================================================

const MS_ANCHORS: usize = 32;
const MS_LANES: usize = 8;
const MS_Q: usize = 64;

#[derive(Default)]
pub(super) struct MicroSlabArena<const SLAB: usize> {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl<const SLAB: usize> MicroSlabArena<SLAB> {
    fn max_tails() -> usize {
        MS_ANCHORS * SLAB
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > Self::max_tails() {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(Self::max_tails());
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }

    pub(super) fn try_walk(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        max_codes: usize,
        dict: &PaDict,
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(MS_ANCHORS..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if max_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
        out.clear();
        out.reserve(n);

        let at: [usize; MS_ANCHORS] = std::array::from_fn(|i| (root as usize + i * m / MS_ANCHORS) % m);
        let initial: [u32; MS_ANCHORS] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut slabs: [Box<[u8; SLAB]>; MS_LANES] = std::array::from_fn(|_| self.take_slab());
        let ok = self.run_and_stitch(links, &initial, root, bits, stop, dict, n, &mut slabs, out);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        for s in slabs {
            self.slabs.push(s);
        }
        if !ok {
            out.clear();
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let cap = self.slabs.len() * SLAB
            + self.tails.capacity()
            + self.chunk_seg.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity();
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_and_stitch(
        &mut self,
        links: &[u32],
        initial: &[u32; MS_ANCHORS],
        root: u32,
        bits: u32,
        stop: u32,
        dict: &PaDict,
        n: usize,
        slabs: &mut [Box<[u8; SLAB]>; MS_LANES],
        out: &mut Vec<u8>,
    ) -> bool {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let prefix_slots = dict.prefix_slots.as_slice();
        let long_spans = dict.long_spans.as_slice();
        let long_spelling = dict.long_spelling.as_slice();

        let mut follower = [MS_ANCHORS; MS_ANCHORS];
        let mut tail_span = [(0u32, 0u16); MS_ANCHORS];
        let mut owner: [usize; MS_LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; MS_LANES] = std::array::from_fn(|k| initial[k]);
        let mut off = [0usize; MS_LANES];
        let mut batch = [[0u16; MS_Q]; MS_LANES];
        let mut next = MS_LANES;
        let mut complete = 0;
        let mut taken = 0;

        #[cfg(diag)]
        let mut p1_ns = 0u64;
        #[cfg(diag)]
        let mut p2_ns = 0u64;

        while complete < MS_ANCHORS {
            #[cfg(diag)]
            let t1 = std::time::Instant::now();
            for step in 0..MS_Q {
                for lane in 0..MS_LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let Some(&nxt) = links.get((x & mask) as usize) else {
                        return false;
                    };
                    state[lane] = nxt;
                }
            }
            #[cfg(diag)]
            {
                p1_ns += t1.elapsed().as_nanos() as u64;
            }
            #[cfg(diag)]
            let t2 = std::time::Instant::now();
            for lane in 0..MS_LANES {
                let part = owner[lane];
                if part == MS_ANCHORS {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let blen = if done {
                    batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(MS_Q)
                } else {
                    MS_Q
                };
                taken += blen;
                if taken > m || blen == 0 {
                    return false;
                }
                let slab = &mut *slabs[lane];
                let mut o = off[lane];
                for &act in &batch[lane][..blen] {
                    let len = usize::from(act & 0xF);
                    let slot = usize::from(act >> 4);
                    if len != 0 && o <= SLAB - INLINE {
                        slab[o..o + INLINE].copy_from_slice(&prefix_slots[slot]);
                        o += len;
                    } else {
                        let mut word = if len != 0 {
                            &prefix_slots[slot][..len]
                        } else {
                            let (s, e) = long_spans[slot];
                            &long_spelling[s as usize..e as usize]
                        };
                        loop {
                            let take = word.len().min(SLAB - o);
                            slab[o..o + take].copy_from_slice(&word[..take]);
                            o += take;
                            word = &word[take..];
                            if o == SLAB {
                                if out.len() + SLAB > n || self.chunk_seg.len() >= u16::MAX as usize {
                                    return false;
                                }
                                out.extend_from_slice(slab);
                                self.chunk_seg.push(part as u8);
                                o = 0;
                            }
                            if word.is_empty() {
                                break;
                            }
                        }
                    }
                }
                if done {
                    if o == SLAB {
                        if out.len() + SLAB > n || self.chunk_seg.len() >= u16::MAX as usize {
                            return false;
                        }
                        out.extend_from_slice(slab);
                        self.chunk_seg.push(part as u8);
                        o = 0;
                    } else if o > 0 {
                        let Some(sp) = self.push_tail(&slab[..o]) else {
                            return false;
                        };
                        tail_span[part] = sp;
                        o = 0;
                    }
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * MS_ANCHORS).div_ceil(m);
                    if id >= MS_ANCHORS || id * m / MS_ANCHORS != offset {
                        return false;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < MS_ANCHORS {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = MS_ANCHORS;
                    }
                }
                off[lane] = o;
            }
            #[cfg(diag)]
            {
                p2_ns += t2.elapsed().as_nanos() as u64;
            }
        }
        if taken != m {
            return false;
        }

        // Verify single cycle and stitch chunks + tails in place (same exact algorithm as lanes.rs).
        #[cfg(diag)]
        let t_st = std::time::Instant::now();
        let mut path = [0usize; MS_ANCHORS];
        let mut seen = [false; MS_ANCHORS];
        let mut seg = 0usize;
        for x in &mut path {
            if seg >= MS_ANCHORS || seen[seg] {
                return false;
            }
            seen[seg] = true;
            *x = seg;
            seg = follower[seg];
        }
        if seg != 0 {
            return false;
        }
        let mut seg_rank = [0usize; MS_ANCHORS];
        for (r, &s) in path.iter().enumerate() {
            seg_rank[s] = r;
        }
        let mut chunk_counts = [0usize; MS_ANCHORS];
        for &s in &self.chunk_seg {
            chunk_counts[seg_rank[usize::from(s)]] += 1;
        }
        let mut rank_start = [0usize; MS_ANCHORS];
        let mut total_chunks = 0usize;
        for r in 0..MS_ANCHORS {
            rank_start[r] = total_chunks;
            total_chunks += chunk_counts[r];
        }
        let total_tail: usize = tail_span.iter().map(|&(_, l)| usize::from(l)).sum();
        if total_chunks * SLAB + total_tail != n {
            return false;
        }
        let mut rank_cursor = rank_start;
        self.order.resize(total_chunks, 0);
        for (old_i, &s) in self.chunk_seg.iter().enumerate() {
            let r = seg_rank[usize::from(s)];
            let new_i = rank_cursor[r];
            rank_cursor[r] += 1;
            self.order[new_i] = old_i as u16;
        }
        self.visited.clear();
        self.visited.resize(total_chunks, false);
        let tmp = &mut *slabs[0];
        for start in 0..total_chunks {
            if self.visited[start] || usize::from(self.order[start]) == start {
                self.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                self.visited[cur] = true;
                let src = usize::from(self.order[cur]);
                if src == start {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(src * SLAB..(src + 1) * SLAB, cur * SLAB);
                cur = src;
            }
        }
        out.resize(n, 0);
        let mut dst_end = n;
        for r in (0..MS_ANCHORS).rev() {
            let s = path[r];
            let (t_off, t_len) = tail_span[s];
            let t_len = usize::from(t_len);
            if t_len > 0 {
                let ts = t_off as usize;
                dst_end -= t_len;
                out[dst_end..dst_end + t_len].copy_from_slice(&self.tails[ts..ts + t_len]);
            }
            let c_cnt = chunk_counts[r];
            if c_cnt > 0 {
                let src_start = rank_start[r] * SLAB;
                let span = c_cnt * SLAB;
                dst_end -= span;
                if dst_end != src_start {
                    out.copy_within(src_start..src_start + span, dst_end);
                }
            }
        }
        #[cfg(diag)]
        record_diag(
            0,
            0,
            0,
            0,
            0,
            p1_ns,
            p2_ns + t_st.elapsed().as_nanos() as u64,
        );
        dst_end == 0
    }
}

/// Exact single-cursor fallback over `edges` using `PaDict` (handles broken/malformed cycles safely).
#[cold]
#[inline(never)]
pub(super) fn emit_pa_fallback(
    edges: &[u32],
    dict: &PaDict,
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    record_fallback();
    let mask = (1u32 << bits) - 1;
    let m = edges.len();
    out.clear();
    out.reserve(n);
    let mut j = mark as usize;
    let mut steps = 0usize;
    while out.len() < n && steps <= m {
        if j >= m {
            break;
        }
        let edge = edges[j];
        let code = (edge >> bits) as usize;
        j = (edge & mask) as usize;
        steps += 1;
        let word: &[u8] = if dict.is_freq_ranked {
            if code < dict.hot_count {
                let s = &dict.hot_slots[code];
                &s[..usize::from(s[15])]
            } else if code >= HOT_CODES && code - HOT_CODES < dict.cold_actions.len() {
                let act = dict.cold_actions[code - HOT_CODES];
                let len = usize::from(act & 0xF);
                let slot = usize::from(act >> 4);
                if len != 0 {
                    &dict.prefix_slots[slot][..len]
                } else {
                    let (s, e) = dict.long_spans[slot];
                    &dict.long_spelling[s as usize..e as usize]
                }
            } else {
                break;
            }
        } else {
            let len = code & 0xF;
            let slot = code >> 4;
            if len != 0 {
                if slot >= dict.prefix_slots.len() {
                    break;
                }
                &dict.prefix_slots[slot][..len]
            } else {
                if slot >= dict.long_spans.len() {
                    break;
                }
                let (s, e) = dict.long_spans[slot];
                &dict.long_spelling[s as usize..e as usize]
            }
        };
        let take = word.len().min(n - out.len());
        out.extend_from_slice(&word[..take]);
    }
    if out.len() < n {
        out.resize(n, 0);
    }
}

/// Exact single-cursor fallback for `FT` (handles broken/malformed cycles safely without editing lanes.rs).
#[cold]
#[inline(never)]
pub(super) fn emit_flat_fallback(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    record_fallback();
    let mask = (1u32 << bits) - 1;
    let m = edges.len();
    out.clear();
    out.reserve(n);
    let mut j = mark as usize;
    let mut steps = 0usize;
    while out.len() < n && steps <= m {
        if j >= m {
            break;
        }
        let edge = edges[j];
        let code = if extra.is_empty() {
            (edge >> bits) as usize
        } else {
            extra[j] as usize
        };
        j = (edge & mask) as usize;
        steps += 1;
        if code >= lens.len() {
            break;
        }
        let len = lens[code];
        if len == LONG {
            let value = long_word(&inline[code], spelling);
            let take = value.len().min(n - out.len());
            out.extend_from_slice(&value[..take]);
            if out.len() < n {
                out.push(inline[code][8]);
            }
        } else {
            let slice = &inline[code][..usize::from(len)];
            let take = slice.len().min(n - out.len());
            out.extend_from_slice(&slice[..take]);
        }
    }
    if out.len() < n {
        out.resize(n, 0);
    }
}

/// Unified per-worker tour arena (only the active arm's inner Vecs ever allocate!).
#[derive(Default)]
pub(super) struct UnifiedTour {
    pub(super) baseline: BaselineTour,
    pub(super) paged: PagedActionTour,
    pub(super) freq: FreqByteTour,
    pub(super) ms1: MicroSlabArena<1024>,
    pub(super) ms2: MicroSlabArena<2048>,
}
