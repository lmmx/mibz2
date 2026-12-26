//! Parallel-scan + L1-tiled fused `spell_settle` + recycled-buffer pool (`10t_par_fused`,
//! feature `par-fused`, investigation `decoder-composition--par-fused-10t`, cost planner rank 1
//! `#3759`).
//!
//! Composes:
//! 1. **Parallel magic scan across all `threads` cores** (including the calling thread as stripe
//!    0), reusing `pooled::find_blocks` with `MAX_BLOCKS` dense-magic bounding every 64 KiB;
//! 2. **Parallel Huffman scan + decode across all `threads` cores** (`threads - 1` background
//!    threads plus the calling thread cooperatively assisting whenever the ordered frontier block
//!    is still in flight);
//! 3. **L1-tiled fused `spell_settle`** (`decode_owned` with `OpenCells::invert_and_unrle_runs`,
//!    avoiding separate RLE1 and CRC passes over cold buffers);
//! 4. **`POOLED_FROM`-guarded shared LIFO recycled worker output buffers** (matching
//!    `StreamDecoder`'s buffer-length preservation so small `< 64 KiB` blocks never shorten a hot
//!    ~900 KiB pooled buffer and `pass1`'s `out.resize` avoids redundant zero-fills, and
//!    avoiding `10t_direct`'s demand-zero page-fault tax on a fresh 839 MB destination);
//! 5. **Targeted condition-variable wakeups** (`front_cv` woken only when the awaited frontier
//!    block lands; `work_cv` woken only when workers are throttled by the window or ready-byte
//!    cap).
//!
//! Every delivered block is verified along the exact stream/block/CRC chain before delivery. On
//! any refusal (false magic on the chain, gap, error, level mismatch, trailing bytes, dense magic
//! cap, or panic), workers halt cleanly and production `StreamDecoder` finishes from the exact
//! delivered byte offset, preserving byte-exact output and identical `Error { kind, block, bit }`
//! without allocating a whole-file contiguous buffer.
#![forbid(unsafe_code)]

use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;

use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::OpenCells;
use crate::parallel::{StreamDecoder, SLOTS_PER_THREAD};
use crate::pooled::{find_blocks, header_level, last_probe, read48};
use crate::{decode_owned, Error, ErrorKind, Kernels, Scratch};

/// Blocks workers may run ahead of the delivering chain frontier, per participating core.
const WINDOW_PER_CORE: usize = 4;
/// Bound speculative candidate metadata even on adversarial dense false magics (~512 KiB).
const MAX_BLOCKS: usize = 65_536;
/// Minimum row/byte size eligible for shared LIFO output buffer recycling (matches
/// `parallel::POOLED_FROM` so tiny runt blocks never truncate hot ~900 KiB buffers).
const POOLED_FROM: usize = 64 << 10;
/// Maximum capacity retained in the recycled buffer pool (prevents run-heavy 46 MB blocks from
/// staying resident in `free`).
const MAX_POOLED_CAP: usize = 4 << 20;
/// Soft cap on unread decoded bytes waiting in `results` before throttling new claims above the
/// concurrency floor (keeps L3 footprint bounded and prevents OOM on high-expansion run bombs).
const READY_BYTE_CAP: usize = 32 << 20;

/// Diagnostic counters from one `par_fused` decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub blocks_delivered: u64,
    pub main_decoded: u64,
    pub worker_decoded: u64,
    pub pool_hits: u64,
    pub pool_misses: u64,
    pub small_blocks: u64,
    pub fallback: bool,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
struct Counters {
    thread_spawns: u64,
    locks_claim: u64,
    locks_take_buf: u64,
    locks_take_buf_small: u64,
    locks_publish: u64,
    locks_try_take: u64,
    locks_recycle: u64,
    locks_wait_for: u64,
    locks_halt: u64,
    work_notify_one: u64,
    work_notify_all: u64,
    worker_waits: u64,
    worker_wasted_wakes: u64,
    front_waits: u64,
    front_notify_one: u64,
    peak_ready_bytes: usize,
    peak_free_len: usize,
    alloc_bytes_on_miss: u64,
    skipped_false_magic: u64,
}

#[cfg(test)]
impl Counters {
    fn locks_total(&self) -> u64 {
        self.locks_claim
            + self.locks_take_buf
            + self.locks_take_buf_small
            + self.locks_publish
            + self.locks_try_take
            + self.locks_recycle
            + self.locks_wait_for
            + self.locks_halt
    }
}

/// A decoded candidate ready for ordered chain verification and delivery.
struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

/// Per-thread reusable decode scratch (zero cross-thread sharing).
#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
}

/// Candidate positions and levels published once after the parallel magic scan completes.
struct Meta {
    cands: Vec<u64>,
    levels: Vec<u32>,
}

/// Single-use startup coordination for fusing the parallel magic scan onto the decode worker team.
struct ScanState {
    last: usize,
    width: usize,
    active: usize,
    extra: Vec<u64>,
    parts: Vec<Option<Option<Vec<u64>>>>,
    arrived: usize,
    failed: bool,
}

#[cfg(test)]
thread_local! {
    static TEST_LAST_COUNTERS: std::cell::Cell<Option<(Stats, Counters)>> = const { std::cell::Cell::new(None) };
}

/// Scan one stride-4 stripe `[i * width, min(stop, last))`, checking `MAX_BLOCKS` and `stop` every
/// 64 KiB so hostile dense magics and early drops abort promptly.
fn scan_stripe(
    data: &[u8],
    last: usize,
    width: usize,
    i: usize,
    stop: Option<&AtomicBool>,
) -> Option<Vec<u64>> {
    let mut v = Vec::new();
    let mut start = i * width;
    let end_limit = (start + width).min(last);
    while start < end_limit {
        if let Some(s) = stop {
            if s.load(Ordering::Relaxed) {
                return None;
            }
        }
        let end = (start + (64 << 10)).min(end_limit);
        find_blocks(data, start, end, &mut v);
        if v.len() > MAX_BLOCKS {
            return None;
        }
        start = end;
    }
    Some(v)
}

/// Merge per-stripe candidate vectors in stripe order, enforce `MAX_BLOCKS`, merge `extra`,
/// and derive block levels.
fn build_meta(
    parts: Vec<Option<Option<Vec<u64>>>>,
    extra: &[u64],
    bytes: &[u8],
) -> Option<Meta> {
    let mut cands = Vec::new();
    for slot in parts {
        let part = slot??;
        if cands.len() + part.len() > MAX_BLOCKS {
            return None;
        }
        cands.extend(part);
    }
    if !extra.is_empty() {
        cands.extend_from_slice(extra);
        cands.sort_unstable();
        cands.dedup();
        if cands.len() > MAX_BLOCKS {
            return None;
        }
    }
    let mut last = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(bytes, c) {
                last = Some(l);
            }
            last.unwrap_or(9)
        })
        .collect();
    Some(Meta { cands, levels })
}

/// Parallel stride-4 magic scan across `cores` threads (kept for direct callers).
#[allow(dead_code)]
pub(crate) fn candidates(data: &[u8], cores: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    if last == 0 {
        return Some(Vec::new());
    }
    let cores = cores.max(1);
    let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
    let active = last.div_ceil(width).clamp(1, cores);
    if active == 1 {
        return scan_stripe(data, last, width, 0, None);
    }
    std::thread::scope(|scope| {
        let mut parts = Vec::with_capacity(active - 1);
        for i in 1..active {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan_stripe(data, last, width, i, None))
                    .ok()?,
            );
        }
        let mut bits = scan_stripe(data, last, width, 0, None)?;
        for h in parts {
            let part = h.join().ok()??;
            if bits.len() + part.len() > MAX_BLOCKS {
                return None;
            }
            bits.extend(part);
        }
        Some(bits)
    })
}

/// Match `stream::Scanner`'s 64 MiB compressed-block limit even on padded Huffman tables.
#[inline]
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = ((bit / 8) as usize).saturating_add(64 << 20);
    &data[..until.min(data.len())]
}

/// Decode one candidate block with `OpenCells` L1-tiled fused `spell_settle` into a recycled
/// output buffer (`take_buf`). Returns `None` on any decode error, overrun, or caught panic.
fn decode_candidate(
    data: &[u8],
    bit: u64,
    level: u32,
    k: Kernels,
    dec: &mut Decoder,
    take_buf: impl FnOnce(usize) -> Vec<u8>,
) -> Option<Done> {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let mut br = Bits::at(item_window(data, bit), bit);
        let item = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut dec.syms),
            &mut dec.scan,
        );
        if br.overran() {
            if let Ok((CompactItem::Block(b), _)) = item {
                dec.syms = b.syms;
            } else if let Ok((CompactItem::End(_), Some(s))) | Err((_, s)) = item {
                dec.syms = s;
            }
            return None;
        }
        let end = br.bit_pos();
        let mut b = match item {
            Ok((CompactItem::Block(b), _)) => b,
            Ok((CompactItem::End(_), s)) => {
                if let Some(s) = s {
                    dec.syms = s;
                }
                return None;
            }
            Err((_, s)) => {
                dec.syms = s;
                return None;
            }
        };
        let crc = b.crc;
        let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
            dec.syms = s;
            take_buf(n)
        });
        if dec.syms.bytes.capacity() == 0 {
            dec.syms = mem::take(&mut b.syms);
        }
        bytes.ok().map(|bytes| Done {
            end,
            level,
            bytes,
            crc,
        })
    }));
    res.unwrap_or_else(|_| {
        dec.scratch = Scratch::default();
        dec.scan = ScanScratch::default();
        dec.syms = SymBuf::default();
        None
    })
}

struct State {
    /// Next candidate index not yet claimed by any thread.
    next: usize,
    /// Ordered chain frontier: every candidate `< base` has been delivered or skipped.
    base: usize,
    /// Per-candidate published result (`None` = not yet finished, `Some(None)` = failed).
    results: Vec<Option<Option<Done>>>,
    /// Sum of `bytes.len()` currently held in `results`.
    ready_bytes: usize,
    /// Shared LIFO pool of hot recycled output buffers (`len >= POOLED_FROM`, `cap <= MAX_POOLED_CAP`).
    free: Vec<Vec<u8>>,
    /// Candidate index the calling thread is blocked waiting for on `front_cv`, if any.
    wait_for: Option<usize>,
    /// Number of background workers currently parked on `work_cv`.
    workers_waiting: usize,
    /// Number of `work_cv` wakeups dispatched that have not yet reacquired `state`.
    wakes_in_flight: usize,
    stats: Stats,
    #[cfg(test)]
    counters: Counters,
}

struct Pool<D> {
    data: D,
    meta: OnceLock<Option<Meta>>,
    scan_last: usize,
    scan_width: usize,
    scan_active: usize,
    scan_state: Mutex<ScanState>,
    scan_cv: Condvar,
    window: usize,
    floor: usize,
    free_cap: usize,
    stop: AtomicBool,
    state: Mutex<State>,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken when `workers_waiting > 0` and slots open (cascade `notify_one`) or `stop` is set.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    fn new(data: D, cores: usize, extra: &[u64]) -> Option<Self> {
        let cores = cores.max(1);
        let bytes = data.as_ref();
        (bytes.len() as u64).checked_mul(8)?;
        let last = last_probe(bytes.len());
        let window = (WINDOW_PER_CORE * cores).max(4);
        let floor = (cores + 4).min(window);
        let free_cap = window;
        let meta = OnceLock::new();
        let (scan_width, scan_active, initial_results_len, parts_len) = if last == 0 {
            let m = build_meta(vec![Some(Some(Vec::new()))], extra, bytes)?;
            let n = m.cands.len();
            let _ = meta.set(Some(m));
            (0, 0, n, 0)
        } else {
            let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
            let active = last.div_ceil(width).clamp(1, cores);
            (width, active, 0, active)
        };
        Some(Pool {
            data,
            meta,
            scan_last: last,
            scan_width,
            scan_active,
            scan_state: Mutex::new(ScanState {
                last,
                width: scan_width,
                active: scan_active,
                extra: extra.to_vec(),
                parts: (0..parts_len).map(|_| None).collect(),
                arrived: 0,
                failed: false,
            }),
            scan_cv: Condvar::new(),
            window,
            floor,
            free_cap,
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                next: 0,
                base: 0,
                results: (0..initial_results_len).map(|_| None).collect(),
                ready_bytes: 0,
                free: Vec::with_capacity(free_cap),
                wait_for: None,
                workers_waiting: 0,
                wakes_in_flight: 0,
                stats: Stats::default(),
                #[cfg(test)]
                counters: Counters::default(),
            }),
            front_cv: Condvar::new(),
            work_cv: Condvar::new(),
        })
    }

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[inline]
    fn lock_scan(&self) -> MutexGuard<'_, ScanState> {
        self.scan_state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Run stripe `stripe_id` (if `< scan_active`) and publish `meta` when the last stripe lands.
    fn finish_scan_stripe(&self, stripe_id: usize) {
        if stripe_id >= self.scan_active || self.meta.get().is_some() {
            return;
        }
        let part = scan_stripe(
            self.data.as_ref(),
            self.scan_last,
            self.scan_width,
            stripe_id,
            Some(&self.stop),
        );
        let mut sc = self.lock_scan();
        if sc.failed || self.meta.get().is_some() {
            return;
        }
        if part.is_none() {
            sc.failed = true;
            self.stop.store(true, Ordering::Release);
            let _ = self.meta.set(None);
            drop(sc);
            self.scan_cv.notify_all();
            self.front_cv.notify_all();
            self.work_cv.notify_all();
            return;
        }
        sc.parts[stripe_id] = Some(part);
        sc.arrived += 1;
        if sc.arrived == sc.active {
            let parts = mem::take(&mut sc.parts);
            let extra = mem::take(&mut sc.extra);
            let _ = (sc.last, sc.width);
            let built = build_meta(parts, &extra, self.data.as_ref());
            if let Some(m) = built {
                let n = m.cands.len();
                let mut st = self.lock();
                st.results = (0..n).map(|_| None).collect();
                drop(st);
                let _ = self.meta.set(Some(m));
            } else {
                sc.failed = true;
                self.stop.store(true, Ordering::Release);
                let _ = self.meta.set(None);
            }
            drop(sc);
            self.scan_cv.notify_all();
            if self.stop.load(Ordering::Acquire) {
                self.front_cv.notify_all();
                self.work_cv.notify_all();
            }
        }
    }

    /// Wait until the parallel magic scan completes (or `stop` is set). Returns `None` on
    /// refusal, dense-magic overflow, or halt.
    fn wait_meta(&self) -> Option<&Meta> {
        if let Some(m) = self.meta.get() {
            return if self.stop.load(Ordering::Acquire) {
                None
            } else {
                m.as_ref()
            };
        }
        let mut sc = self.lock_scan();
        while self.meta.get().is_none() && !self.stop.load(Ordering::Acquire) && !sc.failed {
            sc = self.scan_cv.wait(sc).unwrap_or_else(|e| e.into_inner());
        }
        if self.stop.load(Ordering::Acquire) || sc.failed {
            None
        } else {
            self.meta.get().and_then(|o| o.as_ref())
        }
    }

    #[inline]
    fn can_claim(&self, meta: &Meta, st: &State) -> bool {
        if st.next >= meta.cands.len() {
            return false;
        }
        let ahead = st.next.saturating_sub(st.base);
        if ahead >= self.window {
            return false;
        }
        ahead < self.floor || st.ready_bytes < READY_BYTE_CAP
    }

    /// Background worker: claim the next eligible candidate, sleeping on `work_cv` if throttled.
    /// Uses cascade `notify_one()` so opening `k` slots wakes `min(k, waiting)` workers instead
    /// of thundering-herding every sleeping thread.
    fn claim_work_blocking(&self, meta: &Meta) -> Option<usize> {
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_claim += 1;
        }
        let mut woke_from_wait = false;
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if st.next >= meta.cands.len() {
                return None;
            }
            if self.can_claim(meta, &st) {
                let i = st.next;
                st.next += 1;
                let cascade = woke_from_wait
                    && st.workers_waiting > st.wakes_in_flight
                    && self.can_claim(meta, &st);
                if cascade {
                    st.wakes_in_flight += 1;
                    #[cfg(test)]
                    {
                        st.counters.work_notify_one += 1;
                    }
                }
                drop(st);
                if cascade {
                    self.work_cv.notify_one();
                }
                return Some(i);
            }
            #[cfg(test)]
            if woke_from_wait {
                st.counters.worker_wasted_wakes += 1;
            }
            #[cfg(test)]
            {
                st.counters.worker_waits += 1;
            }
            woke_from_wait = true;
            st.workers_waiting += 1;
            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
            st.wakes_in_flight = st
                .wakes_in_flight
                .saturating_sub(1)
                .min(st.workers_waiting);
        }
    }

    /// Calling thread: claim one candidate without blocking if any is eligible.
    fn try_claim_work(&self, meta: &Meta) -> Option<usize> {
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_claim += 1;
        }
        if st.next < st.base {
            st.next = st.base;
        }
        if self.can_claim(meta, &st) {
            let i = st.next;
            st.next += 1;
            Some(i)
        } else {
            None
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Blocks `< POOLED_FROM` use a fresh small buffer with zero mutex acquisitions (counted
    /// locally in `small_blocks` and folded into `stats` on `publish`).
    fn take_buf(&self, n: usize, small_blocks: &mut u64) -> Vec<u8> {
        if n < POOLED_FROM {
            *small_blocks += 1;
            return Vec::new();
        }
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_take_buf += 1;
        }
        match st.free.pop() {
            Some(mut v) => {
                st.stats.pool_hits += 1;
                drop(st);
                let want = n + 16;
                if v.capacity() < want {
                    v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                }
                v
            }
            None => {
                st.stats.pool_misses += 1;
                let cap = n + n / 16 + 64;
                #[cfg(test)]
                {
                    st.counters.alloc_bytes_on_miss += cap as u64;
                }
                drop(st);
                Vec::with_capacity(cap)
            }
        }
    }

    #[inline]
    fn recycle_eligible(v: &Vec<u8>) -> bool {
        v.len() >= POOLED_FROM && v.capacity() >= POOLED_FROM && v.capacity() <= MAX_POOLED_CAP
    }

    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>) {
        if Self::recycle_eligible(&v) && st.free.len() < self.free_cap {
            st.free.push(v);
            #[cfg(test)]
            if st.free.len() > st.counters.peak_free_len {
                st.counters.peak_free_len = st.free.len();
            }
        }
    }

    fn recycle(&self, v: Vec<u8>) {
        if !Self::recycle_eligible(&v) {
            return;
        }
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_recycle += 1;
        }
        self.recycle_locked(&mut st, v);
    }

    /// Publish candidate `i`'s result, folding worker-local `small_blocks` and waking `front_cv`
    /// only if the calling thread waits on `i`.
    fn publish(&self, i: usize, res: Option<Done>, from_main: bool, small_blocks: &mut u64) {
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_publish += 1;
        }
        if *small_blocks > 0 {
            st.stats.small_blocks += *small_blocks;
            *small_blocks = 0;
        }
        if from_main {
            st.stats.main_decoded += 1;
        } else {
            st.stats.worker_decoded += 1;
        }
        let wake_front = if i >= st.base {
            if let Some(ref d) = res {
                st.ready_bytes = st.ready_bytes.saturating_add(d.bytes.len());
                #[cfg(test)]
                if st.ready_bytes > st.counters.peak_ready_bytes {
                    st.counters.peak_ready_bytes = st.ready_bytes;
                }
            }
            st.results[i] = Some(res);
            st.wait_for == Some(i)
        } else {
            if let Some(d) = res {
                self.recycle_locked(&mut st, d.bytes);
            }
            false
        };
        #[cfg(test)]
        if wake_front {
            st.counters.front_notify_one += 1;
        }
        drop(st);
        if wake_front {
            self.front_cv.notify_one();
        }
    }

    /// Fused buffer-recycle + advance `base` to `i` (discarding and recycling any skipped
    /// false-magic results in `base..i`) + take `results[i]` in a single mutex acquisition.
    /// Wakes `work_cv` only when a worker can actually claim (or when all candidates are done).
    fn try_take_with_recycle(
        &self,
        meta: &Meta,
        i: usize,
        recycle: Option<Vec<u8>>,
    ) -> Option<Option<Done>> {
        let recycle = recycle.filter(Self::recycle_eligible);
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_try_take += 1;
        }
        if let Some(v) = recycle {
            self.recycle_locked(&mut st, v);
        }
        let mut skipped = 0usize;
        if st.base < i {
            let old = st.base;
            skipped = i - old;
            #[cfg(test)]
            {
                st.counters.skipped_false_magic += skipped as u64;
            }
            for j in old..i {
                if let Some(Some(d)) = st.results[j].take() {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                    self.recycle_locked(&mut st, d.bytes);
                }
            }
            st.base = i;
            if st.next < i {
                st.next = i;
            }
        }
        let taken = st.results[i].take();
        if let Some(ref inner) = taken {
            if let Some(ref d) = inner {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
            }
            // Advance base past this delivered block so the window opens immediately.
            st.base = i + 1;
            if st.next < st.base {
                st.next = st.base;
            }
        }
        let unwoken = st.workers_waiting > st.wakes_in_flight;
        let wake_all = unwoken && (skipped > 1 || st.next >= meta.cands.len());
        let wake_one = !wake_all && unwoken && self.can_claim(meta, &st);
        if wake_all {
            st.wakes_in_flight = st.workers_waiting;
            #[cfg(test)]
            {
                st.counters.work_notify_all += 1;
            }
        } else if wake_one {
            st.wakes_in_flight += 1;
            #[cfg(test)]
            {
                st.counters.work_notify_one += 1;
            }
        }
        drop(st);
        if wake_all {
            self.work_cv.notify_all();
        } else if wake_one {
            self.work_cv.notify_one();
        }
        taken
    }

    /// Park the calling thread until candidate `i` is published (or `stop` is set).
    fn wait_for(&self, i: usize) {
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.counters.locks_wait_for += 1;
        }
        if st.results[i].is_some() || self.stop.load(Ordering::Acquire) {
            return;
        }
        st.wait_for = Some(i);
        while st.results[i].is_none() && !self.stop.load(Ordering::Acquire) {
            #[cfg(test)]
            {
                st.counters.front_waits += 1;
            }
            st = self.front_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.wait_for = None;
    }

    /// Single-spawn worker entry point: participate in the magic scan stripe if `< scan_active`,
    /// wait for published `Meta`, then immediately decode blocks on the same OS thread.
    fn worker_entry(&self, stripe_id: usize, k: Kernels) {
        self.finish_scan_stripe(stripe_id);
        let Some(meta) = self.wait_meta() else {
            return;
        };
        let mut dec = Decoder::default();
        let data = self.data.as_ref();
        while let Some(i) = self.claim_work_blocking(meta) {
            let mut small = 0u64;
            let res = decode_candidate(data, meta.cands[i], meta.levels[i], k, &mut dec, |n| {
                self.take_buf(n, &mut small)
            });
            self.publish(i, res, false, &mut small);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        {
            let mut sc = self.lock_scan();
            sc.failed = true;
            drop(sc);
            self.scan_cv.notify_all();
        }
        let mut st = self.lock();
        if st.workers_waiting > 0 {
            st.wakes_in_flight = st.workers_waiting;
            #[cfg(test)]
            {
                st.counters.work_notify_all += 1;
            }
        }
        #[cfg(test)]
        {
            st.counters.locks_halt += 1;
        }
        drop(st);
        self.front_cv.notify_all();
        self.work_cv.notify_all();
    }
}

/// Exact stream/block chain walker (mirrors `pooled::Walk`, non-blocking so the calling thread
/// can assist with decoding whenever the next frontier block is still in flight).
#[derive(Default)]
struct Walk {
    bit: u64,
    started: bool,
    stream: Option<(u32, u32)>,
}

enum NextStep {
    Done(Done),
    Eof,
    Waiting(usize),
    Fallback,
}

impl Walk {
    fn try_next<D: AsRef<[u8]>>(
        &mut self,
        pool: &Pool<D>,
        meta: &Meta,
        recycle: &mut Option<Vec<u8>>,
    ) -> NextStep {
        let data = pool.data.as_ref();
        let len_bits = (data.len() as u64) * 8;
        loop {
            let Some((level, combined)) = self.stream else {
                let at = (self.bit / 8) as usize;
                if at == data.len() && self.started {
                    return NextStep::Eof;
                }
                let level = match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                    _ => return NextStep::Fallback,
                };
                self.started = true;
                self.bit += 32;
                self.stream = Some((level, 0));
                continue;
            };
            match read48(data, self.bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, self.bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits {
                        return NextStep::Fallback;
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return NextStep::Fallback,
                    }
                    self.bit = br.bit_pos().div_ceil(8) * 8;
                    self.stream = None;
                }
                Some(BLOCK_MAGIC) => {
                    let Ok(i) = meta.cands.binary_search(&self.bit) else {
                        return NextStep::Fallback;
                    };
                    let Some(ready) = pool.try_take_with_recycle(meta, i, recycle.take()) else {
                        return NextStep::Waiting(i);
                    };
                    let Some(done) = ready else {
                        return NextStep::Fallback;
                    };
                    if done.level != level {
                        pool.recycle(done.bytes);
                        return NextStep::Fallback;
                    }
                    self.stream = Some((level, combined.rotate_left(1) ^ done.crc));
                    self.bit = done.end;
                    return NextStep::Done(done);
                }
                _ => return NextStep::Fallback,
            }
        }
    }
}

/// Streaming production fallback from `skip` already-delivered bytes onward (no full-output
/// contiguous allocation). Guarantees identical bytes and exact `Error { kind, block, bit }`.
fn stream_fallback(
    data: &[u8],
    threads: usize,
    k: Kernels,
    mut skip: u64,
    mut sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    let dec = StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), k);
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let res = loop {
            match dec.read_block(spent) {
                Ok(Some(block)) => {
                    let len = block.len() as u64;
                    if skip >= len {
                        skip -= len;
                    } else if skip > 0 {
                        sink(&block[skip as usize..]);
                        skip = 0;
                    } else {
                        sink(&block);
                    }
                    spent = block;
                }
                Ok(None) => {
                    if skip > 0 {
                        break Err(Error {
                            kind: ErrorKind::Internal(
                                "stream fallback ended before delivered prefix".into(),
                            ),
                            block: None,
                            bit: None,
                        });
                    }
                    break Ok(());
                }
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        res
    })
}

/// Decode `data` in parallel across `threads` cores (including the calling thread), combining
/// parallel `magic_scan` + `huffman_scan` with `OpenCells` L1-tiled fused `spell_settle` and
/// `POOLED_FROM`-guarded LIFO recycled buffers, delivering each verified block in order to `sink`.
///
/// Exact output and malformed-input errors match production `StreamDecoder` / `decode_parallel`.
pub fn decode_into(data: &[u8], threads: usize, sink: impl FnMut(&[u8])) -> Result<(), Error> {
    decode_into_with_stats(data, threads, sink).map(|_| ())
}

/// [`decode_into`] returning diagnostic counters (`Stats`).
pub fn decode_into_with_stats(
    data: &[u8],
    threads: usize,
    sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    decode_into_inner(data, threads, Kernels::detect(), &[], sink)
}

/// [`decode_into_with_stats`] with explicit `Kernels` (e.g., `Kernels::scalar()`).
pub fn decode_into_with_kernels(
    data: &[u8],
    threads: usize,
    k: Kernels,
    sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    decode_into_inner(data, threads, k, &[], sink)
}

fn decode_into_inner(
    data: &[u8],
    threads: usize,
    k: Kernels,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    let cores = threads.max(1);
    let Some(pool) = Pool::new(data, cores, extra) else {
        stream_fallback(data, threads, k, 0, sink)?;
        return Ok(Stats {
            fallback: true,
            ..Stats::default()
        });
    };
    let mut delivered = 0u64;
    let mut blocks_delivered = 0u64;
    let pool_ref = &pool;
    let bg = cores.saturating_sub(1);
    let ok = std::thread::scope(|s| {
        struct Halt<'p, 'a>(&'p Pool<&'a [u8]>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(pool_ref);
        for idx in 1..=bg {
            #[cfg(test)]
            {
                pool_ref.lock().counters.thread_spawns += 1;
            }
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker_entry(idx, k))
                .is_err()
            {
                pool_ref.halt();
                return false;
            }
        }
        pool_ref.finish_scan_stripe(0);
        let Some(meta) = pool_ref.wait_meta() else {
            return false;
        };
        let mut walk = Walk::default();
        let mut dec = Decoder::default();
        let mut pending_recycle: Option<Vec<u8>> = None;
        loop {
            match walk.try_next(pool_ref, meta, &mut pending_recycle) {
                NextStep::Done(done) => {
                    delivered += done.bytes.len() as u64;
                    blocks_delivered += 1;
                    sink(&done.bytes);
                    pending_recycle = Some(done.bytes);
                }
                NextStep::Eof => return true,
                NextStep::Fallback => return false,
                NextStep::Waiting(need_i) => {
                    if let Some(j) = pool_ref.try_claim_work(meta) {
                        let mut small = 0u64;
                        let res = decode_candidate(
                            data,
                            meta.cands[j],
                            meta.levels[j],
                            k,
                            &mut dec,
                            |n| pool_ref.take_buf(n, &mut small),
                        );
                        pool_ref.publish(j, res, true, &mut small);
                    } else {
                        pool_ref.wait_for(need_i);
                    }
                }
            }
        }
    });
    let (mut stats, _counters) = {
        let st = pool.lock();
        #[cfg(test)]
        {
            (st.stats, st.counters)
        }
        #[cfg(not(test))]
        {
            (st.stats, ())
        }
    };
    stats.blocks_delivered = blocks_delivered;
    #[cfg(test)]
    TEST_LAST_COUNTERS.with(|c| c.set(Some((stats, _counters))));
    if ok {
        Ok(stats)
    } else {
        stats.fallback = true;
        stream_fallback(data, threads, k, delivered, sink)?;
        Ok(stats)
    }
}

/// Lending pull-based reader backing `BzReader::parallel_in_memory` under feature `par-fused`.
/// Spawns `workers` background threads once (fusing magic scan + decode onto the same team) and
/// lets the calling thread cooperatively decode on `next()` whenever the frontier block is in
/// flight (`workers + 1` active cores total — e.g. 9 background + calling thread = 10 cores on a
/// 10-core machine).
pub(crate) struct Lent<D: AsRef<[u8]> + Send + Sync + 'static> {
    data: D,
    pool: Option<Arc<Pool<D>>>,
    workers: Vec<JoinHandle<()>>,
    walk: Walk,
    decoder: Decoder,
    kernels: Kernels,
    cur: Option<Done>,
    delivered: u64,
    fell_back: bool,
}

impl<D: AsRef<[u8]> + Clone + Send + Sync + 'static> Lent<D> {
    pub(crate) fn new(data: D, workers: usize) -> Self {
        let k = Kernels::detect();
        let total_cores = workers.saturating_add(1);
        let Some(pool) = Pool::new(data.clone(), total_cores, &[]) else {
            return Lent {
                data,
                pool: None,
                workers: Vec::new(),
                walk: Walk::default(),
                decoder: Decoder::default(),
                kernels: k,
                cur: None,
                delivered: 0,
                fell_back: true,
            };
        };
        let pool = Arc::new(pool);
        let mut handles = Vec::with_capacity(workers);
        let mut spawn_ok = true;
        for idx in 1..=workers {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker_entry(idx, k)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    break;
                }
            }
        }
        let meta_ok = if spawn_ok {
            pool.finish_scan_stripe(0);
            pool.wait_meta().is_some()
        } else {
            false
        };
        let mut lent = Lent {
            data,
            pool: Some(pool),
            workers: handles,
            walk: Walk::default(),
            decoder: Decoder::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: !spawn_ok || !meta_ok,
        };
        if lent.fell_back {
            lent.stop();
        }
        lent
    }

    pub(crate) fn data(&self) -> &D {
        &self.data
    }

    pub(crate) fn cur(&self) -> &[u8] {
        self.cur.as_ref().map_or(&[], |d| &d.bytes)
    }

    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>, u64> {
        let mut pending_recycle = self.cur.take().map(|d| d.bytes);
        if self.fell_back {
            return Err(self.delivered);
        }
        let Some(pool) = self.pool.as_ref() else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let Some(meta) = pool.meta.get().and_then(|o| o.as_ref()) else {
            self.fell_back = true;
            self.stop();
            return Err(self.delivered);
        };
        let k = self.kernels;
        loop {
            match self.walk.try_next(pool, meta, &mut pending_recycle) {
                NextStep::Done(d) => {
                    self.delivered += d.bytes.len() as u64;
                    return Ok(Some(&self.cur.insert(d).bytes));
                }
                NextStep::Eof => {
                    drop(pending_recycle);
                    self.stop();
                    return Ok(None);
                }
                NextStep::Fallback => {
                    drop(pending_recycle);
                    self.fell_back = true;
                    self.stop();
                    return Err(self.delivered);
                }
                NextStep::Waiting(need_i) => {
                    if let Some(j) = pool.try_claim_work(meta) {
                        let mut small = 0u64;
                        let res = decode_candidate(
                            pool.data.as_ref(),
                            meta.cands[j],
                            meta.levels[j],
                            k,
                            &mut self.decoder,
                            |n| pool.take_buf(n, &mut small),
                        );
                        pool.publish(j, res, true, &mut small);
                    } else {
                        pool.wait_for(need_i);
                    }
                }
            }
        }
    }

    fn stop(&mut self) {
        if let Some(ref pool) = self.pool {
            pool.halt();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        if let Some(ref pool) = self.pool {
            let mut st = pool.lock();
            st.free = Vec::new();
            st.results.iter_mut().for_each(|r| *r = None);
            st.ready_bytes = 0;
        }
    }
}

impl<D: AsRef<[u8]> + Send + Sync + 'static> Drop for Lent<D> {
    fn drop(&mut self) {
        if let Some(ref pool) = self.pool {
            pool.halt();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        if let Some(ref pool) = self.pool {
            let mut st = pool.lock();
            st.free = Vec::new();
            st.results.iter_mut().for_each(|r| *r = None);
            st.ready_bytes = 0;
        }
    }
}

#[cfg(all(test, not(miri)))]
mod tests {
    use super::*;
    use std::io::{BufRead, Read};

    fn compress(raw: &[u8], level: &str) -> Vec<u8> {
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", level])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = raw.to_vec();
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let enc = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        enc
    }

    fn make_text(n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        let mut i = 0u32;
        while out.len() < n {
            out.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{}\",\"v\":{},\"s\":\"alpha beta gamma {}\"}}\n",
                    i,
                    i.wrapping_mul(2_654_435_761) % 977,
                    i % 37
                )
                .as_bytes(),
            );
            i += 1;
        }
        out.truncate(n);
        out
    }

    fn make_noise(n: usize) -> Vec<u8> {
        let mut s = 0x517c_c1b7_2722_0a95u64;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s as u8
            })
            .collect()
    }

    #[test]
    fn exact_single_and_multistream_across_thread_counts() {
        let a = make_text(350_000);
        let b = make_noise(210_000);
        let mut run_heavy = make_text(80_000);
        run_heavy.extend(vec![b'Z'; 120_000]);
        let mut enc = compress(&a, "-1");
        enc.extend(compress(&[], "-9"));
        enc.extend(compress(&b, "-2"));
        enc.extend(compress(&run_heavy, "-1"));
        let want = [a, b, run_heavy].concat();

        for k in [Kernels::detect(), Kernels::scalar()] {
            for t in [1, 2, 4, 8] {
                let mut out = Vec::new();
                let stats = decode_into_with_kernels(&enc, t, k, |blk| out.extend_from_slice(blk))
                    .expect("decode succeeds");
                assert!(!stats.fallback, "threads={t} k={k:?}");
                assert_eq!(out, want, "threads={t} k={k:?}");
                assert!(stats.blocks_delivered >= 5);
            }
        }
    }

    #[test]
    fn empty_streams_succeed_without_fallback() {
        let empty = compress(&[], "-9");
        for enc in [empty.clone(), empty.repeat(4)] {
            for t in [1, 2, 4] {
                let mut out = Vec::new();
                let stats = decode_into_with_stats(&enc, t, |b| out.extend_from_slice(b)).unwrap();
                assert!(!stats.fallback);
                assert!(out.is_empty());
            }
        }
    }

    #[test]
    fn false_magics_and_runt_blocks_preserve_exactness_and_pooling() {
        // Mix large Open blocks (>64 KiB) with tiny runt blocks (<64 KiB) + injected false magics.
        let big = make_text(420_000);
        let tiny = b"tiny runt block".to_vec();
        let mut enc = compress(&big, "-1");
        enc.extend(compress(&tiny, "-1"));
        enc.extend(compress(&big, "-1"));
        let want = [big.clone(), tiny, big].concat();
        let extra: Vec<u64> = (0..(enc.len() as u64) * 8).step_by(97).collect();
        for t in [1, 2, 4] {
            let mut out = Vec::new();
            let stats = decode_into_inner(&enc, t, Kernels::detect(), &extra, |b| {
                out.extend_from_slice(b)
            })
            .unwrap();
            assert!(!stats.fallback, "threads={t}");
            assert_eq!(out, want, "threads={t}");
            assert!(stats.small_blocks >= 1, "runt block took small path");
            assert!(stats.pool_hits >= 1, "large blocks reused pooled buffer");
        }
    }

    #[test]
    fn malformed_and_truncated_parity_matches_production() {
        let raw = make_text(250_000);
        let enc = compress(&raw, "-1");
        let mut cases: Vec<Vec<u8>> =
            vec![vec![], b"XYZ".to_vec(), b"BZh".to_vec(), b"BZh9".to_vec()];
        for end in [
            1,
            4,
            9,
            10,
            enc.len() / 3,
            enc.len() / 2,
            enc.len() - 7,
            enc.len() - 1,
        ] {
            cases.push(enc[..end].to_vec());
        }
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"junk");
        cases.push(trailing);
        let mut trailing_hdr = enc.clone();
        trailing_hdr.extend_from_slice(b"BZh");
        cases.push(trailing_hdr);
        for i in 0..32 {
            let mut bad = enc.clone();
            let pos = (i * 311 + 13) % bad.len();
            bad[pos] ^= 1 << (i % 8);
            cases.push(bad);
        }
        for (idx, data) in cases.iter().enumerate() {
            let want = crate::decode_parallel(data, 4);
            for t in [1, 2, 4] {
                let mut out = Vec::new();
                let got = decode_into(data, t, |b| out.extend_from_slice(b)).map(|()| out);
                assert_eq!(got, want, "case {idx} threads {t}");
            }
        }
    }

    #[test]
    fn bzreader_parallel_in_memory_uses_par_fused_lent_exact_and_early_drop() {
        let raw = make_text(320_000);
        let enc = compress(&raw, "-1");
        for workers in [0, 1, 3] {
            // Read via BufRead::fill_buf (lending)
            let mut r = crate::BzReader::parallel_in_memory_as(enc.clone(), 4, Some(workers));
            let mut got = Vec::new();
            loop {
                let buf = r.fill_buf().unwrap();
                if buf.is_empty() {
                    break;
                }
                got.extend_from_slice(buf);
                let n = buf.len();
                r.consume(n);
            }
            assert_eq!(got, raw, "lent workers={workers}");

            // Early drop after reading 16 bytes
            let mut r2 = crate::BzReader::parallel_in_memory_as(enc.clone(), 4, Some(workers));
            let mut head = [0u8; 16];
            r2.read_exact(&mut head).unwrap();
            assert_eq!(&head, &raw[..16]);
            drop(r2);
        }

        // Malformed input error parity through BzReader::parallel_in_memory_as
        let mut damaged = enc.clone();
        damaged[enc.len() - 10] ^= 0x55;
        let mut r_ref = crate::BzReader::parallel(std::io::Cursor::new(damaged.clone()), 4);
        let mut r_got = crate::BzReader::parallel_in_memory_as(damaged, 4, Some(3));
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let ea = r_ref.read_to_end(&mut a).unwrap_err();
        let eb = r_got.read_to_end(&mut b).unwrap_err();
        assert_eq!(a, b);
        assert_eq!(ea.kind(), eb.kind());
        assert_eq!(ea.to_string(), eb.to_string());
    }

    #[test]
    #[ignore]
    fn lifecycle_probe() {
        let dir = std::env::var("MIBZ2_PROBE_CORPORA").unwrap_or_else(|_| {
            "/home/antigravity/.gemini/jetski/brain/2c59a16161763162df25c42916d4d041/scratch/corpora"
                .to_string()
        });
        let names = [
            "wiki_synth_x4",
            "text_like_x4",
            "small_100k",
            "pattern",
            "runs",
            "random",
            "mixed",
        ];
        for name in names {
            let path = format!("{dir}/{name}.bz2");
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            for t in [1usize, 2, 4, 10] {
                let mut len = 0usize;
                let mut ends = 0u64;
                let stats = decode_into_with_stats(&data, t, |s| {
                    len += s.len();
                    if let Some(&f) = s.first() {
                        ends = ends.wrapping_add(u64::from(f));
                    }
                    if let Some(&l) = s.last() {
                        ends = ends.wrapping_add(u64::from(l));
                    }
                })
                .unwrap();
                assert!(!stats.fallback, "{name} T={t} fell back");
                let (_, c) = TEST_LAST_COUNTERS.with(|x| x.get()).unwrap();
                println!(
                    "PROBE corpus={name} T={t} len={len} ends={ends:016x} blk={} spawns={} locks={} (claim={} take={} take_sm={} pub={} ttake={} rec={} wait={} halt={}) wn1={} wna={} wwait={} wwasted={} fwait={} fnotify={} hits={} miss={} sm={} mdec={} wdec={} pk_ready={} pk_free={} alloc_miss={}",
                    stats.blocks_delivered,
                    c.thread_spawns,
                    c.locks_total(),
                    c.locks_claim,
                    c.locks_take_buf,
                    c.locks_take_buf_small,
                    c.locks_publish,
                    c.locks_try_take,
                    c.locks_recycle,
                    c.locks_wait_for,
                    c.locks_halt,
                    c.work_notify_one,
                    c.work_notify_all,
                    c.worker_waits,
                    c.worker_wasted_wakes,
                    c.front_waits,
                    c.front_notify_one,
                    stats.pool_hits,
                    stats.pool_misses,
                    stats.small_blocks,
                    stats.main_decoded,
                    stats.worker_decoded,
                    c.peak_ready_bytes,
                    c.peak_free_len,
                    c.alloc_bytes_on_miss,
                );
            }
        }
    }
}
