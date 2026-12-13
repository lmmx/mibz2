//! Bounded-memory absorbing-sentinel tour engines and telemetry for `Open::Kernel`.
//! Compile-time specialized (zero runtime mode switches, `#![forbid(unsafe_code)]`):
//! - `#[cfg(tour_96vec)]`: PR #3070/#3072 unbounded 96-`Vec<u16>` reference (`FT`)
//! - `#[cfg(tour_epoch)]`: Bounded L1-resident epoch-decoupled direct-to-`out` tour (`ET`)
//! - `#[cfg(tour_paged16)]`: Single contiguous flat paged `u16` arena tour (`PT16`)
//! - `#[cfg(tour_paged_packed)]`: Single contiguous 1B/2B variable-width packed paged tour (`PT`)

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::INLINE;
#[cfg(any(
    tour_96vec,
    tour_epoch,
    tour_paged16,
    tour_paged_packed,
    tour_paged16_shared
))]
use super::{long_word, LONG};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

// Telemetry counters (always cheap relaxed atomics outside inner loops)
static OPEN_CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOUR_CALLS: AtomicUsize = AtomicUsize::new(0);
static LANES_CALLS: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_CALLS: AtomicUsize = AtomicUsize::new(0);
static TOTAL_VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_FLAT_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static TOTAL_TAPE_BYTES: AtomicU64 = AtomicU64::new(0);

// Optional census / stage diagnostic accumulators (active under `--cfg diag`)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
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
static DIAG_MAX_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_FLAT_STOP: AtomicUsize = AtomicUsize::new(0);
static DIAG_VISITS_LT128: AtomicU64 = AtomicU64::new(0);
static DIAG_VISITS_LT224: AtomicU64 = AtomicU64::new(0);
static DIAG_VISITS_LT256: AtomicU64 = AtomicU64::new(0);
static DIAG_VISITS_GE256: AtomicU64 = AtomicU64::new(0);

pub fn reset_stats() {
    for v in [
        &OPEN_CALLS,
        &FLAT_OVERFLOWS,
        &TOUR_CALLS,
        &LANES_CALLS,
        &FALLBACK_CALLS,
        &TOTAL_VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_FLAT_SCRATCH_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_SUM_LONG_CODES,
        &DIAG_MAX_SPELLING_USED,
        &DIAG_SUM_SPELLING_USED,
        &DIAG_MAX_FLAT_STOP,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &TOTAL_TAPE_BYTES,
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_VISITS_LT128,
        &DIAG_VISITS_LT224,
        &DIAG_VISITS_LT256,
        &DIAG_VISITS_GE256,
    ] {
        v.store(0, Relaxed);
    }
}

#[inline(always)]
pub fn record_open_entry() {
    OPEN_CALLS.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_lanes_walk() {
    LANES_CALLS.fetch_add(1, Relaxed);
}
#[inline(always)]
pub fn record_fallback_walk() {
    FALLBACK_CALLS.fetch_add(1, Relaxed);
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

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_dict(codes: usize, long_codes: usize, spelling_used: usize, flat_stop: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_SUM_LONG_CODES.fetch_add(long_codes, Relaxed);
    DIAG_MAX_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used, Relaxed);
    DIAG_MAX_FLAT_STOP.fetch_max(flat_stop, Relaxed);
}

pub fn record_diag_edge_codes(edges: &[u32], bits: u32) {
    let (mut c128, mut c224, mut c256, mut cge) = (0u64, 0u64, 0u64, 0u64);
    for &e in edges {
        let code = e >> bits;
        if code < 128 {
            c128 += 1;
        } else if code < 224 {
            c224 += 1;
        } else if code < 256 {
            c256 += 1;
        } else {
            cge += 1;
        }
    }
    DIAG_VISITS_LT128.fetch_add(c128, Relaxed);
    DIAG_VISITS_LT224.fetch_add(c224, Relaxed);
    DIAG_VISITS_LT256.fetch_add(c256, Relaxed);
    DIAG_VISITS_GE256.fetch_add(cge, Relaxed);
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

pub fn stats() -> [u64; 12] {
    [
        OPEN_CALLS.load(Relaxed) as u64,
        FLAT_OVERFLOWS.load(Relaxed) as u64,
        TOUR_CALLS.load(Relaxed) as u64,
        LANES_CALLS.load(Relaxed) as u64,
        FALLBACK_CALLS.load(Relaxed) as u64,
        TOTAL_VISITS.load(Relaxed) as u64,
        PEAK_TOUR_CAP.load(Relaxed) as u64,
        PEAK_SPELLING_CAP.load(Relaxed) as u64,
        PEAK_FLAT_SCRATCH_CAP.load(Relaxed) as u64,
        PEAK_EDGES_CAP.load(Relaxed) as u64,
        PEAK_INLINE_CAP.load(Relaxed) as u64,
        TOTAL_TAPE_BYTES.load(Relaxed),
    ]
}

pub fn diag_stats() -> [u64; 19] {
    [
        DIAG_PASS1_NS.load(Relaxed),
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
        DIAG_MAX_SPELLING_USED.load(Relaxed) as u64,
        DIAG_SUM_SPELLING_USED.load(Relaxed) as u64,
        DIAG_MAX_FLAT_STOP.load(Relaxed) as u64,
        DIAG_VISITS_LT128.load(Relaxed),
        DIAG_VISITS_LT224.load(Relaxed),
        DIAG_VISITS_LT256.load(Relaxed),
        DIAG_VISITS_GE256.load(Relaxed),
    ]
}

// ============================================================================
// Engine 0: No tour (`#[cfg(not(any(tour_96vec, tour_epoch, tour_paged16, tour_paged_packed, tour_paged16_shared)))]`)
// ============================================================================
#[cfg(not(any(
    tour_96vec,
    tour_epoch,
    tour_paged16,
    tour_paged_packed,
    tour_paged16_shared
)))]
#[derive(Default)]
pub(super) struct Arena;

#[cfg(not(any(
    tour_96vec,
    tour_epoch,
    tour_paged16,
    tour_paged_packed,
    tour_paged16_shared
)))]
impl Arena {
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk<const FLAT_LONG: bool>(
        &mut self,
        _links: &mut [u32],
        _eligible: bool,
        _root: u32,
        _bits: u32,
        _slots: &[[u8; INLINE]],
        _widths: &[u8],
        _long: &[u8],
        _size: usize,
        _out: &mut Vec<u8>,
        _shared: &mut Vec<u8>,
    ) -> bool {
        false
    }
}

// ============================================================================
// Engine 1: PR #3070/#3072 Unbounded 96-Vec Reference (`#[cfg(tour_96vec)]`)
// ============================================================================
#[cfg(tour_96vec)]
const N96: usize = 96;
#[cfg(tour_96vec)]
const LANES96: usize = 8;
#[cfg(tour_96vec)]
const QUANTUM96: usize = 32;

#[cfg(tour_96vec)]
#[derive(Default)]
pub(super) struct Arena {
    parts: Vec<Vec<u16>>,
}

#[cfg(tour_96vec)]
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
        _shared: &mut Vec<u8>,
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
        TOUR_CALLS.fetch_add(1, Relaxed);
        TOTAL_VISITS.fetch_add(links.len(), Relaxed);
        TOTAL_TAPE_BYTES.fetch_add((links.len() * 2) as u64, Relaxed);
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
    ) -> Option<[usize; N96]> {
        let m = links.len();
        if !(N96..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(N96, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; N96] = std::array::from_fn(|i| (root as usize + i * m / N96) % m);
        let initial: [u32; N96] = std::array::from_fn(|i| {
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
        initial: &[u32; N96],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; N96]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N96; N96];
        let mut owner: [usize; LANES96] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES96] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM96]; LANES96];
        let mut next = LANES96;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N96 {
            for step in 0..QUANTUM96 {
                for lane in 0..LANES96 {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES96 {
                let part = owner[lane];
                if part == N96 {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM96)
                } else {
                    QUANTUM96
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N96).div_ceil(m);
                    if id >= N96 || id * m / N96 != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N96 {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N96;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; N96];
        let mut visited = [false; N96];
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
        path: &[usize; N96],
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

// ============================================================================
// Engine 2: Bounded L1-Resident Epoch-Decoupled Direct-to-Out Tour (`#[cfg(tour_epoch)]`)
// Zero full-block code tape, zero 8x4KiB lane slabs!
// ============================================================================
#[cfg(tour_epoch)]
const NE: usize = if cfg!(epoch_n48) { 48 } else { 32 };
#[cfg(tour_epoch)]
const LANES_E: usize = 8;
#[cfg(tour_epoch)]
const QUANTUM_E: usize = 32;
#[cfg(tour_epoch)]
const EPOCH_QUANTA: usize = if cfg!(epoch_q32) { 32 } else { 16 };
#[cfg(tour_epoch)]
const EPOCH_LEN: usize = EPOCH_QUANTA * QUANTUM_E;
#[cfg(tour_epoch)]
const SLAB_E: usize = 4096;
#[cfg(tour_epoch)]
const MAX_TAILS_E: usize = NE * SLAB_E;
#[cfg(tour_epoch)]
const MAX_RUNS_E: usize = 8;
#[cfg(tour_epoch)]
const EMPTY_OWNER: u8 = 0xFF;

#[cfg(tour_epoch)]
#[derive(Default)]
pub(super) struct Arena {
    /// Bounded `< SLAB_E` tails across finished segments (`<= NE * 4 KiB`)
    tails: Vec<u8>,
    /// Chronological list of committed full chunk `(slot, seg)` pairs (`<= 220` entries)
    committed: Vec<(u16, u8)>,
    /// Current owner of each chunk slot in `out` (`EMPTY_OWNER` if free)
    slot_owner: Vec<u8>,
    /// Permutation scratch & visited bitmap for in-place chunk reordering
    perm: Vec<u16>,
    visited: Vec<bool>,
    /// Single reusable `4 KiB` temp buffer for cycle-following in-place chunk permutation
    tmp_slab: Option<Box<[u8; SLAB_E]>>,
}

#[cfg(tour_epoch)]
impl Arena {
    fn reset(&mut self, max_slots: usize) {
        self.tails.clear();
        self.committed.clear();
        self.slot_owner.clear();
        self.slot_owner.resize(max_slots, EMPTY_OWNER);
        self.perm.clear();
        self.visited.clear();
        if self.tmp_slab.is_none() {
            self.tmp_slab = Some(vec![0u8; SLAB_E].into_boxed_slice().try_into().unwrap());
        }
    }

    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > MAX_TAILS_E {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(MAX_TAILS_E);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }

    fn capacity_bytes(&self) -> usize {
        self.tails.capacity()
            + self.committed.capacity() * std::mem::size_of::<(u16, u8)>()
            + self.slot_owner.capacity()
            + self.perm.capacity() * 2
            + self.visited.capacity()
            + if self.tmp_slab.is_some() { SLAB_E } else { 0 }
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
        n: usize,
        out: &mut Vec<u8>,
        _shared: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let m = links.len();
        if !(NE..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_slots = n / SLAB_E + LANES_E + 2;
        if max_slots > u16::MAX as usize {
            return false;
        }
        let at: [usize; NE] = std::array::from_fn(|i| (root as usize + i * m / NE) % m);
        let initial: [u32; NE] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let ok = self.run_and_emit::<FLAT_LONG>(
            links, &initial, root, bits, stop, slots, widths, long, n, max_slots, out,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if !ok {
            out.clear();
            return false;
        }
        TOUR_CALLS.fetch_add(1, Relaxed);
        TOTAL_VISITS.fetch_add(m, Relaxed);
        // Zero full-block heap tape written! Only L1 stack epoch buffer used.
        PEAK_TOUR_CAP.fetch_max(self.capacity_bytes(), Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_and_emit<const FLAT_LONG: bool>(
        &mut self,
        links: &[u32],
        initial: &[u32; NE],
        root: u32,
        bits: u32,
        stop: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        max_slots: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        let mask = (1u32 << bits) - 1;
        let max_full = n / SLAB_E;
        self.reset(max_slots);
        out.resize(max_slots * SLAB_E + INLINE, 0);

        let mut follower = [NE; NE];
        let mut owner: [usize; LANES_E] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES_E] = std::array::from_fn(|k| initial[k]);
        let mut next = LANES_E;
        let mut complete = 0usize;
        let mut taken = 0usize;

        // Per-segment direct-to-`out` chunk cursors & finished tail spans
        let mut seg_slot = [u16::MAX; NE];
        let mut seg_off = [0u16; NE];
        let mut tail_span = [(0u32, 0u16); NE];
        let mut free_slots = [0u16; LANES_E + 2];
        let mut nfree = 0usize;
        let mut next_slot = 0usize;
        let mut full_chunks = 0usize;

        // L1-resident stack epoch buffer (`8 * (EPOCH_LEN + QUANTUM_E) * 2 B`)
        let mut buf = [[0u16; EPOCH_LEN + QUANTUM_E]; LANES_E];
        let mut runs = [[(0u8, 0u16, false); MAX_RUNS_E]; LANES_E];

        while complete < NE {
            // ------------------------------------------------------------
            // Phase 1 (Chase Epoch): Pure 8-lane absorbing-sentinel chasing
            // into L1 stack `buf` (zero inline16 / spelling / out accesses)
            // ------------------------------------------------------------
            let mut blen = [0usize; LANES_E];
            let mut rcnt = [0usize; LANES_E];
            let mut full_runs = false;

            for _ in 0..EPOCH_QUANTA {
                if complete == NE || full_runs {
                    break;
                }
                let bases = blen;
                for step in 0..QUANTUM_E {
                    for lane in 0..LANES_E {
                        let x = state[lane];
                        buf[lane][bases[lane] + step] = (x >> bits) as u16;
                        let Some(&nxt) = links.get((x & mask) as usize) else {
                            return false;
                        };
                        state[lane] = nxt;
                    }
                }
                for lane in 0..LANES_E {
                    let part = owner[lane];
                    if part == NE {
                        continue;
                    }
                    let done = (state[lane] >> bits) == stop;
                    if !done {
                        taken += QUANTUM_E;
                        if taken > m {
                            return false;
                        }
                        blen[lane] = bases[lane] + QUANTUM_E;
                    } else {
                        let b = bases[lane];
                        let len = buf[lane][b..b + QUANTUM_E]
                            .iter()
                            .position(|&x| x == stop as u16)
                            .unwrap_or(QUANTUM_E);
                        taken += len;
                        if taken > m || len == 0 {
                            return false;
                        }
                        let new_end = b + len;
                        blen[lane] = new_end;
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * NE).div_ceil(m);
                        if id >= NE || id * m / NE != offset {
                            return false;
                        }
                        follower[part] = id;
                        complete += 1;
                        let rc = rcnt[lane];
                        runs[lane][rc] = (part as u8, new_end as u16, true);
                        rcnt[lane] = rc + 1;
                        if rc + 1 >= MAX_RUNS_E - 1 {
                            full_runs = true;
                        }
                        if next < NE {
                            owner[lane] = next;
                            state[lane] = initial[next];
                            next += 1;
                        } else {
                            owner[lane] = NE;
                        }
                    }
                }
            }

            // Close any trailing unfinished run per lane
            for lane in 0..LANES_E {
                let last_end = if rcnt[lane] == 0 {
                    0usize
                } else {
                    runs[lane][rcnt[lane] - 1].1 as usize
                };
                if blen[lane] > last_end {
                    let part = owner[lane];
                    debug_assert!(part < NE);
                    let rc = rcnt[lane];
                    runs[lane][rc] = (part as u8, blen[lane] as u16, false);
                    rcnt[lane] = rc + 1;
                }
            }

            // ------------------------------------------------------------
            // Phase 2 (Spell Epoch): Lane-by-lane sequential emission
            // DIRECTLY into `4 KiB` chunks in `out` (zero `edges` touches,
            // zero 4 KiB lane-slab copies)
            // ------------------------------------------------------------
            for lane in 0..LANES_E {
                let mut start = 0usize;
                for r in 0..rcnt[lane] {
                    let (seg_u8, end_u16, finished) = runs[lane][r];
                    let seg = usize::from(seg_u8);
                    let end = usize::from(end_u16);
                    let mut slot = seg_slot[seg];
                    let mut o = usize::from(seg_off[seg]);
                    if slot == u16::MAX {
                        let s = if nfree > 0 {
                            nfree -= 1;
                            free_slots[nfree]
                        } else {
                            if next_slot >= max_slots {
                                return false;
                            }
                            let s = next_slot as u16;
                            next_slot += 1;
                            s
                        };
                        self.slot_owner[usize::from(s)] = seg_u8;
                        slot = s;
                        o = 0;
                    }
                    let mut base = usize::from(slot) * SLAB_E;
                    for &word in &buf[lane][start..end] {
                        let w = usize::from(word);
                        let len = widths[w];
                        if len != LONG && o <= SLAB_E - INLINE {
                            out[base + o..base + o + INLINE].copy_from_slice(&slots[w]);
                            o += usize::from(len);
                        } else if len == LONG {
                            let value = long_word(&slots[w], long);
                            let extra = usize::from(FLAT_LONG);
                            if value.len() + extra <= SLAB_E - o {
                                out[base + o..base + o + value.len()].copy_from_slice(value);
                                if FLAT_LONG {
                                    out[base + o + value.len()] = slots[w][8];
                                }
                                o += value.len() + extra;
                            } else {
                                let mut rem = value;
                                loop {
                                    let take = rem.len().min(SLAB_E - o);
                                    out[base + o..base + o + take].copy_from_slice(&rem[..take]);
                                    o += take;
                                    rem = &rem[take..];
                                    if o == SLAB_E {
                                        if full_chunks >= max_full {
                                            return false;
                                        }
                                        self.committed.push((slot, seg_u8));
                                        full_chunks += 1;
                                        let s = if nfree > 0 {
                                            nfree -= 1;
                                            free_slots[nfree]
                                        } else {
                                            if next_slot >= max_slots {
                                                return false;
                                            }
                                            let s = next_slot as u16;
                                            next_slot += 1;
                                            s
                                        };
                                        self.slot_owner[usize::from(s)] = seg_u8;
                                        slot = s;
                                        base = usize::from(slot) * SLAB_E;
                                        o = 0;
                                    }
                                    if rem.is_empty() {
                                        break;
                                    }
                                }
                                if FLAT_LONG {
                                    out[base + o] = slots[w][8];
                                    o += 1;
                                    if o == SLAB_E {
                                        if full_chunks >= max_full {
                                            return false;
                                        }
                                        self.committed.push((slot, seg_u8));
                                        full_chunks += 1;
                                        let s = if nfree > 0 {
                                            nfree -= 1;
                                            free_slots[nfree]
                                        } else {
                                            if next_slot >= max_slots {
                                                return false;
                                            }
                                            let s = next_slot as u16;
                                            next_slot += 1;
                                            s
                                        };
                                        self.slot_owner[usize::from(s)] = seg_u8;
                                        slot = s;
                                        base = usize::from(slot) * SLAB_E;
                                        o = 0;
                                    }
                                }
                            }
                        } else {
                            // Short word crossing SLAB_E - INLINE boundary
                            let mut rem = &slots[w][..usize::from(len)];
                            loop {
                                let take = rem.len().min(SLAB_E - o);
                                out[base + o..base + o + take].copy_from_slice(&rem[..take]);
                                o += take;
                                rem = &rem[take..];
                                if o == SLAB_E {
                                    if full_chunks >= max_full {
                                        return false;
                                    }
                                    self.committed.push((slot, seg_u8));
                                    full_chunks += 1;
                                    let s = if nfree > 0 {
                                        nfree -= 1;
                                        free_slots[nfree]
                                    } else {
                                        if next_slot >= max_slots {
                                            return false;
                                        }
                                        let s = next_slot as u16;
                                        next_slot += 1;
                                        s
                                    };
                                    self.slot_owner[usize::from(s)] = seg_u8;
                                    slot = s;
                                    base = usize::from(slot) * SLAB_E;
                                    o = 0;
                                }
                                if rem.is_empty() {
                                    break;
                                }
                            }
                        }
                    }

                    if finished {
                        if o == SLAB_E {
                            if full_chunks >= max_full {
                                return false;
                            }
                            self.committed.push((slot, seg_u8));
                            full_chunks += 1;
                        } else {
                            if o > 0 {
                                let Some(span) = self.push_tail(&out[base..base + o]) else {
                                    return false;
                                };
                                tail_span[seg] = span;
                            }
                            self.slot_owner[usize::from(slot)] = EMPTY_OWNER;
                            free_slots[nfree] = slot;
                            nfree += 1;
                        }
                        seg_slot[seg] = u16::MAX;
                        seg_off[seg] = 0;
                    } else if o == SLAB_E {
                        if full_chunks >= max_full {
                            return false;
                        }
                        self.committed.push((slot, seg_u8));
                        full_chunks += 1;
                        seg_slot[seg] = u16::MAX;
                        seg_off[seg] = 0;
                    } else {
                        seg_slot[seg] = slot;
                        seg_off[seg] = o as u16;
                    }
                    start = end;
                }
            }
        }

        if taken != m {
            return false;
        }
        // Verify single cycle across all NE anchors
        let mut path = [0usize; NE];
        let mut seen = [false; NE];
        let mut part = 0usize;
        for x in &mut path {
            if part >= NE || seen[part] {
                return false;
            }
            seen[part] = true;
            *x = part;
            part = follower[part];
        }
        if part != 0 {
            return false;
        }

        // Verify exact output byte length == n
        let mut total_bytes = full_chunks * SLAB_E;
        for s in 0..NE {
            total_bytes = total_bytes.saturating_add(usize::from(tail_span[s].1));
        }
        if total_bytes != n {
            return false;
        }

        // Build bijection perm[0..next_slot]: full chunks in cycle order first, then unused slots
        let used = next_slot;
        let mut seg_chunks = [0usize; NE];
        self.perm.clear();
        self.perm.reserve(used);
        for &s in &path {
            let s_u8 = s as u8;
            let mut count = 0usize;
            for &(slot, owner) in &self.committed {
                if owner == s_u8 {
                    self.perm.push(slot);
                    count += 1;
                }
            }
            seg_chunks[s] = count;
        }
        debug_assert_eq!(self.perm.len(), full_chunks);
        for slot in 0..used {
            if self.slot_owner[slot] == EMPTY_OWNER {
                self.perm.push(slot as u16);
            }
        }
        if self.perm.len() != used {
            return false;
        }

        // In-place cycle-following chunk permutation inside out[0..used * SLAB_E]
        if used > 1 {
            self.visited.clear();
            self.visited.resize(used, false);
            let tmp = self.tmp_slab.as_mut().unwrap().as_mut_slice();
            for start in 0..used {
                if self.visited[start] || usize::from(self.perm[start]) == start {
                    self.visited[start] = true;
                    continue;
                }
                tmp.copy_from_slice(&out[start * SLAB_E..(start + 1) * SLAB_E]);
                let mut cur = start;
                loop {
                    self.visited[cur] = true;
                    let next = usize::from(self.perm[cur]);
                    if next == start {
                        out[cur * SLAB_E..(cur + 1) * SLAB_E].copy_from_slice(tmp);
                        break;
                    }
                    out.copy_within(next * SLAB_E..(next + 1) * SLAB_E, cur * SLAB_E);
                    cur = next;
                }
            }
        }

        // Single backward pass inserting each segment's `< SLAB_E` tail
        let mut src = full_chunks * SLAB_E;
        let mut dst = n;
        for &s in path.iter().rev() {
            let (t_off, t_len_u16) = tail_span[s];
            let t_len = usize::from(t_len_u16);
            if t_len > 0 {
                dst -= t_len;
                let ts = t_off as usize;
                out[dst..dst + t_len].copy_from_slice(&self.tails[ts..ts + t_len]);
            }
            let full_bytes = seg_chunks[s] * SLAB_E;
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
        out.truncate(n);
        true
    }
}

// ============================================================================
// Engine 3: Single Contiguous Paged `u16` Arena Tour (`#[cfg(tour_paged16)]`)
// Eliminates 96-Vec power-of-2 fragmentation (~4.4x smaller than Tour)
// ============================================================================
#[cfg(tour_paged16)]
const NP16: usize = 96;
#[cfg(tour_paged16)]
const LANES_P16: usize = 8;
#[cfg(tour_paged16)]
const QUANTUM_P16: usize = 32;
#[cfg(tour_paged16)]
const PAGE_U16: usize = 512; // 1 KiB per page (exact multiple of QUANTUM_P16 = 32)
#[cfg(tour_paged16)]
const NO_PAGE: u32 = u32::MAX;

#[cfg(tour_paged16)]
pub(super) struct Arena {
    data: Vec<u16>,
    next_page: Vec<u32>,
    head: [u32; NP16],
    tail: [u32; NP16],
    tail_len: [u16; NP16],
    used_pages: usize,
}

#[cfg(tour_paged16)]
impl Default for Arena {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            next_page: Vec::new(),
            head: [NO_PAGE; NP16],
            tail: [NO_PAGE; NP16],
            tail_len: [0; NP16],
            used_pages: 0,
        }
    }
}

#[cfg(tour_paged16)]
impl Arena {
    #[inline(always)]
    fn alloc_page(&mut self) -> u32 {
        let p = self.used_pages;
        self.used_pages += 1;
        let need = self.used_pages * PAGE_U16;
        if self.data.len() < need {
            // Grow in 64 KiB (`32,768 u16`) increments to avoid power-of-2 doubling waste
            let step = 32 * 1024;
            let new_len = need.div_ceil(step) * step;
            self.data.resize(new_len, 0);
        }
        if self.next_page.len() < self.used_pages {
            self.next_page.resize(self.used_pages.max(64) + 64, NO_PAGE);
        }
        self.next_page[p] = NO_PAGE;
        p as u32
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
        _shared: &mut Vec<u8>,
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
        TOUR_CALLS.fetch_add(1, Relaxed);
        TOTAL_VISITS.fetch_add(links.len(), Relaxed);
        TOTAL_TAPE_BYTES.fetch_add((links.len() * 2) as u64, Relaxed);
        let cap = self.data.capacity() * 2 + self.next_page.capacity() * 4;
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; NP16]> {
        let m = links.len();
        if !(NP16..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.used_pages = 0;
        self.head = [NO_PAGE; NP16];
        self.tail = [NO_PAGE; NP16];
        self.tail_len = [0; NP16];
        let at: [usize; NP16] = std::array::from_fn(|i| (root as usize + i * m / NP16) % m);
        let initial: [u32; NP16] = std::array::from_fn(|i| {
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
        initial: &[u32; NP16],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; NP16]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [NP16; NP16];
        let mut owner: [usize; LANES_P16] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES_P16] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM_P16]; LANES_P16];
        let mut next = LANES_P16;
        let mut complete = 0;
        let mut taken = 0;
        while complete < NP16 {
            for step in 0..QUANTUM_P16 {
                for lane in 0..LANES_P16 {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES_P16 {
                let part = owner[lane];
                if part == NP16 {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM_P16)
                } else {
                    QUANTUM_P16
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                // Append `batch[lane][..len]` into fragment `part`'s linked 512-u16 pages
                let mut tp = self.tail[part];
                let mut off = usize::from(self.tail_len[part]);
                if tp == NO_PAGE {
                    tp = self.alloc_page();
                    self.head[part] = tp;
                    self.tail[part] = tp;
                    off = 0;
                } else if off == PAGE_U16 {
                    let np = self.alloc_page();
                    self.next_page[tp as usize] = np;
                    self.tail[part] = np;
                    tp = np;
                    off = 0;
                }
                let base = tp as usize * PAGE_U16 + off;
                self.data[base..base + len].copy_from_slice(&batch[lane][..len]);
                self.tail_len[part] = (off + len) as u16;
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * NP16).div_ceil(m);
                    if id >= NP16 || id * m / NP16 != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < NP16 {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = NP16;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; NP16];
        let mut visited = [false; NP16];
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
        path: &[usize; NP16],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            let mut p = self.head[fragment];
            let last = self.tail[fragment];
            let last_len = usize::from(self.tail_len[fragment]);
            while p != NO_PAGE {
                let count = if p == last { last_len } else { PAGE_U16 };
                let base = p as usize * PAGE_U16;
                for &word in &self.data[base..base + count] {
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
                p = self.next_page[p as usize];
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
// Engine 4: Single Contiguous 1B/2B Packed Paged Arena Tour (`#[cfg(tour_paged_packed)]`)
// Packs common codes into 1 byte (L2-resident full tour, ~7-12x smaller than Tour)
// ============================================================================
#[cfg(tour_paged_packed)]
const NPP: usize = 96;
#[cfg(tour_paged_packed)]
const LANES_PP: usize = 8;
#[cfg(tour_paged_packed)]
const QUANTUM_PP: usize = 32;
#[cfg(tour_paged_packed)]
const PAGE_BYTES: usize = 512;
#[cfg(tour_paged_packed)]
const NO_PAGE_P: u32 = u32::MAX;
#[cfg(tour_paged_packed)]
const PACK_CUT: u16 = if cfg!(pack_cut224) { 224 } else { 128 };
#[cfg(tour_paged_packed)]
const PACK_MAX_WORDS: usize = if cfg!(pack_cut224) {
    224 + 32 * 256
} else {
    32768
};

#[cfg(tour_paged_packed)]
pub(super) struct Arena {
    bytes: Vec<u8>,
    next_page: Vec<u32>,
    page_len: Vec<u16>,
    head: [u32; NPP],
    tail: [u32; NPP],
    used_pages: usize,
    tape_bytes_written: usize,
}

#[cfg(tour_paged_packed)]
impl Default for Arena {
    fn default() -> Self {
        Self {
            bytes: Vec::new(),
            next_page: Vec::new(),
            page_len: Vec::new(),
            head: [NO_PAGE_P; NPP],
            tail: [NO_PAGE_P; NPP],
            used_pages: 0,
            tape_bytes_written: 0,
        }
    }
}

#[cfg(tour_paged_packed)]
impl Arena {
    #[inline(always)]
    fn alloc_page(&mut self) -> u32 {
        let p = self.used_pages;
        self.used_pages += 1;
        let need = self.used_pages * PAGE_BYTES;
        if self.bytes.len() < need {
            // Grow in 32 KiB increments for tight RSS bounding
            let step = 32 * 1024;
            let new_len = need.div_ceil(step) * step;
            self.bytes.resize(new_len, 0);
        }
        if self.next_page.len() < self.used_pages {
            let nl = self.used_pages.max(64) + 64;
            self.next_page.resize(nl, NO_PAGE_P);
            self.page_len.resize(nl, 0);
        }
        self.next_page[p] = NO_PAGE_P;
        self.page_len[p] = 0;
        p as u32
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
        _shared: &mut Vec<u8>,
    ) -> bool {
        if !eligible || widths.len() > PACK_MAX_WORDS {
            return false;
        }
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        TOUR_CALLS.fetch_add(1, Relaxed);
        TOTAL_VISITS.fetch_add(links.len(), Relaxed);
        TOTAL_TAPE_BYTES.fetch_add(self.tape_bytes_written as u64, Relaxed);
        let cap =
            self.bytes.capacity() + self.next_page.capacity() * 4 + self.page_len.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; NPP]> {
        let m = links.len();
        if !(NPP..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.used_pages = 0;
        self.tape_bytes_written = 0;
        self.head = [NO_PAGE_P; NPP];
        self.tail = [NO_PAGE_P; NPP];
        let at: [usize; NPP] = std::array::from_fn(|i| (root as usize + i * m / NPP) % m);
        let initial: [u32; NPP] = std::array::from_fn(|i| {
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
        initial: &[u32; NPP],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; NPP]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [NPP; NPP];
        let mut owner: [usize; LANES_PP] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES_PP] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM_PP]; LANES_PP];
        let mut next = LANES_PP;
        let mut complete = 0;
        let mut taken = 0;
        while complete < NPP {
            for step in 0..QUANTUM_PP {
                for lane in 0..LANES_PP {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES_PP {
                let part = owner[lane];
                if part == NPP {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM_PP)
                } else {
                    QUANTUM_PP
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut tp = self.tail[part];
                let mut off = if tp == NO_PAGE_P {
                    tp = self.alloc_page();
                    self.head[part] = tp;
                    self.tail[part] = tp;
                    0
                } else {
                    usize::from(self.page_len[tp as usize])
                };
                if off + 2 * len > PAGE_BYTES {
                    let np = self.alloc_page();
                    self.next_page[tp as usize] = np;
                    self.tail[part] = np;
                    tp = np;
                    off = 0;
                }
                let base = tp as usize * PAGE_BYTES;
                let start_off = off;
                let dst = &mut self.bytes[base..base + PAGE_BYTES];
                for &code in &batch[lane][..len] {
                    if code < PACK_CUT {
                        dst[off] = code as u8;
                        off += 1;
                    } else if cfg!(pack_cut224) {
                        let v = code - 224;
                        dst[off] = 224 + (v >> 8) as u8;
                        dst[off + 1] = v as u8;
                        off += 2;
                    } else {
                        dst[off] = 0x80 | (code >> 8) as u8;
                        dst[off + 1] = code as u8;
                        off += 2;
                    }
                }
                self.page_len[tp as usize] = off as u16;
                self.tape_bytes_written += off - start_off;
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * NPP).div_ceil(m);
                    if id >= NPP || id * m / NPP != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < NPP {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = NPP;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; NPP];
        let mut visited = [false; NPP];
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
        path: &[usize; NPP],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            let mut p = self.head[fragment];
            while p != NO_PAGE_P {
                let plen = usize::from(self.page_len[p as usize]);
                let base = p as usize * PAGE_BYTES;
                let slice = &self.bytes[base..base + plen];
                let mut i = 0;
                while i < plen {
                    let b0 = slice[i];
                    let w = if b0 < PACK_CUT as u8 {
                        i += 1;
                        usize::from(b0)
                    } else if cfg!(pack_cut224) {
                        let b1 = slice[i + 1];
                        i += 2;
                        224 + (((usize::from(b0 - 224)) << 8) | usize::from(b1))
                    } else {
                        let b1 = slice[i + 1];
                        i += 2;
                        ((usize::from(b0 & 0x7F)) << 8) | usize::from(b1)
                    };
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
                p = self.next_page[p as usize];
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
// Engine 5: Disjoint-Lifetime Shared-Arena Paged `u16` Tour
// (`#[cfg(tour_paged16_shared)]`)
// Reuses `Kernel::flat_scratch` (dead after `induced_flat()`) starting at byte
// offset 256 (preserving the 0..256 atom table), with 64 anchors and 256-u16
// (512 B) pages so peak combined Flat+Tour retained scratch stays <= 520 KiB.
// ============================================================================
#[cfg(tour_paged16_shared)]
const NP16S: usize = 64;
#[cfg(tour_paged16_shared)]
const LANES_P16S: usize = 8;
#[cfg(tour_paged16_shared)]
const QUANTUM_P16S: usize = 32;
#[cfg(tour_paged16_shared)]
const PAGE_U16S: usize = 256; // 512 B per page (exact 8 * QUANTUM_P16S)
#[cfg(tour_paged16_shared)]
const PAGE_BYTES_S: usize = PAGE_U16S * 2;
#[cfg(tour_paged16_shared)]
const SHARED_OFF: usize = 256; // keep flat_scratch[0..256] = 0..=255 intact
#[cfg(tour_paged16_shared)]
const NO_PAGE_S: u32 = u32::MAX;

#[cfg(tour_paged16_shared)]
pub(super) struct Arena {
    next_page: Vec<u32>,
    head: [u32; NP16S],
    tail: [u32; NP16S],
    tail_len: [u16; NP16S],
    used_pages: usize,
}

#[cfg(tour_paged16_shared)]
impl Default for Arena {
    fn default() -> Self {
        Self {
            next_page: Vec::new(),
            head: [NO_PAGE_S; NP16S],
            tail: [NO_PAGE_S; NP16S],
            tail_len: [0; NP16S],
            used_pages: 0,
        }
    }
}

#[cfg(tour_paged16_shared)]
impl Arena {
    #[inline(always)]
    fn alloc_page(&mut self, shared: &mut Vec<u8>) -> u32 {
        let p = self.used_pages;
        self.used_pages += 1;
        let need = SHARED_OFF + self.used_pages * PAGE_BYTES_S;
        if shared.len() < need {
            let was_empty = shared.len() < 256;
            let step = 64 * 1024;
            let new_len = need.div_ceil(step) * step;
            shared.resize(new_len, 0);
            if was_empty {
                for (x, b) in shared[..256].iter_mut().enumerate() {
                    *b = x as u8;
                }
            }
        }
        if self.next_page.len() < self.used_pages {
            self.next_page
                .resize(self.used_pages.max(64) + 64, NO_PAGE_S);
        }
        self.next_page[p] = NO_PAGE_S;
        p as u32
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
        shared: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let Some(order) = self.route(links, root, bits, widths.len(), shared) else {
            return false;
        };
        if !self.spell::<FLAT_LONG>(&order, slots, widths, long, size, out, shared) {
            return false;
        }
        TOUR_CALLS.fetch_add(1, Relaxed);
        TOTAL_VISITS.fetch_add(links.len(), Relaxed);
        TOTAL_TAPE_BYTES.fetch_add((links.len() * 2) as u64, Relaxed);
        // Report non-shared tour metadata in PEAK_TOUR_CAP and shared buffer in PEAK_FLAT_SCRATCH_CAP
        // so PEAK_TOUR_CAP + PEAK_FLAT_SCRATCH_CAP equals exact total extra bytes retained.
        PEAK_TOUR_CAP.fetch_max(self.next_page.capacity() * 4, Relaxed);
        PEAK_FLAT_SCRATCH_CAP.fetch_max(shared.capacity(), Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
        shared: &mut Vec<u8>,
    ) -> Option<[usize; NP16S]> {
        let m = links.len();
        if !(NP16S..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.used_pages = 0;
        self.head = [NO_PAGE_S; NP16S];
        self.tail = [NO_PAGE_S; NP16S];
        self.tail_len = [0; NP16S];
        let at: [usize; NP16S] = std::array::from_fn(|i| (root as usize + i * m / NP16S) % m);
        let initial: [u32; NP16S] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run(links, &initial, root, bits, stop, shared);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run(
        &mut self,
        links: &[u32],
        initial: &[u32; NP16S],
        root: u32,
        bits: u32,
        stop: u32,
        shared: &mut Vec<u8>,
    ) -> Option<[usize; NP16S]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [NP16S; NP16S];
        let mut owner: [usize; LANES_P16S] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES_P16S] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM_P16S]; LANES_P16S];
        let mut next = LANES_P16S;
        let mut complete = 0;
        let mut taken = 0;
        while complete < NP16S {
            for step in 0..QUANTUM_P16S {
                for lane in 0..LANES_P16S {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES_P16S {
                let part = owner[lane];
                if part == NP16S {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM_P16S)
                } else {
                    QUANTUM_P16S
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut tp = self.tail[part];
                let mut off = usize::from(self.tail_len[part]);
                if tp == NO_PAGE_S {
                    tp = self.alloc_page(shared);
                    self.head[part] = tp;
                    self.tail[part] = tp;
                    off = 0;
                } else if off == PAGE_U16S {
                    let np = self.alloc_page(shared);
                    self.next_page[tp as usize] = np;
                    self.tail[part] = np;
                    tp = np;
                    off = 0;
                }
                let byte_base = SHARED_OFF + tp as usize * PAGE_BYTES_S + off * 2;
                let dst = &mut shared[byte_base..byte_base + len * 2];
                for (chunk, &code) in dst.chunks_exact_mut(2).zip(&batch[lane][..len]) {
                    chunk.copy_from_slice(&code.to_ne_bytes());
                }
                self.tail_len[part] = (off + len) as u16;
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * NP16S).div_ceil(m);
                    if id >= NP16S || id * m / NP16S != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < NP16S {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = NP16S;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; NP16S];
        let mut visited = [false; NP16S];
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
    #[allow(clippy::too_many_arguments)]
    fn spell<const FLAT_LONG: bool>(
        &self,
        path: &[usize; NP16S],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        shared: &[u8],
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            let mut p = self.head[fragment];
            let last = self.tail[fragment];
            let last_len = usize::from(self.tail_len[fragment]);
            while p != NO_PAGE_S {
                let count = if p == last { last_len } else { PAGE_U16S };
                let byte_base = SHARED_OFF + p as usize * PAGE_BYTES_S;
                for chunk in shared[byte_base..byte_base + count * 2].chunks_exact(2) {
                    let w = u16::from_ne_bytes([chunk[0], chunk[1]]) as usize;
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
                p = self.next_page[p as usize];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}
