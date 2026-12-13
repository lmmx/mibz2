//! Action-Partitioned SWAR Spelling, Exact-Offset Collective K-Region Evaluation,
//! Disjoint-Lifetime Time-Multiplexed Shared-Arena Paged Tour (`TM-Pool`), and
//! Implicit Zero-Tape Regenerable Collective 8-Lane Tour (`Regen-Tour`).
//!
//! 100% `#![forbid(unsafe_code)]`. Compile-time specialized per arm with zero runtime switch tax.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

pub const MODE_C: u8 = 0;
pub const MODE_FT_REF: u8 = 1;
pub const MODE_SLF_POOL: u8 = 2;
pub const MODE_SLF_ACTION: u8 = 3;
pub const MODE_SLF_COL4: u8 = 4;
pub const MODE_SLF_REGEN: u8 = 5;
pub const MODE_NSD_ACTION: u8 = 6;

static ARM_MODE: AtomicU8 = AtomicU8::new(MODE_C);

pub fn configure(mode: u8) {
    ARM_MODE.store(mode, Relaxed);
    reset_stats();
}

#[inline(always)]
pub(super) fn arm_mode() -> u8 {
    ARM_MODE.load(Relaxed)
}

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const PAGE_BYTES: usize = PAGE_CODES * 2; // 512 B = 8 cache lines = 8 full quanta

#[derive(Clone, Copy, Default)]
pub(super) struct LongSpan {
    pub(super) start: u32,
    pub(super) end: u32,
    pub(super) extra: u8,
}

/// Monotonic Action-Partitioned Dictionary:
/// - `[0..256)`: self-executing 1-byte literal (ZERO `inline16` slot!)
/// - `[256..long_base)`: short inline word (`2..=16` bytes, ZERO `LONG` check!)
/// - `[long_base..total_codes)`: prefix-shared `LONG` word (`>= 17` bytes, ZERO `inline16` slot!)
#[derive(Default)]
pub(super) struct ActionDict {
    pub(super) short_slots: Vec<[u8; INLINE]>,
    pub(super) short_lens: Vec<u8>,
    pub(super) long_spans: Vec<LongSpan>,
    pub(super) long_base: usize,
}

impl ActionDict {
    pub(super) fn reset(&mut self, large: bool) {
        self.short_slots.clear();
        self.short_lens.clear();
        self.long_spans.clear();
        self.long_base = 256;
        if large && self.short_slots.capacity() < 1280 {
            self.short_slots.reserve(1280 - self.short_slots.len());
            self.short_lens.reserve(1280 - self.short_lens.len());
            self.long_spans.reserve(512 - self.long_spans.len());
        }
    }

    #[inline(always)]
    pub(super) fn total_codes(&self) -> usize {
        self.long_base + self.long_spans.len()
    }
}

// Telemetry & diagnostic counters (always cheap relaxed atomics; hot-path diag counters gated on #[cfg(diag)])
static CALLS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static FALLBACKS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);

static PEAK_TOUR_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_USED: AtomicUsize = AtomicUsize::new(0);
static PEAK_TM_SCRATCH_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SHORT_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_LONG_META_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);

// Diagnostic stage & action census counters (active under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE2_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_LIT_VISITS: AtomicU64 = AtomicU64::new(0);
static DIAG_SWAR4_HITS: AtomicU64 = AtomicU64::new(0);
static DIAG_SHORT_VISITS: AtomicU64 = AtomicU64::new(0);
static DIAG_LONG_VISITS: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_SHORT_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_LONG_CODES: AtomicU64 = AtomicU64::new(0);
static DIAG_SUM_SPELLING_USED: AtomicU64 = AtomicU64::new(0);

pub fn reset_stats() {
    for v in [
        &CALLS,
        &TOURS,
        &VISITS,
        &FALLBACKS,
        &FLAT_OVERFLOWS,
        &PEAK_TOUR_BYTES,
        &PEAK_SPELLING_CAP,
        &PEAK_SPELLING_USED,
        &PEAK_TM_SCRATCH_CAP,
        &PEAK_SHORT_BYTES,
        &PEAK_LONG_META_BYTES,
        &PEAK_EDGES_CAP,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_PHASE1_NS,
        &DIAG_PHASE2_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_LIT_VISITS,
        &DIAG_SWAR4_HITS,
        &DIAG_SHORT_VISITS,
        &DIAG_LONG_VISITS,
        &DIAG_SUM_CODES,
        &DIAG_SUM_SHORT_CODES,
        &DIAG_SUM_LONG_CODES,
        &DIAG_SUM_SPELLING_USED,
    ] {
        v.store(0, Relaxed);
    }
}

pub fn stats() -> [usize; 12] {
    [
        &CALLS,
        &TOURS,
        &VISITS,
        &FALLBACKS,
        &FLAT_OVERFLOWS,
        &PEAK_TOUR_BYTES,
        &PEAK_SPELLING_CAP,
        &PEAK_SPELLING_USED,
        &PEAK_TM_SCRATCH_CAP,
        &PEAK_SHORT_BYTES,
        &PEAK_LONG_META_BYTES,
        &PEAK_EDGES_CAP,
    ]
    .map(|v| v.load(Relaxed))
}

pub fn diag_stats() -> [u64; 18] {
    [
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_PHASE1_NS,
        &DIAG_PHASE2_NS,
        &DIAG_SCANNER_RUN_NS,
        &DIAG_SCANNER_WAIT_NS,
        &DIAG_WORKER_RUN_NS,
        &DIAG_WORKER_WAIT_NS,
        &DIAG_MAGIC_RUN_NS,
        &DIAG_LIT_VISITS,
        &DIAG_SWAR4_HITS,
        &DIAG_SHORT_VISITS,
        &DIAG_LONG_VISITS,
        &DIAG_SUM_CODES,
        &DIAG_SUM_SHORT_CODES,
        &DIAG_SUM_LONG_CODES,
        &DIAG_SUM_SPELLING_USED,
    ]
    .map(|v| v.load(Relaxed))
}

#[inline(always)]
pub(super) fn record_call() {
    CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub(super) fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub(super) fn record_fallback() {
    FALLBACKS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub(super) fn record_caps(
    spelling_cap: usize,
    spelling_used: usize,
    tm_scratch_cap: usize,
    short_bytes: usize,
    long_meta_bytes: usize,
    edges_cap: usize,
) {
    PEAK_SPELLING_CAP.fetch_max(spelling_cap, Relaxed);
    PEAK_SPELLING_USED.fetch_max(spelling_used, Relaxed);
    PEAK_TM_SCRATCH_CAP.fetch_max(tm_scratch_cap, Relaxed);
    PEAK_SHORT_BYTES.fetch_max(short_bytes, Relaxed);
    PEAK_LONG_META_BYTES.fetch_max(long_meta_bytes, Relaxed);
    PEAK_EDGES_CAP.fetch_max(edges_cap, Relaxed);
}

#[inline(always)]
pub(super) fn record_diag_stages(pass1: u64, induce: u64, wire: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
}

#[inline(always)]
pub(super) fn record_diag_dict(
    total_codes: usize,
    short_codes: usize,
    long_codes: usize,
    spelling_used: usize,
) {
    DIAG_SUM_CODES.fetch_add(total_codes as u64, Relaxed);
    DIAG_SUM_SHORT_CODES.fetch_add(short_codes as u64, Relaxed);
    DIAG_SUM_LONG_CODES.fetch_add(long_codes as u64, Relaxed);
    DIAG_SUM_SPELLING_USED.fetch_add(spelling_used as u64, Relaxed);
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

/// Per-worker arena holding disjoint-lifetime `tm_scratch` (shared between `FlatElim` during
/// induction and `SlabPool` pages during walk), compact page links, `ActionDict`, and
/// (only in `FT_Ref`) the legacy `96 × Vec<u16>` parts.
#[derive(Default)]
pub(super) struct Arena {
    /// Disjoint-lifetime shared scratch buffer: `FlatElim` bump tape during induce,
    /// `SlabPool` 512-byte code pages during walk (`~512-550 KiB` total instead of `2,680 KiB`!).
    pub(super) tm_scratch: Vec<u8>,
    /// Compact `u16` page chain links (`next[page]`, `len_codes[page]`) — `~4 KiB` total!
    page_next: Vec<u16>,
    page_len: Vec<u16>,
    /// Exact byte lengths of non-literal codes (`256..total_codes`) for `Col4` and `Regen`.
    code_lens: Vec<u32>,
    /// Action-partitioned dictionary (`short_slots`, `short_lens`, `long_spans`).
    pub(super) dict: ActionDict,
    /// Legacy `96 × Vec<u16>` (used ONLY by `FT_Ref`!).
    parts_ref: Vec<Vec<u16>>,
}

const NO_PAGE: u16 = u16::MAX;

#[inline(always)]
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    debug_assert_eq!(dst.len(), src.len() * 2);
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        chunk.copy_from_slice(&val.to_le_bytes());
    }
}

/// Single-code emission helper into `out` (with `out.len() == n + INLINE` guard) using `ActionDict`.
#[inline(always)]
fn emit_action_one_guarded<const HAS_EXTRA: bool>(
    w: usize,
    dict: &ActionDict,
    spelling: &[u8],
    n: usize,
    out: &mut [u8],
    d: &mut usize,
) -> bool {
    let cur = *d;
    if w < 256 {
        if cur >= n {
            return false;
        }
        out[cur] = w as u8;
        *d = cur + 1;
        #[cfg(diag)]
        DIAG_LIT_VISITS.fetch_add(1, Relaxed);
        true
    } else if w < dict.long_base {
        let idx = w - 256;
        if cur >= n {
            return false;
        }
        out[cur..cur + INLINE].copy_from_slice(&dict.short_slots[idx]);
        *d = cur + usize::from(dict.short_lens[idx]);
        #[cfg(diag)]
        DIAG_SHORT_VISITS.fetch_add(1, Relaxed);
        true
    } else {
        let sp = dict.long_spans[w - dict.long_base];
        let s = &spelling[sp.start as usize..sp.end as usize];
        let extra = usize::from(HAS_EXTRA);
        let need = s.len() + extra;
        if cur + need > n {
            return false;
        }
        out[cur..cur + s.len()].copy_from_slice(s);
        if HAS_EXTRA {
            out[cur + s.len()] = sp.extra;
        }
        *d = cur + need;
        #[cfg(diag)]
        DIAG_LONG_VISITS.fetch_add(1, Relaxed);
        true
    }
}

/// Single-code emission helper into an exact disjoint region slice `slice` (NO trailing `+ INLINE`
/// guard past `slice.len()`, so safe for `split_at_mut` collective regions!).
#[inline(always)]
fn emit_action_one_bounded<const HAS_EXTRA: bool>(
    w: usize,
    dict: &ActionDict,
    spelling: &[u8],
    slice: &mut [u8],
    d: &mut usize,
) -> bool {
    let cur = *d;
    let lim = slice.len();
    if w < 256 {
        if cur >= lim {
            return false;
        }
        slice[cur] = w as u8;
        *d = cur + 1;
        #[cfg(diag)]
        DIAG_LIT_VISITS.fetch_add(1, Relaxed);
        true
    } else if w < dict.long_base {
        let idx = w - 256;
        let len = usize::from(dict.short_lens[idx]);
        if cur + INLINE <= lim {
            slice[cur..cur + INLINE].copy_from_slice(&dict.short_slots[idx]);
        } else if cur + len <= lim {
            slice[cur..cur + len].copy_from_slice(&dict.short_slots[idx][..len]);
        } else {
            return false;
        }
        *d = cur + len;
        #[cfg(diag)]
        DIAG_SHORT_VISITS.fetch_add(1, Relaxed);
        true
    } else {
        let sp = dict.long_spans[w - dict.long_base];
        let s = &spelling[sp.start as usize..sp.end as usize];
        let extra = usize::from(HAS_EXTRA);
        let need = s.len() + extra;
        if cur + need > lim {
            return false;
        }
        slice[cur..cur + s.len()].copy_from_slice(s);
        if HAS_EXTRA {
            slice[cur + s.len()] = sp.extra;
        }
        *d = cur + need;
        #[cfg(diag)]
        DIAG_LONG_VISITS.fetch_add(1, Relaxed);
        true
    }
}

/// Emit 4 packed LE `u16` codes (`q: u64`) into guarded `out` using 4-code SWAR Literal-Run Bypass!
#[inline(always)]
fn emit_action_q_guarded<const HAS_EXTRA: bool>(
    q: u64,
    dict: &ActionDict,
    spelling: &[u8],
    n: usize,
    out: &mut [u8],
    d: &mut usize,
) -> bool {
    if (q & 0xFF00_FF00_FF00_FF00) == 0 {
        let cur = *d;
        if cur + 4 > n {
            return false;
        }
        let packed: u32 = ((q & 0xFF)
            | ((q >> 8) & 0xFF00)
            | ((q >> 16) & 0xFF_0000)
            | ((q >> 24) & 0xFF00_0000)) as u32;
        out[cur..cur + 4].copy_from_slice(&packed.to_le_bytes());
        *d = cur + 4;
        #[cfg(diag)]
        {
            DIAG_LIT_VISITS.fetch_add(4, Relaxed);
            DIAG_SWAR4_HITS.fetch_add(1, Relaxed);
        }
        return true;
    }
    emit_action_one_guarded::<HAS_EXTRA>((q & 0xFFFF) as usize, dict, spelling, n, out, d)
        && emit_action_one_guarded::<HAS_EXTRA>(
            ((q >> 16) & 0xFFFF) as usize,
            dict,
            spelling,
            n,
            out,
            d,
        )
        && emit_action_one_guarded::<HAS_EXTRA>(
            ((q >> 32) & 0xFFFF) as usize,
            dict,
            spelling,
            n,
            out,
            d,
        )
        && emit_action_one_guarded::<HAS_EXTRA>(
            ((q >> 48) & 0xFFFF) as usize,
            dict,
            spelling,
            n,
            out,
            d,
        )
}

/// Emit 4 packed LE `u16` codes (`q: u64`) into exact bounded slice using 4-code SWAR Literal-Run Bypass!
#[inline(always)]
fn emit_action_q_bounded<const HAS_EXTRA: bool>(
    q: u64,
    dict: &ActionDict,
    spelling: &[u8],
    slice: &mut [u8],
    d: &mut usize,
) -> bool {
    if (q & 0xFF00_FF00_FF00_FF00) == 0 {
        let cur = *d;
        if cur + 4 > slice.len() {
            return false;
        }
        let packed: u32 = ((q & 0xFF)
            | ((q >> 8) & 0xFF00)
            | ((q >> 16) & 0xFF_0000)
            | ((q >> 24) & 0xFF00_0000)) as u32;
        slice[cur..cur + 4].copy_from_slice(&packed.to_le_bytes());
        *d = cur + 4;
        #[cfg(diag)]
        {
            DIAG_LIT_VISITS.fetch_add(4, Relaxed);
            DIAG_SWAR4_HITS.fetch_add(1, Relaxed);
        }
        return true;
    }
    emit_action_one_bounded::<HAS_EXTRA>((q & 0xFFFF) as usize, dict, spelling, slice, d)
        && emit_action_one_bounded::<HAS_EXTRA>(
            ((q >> 16) & 0xFFFF) as usize,
            dict,
            spelling,
            slice,
            d,
        )
        && emit_action_one_bounded::<HAS_EXTRA>(
            ((q >> 32) & 0xFFFF) as usize,
            dict,
            spelling,
            slice,
            d,
        )
        && emit_action_one_bounded::<HAS_EXTRA>(
            ((q >> 48) & 0xFFFF) as usize,
            dict,
            spelling,
            slice,
            d,
        )
}

/// Accumulate output byte length of `batch[..len]` using 4-literal fast path + L1d `code_lens`.
#[inline(always)]
fn sum_batch_bytes(batch: &[u16], code_lens: &[u32]) -> usize {
    let mut sum = 0usize;
    let mut chunks = batch.chunks_exact(4);
    for ch in &mut chunks {
        let (c0, c1, c2, c3) = (ch[0], ch[1], ch[2], ch[3]);
        if (c0 | c1 | c2 | c3) < 256 {
            sum += 4;
        } else {
            sum += if c0 < 256 {
                1
            } else {
                code_lens[(c0 - 256) as usize] as usize
            };
            sum += if c1 < 256 {
                1
            } else {
                code_lens[(c1 - 256) as usize] as usize
            };
            sum += if c2 < 256 {
                1
            } else {
                code_lens[(c2 - 256) as usize] as usize
            };
            sum += if c3 < 256 {
                1
            } else {
                code_lens[(c3 - 256) as usize] as usize
            };
        }
    }
    for &c in chunks.remainder() {
        sum += if c < 256 {
            1
        } else {
            code_lens[(c - 256) as usize] as usize
        };
    }
    sum
}

/// Build `code_lens[0..total_codes - 256]` (exact byte lengths of non-literal codes, ~4-7 KiB L1d!).
fn build_code_lens<const HAS_EXTRA: bool>(dict: &ActionDict, out: &mut Vec<u32>) {
    out.clear();
    let extra = u32::from(HAS_EXTRA);
    out.reserve(dict.short_lens.len() + dict.long_spans.len());
    for &l in &dict.short_lens {
        out.push(u32::from(l));
    }
    for sp in &dict.long_spans {
        out.push((sp.end - sp.start) + extra);
    }
}

/// Safe single-cursor fallback emitter for `ActionDict` (handles tiny blocks `m < 96`, wide edges,
/// or malformed cycles cleanly with 100% exactness).
pub(super) fn emit_action_fallback<const HAS_EXTRA: bool>(
    edges: &[u32],
    extra: &[u32],
    dict: &ActionDict,
    spelling: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(n + INLINE, 0);
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    let mut j = mark as usize;
    let mut d = 0usize;
    let mut steps = 0usize;
    let m = edges.len();
    while d < n && steps < m {
        let e = edges[j];
        let w = if wide {
            extra[j] as usize
        } else {
            (e >> bits) as usize
        };
        j = (e & mask) as usize;
        steps += 1;
        if !emit_action_one_guarded::<HAS_EXTRA>(w, dict, spelling, n, out, &mut d) {
            break;
        }
        if j == mark as usize {
            break;
        }
    }
    out.truncate(d.min(n));
    super::repeat(n, out);
}

/// Verify single cycle over `N` fragments and return cycle order `path[0..N]`.
#[inline(always)]
fn verify_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for slot in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *slot = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

impl Arena {
    // =========================================================================
    // ENGINE 1: Reference PR #3072 `FT_Ref` (`96 × Vec<u16>`)
    // =========================================================================
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_ref(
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
        let Some(order) = self.route_ref(links, root, bits, widths.len()) else {
            return false;
        };
        #[cfg(diag)]
        let p1_ns = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_ref(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PHASE1_NS.fetch_add(p1_ns, Relaxed);
            DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self
            .parts_ref
            .iter()
            .map(|v| v.capacity() * 2)
            .sum::<usize>()
            + self.parts_ref.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_BYTES.fetch_max(total, Relaxed);
        true
    }

    fn route_ref(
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
        self.parts_ref.resize_with(N, Vec::new);
        for p in &mut self.parts_ref {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_ref(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run_ref(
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
                self.parts_ref[part].extend_from_slice(&batch[lane][..len]);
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
        verify_cycle(&follower)
    }

    #[inline(never)]
    fn spell_ref(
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
            for &word in &self.parts_ref[fragment] {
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

    // =========================================================================
    // SHARED PHASE 1 FOR `TM-Pool` (`SLF_Pool`, `SLF_Action`, `SLF_Col4`, `NSD_Action`)
    // Reuses `self.tm_scratch` as a flat contiguous pool of 512 B (256 u16) pages!
    // =========================================================================
    #[inline(never)]
    fn route_tm_pool<const COMPUTE_LEN: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<([usize; N], [u16; N], [usize; N])> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        let max_pages = m.div_ceil(PAGE_CODES) + N + 2;
        if max_pages >= NO_PAGE as usize {
            return None;
        }
        let need_bytes = max_pages * PAGE_BYTES;
        if self.tm_scratch.len() < need_bytes {
            self.tm_scratch.resize(need_bytes, 0);
        }
        if self.page_next.len() < max_pages {
            self.page_next.resize(max_pages, NO_PAGE);
            self.page_len.resize(max_pages, 0);
        }

        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run_tm_pool::<COMPUTE_LEN>(links, &initial, root, bits, stop, max_pages);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run_tm_pool<const COMPUTE_LEN: bool>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
    ) -> Option<([usize; N], [u16; N], [usize; N])> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut frag_head = [NO_PAGE; N];
        let mut frag_tail = [NO_PAGE; N];
        let mut frag_pos = [0usize; N];
        let mut frag_bytes = [0usize; N];
        let mut next_page = 0usize;

        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;

        let scratch = &mut self.tm_scratch;
        let page_next = &mut self.page_next;
        let page_len = &mut self.page_len;
        let code_lens = &self.code_lens;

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
                let src = &batch[lane][..len];
                if COMPUTE_LEN {
                    frag_bytes[part] += sum_batch_bytes(src, code_lens);
                }
                let mut tail = frag_tail[part];
                let mut pos = frag_pos[part];
                if tail == NO_PAGE || pos == PAGE_CODES {
                    if next_page >= max_pages {
                        return None;
                    }
                    let p = next_page as u16;
                    next_page += 1;
                    page_next[p as usize] = NO_PAGE;
                    page_len[p as usize] = 0;
                    if tail == NO_PAGE {
                        frag_head[part] = p;
                    } else {
                        page_next[tail as usize] = p;
                    }
                    frag_tail[part] = p;
                    tail = p;
                    pos = 0;
                }
                let byte_off = (tail as usize) * PAGE_BYTES + pos * 2;
                write_u16_slice_le(&mut scratch[byte_off..byte_off + len * 2], src);
                pos += len;
                frag_pos[part] = pos;
                page_len[tail as usize] = pos as u16;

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
        let path = verify_cycle(&follower)?;
        let tour_bytes =
            next_page * PAGE_BYTES + self.page_next.capacity() * 2 + self.page_len.capacity() * 2;
        PEAK_TOUR_BYTES.fetch_max(tour_bytes, Relaxed);
        Some((path, frag_head, frag_bytes))
    }

    // =========================================================================
    // ENGINE 2: `SLF_Pool` (`TM-Pool` + Legacy 1-Stream Spelling)
    // =========================================================================
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_slf_pool(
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
        let Some((path, frag_head, _)) =
            self.route_tm_pool::<false>(links, root, bits, widths.len())
        else {
            return false;
        };
        #[cfg(diag)]
        let p1_ns = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_pooled_legacy(&path, &frag_head, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PHASE1_NS.fetch_add(p1_ns, Relaxed);
            DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        true
    }

    #[inline(never)]
    fn spell_pooled_legacy(
        &self,
        path: &[usize; N],
        frag_head: &[u16; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let scratch = &self.tm_scratch;
        for &fragment in path {
            let mut p = frag_head[fragment];
            while p != NO_PAGE {
                let pi = p as usize;
                let cnt = self.page_len[pi] as usize;
                let bytes = &scratch[pi * PAGE_BYTES..pi * PAGE_BYTES + cnt * 2];
                for pair in bytes.chunks_exact(2) {
                    let w = u16::from_le_bytes([pair[0], pair[1]]) as usize;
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
                p = self.page_next[pi];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // =========================================================================
    // ENGINE 3: `SLF_Action` & `NSD_Action` (`TM-Pool` + Action-Partitioned SWAR-Lit)
    // =========================================================================
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_action<const HAS_EXTRA: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        spelling: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        let total_codes = self.dict.total_codes();
        let Some((path, frag_head, _)) =
            self.route_tm_pool::<false>(links, root, bits, total_codes)
        else {
            return false;
        };
        #[cfg(diag)]
        let p1_ns = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_pooled_action::<HAS_EXTRA>(&path, &frag_head, spelling, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PHASE1_NS.fetch_add(p1_ns, Relaxed);
            DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        true
    }

    #[inline(never)]
    fn spell_pooled_action<const HAS_EXTRA: bool>(
        &self,
        path: &[usize; N],
        frag_head: &[u16; N],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0usize;
        let scratch = &self.tm_scratch;
        let dict = &self.dict;
        for &fragment in path {
            let mut p = frag_head[fragment];
            while p != NO_PAGE {
                let pi = p as usize;
                let cnt = self.page_len[pi] as usize;
                let bytes = &scratch[pi * PAGE_BYTES..pi * PAGE_BYTES + cnt * 2];
                let mut chunks = bytes.chunks_exact(8);
                for ch in &mut chunks {
                    let q = u64::from_le_bytes(ch.try_into().unwrap());
                    if !emit_action_q_guarded::<HAS_EXTRA>(q, dict, spelling, n, out, &mut d) {
                        return false;
                    }
                }
                for pair in chunks.remainder().chunks_exact(2) {
                    let w = u16::from_le_bytes([pair[0], pair[1]]) as usize;
                    if !emit_action_one_guarded::<HAS_EXTRA>(w, dict, spelling, n, out, &mut d) {
                        return false;
                    }
                }
                p = self.page_next[pi];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // =========================================================================
    // ENGINE 4: `SLF_Col4` (`TM-Pool` + Exact-Offset Collective 4-Region Direct-to-`out`)
    // =========================================================================
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_col4<const HAS_EXTRA: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        spelling: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        build_code_lens::<HAS_EXTRA>(&self.dict, &mut self.code_lens);
        let total_codes = self.dict.total_codes();
        let Some((path, frag_head, frag_bytes)) =
            self.route_tm_pool::<true>(links, root, bits, total_codes)
        else {
            return false;
        };
        #[cfg(diag)]
        let p1_ns = t1.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_col4::<HAS_EXTRA>(&path, &frag_head, &frag_bytes, spelling, size, out) {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PHASE1_NS.fetch_add(p1_ns, Relaxed);
            DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        true
    }

    #[inline(never)]
    fn spell_col4<const HAS_EXTRA: bool>(
        &self,
        path: &[usize; N],
        frag_head: &[u16; N],
        frag_bytes: &[usize; N],
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut total = 0usize;
        let mut cum = [0usize; N + 1];
        for (i, &f) in path.iter().enumerate() {
            total += frag_bytes[f];
            cum[i + 1] = total;
        }
        if total != n {
            return false;
        }
        // Partition ordered fragments `0..N` into 4 balanced contiguous regions.
        let mut splits = [0usize; 5];
        splits[4] = N;
        for r in 1..4 {
            let target = (n * r) / 4;
            let mut idx = splits[r - 1];
            while idx < N && cum[idx] < target {
                idx += 1;
            }
            splits[r] = idx;
        }
        out.resize(n, 0);
        let b0 = cum[splits[1]];
        let b1 = cum[splits[2]];
        let b2 = cum[splits[3]];
        let (s0, rest) = out[..n].split_at_mut(b0);
        let (s1, rest) = rest.split_at_mut(b1 - b0);
        let (s2, s3) = rest.split_at_mut(b2 - b1);
        let mut slices: [&mut [u8]; 4] = [s0, s1, s2, s3];

        struct Region {
            pos: usize,
            end: usize,
            page: u16,
            byte_off: usize,
            page_end: usize,
            d: usize,
            done: bool,
        }
        let mut regs: [Region; 4] = std::array::from_fn(|k| {
            let pos = splits[k];
            let end = splits[k + 1];
            if pos < end {
                let p = frag_head[path[pos]];
                let page_end = if p == NO_PAGE {
                    0
                } else {
                    self.page_len[p as usize] as usize * 2
                };
                Region {
                    pos,
                    end,
                    page: p,
                    byte_off: 0,
                    page_end,
                    d: 0,
                    done: p == NO_PAGE,
                }
            } else {
                Region {
                    pos,
                    end,
                    page: NO_PAGE,
                    byte_off: 0,
                    page_end: 0,
                    d: 0,
                    done: true,
                }
            }
        });

        let scratch = &self.tm_scratch;
        let dict = &self.dict;
        let mut active = regs.iter().filter(|r| !r.done).count();
        const STEP_BYTES: usize = 32; // 16 codes = 4 u64s per region per collective round

        while active > 0 {
            for k in 0..4 {
                let reg = &mut regs[k];
                if reg.done {
                    continue;
                }
                let slice = &mut slices[k];
                let mut budget = STEP_BYTES;
                while budget > 0 {
                    if reg.byte_off >= reg.page_end {
                        // Advance page or fragment
                        let next_p = self.page_next[reg.page as usize];
                        if next_p != NO_PAGE {
                            reg.page = next_p;
                            reg.byte_off = 0;
                            reg.page_end = self.page_len[next_p as usize] as usize * 2;
                        } else {
                            reg.pos += 1;
                            if reg.pos >= reg.end {
                                reg.done = true;
                                active -= 1;
                                break;
                            }
                            let p = frag_head[path[reg.pos]];
                            if p == NO_PAGE {
                                reg.done = true;
                                active -= 1;
                                break;
                            }
                            reg.page = p;
                            reg.byte_off = 0;
                            reg.page_end = self.page_len[p as usize] as usize * 2;
                        }
                    }
                    let base = (reg.page as usize) * PAGE_BYTES;
                    let avail = reg.page_end - reg.byte_off;
                    let take = avail.min(budget);
                    let chunk_slice = &scratch[base + reg.byte_off..base + reg.byte_off + take];
                    let mut chunks = chunk_slice.chunks_exact(8);
                    for ch in &mut chunks {
                        let q = u64::from_le_bytes(ch.try_into().unwrap());
                        if !emit_action_q_bounded::<HAS_EXTRA>(q, dict, spelling, slice, &mut reg.d)
                        {
                            return false;
                        }
                    }
                    for pair in chunks.remainder().chunks_exact(2) {
                        let w = u16::from_le_bytes([pair[0], pair[1]]) as usize;
                        if !emit_action_one_bounded::<HAS_EXTRA>(
                            w, dict, spelling, slice, &mut reg.d,
                        ) {
                            return false;
                        }
                    }
                    reg.byte_off += take;
                    budget -= take;
                }
            }
        }
        for k in 0..4 {
            if regs[k].d != slices[k].len() {
                return false;
            }
        }
        true
    }

    // =========================================================================
    // ENGINE 5: `SLF_Regen` (Implicit Zero-Tape `768 B` Regenerable Collective 8-Lane Tour!)
    // =========================================================================
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_regen<const HAS_EXTRA: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        spelling: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let m = links.len();
        let total_codes = self.dict.total_codes();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if total_codes > stop as usize || m > (1usize << bits) {
            return false;
        }

        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        build_code_lens::<HAS_EXTRA>(&self.dict, &mut self.code_lens);
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        let scout_res = self.scout_zero_tape(links, &initial, root, bits, stop);
        let Some((path, frag_bytes)) = scout_res else {
            for (a, e) in at.into_iter().zip(initial) {
                links[a] = e;
            }
            return false;
        };
        #[cfg(diag)]
        let p1_ns = t1.elapsed().as_nanos() as u64;

        let total_out: usize = frag_bytes.iter().sum();
        if total_out != size {
            for (a, e) in at.into_iter().zip(initial) {
                links[a] = e;
            }
            return false;
        }

        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let ok = self.regen_collective_8lane::<HAS_EXTRA>(
            links,
            &initial,
            &path,
            &frag_bytes,
            bits,
            stop,
            spelling,
            size,
            out,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        if !ok {
            return false;
        }
        #[cfg(diag)]
        {
            DIAG_PHASE1_NS.fetch_add(p1_ns, Relaxed);
            DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        // Zero tour code tape: only `N * 8 = 768 B` for `(follower, frag_bytes)`!
        PEAK_TOUR_BYTES.fetch_max(N * 8, Relaxed);
        true
    }

    #[inline(never)]
    fn scout_zero_tape(
        &self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<([usize; N], [usize; N])> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut frag_bytes = [0usize; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let code_lens = &self.code_lens;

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
                frag_bytes[part] += sum_batch_bytes(&batch[lane][..len], code_lens);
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
        let path = verify_cycle(&follower)?;
        Some((path, frag_bytes))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn regen_collective_8lane<const HAS_EXTRA: bool>(
        &self,
        links: &[u32],
        initial: &[u32; N],
        path: &[usize; N],
        frag_bytes: &[usize; N],
        bits: u32,
        stop: u32,
        spelling: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n, 0);
        // Split `out[..n]` into `N` exact disjoint fragment slices in cycle order `path[0..N]`.
        let mut slot_out: [Option<&mut [u8]>; N] = std::array::from_fn(|_| None);
        {
            let mut rem = &mut out[..n];
            for &frag in path {
                let (head, tail) = rem.split_at_mut(frag_bytes[frag]);
                slot_out[frag] = Some(head);
                rem = tail;
            }
            debug_assert!(rem.is_empty());
        }

        let mask = (1 << bits) - 1;
        let dict = &self.dict;
        // Schedule fragments in cycle order `path[0..N]` so writes advance quasi-sequentially in `out`!
        let mut owner: [usize; LANES] = std::array::from_fn(|k| path[k]);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[path[k]]);
        let mut lane_out: [Option<&mut [u8]>; LANES] =
            std::array::from_fn(|k| slot_out[path[k]].take());
        let mut lane_d = [0usize; LANES];
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;

        while complete < N {
            // Step A: Q=32 pure `edges` chase across 8 lanes (L1d stack batch, zero dict reads!)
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
            // Step B: Direct-to-`out` collective SWAR-Lit spelling into each lane's exact slice!
            for lane in 0..LANES {
                if owner[lane] == N {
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
                let slice = lane_out[lane].as_deref_mut().unwrap();
                let d = &mut lane_d[lane];
                let codes = &batch[lane][..len];
                let mut chunks = codes.chunks_exact(4);
                for ch in &mut chunks {
                    let q = (ch[0] as u64)
                        | ((ch[1] as u64) << 16)
                        | ((ch[2] as u64) << 32)
                        | ((ch[3] as u64) << 48);
                    if !emit_action_q_bounded::<HAS_EXTRA>(q, dict, spelling, slice, d) {
                        return false;
                    }
                }
                for &w in chunks.remainder() {
                    if !emit_action_one_bounded::<HAS_EXTRA>(w as usize, dict, spelling, slice, d) {
                        return false;
                    }
                }
                if done {
                    if *d != slice.len() {
                        return false;
                    }
                    lane_out[lane] = None;
                    complete += 1;
                    if next < N {
                        let nf = path[next];
                        owner[lane] = nf;
                        state[lane] = initial[nf];
                        lane_out[lane] = slot_out[nf].take();
                        lane_d[lane] = 0;
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        true
    }
}
