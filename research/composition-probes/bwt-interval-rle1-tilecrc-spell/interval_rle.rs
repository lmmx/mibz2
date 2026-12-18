//! Interval-Certified Pre-Tour RLE1 Discovery (`J(a,1) -> J(a,2) -> J(a,3)` single-hop chain +
//! Seal-Time SWAR-u128 Word Certificates + Wire-Time L1-Hot `J(a,1)` Exclusion) and Fused L2-Hot
//! Tile-CRC hook for OSF (`out-scratch-flat`).
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`). Research-only overlay module.
#![forbid(unsafe_code)]

use super::{long_slot, long_word, Kernel, INLINE, LONG};
use crate::Kernels;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Hit {
    pub(crate) row: u32,
    pub(crate) j: u32,
    pub(crate) letter: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AaBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) y_first: u32,
    pub(crate) y_last: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SuffixBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) a: u8,
    pub(crate) max_j: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct InteriorBand {
    pub(crate) dst: u32,
    pub(crate) span: u32,
    pub(crate) code: u32,
}

/// Per-Kernel reusable metadata populated for free during OSF endpoint formation, sealing,
/// and forward wiring. Total retained scratch is a few KiB per worker (vectors reuse capacity).
pub(crate) struct RleMeta {
    pub(crate) valid: bool,
    pub(crate) raw_mass: usize,
    pub(crate) ret_start: [u32; 257],
    pub(crate) aa_band_starts: [u32; 257],
    pub(crate) aa_bands: Vec<AaBand>,
    pub(crate) suffix_bands: Vec<SuffixBand>,
    pub(crate) interior_bands: Vec<InteriorBand>,
    pub(crate) hits: Vec<Hit>,
    pub(crate) revert: Vec<(usize, u32)>,
    pub(crate) edit_buf: Vec<u8>,
}

impl Default for RleMeta {
    fn default() -> Self {
        Self {
            valid: false,
            raw_mass: 0,
            ret_start: [0; 257],
            aa_band_starts: [0; 257],
            aa_bands: Vec::new(),
            suffix_bands: Vec::new(),
            interior_bands: Vec::new(),
            hits: Vec::new(),
            revert: Vec::new(),
            edit_buf: Vec::new(),
        }
    }
}

impl RleMeta {
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.valid = false;
        self.raw_mass = 0;
        self.aa_bands.clear();
        self.suffix_bands.clear();
        self.interior_bands.clear();
    }
}

/// In-register SWAR-u128 test for any interior quartet `bbbb` whose 5th byte (count) lies
/// strictly inside `arr[..len]` (`len` in `5..=16`). Zero memory reads, zero false negatives.
#[inline(always)]
pub(crate) fn swar_u128_has_interior_quartet(arr: [u8; INLINE], len: usize) -> bool {
    debug_assert!((5..=16).contains(&len));
    let u = u128::from_le_bytes(arr);
    let d = u ^ (u >> 8);
    let q = d | (d >> 8) | (d >> 16);
    let mask_unused = !0u128 << ((len - 4) * 8);
    let qm = q | mask_unused;
    let z = qm.wrapping_sub(0x0101_0101_0101_0101_0101_0101_0101_0101u128)
        & !qm
        & 0x8080_8080_8080_8080_8080_8080_8080_8080u128;
    z != 0
}

/// Fast SWAR-u128 13-byte-stride scan of a newly created unique `LONG` word (`len >= 17`) to
/// certify whether it contains any interior quartet (`k + 4 < len`) and count its trailing run
/// length (`1..=4`). Zero `unsafe`, zero false negatives.
#[inline]
pub(crate) fn scan_long_word_flags(bytes: &[u8]) -> u8 {
    let len = bytes.len();
    debug_assert!(len >= 17);
    let last = bytes[len - 1];
    let mut suff = 1u8;
    if bytes[len - 2] == last {
        suff = 2;
        if bytes[len - 3] == last {
            suff = 3;
            if bytes[len - 4] == last {
                suff = 4;
            }
        }
    }
    const MASK13: u128 = !0u128 << (13 * 8);
    const LO: u128 = 0x0101_0101_0101_0101_0101_0101_0101_0101;
    const HI: u128 = 0x8080_8080_8080_8080_8080_8080_8080_8080;
    let check16 = |slice: &[u8]| -> bool {
        let u = u128::from_le_bytes(slice.try_into().unwrap());
        let d = u ^ (u >> 8);
        let q = d | (d >> 8) | (d >> 16) | MASK13;
        (q.wrapping_sub(LO) & !q & HI) != 0
    };
    let mut has_int = 0u8;
    let mut i = 0usize;
    let limit = len - 17;
    while i < limit {
        if check16(&bytes[i..i + 16]) {
            has_int = 1;
            break;
        }
        i += 13;
    }
    if has_int == 0 && check16(&bytes[limit..limit + 16]) {
        has_int = 1;
    }
    (has_int << 3) | suff
}

// ---------------------------------------------------------------------------
// Thread-local block handoff between `decode_owned` and `OpenCells::invert_runs`
// ---------------------------------------------------------------------------

type OracleKey = (u32, usize, u32);
type OracleMap = BTreeMap<OracleKey, Box<[Hit]>>;

static ORACLE_HINTS: OnceLock<OracleMap> = OnceLock::new();
static ORACLE_TRAIN: Mutex<Option<OracleMap>> = Mutex::new(None);
static ORACLE_TRAINING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static CTX_KEY: Cell<Option<(OracleKey, Kernels)>> = const { Cell::new(None) };
    /// Result handed back to `decode_owned`:
    /// - `None`: stock path (`decode_owned` runs `rle::unrle_in_place` normally)
    /// - `Some(Some(crc))`: RLE1 already undone AND CRC already computed via L2-hot Tile-CRC
    /// - `Some(None)`: RLE1 already undone, `decode_owned` computes contiguous `crc32(&out, k)`
    static RLE_DONE: Cell<Option<Option<u32>>> = const { Cell::new(None) };
}

pub fn begin_oracle_train() {
    *ORACLE_TRAIN.lock().unwrap() = Some(BTreeMap::new());
    ORACLE_TRAINING.store(true, std::sync::atomic::Ordering::Release);
}

pub fn freeze_oracle() -> (usize, usize) {
    ORACLE_TRAINING.store(false, std::sync::atomic::Ordering::Release);
    let map = ORACLE_TRAIN.lock().unwrap().take().unwrap_or_default();
    let stats = (map.len(), map.values().map(|v| v.len()).sum());
    let _ = ORACLE_HINTS.set(map);
    stats
}

#[inline(always)]
pub(crate) fn is_training() -> bool {
    ORACLE_TRAINING.load(std::sync::atomic::Ordering::Relaxed)
}

#[inline(always)]
pub(crate) fn begin_block(crc: u32, n: usize, p: u32, k: Kernels) {
    CTX_KEY.with(|c| c.set(Some(((crc, n, p), k))));
    RLE_DONE.with(|c| c.set(None));
}

#[inline(always)]
pub(crate) fn take_result() -> Option<Option<u32>> {
    CTX_KEY.with(|c| c.set(None));
    RLE_DONE.with(|c| c.replace(None))
}

// ---------------------------------------------------------------------------
// Optional Stage-0 Census & Stage-3 Diag instrumentation (zero cost unless cfg enabled)
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Debug)]
pub struct CensusStats {
    pub blocks_attempted: usize,
    pub blocks_ok: usize,
    pub blocks_declined: [usize; 8],
    pub total_bands: usize,
    pub short_swar_checked: usize,
    pub long_unique_scanned: usize,
    pub long_unique_bytes: usize,
    pub long_dedup_hits: usize,
    pub suffix_bands: usize,
    pub interior_bands: usize,
    pub aa_bands: usize,
    pub active_bytes_j2: usize,
    pub active_bytes_j3: usize,
    pub edge_reads_j2: usize,
    pub edge_reads_j3: usize,
    pub edge_reads_band_bs: usize,
    pub edge_reads_at_guard: usize,
    pub hits_j1: usize,
    pub hits_j2: usize,
    pub hits_j3: usize,
    pub hits_j4: usize,
    pub hits_interior: usize,
    pub commands_edited: usize,
    pub raw_bytes_in: usize,
    pub final_bytes_out: usize,
    pub wide_chunks_total: usize,
    pub wide_chunks_all_lit: usize,
    pub wide_steps_non_lit: usize,
    // Diag timing spans (ns summed across workers when --cfg diag)
    pub ns_discover: u64,
    pub ns_edit: u64,
    pub ns_tour_phase1: u64,
    pub ns_tour_spell_crc: u64,
    pub ns_post_rle_crc: u64,
}

static CENSUS: Mutex<CensusStats> = Mutex::new(CensusStats {
    blocks_attempted: 0,
    blocks_ok: 0,
    blocks_declined: [0; 8],
    total_bands: 0,
    short_swar_checked: 0,
    long_unique_scanned: 0,
    long_unique_bytes: 0,
    long_dedup_hits: 0,
    suffix_bands: 0,
    interior_bands: 0,
    aa_bands: 0,
    active_bytes_j2: 0,
    active_bytes_j3: 0,
    edge_reads_j2: 0,
    edge_reads_j3: 0,
    edge_reads_band_bs: 0,
    edge_reads_at_guard: 0,
    hits_j1: 0,
    hits_j2: 0,
    hits_j3: 0,
    hits_j4: 0,
    hits_interior: 0,
    commands_edited: 0,
    raw_bytes_in: 0,
    final_bytes_out: 0,
    wide_chunks_total: 0,
    wide_chunks_all_lit: 0,
    wide_steps_non_lit: 0,
    ns_discover: 0,
    ns_edit: 0,
    ns_tour_phase1: 0,
    ns_tour_spell_crc: 0,
    ns_post_rle_crc: 0,
});

pub fn reset_census() {
    *CENSUS.lock().unwrap() = CensusStats::default();
}

pub fn take_census() -> CensusStats {
    std::mem::take(&mut *CENSUS.lock().unwrap())
}

#[inline]
pub(crate) fn merge_census(local: &CensusStats) {
    if !(cfg!(census) || cfg!(diag)) {
        return;
    }
    let mut g = CENSUS.lock().unwrap();
    g.blocks_attempted += local.blocks_attempted;
    g.blocks_ok += local.blocks_ok;
    for i in 0..8 {
        g.blocks_declined[i] += local.blocks_declined[i];
    }
    g.total_bands += local.total_bands;
    g.short_swar_checked += local.short_swar_checked;
    g.long_unique_scanned += local.long_unique_scanned;
    g.long_unique_bytes += local.long_unique_bytes;
    g.long_dedup_hits += local.long_dedup_hits;
    g.suffix_bands += local.suffix_bands;
    g.interior_bands += local.interior_bands;
    g.aa_bands += local.aa_bands;
    g.active_bytes_j2 += local.active_bytes_j2;
    g.active_bytes_j3 += local.active_bytes_j3;
    g.edge_reads_j2 += local.edge_reads_j2;
    g.edge_reads_j3 += local.edge_reads_j3;
    g.edge_reads_band_bs += local.edge_reads_band_bs;
    g.edge_reads_at_guard += local.edge_reads_at_guard;
    g.hits_j1 += local.hits_j1;
    g.hits_j2 += local.hits_j2;
    g.hits_j3 += local.hits_j3;
    g.hits_j4 += local.hits_j4;
    g.hits_interior += local.hits_interior;
    g.commands_edited += local.commands_edited;
    g.raw_bytes_in += local.raw_bytes_in;
    g.final_bytes_out += local.final_bytes_out;
    g.wide_chunks_total += local.wide_chunks_total;
    g.wide_chunks_all_lit += local.wide_chunks_all_lit;
    g.wide_steps_non_lit += local.wide_steps_non_lit;
    g.ns_discover += local.ns_discover;
    g.ns_edit += local.ns_edit;
    g.ns_tour_phase1 += local.ns_tour_phase1;
    g.ns_tour_spell_crc += local.ns_tour_spell_crc;
    g.ns_post_rle_crc += local.ns_post_rle_crc;
}

// ---------------------------------------------------------------------------
// Single-Hop J(a,1) -> J(a,2) -> J(a,3) Query & Edit Engine
// ---------------------------------------------------------------------------

#[inline(always)]
fn word_slice<'a>(
    code: u32,
    lens: &[u8],
    inline16: &'a [[u8; INLINE]],
    spelling: &'a [u8],
) -> &'a [u8] {
    let i = code as usize;
    let l = lens[i];
    if l == LONG {
        long_word(&inline16[i], spelling)
    } else {
        &inline16[i][..usize::from(l)]
    }
}

/// Compare S(r)[0..2] vs `aa` for `r in J(a,1) = [lo1, hi1)` in EXACTLY ONE `edges[r]` read.
#[inline(always)]
fn cmp2_single_hop(
    r: u32,
    a: u8,
    lo1: u32,
    hi1: u32,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo1 {
            -1
        } else if y >= hi1 {
            1
        } else {
            0
        }
    } else {
        let w = word_slice(code, lens, inline16, spelling);
        i32::from(w[1]) - i32::from(a)
    }
}

/// Compare S(r)[0..3] vs `aaa` for `r in J(a,2) = [lo2, hi2)` in EXACTLY ONE `edges[r]` read.
#[inline(always)]
fn cmp3_single_hop(
    r: u32,
    a: u8,
    lo1: u32,
    hi1: u32,
    lo2: u32,
    hi2: u32,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
) -> i32 {
    let e = edges[r as usize];
    let code = e >> bits;
    if code < 256 {
        let y = e & mask;
        if y < lo2 {
            -1
        } else if y >= hi2 {
            1
        } else {
            0
        }
    } else {
        let i = code as usize;
        let l = lens[i];
        if l == 2 {
            let y = e & mask;
            if y < lo1 {
                -1
            } else if y >= hi1 {
                1
            } else {
                0
            }
        } else if l != LONG {
            i32::from(inline16[i][2]) - i32::from(a)
        } else {
            let w = long_word(&inline16[i], spelling);
            i32::from(w[2]) - i32::from(a)
        }
    }
}

/// Locate the `(row, offset)` at distance `off` bytes forward from retained row `x`.
#[inline(always)]
fn locate_at(
    mut x: u32,
    mut off: usize,
    letter: u8,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
    edge_reads: &mut usize,
) -> Hit {
    loop {
        if cfg!(census) {
            *edge_reads += 1;
        }
        let e = edges[x as usize];
        let code = e >> bits;
        let len = if code < 256 {
            1
        } else {
            let l = lens[code as usize];
            if l == LONG {
                long_word(&inline16[code as usize], spelling).len()
            } else {
                usize::from(l)
            }
        };
        if off < len {
            return Hit {
                row: x,
                j: off as u32,
                letter,
            };
        }
        off -= len;
        x = e & mask;
    }
}

/// Check if the next `cnt` bytes starting at `(x, off)` all equal `target`.
#[inline(always)]
fn next_bytes_eq(
    mut x: u32,
    mut off: usize,
    target: u8,
    mut cnt: usize,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
    edge_reads: &mut usize,
) -> bool {
    while cnt > 0 {
        if cfg!(census) {
            *edge_reads += 1;
        }
        let e = edges[x as usize];
        let w = word_slice(e >> bits, lens, inline16, spelling);
        if off >= w.len() {
            off -= w.len();
            x = e & mask;
            continue;
        }
        let take = cnt.min(w.len() - off);
        for &b in &w[off..off + take] {
            if b != target {
                return false;
            }
        }
        cnt -= take;
        off = 0;
        x = e & mask;
    }
    true
}

/// Binary-search sorted `edges[dst..dst+span]` (by `e & mask`) for all entries in `[lo, hi)`,
/// emitting `locate_at(y, rem_off, a)` into `hits`. Zero chases to `edges[y]` for non-hits!
#[inline]
#[allow(clippy::too_many_arguments)]
fn emit_band_range_hits(
    dst: u32,
    span: u32,
    lo: u32,
    hi: u32,
    rem_off: usize,
    a: u8,
    edges: &[u32],
    bits: u32,
    mask: u32,
    lens: &[u8],
    inline16: &[[u8; INLINE]],
    spelling: &[u8],
    hits: &mut Vec<Hit>,
    bs_reads: &mut usize,
    at_reads: &mut usize,
    hit_counter: &mut usize,
) {
    let slice = &edges[dst as usize..(dst + span) as usize];
    if slice.is_empty() {
        return;
    }
    let y0 = slice[0] & mask;
    let y1 = slice[slice.len() - 1] & mask;
    if cfg!(census) {
        *bs_reads += 2;
    }
    if y1 < lo || y0 >= hi {
        return;
    }
    let mut i = if y0 >= lo {
        0
    } else {
        let mut l = 1usize;
        let mut h = slice.len();
        while l < h {
            let mid = (l + h) >> 1;
            if cfg!(census) {
                *bs_reads += 1;
            }
            if (slice[mid] & mask) < lo {
                l = mid + 1;
            } else {
                h = mid;
            }
        }
        l
    };
    while i < slice.len() {
        if cfg!(census) {
            *bs_reads += 1;
        }
        let y = slice[i] & mask;
        if y >= hi {
            break;
        }
        hits.push(locate_at(
            y, rem_off, a, edges, bits, mask, lens, inline16, spelling, at_reads,
        ));
        if cfg!(census) {
            *hit_counter += 1;
        }
        i += 1;
    }
}

/// Main entry point called from `Kernel::walk` when a pre-tour RLE1 arm is active.
/// Returns `true` if the block was completely spelled (post-RLE1) into `out` and handled;
/// returns `false` (leaving `edges`, `inline16`, `lens`, `spelling` pristine) on decline.
pub(super) fn try_pre_tour_rle1(
    o: &mut Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) -> bool {
    let Some((key, kernels)) = CTX_KEY.with(|c| c.get()) else {
        return false;
    };
    if !o.rle_meta.valid || o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {
        return false;
    }
    let mask = (1u32 << bits) - 1;
    let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
    let mut local = CensusStats::default();
    if cfg!(census) {
        local.blocks_attempted = 1;
        local.total_bands = o.bands.len();
        local.suffix_bands = o.rle_meta.suffix_bands.len();
        local.interior_bands = o.rle_meta.interior_bands.len();
        local.aa_bands = o.rle_meta.aa_bands.len();
        local.raw_bytes_in = n;
    }

    let t0 = if cfg!(diag) {
        Some(std::time::Instant::now())
    } else {
        None
    };

    let mut decline_reason = 0usize;
    o.rle_meta.hits.clear();

    let use_oracle = cfg!(arm_g_crc) && !ORACLE_TRAINING.load(std::sync::atomic::Ordering::Relaxed);
    if use_oracle {
        if let Some(map) = ORACLE_HINTS.get() {
            if let Some(v) = map.get(&key) {
                o.rle_meta.hits.extend_from_slice(v);
            } else {
                decline_reason = 7;
            }
        } else {
            decline_reason = 7;
        }
    } else {
        // 1. Mass check (computed for free during seal!)
        if o.rle_meta.raw_mass != n {
            decline_reason = 1;
        } else {
            // 2. Single-hop J(a,1) -> J(a,2) -> J(a,3) for active bytes only!
            let mut j2_bounds = [(0u32, 0u32); 256];
            let edges = &o.edges[..m];
            let lens = &o.lens[..];
            let inline16 = &o.inline16[..];
            let spelling = &o.spelling[..];
            let ret_start = &o.rle_meta.ret_start;
            let aa_starts = &o.rle_meta.aa_band_starts;
            let aa_bands = &o.rle_meta.aa_bands;
            let hits = &mut o.rle_meta.hits;

            for a in 0..256usize {
                let s0 = aa_starts[a] as usize;
                let s1 = aa_starts[a + 1] as usize;
                if s0 == s1 {
                    continue;
                }
                let ab = a as u8;
                let lo1 = ret_start[a];
                let hi1 = ret_start[a + 1];
                if cfg!(census) {
                    local.active_bytes_j2 += 1;
                }
                // Find J(a, 2) = [lo2, hi2) inside [lo1, hi1) using single-hop cmp2
                let mut l = lo1;
                let mut h = hi1;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cfg!(census) {
                        local.edge_reads_j2 += 1;
                    }
                    if cmp2_single_hop(mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling) < 0 {
                        l = mid + 1;
                    } else {
                        h = mid;
                    }
                }
                let lo2 = l;
                let mut l = lo2;
                let mut h = hi1;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cfg!(census) {
                        local.edge_reads_j2 += 1;
                    }
                    if cmp2_single_hop(mid, ab, lo1, hi1, edges, bits, mask, lens, inline16, spelling) <= 0 {
                        l = mid + 1;
                    } else {
                        h = mid;
                    }
                }
                let hi2 = l;
                j2_bounds[a] = (lo2, hi2);
                if lo2 == hi2 {
                    continue;
                }

                // Fast negative certificate: does ANY aa_band for byte `a` overlap [lo2, hi2)?
                if aa_bands[s1 - 1].y_last < lo2 || aa_bands[s0].y_first >= hi2 {
                    continue;
                }

                if cfg!(census) {
                    local.active_bytes_j3 += 1;
                }
                // Find J(a, 3) = [lo3, hi3) inside [lo2, hi2) using single-hop cmp3
                let mut l = lo2;
                let mut h = hi2;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cfg!(census) {
                        local.edge_reads_j3 += 1;
                    }
                    if cmp3_single_hop(mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16, spelling) < 0 {
                        l = mid + 1;
                    } else {
                        h = mid;
                    }
                }
                let lo3 = l;
                let mut l = lo3;
                let mut h = hi2;
                while l < h {
                    let mid = (l + h) >> 1;
                    if cfg!(census) {
                        local.edge_reads_j3 += 1;
                    }
                    if cmp3_single_hop(mid, ab, lo1, hi1, lo2, hi2, edges, bits, mask, lens, inline16, spelling) <= 0 {
                        l = mid + 1;
                    } else {
                        h = mid;
                    }
                }
                let hi3 = l;
                if lo3 == hi3 {
                    continue;
                }

                // Intersect aa_bands[s0..s1] against [lo3, hi3) using cached y_first/y_last!
                // Binary search aa_bands[s0..s1] for first band with y_last >= lo3.
                let mut bl = s0;
                let mut bh = s1;
                while bl < bh {
                    let mid = (bl + bh) >> 1;
                    if aa_bands[mid].y_last < lo3 {
                        bl = mid + 1;
                    } else {
                        bh = mid;
                    }
                }
                while bl < s1 && aa_bands[bl].y_first < hi3 {
                    let b = aa_bands[bl];
                    emit_band_range_hits(
                        b.dst,
                        b.span,
                        lo3,
                        hi3,
                        3,
                        ab,
                        edges,
                        bits,
                        mask,
                        lens,
                        inline16,
                        spelling,
                        hits,
                        &mut local.edge_reads_band_bs,
                        &mut local.edge_reads_at_guard,
                        &mut local.hits_j1,
                    );
                    bl += 1;
                }
            }

            // 3. Suffix doublet/triplet/quartet bands (tiny list flagged at seal time!)
            for &sb in &o.rle_meta.suffix_bands {
                let a = sb.a;
                let ai = usize::from(a);
                let (lo2, hi2) = j2_bounds[ai];
                if lo2 < hi2 {
                    emit_band_range_hits(
                        sb.dst,
                        sb.span,
                        lo2,
                        hi2,
                        2,
                        a,
                        edges,
                        bits,
                        mask,
                        lens,
                        inline16,
                        spelling,
                        hits,
                        &mut local.edge_reads_band_bs,
                        &mut local.edge_reads_at_guard,
                        &mut local.hits_j2,
                    );
                }
                if sb.max_j >= 3 {
                    let lo1 = ret_start[ai];
                    let hi1 = ret_start[ai + 1];
                    if lo1 < hi1 {
                        emit_band_range_hits(
                            sb.dst,
                            sb.span,
                            lo1,
                            hi1,
                            1,
                            a,
                            edges,
                            bits,
                            mask,
                            lens,
                            inline16,
                            spelling,
                            hits,
                            &mut local.edge_reads_band_bs,
                            &mut local.edge_reads_at_guard,
                            &mut local.hits_j3,
                        );
                    }
                    if sb.max_j >= 4 {
                        for row in sb.dst..sb.dst + sb.span {
                            if cfg!(census) {
                                local.edge_reads_band_bs += 1;
                            }
                            let y = edges[row as usize] & mask;
                            hits.push(locate_at(
                                y,
                                0,
                                a,
                                edges,
                                bits,
                                mask,
                                lens,
                                inline16,
                                spelling,
                                &mut local.edge_reads_at_guard,
                            ));
                            if cfg!(census) {
                                local.hits_j4 += 1;
                            }
                        }
                    }
                }
            }

            // 4. Interior bands (tiny list flagged by SWAR-u128 / LONG-cache at seal time!)
            for &ib in &o.rle_meta.interior_bands {
                let w = word_slice(ib.code, lens, inline16, spelling);
                let mut i = 0usize;
                let end = w.len() - 4;
                while i < end {
                    let c = w[i];
                    if w[i + 1] == c && w[i + 2] == c && w[i + 3] == c {
                        let count_pos = (i + 4) as u32;
                        for row in ib.dst..ib.dst + ib.span {
                            hits.push(Hit {
                                row,
                                j: count_pos,
                                letter: c,
                            });
                            if cfg!(census) {
                                local.hits_interior += 1;
                            }
                        }
                        i += 5;
                    } else {
                        i += 1;
                    }
                }
            }

            // 5. Sort & Sound Guard
            hits.sort_unstable();
            // Guard A: no hit in first 4 bytes of block (also catches unfinished terminal quartet
            // and all cyclic wrap-around seams).
            if !hits.is_empty() {
                for j in 0..4usize {
                    let p = locate_at(
                        mark,
                        j,
                        0,
                        edges,
                        bits,
                        mask,
                        lens,
                        inline16,
                        spelling,
                        &mut local.edge_reads_at_guard,
                    );
                    if hits
                        .binary_search_by_key(&(p.row, p.j), |h| (h.row, h.j))
                        .is_ok()
                    {
                        decline_reason = 2;
                        break;
                    }
                }
            }
            // Guard B: no duplicate (row, j), no count == letter, and no disjoint next-door
            // quartet starting at count byte.
            if decline_reason == 0 {
                let mut prev_pos = (u32::MAX, u32::MAX);
                for &h in hits.iter() {
                    if (h.row, h.j) == prev_pos {
                        decline_reason = 3;
                        break;
                    }
                    prev_pos = (h.row, h.j);
                    if cfg!(census) {
                        local.edge_reads_at_guard += 1;
                    }
                    let e = edges[h.row as usize];
                    let w = word_slice(e >> bits, lens, inline16, spelling);
                    let c = w[h.j as usize];
                    if c == h.letter {
                        decline_reason = 3;
                        break;
                    }
                    if next_bytes_eq(
                        h.row,
                        h.j as usize + 1,
                        c,
                        3,
                        edges,
                        bits,
                        mask,
                        lens,
                        inline16,
                        spelling,
                        &mut local.edge_reads_at_guard,
                    ) {
                        decline_reason = 3;
                        break;
                    }
                }
            }
            if decline_reason == 0
                && ORACLE_TRAINING.load(std::sync::atomic::Ordering::Relaxed)
            {
                let mut g = ORACLE_TRAIN.lock().unwrap();
                if let Some(map) = g.as_mut() {
                    if let Some(prev) = map.get(&key) {
                        assert_eq!(&prev[..], &hits[..], "oracle train key collision");
                    } else {
                        map.insert(key, hits.clone().into_boxed_slice());
                    }
                }
            }
        }
    }

    if let Some(t) = t0 {
        local.ns_discover = t.elapsed().as_nanos() as u64;
    }

    if decline_reason != 0 {
        if cfg!(census) {
            local.blocks_declined[decline_reason] = 1;
        }
        merge_census(&local);
        return false;
    }

    // 6. Apply count-only dictionary edits (temporary suffix; rollback on refusal)
    let t_edit = if cfg!(diag) {
        Some(std::time::Instant::now())
    } else {
        None
    };

    let saved_codes = o.lens.len();
    let saved_spelling = o.spelling.len();
    let mut final_n = n;
    o.rle_meta.revert.clear();

    let mut i = 0usize;
    let nhits = o.rle_meta.hits.len();
    while i < nhits {
        if o.lens.len() >= stop {
            decline_reason = 4;
            break;
        }
        let x = o.rle_meta.hits[i].row as usize;
        let e = o.edges[x];
        let orig_code = e >> bits;
        let w = word_slice(orig_code, &o.lens, &o.inline16, &o.spelling);
        let wlen = w.len();
        o.rle_meta.edit_buf.clear();
        let mut prev = 0usize;
        while i < nhits && o.rle_meta.hits[i].row as usize == x {
            let h = o.rle_meta.hits[i];
            let p = h.j as usize;
            o.rle_meta.edit_buf.extend_from_slice(&w[prev..p]);
            let extra = usize::from(w[p]);
            let new_len = o.rle_meta.edit_buf.len() + extra;
            o.rle_meta.edit_buf.resize(new_len, h.letter);
            prev = p + 1;
            i += 1;
        }
        o.rle_meta.edit_buf.extend_from_slice(&w[prev..]);
        let elen = o.rle_meta.edit_buf.len();
        final_n = final_n + elen - wlen;
        if final_n > 2 * n {
            decline_reason = 6;
            break;
        }
        if cfg!(census) {
            local.commands_edited += 1;
        }
        let new_code = o.lens.len();
        let (len_tag, slot) = if elen <= INLINE {
            let mut slot = [0u8; INLINE];
            slot[..elen].copy_from_slice(&o.rle_meta.edit_buf);
            (elen as u8, slot)
        } else {
            let from = o.spelling.len();
            o.spelling.extend_from_slice(&o.rle_meta.edit_buf);
            (LONG, long_slot(from as u32, o.spelling.len() as u32))
        };
        o.lens.push(len_tag);
        o.inline16.push(slot);
        o.rle_meta.revert.push((x, e));
        o.edges[x] = ((new_code as u32) << bits) | (e & mask);
    }

    if let Some(t) = t_edit {
        local.ns_edit = t.elapsed().as_nanos() as u64;
    }

    if decline_reason != 0 {
        for &(row, e) in &o.rle_meta.revert {
            o.edges[row] = e;
        }
        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
        o.spelling.truncate(saved_spelling);
        if cfg!(census) {
            local.blocks_declined[decline_reason] = 1;
        }
        merge_census(&local);
        return false;
    }

    // 7. Run OSF tour to spell final post-RLE1 bytes directly into `out`!
    // For E_TILE / G_CRC / EW_FULL, compute L2-hot Tile-CRC directly during spelling.
    // For E_SEP, spell without tile-CRC and let `decode_owned` run contiguous `crc32(&out, k)`.
    let tile_crc = cfg!(any(arm_e_tile, arm_g_crc, arm_ew_full));
    let wide_spell = cfg!(arm_ew_full);

    let crc_opt = o.tour.try_walk_ext(
        &mut o.edges[..m],
        true,
        mark,
        bits,
        &o.inline16,
        &o.lens,
        &o.spelling,
        final_n,
        out,
        tile_crc,
        wide_spell,
        kernels,
        &mut local,
    );

    let Some(computed_crc) = crc_opt else {
        for &(row, e) in &o.rle_meta.revert {
            o.edges[row] = e;
        }
        o.lens.truncate(saved_codes);
        o.inline16.truncate(saved_codes);
        o.spelling.truncate(saved_spelling);
        if cfg!(census) {
            local.blocks_declined[5] = 1;
        }
        merge_census(&local);
        return false;
    };

    // Consumed edges are dead; discard only the temporary dictionary suffix.
    o.lens.truncate(saved_codes);
    o.inline16.truncate(saved_codes);
    o.spelling.truncate(saved_spelling);

    if cfg!(census) {
        local.blocks_ok = 1;
        local.final_bytes_out = final_n;
    }
    merge_census(&local);
    RLE_DONE.with(|c| c.set(Some(computed_crc)));
    true
}
