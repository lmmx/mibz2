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
    pub threads_spawned: u64,
    pub lock_acquires: u64,
    pub front_waits: u64,
    pub worker_waits: u64,
    pub work_notify_one: u64,
    pub work_notify_all: u64,
    pub main_local_reuse: u64,
    pub max_free: usize,
    pub max_ready_bytes: usize,
    pub fallback: bool,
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

/// Per-thread lifecycle counters folded into `State::stats` once at exit (avoids global locks
/// on `< POOLED_FROM` blocks and caller-local buffer reuse).
#[derive(Default)]
struct LocalCounts {
    small_blocks: u64,
    main_local_reuse: u64,
    local_pool_hits: u64,
}

fn scan_stripe_range(data: &[u8], i: usize, width: usize, last: usize) -> Option<Vec<u64>> {
    let mut v = Vec::new();
    let mut start = i * width;
    let stop = (start + width).min(last);
    while start < stop {
        let end = (start + (64 << 10)).min(stop);
        find_blocks(data, start, end, &mut v);
        if v.len() > MAX_BLOCKS {
            return None;
        }
        start = end;
    }
    Some(v)
}

#[inline]
fn scan_geometry(len: usize, cores: usize) -> Option<(usize, usize, usize)> {
    (len as u64).checked_mul(8)?;
    let last = last_probe(len);
    if last == 0 {
        return Some((0, 0, 0));
    }
    let cores = cores.max(1);
    let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
    let active = last.div_ceil(width).clamp(1, cores);
    Some((last, width, active))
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanPhase {
    Scanning,
    Ready,
    Aborted,
}

struct ScanState {
    pending: usize,
    parts: Vec<Option<Option<Vec<u64>>>>,
    phase: ScanPhase,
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
    stats: Stats,
}

enum TakeOrClaim {
    Ready(Option<Done>),
    Claimed(usize),
}

struct Pool<D> {
    data: D,
    last: usize,
    width: usize,
    active: usize,
    window: usize,
    floor: usize,
    free_cap: usize,
    stop: AtomicBool,
    cands: OnceLock<Vec<u64>>,
    levels: OnceLock<Vec<u32>>,
    scan_state: Mutex<ScanState>,
    scan_cv: Condvar,
    state: Mutex<State>,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken only when `workers_waiting > 0` and the window/ready cap opens or `stop` is set.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    fn new_unscanned(data: D, cores: usize) -> Option<Self> {
        let cores = cores.max(1);
        let (last, width, active) = scan_geometry(data.as_ref().len(), cores)?;
        let pending = active.saturating_sub(1);
        let window = (WINDOW_PER_CORE * cores).max(4);
        let floor = (cores + 4).min(window);
        let free_cap = window;
        Some(Pool {
            data,
            last,
            width,
            active,
            window,
            floor,
            free_cap,
            stop: AtomicBool::new(false),
            cands: OnceLock::new(),
            levels: OnceLock::new(),
            scan_state: Mutex::new(ScanState {
                pending,
                parts: (0..pending).map(|_| None).collect(),
                phase: ScanPhase::Scanning,
            }),
            scan_cv: Condvar::new(),
            state: Mutex::new(State {
                next: 0,
                base: 0,
                results: Vec::new(),
                ready_bytes: 0,
                free: Vec::with_capacity(free_cap),
                wait_for: None,
                workers_waiting: 0,
                stats: Stats::default(),
            }),
            front_cv: Condvar::new(),
            work_cv: Condvar::new(),
        })
    }

    /// Background worker entry: run its assigned scan stripe (if any), wait once for the caller
    /// to finalize `cands`/`levels`, then enter the decode loop on the exact same OS thread.
    fn worker_entry(&self, worker_id: usize, k: Kernels) {
        if worker_id < self.active {
            let stripe = scan_stripe_range(self.data.as_ref(), worker_id, self.width, self.last);
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            if worker_id - 1 < sc.parts.len() {
                sc.parts[worker_id - 1] = Some(stripe);
            }
            if sc.pending > 0 {
                sc.pending -= 1;
            }
            let done_scanning = sc.pending == 0;
            drop(sc);
            if done_scanning {
                self.scan_cv.notify_all();
            }
        }
        {
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            while sc.phase == ScanPhase::Scanning && !self.stop.load(Ordering::Acquire) {
                sc = self.scan_cv.wait(sc).unwrap_or_else(|e| e.into_inner());
            }
            if sc.phase != ScanPhase::Ready || self.stop.load(Ordering::Acquire) {
                return;
            }
        }
        self.worker_loop(k);
    }

    /// Calling thread: scan stripe 0 in parallel with background workers, wait once for the
    /// remaining stripes, merge + compute `levels`, allocate `results`, and release workers.
    fn finish_scan(&self, extra: &[u64], spawned_workers: usize) -> bool {
        let mut bits = if self.active > 0 {
            match scan_stripe_range(self.data.as_ref(), 0, self.width, self.last) {
                Some(v) => v,
                None => {
                    self.abort_scan();
                    return false;
                }
            }
        } else {
            Vec::new()
        };

        let parts = {
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            while sc.pending > 0 && !self.stop.load(Ordering::Acquire) {
                sc = self.scan_cv.wait(sc).unwrap_or_else(|e| e.into_inner());
            }
            if self.stop.load(Ordering::Acquire) {
                sc.phase = ScanPhase::Aborted;
                drop(sc);
                self.scan_cv.notify_all();
                return false;
            }
            mem::take(&mut sc.parts)
        };

        for p in parts {
            let Some(Some(part)) = p else {
                self.abort_scan();
                return false;
            };
            if bits.len() + part.len() > MAX_BLOCKS {
                self.abort_scan();
                return false;
            }
            bits.extend(part);
        }
        if !extra.is_empty() {
            bits.extend_from_slice(extra);
            bits.sort_unstable();
            bits.dedup();
            if bits.len() > MAX_BLOCKS {
                self.abort_scan();
                return false;
            }
        }

        let bytes = self.data.as_ref();
        let mut last_lvl = None;
        let levels: Vec<u32> = bits
            .iter()
            .map(|&c| {
                if let Some(l) = header_level(bytes, c) {
                    last_lvl = Some(l);
                }
                last_lvl.unwrap_or(9)
            })
            .collect();
        let n = bits.len();
        let _ = self.cands.set(bits);
        let _ = self.levels.set(levels);
        {
            let mut st = self.lock();
            st.results = (0..n).map(|_| None).collect();
            st.stats.threads_spawned = spawned_workers as u64;
        }
        {
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            sc.phase = ScanPhase::Ready;
        }
        self.scan_cv.notify_all();
        true
    }

    fn abort_scan(&self) {
        self.stop.store(true, Ordering::Release);
        {
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            sc.phase = ScanPhase::Aborted;
        }
        self.scan_cv.notify_all();
        self.halt();
    }

    #[inline]
    fn cands(&self) -> &[u64] {
        self.cands.get().map_or(&[], Vec::as_slice)
    }

    #[inline]
    fn levels(&self) -> &[u32] {
        self.levels.get().map_or(&[], Vec::as_slice)
    }

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.stats.lock_acquires += 1;
        g
    }

    #[inline]
    fn can_claim(&self, st: &State) -> bool {
        if st.next >= self.cands().len() {
            return false;
        }
        let ahead = st.next.saturating_sub(st.base);
        if ahead >= self.window {
            return false;
        }
        ahead < self.floor || st.ready_bytes < READY_BYTE_CAP
    }

    /// Background worker: claim the next eligible candidate, sleeping on `work_cv` if throttled.
    fn claim_work_blocking(&self) -> Option<usize> {
        let cands_len = self.cands().len();
        let mut st = self.lock();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if st.next >= cands_len {
                return None;
            }
            if self.can_claim(&st) {
                let i = st.next;
                st.next += 1;
                return Some(i);
            }
            st.workers_waiting += 1;
            st.stats.worker_waits += 1;
            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Blocks `< POOLED_FROM` never acquire the global lock and increment `counts.small_blocks`
    /// locally, preserving hot ~900 KiB pooled buffers.
    fn take_buf_with_local(
        &self,
        n: usize,
        counts: &mut LocalCounts,
        local: &mut Option<Vec<u8>>,
    ) -> Vec<u8> {
        if n < POOLED_FROM {
            counts.small_blocks += 1;
            return Vec::new();
        }
        if let Some(mut v) = local.take() {
            counts.main_local_reuse += 1;
            counts.local_pool_hits += 1;
            let want = n + 16;
            if v.capacity() < want {
                v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
            }
            return v;
        }
        let mut st = self.lock();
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
                drop(st);
                Vec::with_capacity(n + n / 16 + 64)
            }
        }
    }

    #[inline]
    fn flush_local_counts(&self, counts: &mut LocalCounts) {
        if counts.small_blocks == 0 && counts.main_local_reuse == 0 && counts.local_pool_hits == 0 {
            return;
        }
        let mut st = self.lock();
        st.stats.small_blocks += counts.small_blocks;
        st.stats.main_local_reuse += counts.main_local_reuse;
        st.stats.pool_hits += counts.local_pool_hits;
        counts.small_blocks = 0;
        counts.main_local_reuse = 0;
        counts.local_pool_hits = 0;
    }

    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>) {
        if v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free.len() < self.free_cap
        {
            st.free.push(v);
            if st.free.len() > st.stats.max_free {
                st.stats.max_free = st.free.len();
            }
        }
    }

    fn recycle(&self, v: Vec<u8>) {
        if v.len() < POOLED_FROM || v.capacity() < POOLED_FROM || v.capacity() > MAX_POOLED_CAP {
            return;
        }
        let mut st = self.lock();
        self.recycle_locked(&mut st, v);
    }

    /// Publish candidate `i`'s result, waking `front_cv` only if the calling thread waits on `i`.
    fn publish(&self, i: usize, res: Option<Done>, from_main: bool) {
        let mut st = self.lock();
        if from_main {
            st.stats.main_decoded += 1;
        } else {
            st.stats.worker_decoded += 1;
        }
        let wake_front = if i >= st.base {
            if let Some(ref d) = res {
                st.ready_bytes = st.ready_bytes.saturating_add(d.bytes.len());
                if st.ready_bytes > st.stats.max_ready_bytes {
                    st.stats.max_ready_bytes = st.ready_bytes;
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
        drop(st);
        if wake_front {
            self.front_cv.notify_one();
        }
    }

    /// Fused frontier transition under a single mutex acquisition:
    /// - skips and recycles any false-magic results in `base..i`,
    /// - if `results[i]` is ready, recycles `recycle` into `free`, advances `base`, and wakes
    ///   one worker (or all if multiple false magics were skipped),
    /// - otherwise claims the next eligible candidate while keeping `recycle` on the caller for
    ///   zero-lock local reuse,
    /// - or if nothing is claimable, recycles `recycle` and parks on `front_cv` inside the same
    ///   lock acquisition until `results[i]` lands.
    fn try_take_or_claim(&self, i: usize, recycle: &mut Option<Vec<u8>>) -> TakeOrClaim {
        let mut st = self.lock();
        let mut skipped = 0usize;
        if st.base < i {
            let old = st.base;
            skipped = i - old;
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
        loop {
            if let Some(inner) = st.results[i].take() {
                if let Some(ref d) = inner {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                }
                if let Some(v) = recycle.take() {
                    self.recycle_locked(&mut st, v);
                }
                st.base = i + 1;
                if st.next < st.base {
                    st.next = st.base;
                }
                let wake_all = skipped > 0 && st.workers_waiting > 0;
                let wake_one = !wake_all && st.workers_waiting > 0;
                if wake_all {
                    st.stats.work_notify_all += 1;
                } else if wake_one {
                    st.stats.work_notify_one += 1;
                }
                drop(st);
                if wake_all {
                    self.work_cv.notify_all();
                } else if wake_one {
                    self.work_cv.notify_one();
                }
                return TakeOrClaim::Ready(inner);
            }
            if self.stop.load(Ordering::Acquire) {
                if let Some(v) = recycle.take() {
                    self.recycle_locked(&mut st, v);
                }
                return TakeOrClaim::Ready(None);
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if self.can_claim(&st) {
                let j = st.next;
                st.next += 1;
                let wake_all = skipped > 0 && st.workers_waiting > 0;
                if wake_all {
                    st.stats.work_notify_all += 1;
                }
                drop(st);
                if wake_all {
                    self.work_cv.notify_all();
                }
                return TakeOrClaim::Claimed(j);
            }
            if let Some(v) = recycle.take() {
                self.recycle_locked(&mut st, v);
            }
            if skipped > 0 && st.workers_waiting > 0 {
                st.stats.work_notify_all += 1;
                self.work_cv.notify_all();
                skipped = 0;
            }
            st.wait_for = Some(i);
            while st.results[i].is_none() && !self.stop.load(Ordering::Acquire) {
                st.stats.front_waits += 1;
                st = self.front_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            st.wait_for = None;
        }
    }

    fn worker_loop(&self, k: Kernels) {
        let mut dec = Decoder::default();
        let mut counts = LocalCounts::default();
        let mut no_local = None;
        let data = self.data.as_ref();
        let cands = self.cands();
        let levels = self.levels();
        while let Some(i) = self.claim_work_blocking() {
            let res = decode_candidate(data, cands[i], levels[i], k, &mut dec, |n| {
                self.take_buf_with_local(n, &mut counts, &mut no_local)
            });
            self.publish(i, res, false);
        }
        self.flush_local_counts(&mut counts);
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        {
            let mut sc = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            if sc.phase == ScanPhase::Scanning {
                sc.phase = ScanPhase::Aborted;
            }
        }
        self.scan_cv.notify_all();
        let _st = self.lock();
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
    Claimed(usize),
    Fallback,
}

impl Walk {
    fn try_next_or_claim<D: AsRef<[u8]>>(
        &mut self,
        pool: &Pool<D>,
        recycle: &mut Option<Vec<u8>>,
    ) -> NextStep {
        let data = pool.data.as_ref();
        let len_bits = (data.len() as u64) * 8;
        let cands = pool.cands();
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
                    let Ok(i) = cands.binary_search(&self.bit) else {
                        return NextStep::Fallback;
                    };
                    match pool.try_take_or_claim(i, recycle) {
                        TakeOrClaim::Ready(Some(done)) => {
                            if done.level != level {
                                pool.recycle(done.bytes);
                                return NextStep::Fallback;
                            }
                            self.stream = Some((level, combined.rotate_left(1) ^ done.crc));
                            self.bit = done.end;
                            return NextStep::Done(done);
                        }
                        TakeOrClaim::Ready(None) => return NextStep::Fallback,
                        TakeOrClaim::Claimed(j) => return NextStep::Claimed(j),
                    }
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

#[inline]
fn eligible_for_pool(v: &Vec<u8>) -> bool {
    v.len() >= POOLED_FROM && v.capacity() >= POOLED_FROM && v.capacity() <= MAX_POOLED_CAP
}

fn decode_into_inner(
    data: &[u8],
    threads: usize,
    k: Kernels,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<Stats, Error> {
    let cores = threads.max(1);
    let Some(pool) = Pool::new_unscanned(data, cores) else {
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
        let mut spawned = 0usize;
        for w in 1..=bg {
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker_entry(w, k))
                .is_err()
            {
                pool_ref.abort_scan();
                return false;
            }
            spawned += 1;
        }
        if !pool_ref.finish_scan(extra, spawned) {
            return false;
        }
        let mut walk = Walk::default();
        let mut dec = Decoder::default();
        let mut counts = LocalCounts::default();
        let mut recycle: Option<Vec<u8>> = None;
        let cands = pool_ref.cands();
        let levels = pool_ref.levels();
        let ok = loop {
            match walk.try_next_or_claim(pool_ref, &mut recycle) {
                NextStep::Done(done) => {
                    delivered += done.bytes.len() as u64;
                    blocks_delivered += 1;
                    sink(&done.bytes);
                    if eligible_for_pool(&done.bytes) {
                        if let Some(old) = recycle.replace(done.bytes) {
                            pool_ref.recycle(old);
                        }
                    }
                }
                NextStep::Eof => break true,
                NextStep::Fallback => break false,
                NextStep::Claimed(j) => {
                    let res = decode_candidate(data, cands[j], levels[j], k, &mut dec, |n| {
                        pool_ref.take_buf_with_local(n, &mut counts, &mut recycle)
                    });
                    pool_ref.publish(j, res, true);
                }
            }
        };
        drop(recycle);
        pool_ref.flush_local_counts(&mut counts);
        ok
    });
    let mut stats = pool.lock().stats;
    stats.blocks_delivered = blocks_delivered;
    if ok {
        Ok(stats)
    } else {
        stats.fallback = true;
        stream_fallback(data, threads, k, delivered, sink)?;
        Ok(stats)
    }
}

/// Lending pull-based reader backing `BzReader::parallel_in_memory` under feature `par-fused`.
/// Spawns `workers` background threads once (they scan their input stripes, synchronize at a
/// single barrier, and immediately enter the decode loop on the exact same OS threads) and lets
/// the calling thread cooperatively decode on `next()` whenever the frontier block is in flight
/// (`workers + 1` active cores total — e.g. 9 background + calling thread = 10 cores on a
/// 10-core machine).
pub(crate) struct Lent<D: AsRef<[u8]> + Send + Sync + 'static> {
    data: D,
    pool: Option<Arc<Pool<D>>>,
    workers: Vec<JoinHandle<()>>,
    walk: Walk,
    decoder: Decoder,
    counts: LocalCounts,
    kernels: Kernels,
    cur: Option<Done>,
    delivered: u64,
    fell_back: bool,
}

impl<D: AsRef<[u8]> + Clone + Send + Sync + 'static> Lent<D> {
    pub(crate) fn new(data: D, workers: usize) -> Self {
        let k = Kernels::detect();
        let total_cores = workers.saturating_add(1);
        let Some(pool) = Pool::new_unscanned(data.clone(), total_cores) else {
            return Lent {
                data,
                pool: None,
                workers: Vec::new(),
                walk: Walk::default(),
                decoder: Decoder::default(),
                counts: LocalCounts::default(),
                kernels: k,
                cur: None,
                delivered: 0,
                fell_back: true,
            };
        };
        let pool = Arc::new(pool);
        let mut handles = Vec::with_capacity(workers);
        let mut spawn_ok = true;
        for w in 1..=workers {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker_entry(w, k)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    break;
                }
            }
        }
        let ready = if spawn_ok {
            pool.finish_scan(&[], handles.len())
        } else {
            pool.abort_scan();
            false
        };
        let mut lent = Lent {
            data,
            pool: Some(pool),
            workers: handles,
            walk: Walk::default(),
            decoder: Decoder::default(),
            counts: LocalCounts::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: !ready,
        };
        if !ready {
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
        let mut recycle = self
            .cur
            .take()
            .map(|d| d.bytes)
            .filter(eligible_for_pool);
        if self.fell_back {
            return Err(self.delivered);
        }
        let Some(pool) = self.pool.as_ref() else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let k = self.kernels;
        let data = pool.data.as_ref();
        let cands = pool.cands();
        let levels = pool.levels();
        loop {
            match self.walk.try_next_or_claim(pool, &mut recycle) {
                NextStep::Done(d) => {
                    if let Some(old) = recycle.take() {
                        pool.recycle(old);
                    }
                    self.delivered += d.bytes.len() as u64;
                    return Ok(Some(&self.cur.insert(d).bytes));
                }
                NextStep::Eof => {
                    drop(recycle);
                    pool.flush_local_counts(&mut self.counts);
                    self.stop();
                    return Ok(None);
                }
                NextStep::Fallback => {
                    drop(recycle);
                    self.fell_back = true;
                    pool.flush_local_counts(&mut self.counts);
                    self.stop();
                    return Err(self.delivered);
                }
                NextStep::Claimed(j) => {
                    let res = decode_candidate(data, cands[j], levels[j], k, &mut self.decoder, |n| {
                        pool.take_buf_with_local(n, &mut self.counts, &mut recycle)
                    });
                    pool.publish(j, res, true);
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
}
