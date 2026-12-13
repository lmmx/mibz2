//! Sparse-Word Bitmask-Split Tour (`SWCT`) + Reference 96-Vec `Tour` + Telemetry.
//!
//! `SWCT` replaces `Tour`'s `96 x Vec<u16>` (`2.22 MiB/worker`) with a single hard-capped
//! flat paged pool (`<= 384 KiB/worker`) storing each `Q`-step lane quantum in branchless,
//! escape-free bitmask-split form:
//!   `[n_steps: u8][mask: u32/u64][contiguous literal u8s][contiguous non-literal u16s (w-256)]`
//!
//! Phase 2 iterates only over set bits of `mask` (`~18%` of steps, `5.5x` fewer iterations),
//! bulk-copying literal runs via `trailing_zeros()` and dispatching non-literal words through
//! either `NoLit-Inline16` or range-partitioned `ActionTable` (`short7` 8B / `mid15` 16B /
//! `LONG` 8B, zero `widths[]` array).
//!
//! `#![forbid(unsafe_code)]` — zero edits to repository `src/`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::endpoint::rc_flat_arena::{reset_rc_stats, ActionTable};
use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const PAGE_STRIDE: usize = 2048;
/// 16 bytes of trailing slack per page guarantee safe 16B literal-run loads without crossing pages.
const PAGE_USABLE: usize = PAGE_STRIDE - 16;
const DEFAULT_MAX_PAGES: usize = 192; // 192 * 2048 = 384 KiB hard cap (5.8x below 2.22 MiB Tour)
const NO_PAGE: u16 = u16::MAX;

// --- Runtime arm selection ---
// 0 = C     (stock ExprStore + lanes::walk)
// 1 = FT    (ref 512 KiB Flat + ref 96-Vec Tour)
// 2 = R     (RC-Flat 128 KiB + lanes::walk)
// 3 = S32   (stock ExprStore + SWCT Q=32)
// 4 = S64   (stock ExprStore + SWCT Q=64)
// 5 = RS32  (RC-Flat 128 KiB + SWCT Q=32 + Inline16)
// 6 = RS64  (RC-Flat 128 KiB + SWCT Q=64 + Inline16)
// 7 = RSA32 (RC-Flat 128 KiB + SWCT Q=32 + ActionSplit)
// 8 = RSA64 (RC-Flat 128 KiB + SWCT Q=64 + ActionSplit)
// 9 = T     (stock ExprStore + ref 96-Vec Tour, for direct SWCT vs Tour comparison)
static MODE: AtomicU8 = AtomicU8::new(0);
static RC_CAP_OVERRIDE: AtomicUsize = AtomicUsize::new(1 << 17); // 128 KiB default
static SWCT_MAX_PAGES: AtomicUsize = AtomicUsize::new(DEFAULT_MAX_PAGES);

// --- Core & census counters ---
static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_USED: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static SWCT_FALLBACKS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK_USED: AtomicUsize = AtomicUsize::new(0);

// SWCT byte-traffic & structural census counters
static SWCT_TOTAL_BYTES: AtomicU64 = AtomicU64::new(0);
static SWCT_PEAK_BLOCK_BYTES: AtomicUsize = AtomicUsize::new(0);
static SWCT_PEAK_PAGES: AtomicUsize = AtomicUsize::new(0);
static SWCT_LIT_STEPS: AtomicU64 = AtomicU64::new(0);
static SWCT_WORD_STEPS: AtomicU64 = AtomicU64::new(0);
static SWCT_ALL_LIT_QUANTA: AtomicU64 = AtomicU64::new(0);
static SWCT_TOTAL_QUANTA: AtomicU64 = AtomicU64::new(0);

// Diagnostic stage & per-thread schedstat counters (--cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_P1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_P2_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_TOTAL_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Arm {
    C = 0,
    FT = 1,
    R = 2,
    S32 = 3,
    S64 = 4,
    RS32 = 5,
    RS64 = 6,
    RSA32 = 7,
    RSA64 = 8,
    T = 9,
}

impl Arm {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::FT,
            2 => Self::R,
            3 => Self::S32,
            4 => Self::S64,
            5 => Self::RS32,
            6 => Self::RS64,
            7 => Self::RSA32,
            8 => Self::RSA64,
            9 => Self::T,
            _ => Self::C,
        }
    }
    pub fn from_name(s: &str) -> Self {
        match s {
            "C" => Self::C,
            "FT" => Self::FT,
            "R" => Self::R,
            "S32" => Self::S32,
            "S64" => Self::S64,
            "RS32" => Self::RS32,
            "RS64" => Self::RS64,
            "RSA32" => Self::RSA32,
            "RSA64" => Self::RSA64,
            "T" => Self::T,
            _ => panic!("unknown arm: {s}"),
        }
    }
}

pub fn configure(arm: Arm, rc_cap: usize, swct_max_pages: usize) {
    MODE.store(arm as u8, Relaxed);
    RC_CAP_OVERRIDE.store(rc_cap, Relaxed);
    SWCT_MAX_PAGES.store(swct_max_pages, Relaxed);
    reset_rc_stats();
    for v in [
        &CALLS,
        &FLAT_USED,
        &FLAT_OVERFLOWS,
        &TOURS,
        &SWCT_FALLBACKS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_WALK_USED,
        &SWCT_PEAK_BLOCK_BYTES,
        &SWCT_PEAK_PAGES,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &SWCT_TOTAL_BYTES,
        &SWCT_LIT_STEPS,
        &SWCT_WORD_STEPS,
        &SWCT_ALL_LIT_QUANTA,
        &SWCT_TOTAL_QUANTA,
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_P1_NS,
        &DIAG_WALK_P2_NS,
        &DIAG_WALK_TOTAL_NS,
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
pub fn current_arm() -> Arm {
    Arm::from_u8(MODE.load(Relaxed))
}

#[inline(always)]
pub fn rc_cap() -> usize {
    RC_CAP_OVERRIDE.load(Relaxed)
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
pub fn record_capacities(spelling_cap: usize, edges_cap: usize, inline_cap: usize) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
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

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk_total: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_TOTAL_NS.fetch_add(walk_total, Relaxed);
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

pub fn stats() -> [u64; 19] {
    [
        CALLS.load(Relaxed) as u64,
        FLAT_USED.load(Relaxed) as u64,
        FLAT_OVERFLOWS.load(Relaxed) as u64,
        TOURS.load(Relaxed) as u64,
        SWCT_FALLBACKS.load(Relaxed) as u64,
        VISITS.load(Relaxed) as u64,
        PEAK_TOUR_CAP.load(Relaxed) as u64,
        PEAK_SPELLING_CAP.load(Relaxed) as u64,
        PEAK_EDGES_CAP.load(Relaxed) as u64,
        PEAK_INLINE_CAP.load(Relaxed) as u64,
        LANES_USED.load(Relaxed) as u64,
        FALLBACK_WALK_USED.load(Relaxed) as u64,
        SWCT_TOTAL_BYTES.load(Relaxed),
        SWCT_PEAK_BLOCK_BYTES.load(Relaxed) as u64,
        SWCT_PEAK_PAGES.load(Relaxed) as u64,
        SWCT_LIT_STEPS.load(Relaxed),
        SWCT_WORD_STEPS.load(Relaxed),
        SWCT_ALL_LIT_QUANTA.load(Relaxed),
        SWCT_TOTAL_QUANTA.load(Relaxed),
    ]
}

pub fn diag_stats() -> [u64; 11] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_P1_NS.load(Relaxed),
        DIAG_WALK_P2_NS.load(Relaxed),
        DIAG_WALK_TOTAL_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
    ]
}

// ============================================================================
// 1. SWCT Paged Pool Arena + Reference 96-Vec Tour Arena
// ============================================================================

pub use super::endpoint::rc_flat_arena::rc_stats;

pub(super) struct Arena {
    // Reference 96-Vec Tour (only allocated when Arm::FT or Arm::T runs)
    ref_parts: Vec<Vec<u16>>,
    // SWCT single hard-capped flat paged pool (only allocated when SWCT runs)
    pool: Vec<u8>,
    page_next: Vec<u16>,
    page_used: Vec<u16>,
    pages_allocated: usize,
    frag_head: [u16; N],
    frag_tail: [u16; N],
}

impl Default for Arena {
    fn default() -> Self {
        Self {
            ref_parts: Vec::new(),
            pool: Vec::new(),
            page_next: Vec::new(),
            page_used: Vec::new(),
            pages_allocated: 0,
            frag_head: [NO_PAGE; N],
            frag_tail: [NO_PAGE; N],
        }
    }
}

impl Arena {
    #[inline(always)]
    fn swct_reset(&mut self) {
        self.pages_allocated = 0;
        self.frag_head = [NO_PAGE; N];
        self.frag_tail = [NO_PAGE; N];
    }

    #[inline(always)]
    fn swct_alloc_page(&mut self, max_pages: usize) -> Option<u16> {
        let idx = self.pages_allocated;
        if idx >= max_pages {
            return None;
        }
        self.pages_allocated = idx + 1;
        let need_bytes = (idx + 1) * PAGE_STRIDE;
        if self.pool.len() < need_bytes {
            // Grow in bounded steps capped strictly at `max_pages * PAGE_STRIDE`.
            let cur_pages = self.pool.len() / PAGE_STRIDE;
            let target_pages = (cur_pages.saturating_mul(2)).max(idx + 1).max(16).min(max_pages);
            let target_bytes = target_pages * PAGE_STRIDE;
            if self.pool.capacity() < target_bytes {
                self.pool.reserve_exact(target_bytes - self.pool.len());
            }
            self.pool.resize(target_bytes, 0);
            self.page_next.resize(target_pages, NO_PAGE);
            self.page_used.resize(target_pages, 0);
        }
        self.page_next[idx] = NO_PAGE;
        self.page_used[idx] = 0;
        Some(idx as u16)
    }

    #[inline(always)]
    fn swct_ensure_space(&mut self, part: usize, need: usize, max_pages: usize) -> Option<(usize, usize)> {
        let tail = self.frag_tail[part];
        if tail != NO_PAGE {
            let u = usize::from(self.page_used[usize::from(tail)]);
            if u + need <= PAGE_USABLE {
                return Some((usize::from(tail), u));
            }
        }
        let np = self.swct_alloc_page(max_pages)?;
        if tail == NO_PAGE {
            self.frag_head[part] = np;
        } else {
            self.page_next[usize::from(tail)] = np;
        }
        self.frag_tail[part] = np;
        Some((usize::from(np), 0))
    }

    /// Encode `batch[..len]` (`len <= 32`) branchlessly into SWCT `u32`-mask record.
    #[inline(always)]
    fn swct_push_q32(&mut self, part: usize, batch: &[u16; 32], len: usize, max_pages: usize) -> bool {
        let mut mask = 0u32;
        let mut lits = [0u8; 33];
        let mut words = [0u16; 33];
        let mut li = 0usize;
        let mut wi = 0usize;
        for (i, &w) in batch[..len].iter().enumerate() {
            let is_word = usize::from(w >= 256);
            mask |= (is_word as u32) << i;
            lits[li] = w as u8;
            li += 1 - is_word;
            words[wi] = w.wrapping_sub(256);
            wi += is_word;
        }
        let rec_bytes = 5 + li + 2 * wi;
        let Some((page, off)) = self.swct_ensure_space(part, rec_bytes, max_pages) else {
            return false;
        };
        let base = page * PAGE_STRIDE + off;
        self.pool[base] = len as u8;
        self.pool[base + 1..base + 5].copy_from_slice(&mask.to_le_bytes());
        self.pool[base + 5..base + 5 + li].copy_from_slice(&lits[..li]);
        let mut wp = base + 5 + li;
        for &code in &words[..wi] {
            let b = code.to_le_bytes();
            self.pool[wp] = b[0];
            self.pool[wp + 1] = b[1];
            wp += 2;
        }
        self.page_used[page] = (off + rec_bytes) as u16;
        #[cfg(census)]
        {
            SWCT_TOTAL_QUANTA.fetch_add(1, Relaxed);
            SWCT_LIT_STEPS.fetch_add(li as u64, Relaxed);
            SWCT_WORD_STEPS.fetch_add(wi as u64, Relaxed);
            if wi == 0 {
                SWCT_ALL_LIT_QUANTA.fetch_add(1, Relaxed);
            }
        }
        true
    }

    /// Encode `batch[..len]` (`len <= 64`) branchlessly into SWCT `u64`-mask record.
    #[inline(always)]
    fn swct_push_q64(&mut self, part: usize, batch: &[u16; 64], len: usize, max_pages: usize) -> bool {
        let mut mask = 0u64;
        let mut lits = [0u8; 65];
        let mut words = [0u16; 65];
        let mut li = 0usize;
        let mut wi = 0usize;
        for (i, &w) in batch[..len].iter().enumerate() {
            let is_word = usize::from(w >= 256);
            mask |= (is_word as u64) << i;
            lits[li] = w as u8;
            li += 1 - is_word;
            words[wi] = w.wrapping_sub(256);
            wi += is_word;
        }
        let rec_bytes = 9 + li + 2 * wi;
        let Some((page, off)) = self.swct_ensure_space(part, rec_bytes, max_pages) else {
            return false;
        };
        let base = page * PAGE_STRIDE + off;
        self.pool[base] = len as u8;
        self.pool[base + 1..base + 9].copy_from_slice(&mask.to_le_bytes());
        self.pool[base + 9..base + 9 + li].copy_from_slice(&lits[..li]);
        let mut wp = base + 9 + li;
        for &code in &words[..wi] {
            let b = code.to_le_bytes();
            self.pool[wp] = b[0];
            self.pool[wp + 1] = b[1];
            wp += 2;
        }
        self.page_used[page] = (off + rec_bytes) as u16;
        #[cfg(census)]
        {
            SWCT_TOTAL_QUANTA.fetch_add(1, Relaxed);
            SWCT_LIT_STEPS.fetch_add(li as u64, Relaxed);
            SWCT_WORD_STEPS.fetch_add(wi as u64, Relaxed);
            if wi == 0 {
                SWCT_ALL_LIT_QUANTA.fetch_add(1, Relaxed);
            }
        }
        true
    }

    #[inline(never)]
    fn swct_run<const Q: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
    ) -> Option<[usize; N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; Q]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N {
            for step in 0..Q {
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
                        .unwrap_or(Q)
                } else {
                    Q
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let ok = if Q == 32 {
                    let b32: &[u16; 32] = batch[lane][..32].try_into().unwrap();
                    self.swct_push_q32(part, b32, len, max_pages)
                } else {
                    let b64: &[u16; 64] = batch[lane][..64].try_into().unwrap();
                    self.swct_push_q64(part, b64, len, max_pages)
                };
                if !ok {
                    SWCT_FALLBACKS.fetch_add(1, Relaxed);
                    return None;
                }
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

    fn swct_route<const Q: usize>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
        max_pages: usize,
    ) -> Option<[usize; N]> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.swct_reset();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.swct_run::<Q>(links, &initial, root, bits, stop, max_pages);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    /// SWCT Phase 2 using `inline16` + `widths` (skipping all literal `0..256` table lookups).
    #[inline(never)]
    fn swct_spell_inline<const Q: usize, const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let hdr_bytes = if Q == 32 { 5usize } else { 9usize };
        for &fragment in path {
            let mut p = self.frag_head[fragment];
            while p != NO_PAGE {
                let pi = usize::from(p);
                let used = usize::from(self.page_used[pi]);
                let buf = &self.pool[pi * PAGE_STRIDE..(pi + 1) * PAGE_STRIDE];
                let mut pos = 0usize;
                while pos < used {
                    let n_steps = usize::from(buf[pos]);
                    let mut mask: u64 = if Q == 32 {
                        u64::from(u32::from_le_bytes(buf[pos + 1..pos + 5].try_into().unwrap()))
                    } else {
                        u64::from_le_bytes(buf[pos + 1..pos + 9].try_into().unwrap())
                    };
                    let n_words = mask.count_ones() as usize;
                    let n_lits = n_steps - n_words;
                    let lits_start = pos + hdr_bytes;
                    let words_start = lits_start + n_lits;
                    pos = words_start + 2 * n_words;

                    if mask == 0 {
                        if d + n_steps > n {
                            return false;
                        }
                        out[d..d + n_steps].copy_from_slice(&buf[lits_start..lits_start + n_steps]);
                        d += n_steps;
                        continue;
                    }
                    let mut li = lits_start;
                    let mut wi = words_start;
                    let mut prev = 0u32;
                    while mask != 0 {
                        let bit = mask.trailing_zeros();
                        let run = (bit - prev) as usize;
                        if run <= INLINE {
                            if d + run > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&buf[li..li + INLINE]);
                            d += run;
                            li += run;
                        } else {
                            if d + run > n {
                                return false;
                            }
                            out[d..d + run].copy_from_slice(&buf[li..li + run]);
                            d += run;
                            li += run;
                        }
                        let w = 256 + usize::from(u16::from_le_bytes([buf[wi], buf[wi + 1]]));
                        wi += 2;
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
                            let ulen = usize::from(len);
                            if d + ulen > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += ulen;
                        }
                        mask &= mask - 1;
                        prev = bit + 1;
                    }
                    let tail = n_steps - prev as usize;
                    if tail > 0 {
                        if d + tail > n {
                            return false;
                        }
                        if tail <= INLINE {
                            out[d..d + INLINE].copy_from_slice(&buf[li..li + INLINE]);
                        } else {
                            out[d..d + tail].copy_from_slice(&buf[li..li + tail]);
                        }
                        d += tail;
                    }
                }
                p = self.page_next[pi];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(n);
        true
    }

    /// SWCT Phase 2 using range-partitioned `ActionTable` (zero `widths[]` lookup, 8B `short7`,
    /// 16B `mid15`, 8B `LONG` descriptors, zero `inline16[0..256]`).
    #[inline(never)]
    fn swct_spell_action<const Q: usize>(
        &self,
        path: &[usize; N],
        act: &ActionTable,
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let hdr_bytes = if Q == 32 { 5usize } else { 9usize };
        let short7 = act.short7.as_slice();
        let mid15 = act.mid15.as_slice();
        let longs = act.longs.as_slice();
        let n_short = short7.len();
        let mid_end = n_short + mid15.len();

        for &fragment in path {
            let mut p = self.frag_head[fragment];
            while p != NO_PAGE {
                let pi = usize::from(p);
                let used = usize::from(self.page_used[pi]);
                let buf = &self.pool[pi * PAGE_STRIDE..(pi + 1) * PAGE_STRIDE];
                let mut pos = 0usize;
                while pos < used {
                    let n_steps = usize::from(buf[pos]);
                    let mut mask: u64 = if Q == 32 {
                        u64::from(u32::from_le_bytes(buf[pos + 1..pos + 5].try_into().unwrap()))
                    } else {
                        u64::from_le_bytes(buf[pos + 1..pos + 9].try_into().unwrap())
                    };
                    let n_words = mask.count_ones() as usize;
                    let n_lits = n_steps - n_words;
                    let lits_start = pos + hdr_bytes;
                    let words_start = lits_start + n_lits;
                    pos = words_start + 2 * n_words;

                    if mask == 0 {
                        if d + n_steps > n {
                            return false;
                        }
                        out[d..d + n_steps].copy_from_slice(&buf[lits_start..lits_start + n_steps]);
                        d += n_steps;
                        continue;
                    }
                    let mut li = lits_start;
                    let mut wi = words_start;
                    let mut prev = 0u32;
                    while mask != 0 {
                        let bit = mask.trailing_zeros();
                        let run = (bit - prev) as usize;
                        if run <= INLINE {
                            if d + run > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&buf[li..li + INLINE]);
                            d += run;
                            li += run;
                        } else {
                            if d + run > n {
                                return false;
                            }
                            out[d..d + run].copy_from_slice(&buf[li..li + run]);
                            d += run;
                            li += run;
                        }
                        let idx = usize::from(u16::from_le_bytes([buf[wi], buf[wi + 1]]));
                        wi += 2;
                        if idx < n_short {
                            let e = short7[idx];
                            let ulen = usize::from(e[7]);
                            if d + ulen > n {
                                return false;
                            }
                            out[d..d + 8].copy_from_slice(&e);
                            d += ulen;
                        } else if idx < mid_end {
                            let e = mid15[idx - n_short];
                            let ulen = usize::from(e[15]);
                            if d + ulen > n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&e);
                            d += ulen;
                        } else {
                            let [w0, len] = longs[idx - mid_end];
                            let start = (w0 & 0x00FF_FFFF) as usize;
                            let extra = (w0 >> 24) as u8;
                            let wlen = len as usize;
                            if d + wlen + 1 > n {
                                return false;
                            }
                            out[d..d + wlen].copy_from_slice(&long[start..start + wlen]);
                            out[d + wlen] = extra;
                            d += wlen + 1;
                        }
                        mask &= mask - 1;
                        prev = bit + 1;
                    }
                    let tail = n_steps - prev as usize;
                    if tail > 0 {
                        if d + tail > n {
                            return false;
                        }
                        if tail <= INLINE {
                            out[d..d + INLINE].copy_from_slice(&buf[li..li + INLINE]);
                        } else {
                            out[d..d + tail].copy_from_slice(&buf[li..li + tail]);
                        }
                        d += tail;
                    }
                }
                p = self.page_next[pi];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(n);
        true
    }

    // --- Reference 96-Vec Tour (unchanged PR #3072 implementation for FT / T comparison) ---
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
        self.ref_parts.resize_with(N, Vec::new);
        for p in &mut self.ref_parts {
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
        const REF_Q: usize = 32;
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; REF_Q]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N {
            for step in 0..REF_Q {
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
                        .unwrap_or(REF_Q)
                } else {
                    REF_Q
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
            for &word in &self.ref_parts[fragment] {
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
        out.truncate(n);
        true
    }

    // --- Unified entry point called from open.rs::walk ---
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk(
        &mut self,
        arm: Arm,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        act: &ActionTable,
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        match arm {
            Arm::C | Arm::R => false,
            Arm::FT | Arm::T => {
                #[cfg(diag)]
                let t1 = std::time::Instant::now();
                let Some(order) = self.ref_route(links, root, bits, widths.len()) else {
                    return false;
                };
                #[cfg(diag)]
                let p1_ns = t1.elapsed().as_nanos() as u64;
                #[cfg(diag)]
                let t2 = std::time::Instant::now();
                let ok = if arm == Arm::FT {
                    self.ref_spell::<true>(&order, slots, widths, long, size, out)
                } else {
                    self.ref_spell::<false>(&order, slots, widths, long, size, out)
                };
                if !ok {
                    return false;
                }
                #[cfg(diag)]
                {
                    DIAG_WALK_P1_NS.fetch_add(p1_ns, Relaxed);
                    DIAG_WALK_P2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
                }
                TOURS.fetch_add(1, Relaxed);
                VISITS.fetch_add(links.len(), Relaxed);
                let total = self.ref_parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
                    + self.ref_parts.capacity() * std::mem::size_of::<Vec<u16>>();
                PEAK_TOUR_CAP.fetch_max(total, Relaxed);
                let blk_bytes = links.len() * 2;
                SWCT_TOTAL_BYTES.fetch_add(blk_bytes as u64, Relaxed);
                SWCT_PEAK_BLOCK_BYTES.fetch_max(blk_bytes, Relaxed);
                true
            }
            Arm::S32 | Arm::S64 | Arm::RS32 | Arm::RS64 | Arm::RSA32 | Arm::RSA64 => {
                let max_pages = SWCT_MAX_PAGES.load(Relaxed);
                let words = if act.active {
                    act.total_codes()
                } else {
                    widths.len()
                };
                #[cfg(diag)]
                let t1 = std::time::Instant::now();
                let order = match arm {
                    Arm::S32 | Arm::RS32 | Arm::RSA32 => {
                        self.swct_route::<32>(links, root, bits, words, max_pages)
                    }
                    _ => self.swct_route::<64>(links, root, bits, words, max_pages),
                };
                let Some(order) = order else {
                    return false;
                };
                #[cfg(diag)]
                let p1_ns = t1.elapsed().as_nanos() as u64;
                #[cfg(diag)]
                let t2 = std::time::Instant::now();
                let ok = match arm {
                    Arm::S32 => {
                        self.swct_spell_inline::<32, false>(&order, slots, widths, long, size, out)
                    }
                    Arm::S64 => {
                        self.swct_spell_inline::<64, false>(&order, slots, widths, long, size, out)
                    }
                    Arm::RS32 => {
                        self.swct_spell_inline::<32, true>(&order, slots, widths, long, size, out)
                    }
                    Arm::RS64 => {
                        self.swct_spell_inline::<64, true>(&order, slots, widths, long, size, out)
                    }
                    Arm::RSA32 => self.swct_spell_action::<32>(&order, act, long, size, out),
                    Arm::RSA64 => self.swct_spell_action::<64>(&order, act, long, size, out),
                    _ => unreachable!(),
                };
                if !ok {
                    return false;
                }
                #[cfg(diag)]
                {
                    DIAG_WALK_P1_NS.fetch_add(p1_ns, Relaxed);
                    DIAG_WALK_P2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
                }
                TOURS.fetch_add(1, Relaxed);
                VISITS.fetch_add(links.len(), Relaxed);
                let cap = self.pool.capacity()
                    + self.page_next.capacity() * 2
                    + self.page_used.capacity() * 2;
                PEAK_TOUR_CAP.fetch_max(cap, Relaxed);
                SWCT_PEAK_PAGES.fetch_max(self.pages_allocated, Relaxed);
                let blk_bytes: usize = self.page_used[..self.pages_allocated]
                    .iter()
                    .map(|&u| usize::from(u))
                    .sum();
                SWCT_TOTAL_BYTES.fetch_add(blk_bytes as u64, Relaxed);
                SWCT_PEAK_BLOCK_BYTES.fetch_max(blk_bytes, Relaxed);
                true
            }
        }
    }
}
