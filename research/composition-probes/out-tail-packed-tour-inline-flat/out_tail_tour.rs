//! Zero-RSS `out`-tail paged absorbing-sentinel tour architectures (`OT_U16`, `OT_P12`, `OT_FR`)
//! alongside exact PR #3072 96-`Vec<u16>` reference (`RefVecTour`) and telemetry.
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256; // exact 8 * QUANTUM -> zero page-straddling writes
const U16_PAGE_BYTES: usize = PAGE_CODES * 2; // 512 B
const P12_PAGE_BYTES: usize = (PAGE_CODES / 4) * 6; // 384 B
const NONE_PAGE: u16 = u16::MAX;

// Induce modes:
// 0 = Stock, 1 = RefFlat (512 KiB), 2 = InlineShort (IF_SH), 3 = RankInlineShort (RK_IF_SH),
// 4 = OutScratchFlat (OSF), 5 = RankOutScratchFlat (RK_OSF)
pub const INDUCE_STOCK: u8 = 0;
pub const INDUCE_REF_FLAT: u8 = 1;
pub const INDUCE_INLINE_SHORT: u8 = 2;
pub const INDUCE_RANK_INLINE_SHORT: u8 = 3;
pub const INDUCE_OUT_SCRATCH_FLAT: u8 = 4;
pub const INDUCE_RANK_OUT_SCRATCH_FLAT: u8 = 5;

// Walk modes:
// 0 = Stock lanes::walk, 1 = RefVecTour (96 Vec<u16>), 2 = OutTailU16, 3 = OutTailP12,
// 4 = OutTailFrontier, 5 = OutTailU16V2 (hoisted + dead-edges evac), 6 = PoolU16 (single flat Vec<u16>)
pub const WALK_STOCK: u8 = 0;
pub const WALK_REF_VEC: u8 = 1;
pub const WALK_OUT_U16: u8 = 2;
pub const WALK_OUT_P12: u8 = 3;
pub const WALK_OUT_FRONTIER: u8 = 4;
pub const WALK_OUT_U16_V2: u8 = 5;
pub const WALK_POOL_U16: u8 = 6;

static INDUCE_MODE: AtomicU8 = AtomicU8::new(INDUCE_STOCK);
static WALK_MODE: AtomicU8 = AtomicU8::new(WALK_STOCK);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK_TOUR_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EVAC_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_SPELLING_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_EDGES_CAP: AtomicUsize = AtomicUsize::new(0);
static PEAK_INLINE_CAP: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_USED: AtomicUsize = AtomicUsize::new(0);

static SUM_TAPE_BYTES: AtomicU64 = AtomicU64::new(0);
static SUM_EVAC_BYTES: AtomicU64 = AtomicU64::new(0);
static SUM_PEAK_LIVE_BYTES: AtomicU64 = AtomicU64::new(0);
static SUM_TOP256_VISITS: AtomicU64 = AtomicU64::new(0);
static SUM_ALL_VISITS: AtomicU64 = AtomicU64::new(0);

// Diagnostic-only accumulators (active only under --cfg diag)
static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_PHASE2_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_EVAC_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_SCANNER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_SCANNER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WORKER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_RUN_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_MAGIC_WAIT_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_SPELLING: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_SPELLING: AtomicUsize = AtomicUsize::new(0);

pub fn configure(induce: u8, walk: u8) {
    INDUCE_MODE.store(induce, Relaxed);
    WALK_MODE.store(walk, Relaxed);
    for v in [
        &CALLS,
        &FLAT_OVERFLOWS,
        &TOURS,
        &VISITS,
        &PEAK_TOUR_CAP,
        &PEAK_EVAC_CAP,
        &PEAK_SPELLING_CAP,
        &PEAK_EDGES_CAP,
        &PEAK_INLINE_CAP,
        &LANES_USED,
        &FALLBACK_USED,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_SPELLING,
        &DIAG_SUM_SPELLING,
    ] {
        v.store(0, Relaxed);
    }
    for v in [
        &SUM_TAPE_BYTES,
        &SUM_EVAC_BYTES,
        &SUM_PEAK_LIVE_BYTES,
        &SUM_TOP256_VISITS,
        &SUM_ALL_VISITS,
        &DIAG_PASS1_NS,
        &DIAG_INDUCE_NS,
        &DIAG_WIRE_NS,
        &DIAG_WALK_NS,
        &DIAG_PHASE1_NS,
        &DIAG_PHASE2_NS,
        &DIAG_EVAC_NS,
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
    FALLBACK_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_rank_hits(top256: u64, all: u64) {
    SUM_TOP256_VISITS.fetch_add(top256, Relaxed);
    SUM_ALL_VISITS.fetch_add(all, Relaxed);
}

pub fn stats() -> [u64; 16] {
    [
        CALLS.load(Relaxed) as u64,
        FLAT_OVERFLOWS.load(Relaxed) as u64,
        TOURS.load(Relaxed) as u64,
        VISITS.load(Relaxed) as u64,
        PEAK_TOUR_CAP.load(Relaxed) as u64,
        PEAK_EVAC_CAP.load(Relaxed) as u64,
        PEAK_SPELLING_CAP.load(Relaxed) as u64,
        PEAK_EDGES_CAP.load(Relaxed) as u64,
        PEAK_INLINE_CAP.load(Relaxed) as u64,
        LANES_USED.load(Relaxed) as u64,
        FALLBACK_USED.load(Relaxed) as u64,
        SUM_TAPE_BYTES.load(Relaxed),
        SUM_EVAC_BYTES.load(Relaxed),
        SUM_PEAK_LIVE_BYTES.load(Relaxed),
        SUM_TOP256_VISITS.load(Relaxed),
        SUM_ALL_VISITS.load(Relaxed),
    ]
}

pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

pub fn record_diag_dict(codes: usize, spelling_used: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_MAX_SPELLING.fetch_max(spelling_used, Relaxed);
    DIAG_SUM_SPELLING.fetch_add(spelling_used, Relaxed);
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

pub fn diag_stats() -> [u64; 17] {
    [
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_PHASE1_NS.load(Relaxed),
        DIAG_PHASE2_NS.load(Relaxed),
        DIAG_EVAC_NS.load(Relaxed),
        DIAG_SCANNER_RUN_NS.load(Relaxed),
        DIAG_SCANNER_WAIT_NS.load(Relaxed),
        DIAG_WORKER_RUN_NS.load(Relaxed),
        DIAG_WORKER_WAIT_NS.load(Relaxed),
        DIAG_MAGIC_RUN_NS.load(Relaxed),
        DIAG_MAGIC_WAIT_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_MAX_SPELLING.load(Relaxed) as u64,
        DIAG_SUM_SPELLING.load(Relaxed) as u64,
    ]
}

#[derive(Default)]
pub(super) struct Arena {
    // Only allocated when WALK_REF_VEC is active (reference FT_REF)
    parts: Vec<Vec<u16>>,
    // Only allocated when WALK_POOL_U16 is active (single flat Vec<u16> page pool)
    pool_u16: Vec<u16>,
    // Tiny metadata + bounded tail evacuation scratch for OutTail* modes
    next_page: Vec<u16>,
    free_pages: Vec<u16>,
    evac_u16: Vec<u16>,
    evac_bytes: Vec<u8>,
}

const POOL_PAGE_CODES: usize = 512; // 16 * QUANTUM = 1 KiB pages

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    debug_assert_eq!(dst.len(), src.len() * 2);
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        let b = val.to_le_bytes();
        chunk[0] = b[0];
        chunk[1] = b[1];
    }
}

#[inline(always)]
fn write_u16_quantum32(dst: &mut [u8], src: &[u16; QUANTUM]) {
    let dst_arr: &mut [u8; 64] = dst.try_into().unwrap();
    for i in 0..8 {
        let j = i * 4;
        let v = u64::from(src[j])
            | (u64::from(src[j + 1]) << 16)
            | (u64::from(src[j + 2]) << 32)
            | (u64::from(src[j + 3]) << 48);
        dst_arr[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    }
}

#[inline(always)]
fn read_u16_slice_le(src: &[u8], dst: &mut [u16]) {
    debug_assert_eq!(src.len(), dst.len() * 2);
    for (out, chunk) in dst.iter_mut().zip(src.chunks_exact(2)) {
        *out = u16::from_le_bytes([chunk[0], chunk[1]]);
    }
}

#[inline(always)]
fn read_u16_page256(src: &[u8], dst: &mut [u16; PAGE_CODES]) {
    let src_arr: &[u8; U16_PAGE_BYTES] = src.try_into().unwrap();
    for i in 0..64 {
        let v = u64::from_le_bytes(src_arr[i * 8..i * 8 + 8].try_into().unwrap());
        let j = i * 4;
        dst[j] = v as u16;
        dst[j + 1] = (v >> 16) as u16;
        dst[j + 2] = (v >> 32) as u16;
        dst[j + 3] = (v >> 48) as u16;
    }
}

#[inline(always)]
fn pack12_quantum32(dst: &mut [u8], src: &[u16; QUANTUM]) {
    debug_assert_eq!(dst.len(), 48);
    for g in 0..8 {
        let i = g * 4;
        let v: u64 = u64::from(src[i])
            | (u64::from(src[i + 1]) << 12)
            | (u64::from(src[i + 2]) << 24)
            | (u64::from(src[i + 3]) << 36);
        let b = v.to_le_bytes();
        dst[g * 6..g * 6 + 6].copy_from_slice(&b[..6]);
    }
}

#[inline(always)]
fn pack12_slice(dst: &mut [u8], src: &[u16]) {
    let mut i = 0;
    let mut o = 0;
    while i < src.len() {
        let c0 = u64::from(src[i]);
        let c1 = if i + 1 < src.len() {
            u64::from(src[i + 1])
        } else {
            0
        };
        let c2 = if i + 2 < src.len() {
            u64::from(src[i + 2])
        } else {
            0
        };
        let c3 = if i + 3 < src.len() {
            u64::from(src[i + 3])
        } else {
            0
        };
        let v = c0 | (c1 << 12) | (c2 << 24) | (c3 << 36);
        let b = v.to_le_bytes();
        dst[o..o + 6].copy_from_slice(&b[..6]);
        i += 4;
        o += 6;
    }
}

#[inline(always)]
fn unpack12_page(raw: &[u8], cnt: usize, dst: &mut [u16; PAGE_CODES]) {
    let groups = cnt.div_ceil(4);
    let fast_groups = groups.min(63);
    for g in 0..fast_groups {
        let o = g * 6;
        let v = u64::from_le_bytes(raw[o..o + 8].try_into().unwrap());
        let i = g * 4;
        dst[i] = (v & 0xFFF) as u16;
        dst[i + 1] = ((v >> 12) & 0xFFF) as u16;
        dst[i + 2] = ((v >> 24) & 0xFFF) as u16;
        dst[i + 3] = ((v >> 36) & 0xFFF) as u16;
    }
    if groups == 64 {
        let o = 63 * 6;
        let mut buf = [0u8; 8];
        buf[..6].copy_from_slice(&raw[o..o + 6]);
        let v = u64::from_le_bytes(buf);
        dst[252] = (v & 0xFFF) as u16;
        dst[253] = ((v >> 12) & 0xFFF) as u16;
        dst[254] = ((v >> 24) & 0xFFF) as u16;
        dst[255] = ((v >> 36) & 0xFFF) as u16;
    }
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
        let mode = WALK_MODE.load(Relaxed);
        if mode == WALK_STOCK || !eligible {
            return false;
        }
        match mode {
            WALK_REF_VEC => self
                .try_walk_ref_vec::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            WALK_OUT_U16 => self
                .try_walk_out_u16::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            WALK_OUT_P12 => self
                .try_walk_out_p12::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            WALK_OUT_FRONTIER => self.try_walk_out_frontier::<FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out,
            ),
            WALK_OUT_U16_V2 => self.try_walk_out_u16_v2::<FLAT_LONG>(
                links, root, bits, slots, widths, long, size, out,
            ),
            WALK_POOL_U16 => self
                .try_walk_pool_u16::<FLAT_LONG>(links, root, bits, slots, widths, long, size, out),
            _ => false,
        }
    }

    // -------------------------------------------------------------------------
    // 1. Exact PR #3072 Reference: 96 Vec<u16> Tour
    // -------------------------------------------------------------------------
    fn try_walk_ref_vec<const FLAT_LONG: bool>(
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
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        self.parts.resize_with(N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let order = self.run_ref_vec(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        let Some(order) = order else {
            return false;
        };
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        if !self.spell_ref_vec::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let total = self.parts.iter().map(|v| v.capacity() * 2).sum::<usize>()
            + self.parts.capacity() * std::mem::size_of::<Vec<u16>>();
        PEAK_TOUR_CAP.fetch_max(total, Relaxed);
        SUM_TAPE_BYTES.fetch_add((m * 2) as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add((m * 2) as u64, Relaxed);
        true
    }

    #[inline(never)]
    fn run_ref_vec(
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
        trace_cycle(&follower)
    }

    #[inline(never)]
    fn spell_ref_vec<const FLAT_LONG: bool>(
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

    // -------------------------------------------------------------------------
    // 2. OutTailU16: Zero-RSS `out`-Tail Paged `u16` Tour + Cold Evacuation
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_u16<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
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
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        out.resize(n + INLINE, 0);
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_out_u16(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let ok = self.spell_out_u16::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
        );
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        if !ok {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let meta_cap = self.next_page.capacity() * 2;
        let evac_cap = self.evac_u16.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(meta_cap + evac_cap, Relaxed);
        PEAK_EVAC_CAP.fetch_max(evac_cap, Relaxed);
        SUM_TAPE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_out_u16(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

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
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                seg_tail_len[part] = (tlen + len) as u16;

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
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }

    #[cold]
    #[inline(never)]
    fn evacuate_u16(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        next_in_cur: u16,
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        n: usize,
        out: &[u8],
    ) {
        #[cfg(diag)]
        let te = std::time::Instant::now();
        self.evac_u16.clear();
        // Remaining pages of current segment
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let start = self.evac_u16.len();
            self.evac_u16.resize(start + cnt, 0);
            let base = page_start(n, p, U16_PAGE_BYTES);
            read_u16_slice_le(
                &out[base..base + cnt * 2],
                &mut self.evac_u16[start..start + cnt],
            );
            p = self.next_page[usize::from(p)];
        }
        // All pages of subsequent segments
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let start = self.evac_u16.len();
                self.evac_u16.resize(start + cnt, 0);
                let base = page_start(n, q, U16_PAGE_BYTES);
                read_u16_slice_le(
                    &out[base..base + cnt * 2],
                    &mut self.evac_u16[start..start + cnt],
                );
                q = self.next_page[usize::from(q)];
            }
        }
        SUM_EVAC_BYTES.fetch_add((self.evac_u16.len() * 2) as u64, Relaxed);
        #[cfg(diag)]
        DIAG_EVAC_NS.fetch_add(te.elapsed().as_nanos() as u64, Relaxed);
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_u16<const FLAT_LONG: bool>(
        &mut self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        mut safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut d = 0usize;
        let mut evacuated = false;
        let mut cur_buf = [0u16; PAGE_CODES];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);

                for &word in &cur_buf[..cnt] {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let extra = usize::from(FLAT_LONG);
                        let end = d + value.len() + extra;
                        if end > n {
                            return false;
                        }
                        if !evacuated && end > safe_top {
                            self.evacuate_u16(
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[d + value.len()] = slots[w][8];
                        }
                        d = end;
                    } else {
                        if d >= n {
                            return false;
                        }
                        if !evacuated && d + INLINE > safe_top {
                            self.evacuate_u16(
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                if evacuated {
                    // Finish all remaining codes directly from contiguous `self.evac_u16`!
                    return self.spell_evac_u16::<FLAT_LONG>(d, slots, widths, long, n, out);
                }
                p = next_p;
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    #[inline(never)]
    fn spell_evac_u16<const FLAT_LONG: bool>(
        &self,
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        for &word in &self.evac_u16 {
            let w = usize::from(word);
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
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // 3. OutTailP12: Zero-RSS `out`-Tail Branchless 12-Bit Packed Tour (4 -> 6 B)
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_p12<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        // Every code must fit in 12 bits (0..=4095); fallback to OutTailU16 if > 4096 codes
        if widths.len() > 4096 {
            return self
                .try_walk_out_u16::<FLAT_LONG>(links, root, bits, slots, widths, long, n, out);
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * P12_PAGE_BYTES > n {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        out.resize(n + INLINE, 0);
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_out_p12(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * P12_PAGE_BYTES;
        let back_top = n - tape_bytes;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let ok = self.spell_out_p12::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
        );
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        if !ok {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let meta_cap = self.next_page.capacity() * 2;
        let evac_cap = self.evac_u16.capacity() * 2 + self.evac_bytes.capacity();
        PEAK_TOUR_CAP.fetch_max(meta_cap + evac_cap, Relaxed);
        PEAK_EVAC_CAP.fetch_max(evac_cap, Relaxed);
        SUM_TAPE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_out_p12(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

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
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                // tlen is always a multiple of QUANTUM = 32 (divisible by 4)
                let base = page_start(n, tpage, P12_PAGE_BYTES) + (tlen / 4) * 6;
                if len == QUANTUM {
                    pack12_quantum32(&mut out[base..base + 48], &batch[lane]);
                } else {
                    let bytes_need = len.div_ceil(4) * 6;
                    pack12_slice(&mut out[base..base + bytes_need], &batch[lane][..len]);
                }
                seg_tail_len[part] = (tlen + len) as u16;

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
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }

    #[cold]
    #[inline(never)]
    fn evacuate_p12(
        &mut self,
        path: &[usize; N],
        cur_idx: usize,
        next_in_cur: u16,
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        n: usize,
        out: &[u8],
    ) {
        #[cfg(diag)]
        let te = std::time::Instant::now();
        self.evac_u16.clear();
        let mut tmp = [0u16; PAGE_CODES];
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, p, P12_PAGE_BYTES);
            unpack12_page(&out[base..base + P12_PAGE_BYTES], cnt, &mut tmp);
            self.evac_u16.extend_from_slice(&tmp[..cnt]);
            p = self.next_page[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, q, P12_PAGE_BYTES);
                unpack12_page(&out[base..base + P12_PAGE_BYTES], cnt, &mut tmp);
                self.evac_u16.extend_from_slice(&tmp[..cnt]);
                q = self.next_page[usize::from(q)];
            }
        }
        // Record packed bytes evacuated
        SUM_EVAC_BYTES.fetch_add(((self.evac_u16.len() * 3) / 2) as u64, Relaxed);
        #[cfg(diag)]
        DIAG_EVAC_NS.fetch_add(te.elapsed().as_nanos() as u64, Relaxed);
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_p12<const FLAT_LONG: bool>(
        &mut self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        mut safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let mut d = 0usize;
        let mut evacuated = false;
        let mut cur_buf = [0u16; PAGE_CODES];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, P12_PAGE_BYTES);
                unpack12_page(&out[base..base + P12_PAGE_BYTES], cnt, &mut cur_buf);

                for &word in &cur_buf[..cnt] {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let extra = usize::from(FLAT_LONG);
                        let end = d + value.len() + extra;
                        if end > n {
                            return false;
                        }
                        if !evacuated && end > safe_top {
                            self.evacuate_p12(
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[d + value.len()] = slots[w][8];
                        }
                        d = end;
                    } else {
                        if d >= n {
                            return false;
                        }
                        if !evacuated && d + INLINE > safe_top {
                            self.evacuate_p12(
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                if evacuated {
                    return self.spell_evac_u16::<FLAT_LONG>(d, slots, widths, long, n, out);
                }
                p = next_p;
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // 4. OutTailFrontier: Frontier-Priority Streaming LIFO Page Recycling
    //    Tests the exact ODE B_max = t* - 1 + (1 - t*)^(1/8) = 0.650.
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_frontier<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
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
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        out.resize(n + INLINE, 0);
        self.next_page.clear();
        self.free_pages.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });

        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let mut seg_state = [0u8; N]; // 0=unstarted, 1=active, 2=done-buffered, 3=spelled
        let mut follower = [N; N];
        let mut owner = [N; LANES];
        let mut state = [0u32; LANES];
        for k in 0..LANES {
            owner[k] = k;
            state[k] = initial[k];
            seg_state[k] = 1;
        }
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next_scan = LANES;
        let mut complete = 0usize;
        let mut taken = 0usize;
        let mut num_pages = 0usize;
        let mut live_pages = 0usize;
        let mut peak_live_pages = 0usize;
        let mut spell_seg = 0usize;
        let mut spelled_segs = 0usize;
        let mut d = 0usize;
        let mut frontier_paused = false;
        let mut cur_buf = [0u16; PAGE_CODES];
        let mask = (1 << bits) - 1;
        let mut bad = false;

        'outer: while complete < N {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    match links.get((x & mask) as usize) {
                        Some(&v) => state[lane] = v,
                        None => {
                            bad = true;
                            break 'outer;
                        }
                    }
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
                    bad = true;
                    break 'outer;
                }
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == PAGE_CODES {
                    let p = if let Some(recycled) = self.free_pages.pop() {
                        self.next_page[usize::from(recycled)] = NONE_PAGE;
                        recycled
                    } else {
                        if num_pages >= max_pages {
                            bad = true;
                            break 'outer;
                        }
                        let new_p = num_pages as u16;
                        // Ensure new page never overlaps already-spelled prefix out[0..d + INLINE]
                        let new_start = page_start(n, new_p, U16_PAGE_BYTES);
                        if new_start < d + INLINE {
                            bad = true;
                            break 'outer;
                        }
                        num_pages += 1;
                        self.next_page.push(NONE_PAGE);
                        new_p
                    };
                    live_pages += 1;
                    peak_live_pages = peak_live_pages.max(live_pages);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                seg_tail_len[part] = (tlen + len) as u16;

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        bad = true;
                        break 'outer;
                    }
                    follower[part] = id;
                    seg_state[part] = 2;
                    complete += 1;

                    // Frontier-priority immediate spelling + LIFO page recycling!
                    if !frontier_paused && part == spell_seg {
                        while spelled_segs < N && seg_state[spell_seg] == 2 {
                            let safe_top = n - num_pages * U16_PAGE_BYTES;
                            // Leave safety headroom so Phase 1 can still allocate without colliding
                            let guard_top = safe_top.saturating_sub(64 * 1024);
                            if d + INLINE > guard_top {
                                frontier_paused = true;
                                break;
                            }
                            let mut p = seg_head[spell_seg];
                            let mut seg_aborted = false;
                            while p != NONE_PAGE {
                                let cnt = if p == seg_tail[spell_seg] {
                                    usize::from(seg_tail_len[spell_seg])
                                } else {
                                    PAGE_CODES
                                };
                                let next_p = self.next_page[usize::from(p)];
                                let pbase = page_start(n, p, U16_PAGE_BYTES);
                                read_u16_slice_le(
                                    &out[pbase..pbase + cnt * 2],
                                    &mut cur_buf[..cnt],
                                );
                                // Check whether spelling this page would cross safe_top before mutating
                                let mut need = 0usize;
                                for &w in &cur_buf[..cnt] {
                                    let wl = widths[usize::from(w)];
                                    need += if wl == LONG {
                                        long_word(&slots[usize::from(w)], long).len()
                                            + usize::from(FLAT_LONG)
                                    } else {
                                        usize::from(wl)
                                    };
                                }
                                if d + need + INLINE > safe_top {
                                    // Keep remaining pages of spell_seg intact for Phase 2!
                                    seg_head[spell_seg] = p;
                                    frontier_paused = true;
                                    seg_aborted = true;
                                    break;
                                }
                                // Safe to recycle `p` right now because its codes are in `cur_buf`!
                                self.free_pages.push(p);
                                live_pages -= 1;
                                for &word in &cur_buf[..cnt] {
                                    let w = usize::from(word);
                                    let wl = widths[w];
                                    if wl == LONG {
                                        let value = long_word(&slots[w], long);
                                        let extra = usize::from(FLAT_LONG);
                                        if d + value.len() + extra > n {
                                            bad = true;
                                            break 'outer;
                                        }
                                        out[d..d + value.len()].copy_from_slice(value);
                                        if FLAT_LONG {
                                            out[d + value.len()] = slots[w][8];
                                        }
                                        d += value.len() + extra;
                                    } else {
                                        if d >= n {
                                            bad = true;
                                            break 'outer;
                                        }
                                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                                        d += usize::from(wl);
                                    }
                                }
                                p = next_p;
                            }
                            if seg_aborted {
                                break;
                            }
                            seg_head[spell_seg] = NONE_PAGE;
                            seg_state[spell_seg] = 3;
                            spelled_segs += 1;
                            spell_seg = follower[spell_seg];
                        }
                    }

                    // Priority assignment: chase `spell_seg` first if unstarted!
                    let assign = if !frontier_paused && spell_seg < N && seg_state[spell_seg] == 0 {
                        Some(spell_seg)
                    } else {
                        while next_scan < N && seg_state[next_scan] != 0 {
                            next_scan += 1;
                        }
                        if next_scan < N {
                            let s = next_scan;
                            next_scan += 1;
                            Some(s)
                        } else {
                            None
                        }
                    };
                    if let Some(s) = assign {
                        seg_state[s] = 1;
                        owner[lane] = s;
                        state[lane] = initial[s];
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }

        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        if bad || taken != m {
            return false;
        }
        let Some(path) = trace_cycle(&follower) else {
            return false;
        };

        // Finish spelling any remaining segments starting at `spelled_segs..N`
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let mut safe_top = n - num_pages * U16_PAGE_BYTES;
        let mut evacuated = false;
        for idx in spelled_segs..N {
            let seg = path[idx];
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);
                for &word in &cur_buf[..cnt] {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let extra = usize::from(FLAT_LONG);
                        let end = d + value.len() + extra;
                        if end > n {
                            return false;
                        }
                        if !evacuated && end > safe_top {
                            self.evacuate_u16(
                                &path,
                                idx,
                                next_p,
                                &seg_head,
                                &seg_tail,
                                &seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[d + value.len()] = slots[w][8];
                        }
                        d = end;
                    } else {
                        if d >= n {
                            return false;
                        }
                        if !evacuated && d + INLINE > safe_top {
                            self.evacuate_u16(
                                &path,
                                idx,
                                next_p,
                                &seg_head,
                                &seg_tail,
                                &seg_tail_len,
                                n,
                                out,
                            );
                            evacuated = true;
                            safe_top = n + INLINE;
                        }
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                if evacuated {
                    let ok = self.spell_evac_u16::<FLAT_LONG>(d, slots, widths, long, n, out);
                    #[cfg(diag)]
                    DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
                    if !ok {
                        return false;
                    }
                    TOURS.fetch_add(1, Relaxed);
                    VISITS.fetch_add(m, Relaxed);
                    let meta_cap = self.next_page.capacity() * 2 + self.free_pages.capacity() * 2;
                    let evac_cap = self.evac_u16.capacity() * 2;
                    PEAK_TOUR_CAP.fetch_max(meta_cap + evac_cap, Relaxed);
                    PEAK_EVAC_CAP.fetch_max(evac_cap, Relaxed);
                    SUM_TAPE_BYTES.fetch_add((num_pages * U16_PAGE_BYTES) as u64, Relaxed);
                    SUM_PEAK_LIVE_BYTES
                        .fetch_add((peak_live_pages * U16_PAGE_BYTES) as u64, Relaxed);
                    return true;
                }
                p = next_p;
            }
        }
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        if d != n {
            return false;
        }
        out.truncate(d);
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let meta_cap = self.next_page.capacity() * 2 + self.free_pages.capacity() * 2;
        let evac_cap = self.evac_u16.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(meta_cap + evac_cap, Relaxed);
        PEAK_EVAC_CAP.fetch_max(evac_cap, Relaxed);
        SUM_TAPE_BYTES.fetch_add((num_pages * U16_PAGE_BYTES) as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add((peak_live_pages * U16_PAGE_BYTES) as u64, Relaxed);
        true
    }

    // -------------------------------------------------------------------------
    // 5. OutTailU16V2: 2 KiB-Retained Hoisted-Check OutTail + Dead-`edges` Evac
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_out_u16_v2<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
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
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_out_u16_v2(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        );
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        if !ok {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let meta_cap = self.next_page.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(meta_cap, Relaxed);
        SUM_TAPE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_out_u16_v2(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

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
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                if len == QUANTUM {
                    write_u16_quantum32(&mut out[base..base + 64], &batch[lane]);
                } else {
                    write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
                }
                seg_tail_len[part] = (tlen + len) as u16;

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
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_to_edges(
        &self,
        cur_rem: &[u16],
        path: &[usize; N],
        cur_idx: usize,
        next_in_cur: u16,
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        n: usize,
        out: &[u8],
        edges_buf: &mut [u32],
    ) -> usize {
        #[cfg(diag)]
        let te = std::time::Instant::now();
        let mut pos = 0usize;
        for &c in cur_rem {
            edges_buf[pos] = u32::from(c);
            pos += 1;
        }
        let mut tmp = [0u16; PAGE_CODES];
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, p, U16_PAGE_BYTES);
            if cnt == PAGE_CODES {
                read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
            } else {
                read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
            }
            for &c in &tmp[..cnt] {
                edges_buf[pos] = u32::from(c);
                pos += 1;
            }
            p = self.next_page[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, q, U16_PAGE_BYTES);
                if cnt == PAGE_CODES {
                    read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut tmp);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut tmp[..cnt]);
                }
                for &c in &tmp[..cnt] {
                    edges_buf[pos] = u32::from(c);
                    pos += 1;
                }
                q = self.next_page[usize::from(q)];
            }
        }
        SUM_EVAC_BYTES.fetch_add((pos * 2) as u64, Relaxed);
        #[cfg(diag)]
        DIAG_EVAC_NS.fetch_add(te.elapsed().as_nanos() as u64, Relaxed);
        pos
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_u16_v2<const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        let mut d = 0usize;
        let mut cur_buf = [0u16; PAGE_CODES];

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if cnt == PAGE_CODES {
                    read_u16_page256(&out[base..base + U16_PAGE_BYTES], &mut cur_buf);
                } else {
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);
                }
                // Hoisted page invariant: d + cnt * INLINE <= safe_top guarantees no short word
                // in this page can reach safe_top or n.
                if d + cnt * INLINE > safe_top {
                    let evac_len = self.evacuate_to_edges(
                        &cur_buf[..cnt],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return spell_evac_u32::<FLAT_LONG>(
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {
                    let w = usize::from(word);
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        let extra = usize::from(FLAT_LONG);
                        let end = d + value.len() + extra;
                        if end > n {
                            return false;
                        }
                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            let evac_len = self.evacuate_to_edges(
                                &cur_buf[wi + 1..cnt],
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                                links,
                            );
                            out[d..d + value.len()].copy_from_slice(value);
                            if FLAT_LONG {
                                out[d + value.len()] = slots[w][8];
                            }
                            return spell_evac_u32::<FLAT_LONG>(
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                            );
                        }
                        out[d..d + value.len()].copy_from_slice(value);
                        if FLAT_LONG {
                            out[d + value.len()] = slots[w][8];
                        }
                        d = end;
                    } else {
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
                p = next_p;
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    // -------------------------------------------------------------------------
    // 6. PoolU16: Single Flat Paged `Vec<u16>` Pool (`512`-code `1 KiB` pages)
    // -------------------------------------------------------------------------
    #[allow(clippy::too_many_arguments)]
    fn try_walk_pool_u16<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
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
        let max_pages = m / POOL_PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) {
            return false;
        }
        #[cfg(diag)]
        let t1 = std::time::Instant::now();
        let need_u16 = max_pages * POOL_PAGE_CODES;
        if self.pool_u16.len() < need_u16 {
            self.pool_u16.resize(need_u16, 0);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_pool_u16(
            links,
            &initial,
            root,
            bits,
            stop,
            max_pages,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        #[cfg(diag)]
        DIAG_PHASE1_NS.fetch_add(t1.elapsed().as_nanos() as u64, Relaxed);
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        #[cfg(diag)]
        let t2 = std::time::Instant::now();
        let ok = self.spell_pool_u16::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            slots,
            widths,
            long,
            n,
            out,
        );
        #[cfg(diag)]
        DIAG_PHASE2_NS.fetch_add(t2.elapsed().as_nanos() as u64, Relaxed);
        if !ok {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(m, Relaxed);
        let pool_cap = self.pool_u16.capacity() * 2 + self.next_page.capacity() * 2;
        PEAK_TOUR_CAP.fetch_max(pool_cap, Relaxed);
        let tape_bytes = num_pages * POOL_PAGE_CODES * 2;
        SUM_TAPE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        SUM_PEAK_LIVE_BYTES.fetch_add(tape_bytes as u64, Relaxed);
        true
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn run_pool_u16(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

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
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == POOL_PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let base = usize::from(tpage) * POOL_PAGE_CODES + tlen;
                self.pool_u16[base..base + len].copy_from_slice(&batch[lane][..len]);
                seg_tail_len[part] = (tlen + len) as u16;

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
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_pool_u16<const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        let mut d = 0usize;
        for &seg in path {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    POOL_PAGE_CODES
                };
                let base = usize::from(p) * POOL_PAGE_CODES;
                for &word in &self.pool_u16[base..base + cnt] {
                    let w = usize::from(word);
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
                p = self.next_page[usize::from(p)];
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}

#[inline(never)]
fn spell_evac_u32<const FLAT_LONG: bool>(
    evac: &[u32],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    for &word in evac {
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
    if d != n {
        return false;
    }
    out.truncate(d);
    true
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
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
