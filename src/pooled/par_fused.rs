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
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::OpenCells;
use crate::parallel::{StreamDecoder, SLOTS_PER_THREAD};
use crate::pooled::{find_blocks, header_level, last_probe, read48};
use crate::{decode_owned, Error, ErrorKind, Kernels, Scratch};

/// Blocks workers may run ahead of the delivering chain frontier, per participating core.
/// Sized to 4/core so bursts of tiny runt blocks never stall workers, while `READY_BYTE_CAP`
/// independently caps L3-resident ready bytes.
const WINDOW_PER_CORE: usize = 4;
/// Bound speculative candidate metadata even on adversarial dense false magics (~512 KiB).
const MAX_BLOCKS: usize = 65_536;
/// Minimum row/byte size eligible for shared LIFO output buffer recycling (matches
/// `parallel::POOLED_FROM` so tiny runt blocks never truncate hot ~900 KiB buffers).
pub(crate) const POOLED_FROM: usize = 64 << 10;
/// Maximum capacity retained in the recycled buffer pool (prevents run-heavy 46 MB blocks from
/// staying resident in `free`).
pub(crate) const MAX_POOLED_CAP: usize = 4 << 20;
/// Soft cap on unread decoded bytes waiting in `results` before throttling new claims above the
/// concurrency floor. Sized to 8 MiB so ready blocks stay L3-resident on a 20 MiB L3 alongside
/// 10 active workers' working sets (~12 MiB).
const READY_BYTE_CAP: usize = 8 << 20;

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

/// A decoded candidate ready for ordered chain verification and delivery.
/// `bytes` may keep its full `ROOM` initialized length so recycled buffers never re-zero or
/// fault untouched tail pages; valid decoded bytes live in `bytes[..len]`.
pub(crate) struct Done {
    pub(crate) end: u64,
    pub(crate) level: u32,
    pub(crate) bytes: Vec<u8>,
    pub(crate) len: usize,
    pub(crate) crc: u32,
}

impl Done {
    #[inline]
    pub(crate) fn slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// Per-thread reusable decode scratch (zero cross-thread sharing).
#[derive(Default)]
pub(crate) struct Decoder {
    pub(crate) scratch: Scratch<OpenCells>,
    pub(crate) scan: ScanScratch,
    pub(crate) syms: SymBuf,
    joined: Option<Box<crate::joined::Front>>,
    joined_init: bool,
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    non_open_streak: u8,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: crate::runs::ranks::Ranks,
}

/// Parallel stride-4 magic scan across `cores` threads (including the calling thread as stripe 0),
/// checking `MAX_BLOCKS` every 64 KiB so hostile dense magics refuse before large allocations.
pub(crate) fn candidates(data: &[u8], cores: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    if last == 0 {
        return Some(Vec::new());
    }
    let cores = cores.max(1);
    let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
    let active = last.div_ceil(width).clamp(1, cores);
    let scan_stripe = |i: usize| -> Option<Vec<u64>> {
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
    };
    if active == 1 {
        return scan_stripe(0);
    }
    std::thread::scope(|scope| {
        let mut parts = Vec::with_capacity(active - 1);
        for i in 1..active {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan_stripe(i))
                    .ok()?,
            );
        }
        let mut bits = scan_stripe(0)?;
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

/// Decode one candidate block, composing `joined::Front` (AVX2/BMI2 fused Huffman + dense rank
/// front-end) with `OpenCells::invert_ranks_in_out` (storage-effects `queues`-in-`out` overlay:
/// `R |> K |> I = A <= A`), falling back cleanly to shipped `decode_owned` on non-Open, runt, or
/// rare `RetryFromRuns` blocks. Returns `None` on any decode error, overrun, or caught panic.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decode_candidate_until(
    data: &[u8],
    bit: u64,
    until: u64,
    level: u32,
    k: Kernels,
    dec: &mut Decoder,
    take_buf: impl FnMut(usize) -> Vec<u8>,
    recycle_buf: impl FnMut(Vec<u8>),
) -> Option<Done> {
    decode_candidate_until_shared(data, bit, until, level, k, dec, take_buf, recycle_buf, None)
}

/// Like [`decode_candidate_until`], optionally sharing a cross-worker `non_open_streak` counter
/// so sustained non-Open streams skip dense-front overlay attempts across all workers while
/// probing periodically to recover on mixed streams.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decode_candidate_until_shared(
    data: &[u8],
    bit: u64,
    until: u64,
    level: u32,
    k: Kernels,
    dec: &mut Decoder,
    mut take_buf: impl FnMut(usize) -> Vec<u8>,
    #[allow(unused_variables, unused_mut)] mut recycle_buf: impl FnMut(Vec<u8>),
    #[allow(unused_variables)] shared_non_open: Option<&std::sync::atomic::AtomicUsize>,
) -> Option<Done> {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let window = item_window(data, bit);
        #[allow(unused_variables)]
        let until_clamped = until.min((window.len() as u64).saturating_mul(8));

        // 1. Fast fused path: joined::Front + lazy storage-effects queues-in-out overlay.
        // Skip Front::new entirely on tiny (< 4096-bit) blocks such as pattern.bz2.
        #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
        if until_clamped.saturating_sub(bit) >= 4096 && !crate::joined::all_bytes(window, bit) {
            if !dec.joined_init {
                dec.joined_init = true;
                dec.joined = crate::joined::Front::new(k).map(Box::new);
            }
            if let Some(front) = dec.joined.as_mut() {
                let full = until_clamped.saturating_sub(bit) >= crate::joined::FULL;
                let g_non_open = shared_non_open.map_or(0, |a| a.load(Ordering::Relaxed));
                let try_overlay = full
                    && if g_non_open < 2 {
                        dec.non_open_streak < 2 || (dec.non_open_streak & 15) == 0
                    } else {
                        (g_non_open & 31) == 0
                    };
                let job = crate::joined::Job {
                    data: window,
                    bit,
                    until: until_clamped,
                    level,
                };
                let mut alloc_q =
                    |max_len: usize, ranks: &mut crate::runs::ranks::Ranks| -> Option<Vec<u8>> {
                        if !try_overlay {
                            return None;
                        }
                        let need_strips = crate::joined::Front::strip_words(max_len);
                        if ranks.strips.capacity() < need_strips {
                            ranks.strips.reserve(need_strips - ranks.strips.len());
                        }
                        let mut v = take_buf(crate::runs::ranks::ROOM);
                        if v.len() < crate::runs::ranks::ROOM {
                            v.resize(crate::runs::ranks::ROOM, 0);
                        }
                        Some(v)
                    };
                match front.read_lazy(job, mem::take(&mut dec.syms), &mut dec.ranks, &mut alloc_q) {
                    Ok(((mut b, end), mut overlay_buf)) => {
                        if let Some(mut out) = overlay_buf.take() {
                            if b.max_len >= 65_536
                                && crate::runs::takes_runs_compact(&b)
                                && front
                                    .front(&b, &mut dec.ranks, &mut out, k)
                                    .is_some_and(|n| n >= 65_536)
                            {
                                if let Some((computed, len)) =
                                    dec.scratch.inverse.invert_ranks_in_out(
                                        &dec.ranks,
                                        &mut out,
                                        &mut dec.scratch.rle_runs,
                                        k,
                                    )
                                {
                                    dec.non_open_streak = 0;
                                    if let Some(a) = shared_non_open {
                                        a.store(0, Ordering::Relaxed);
                                    }
                                    dec.syms = b.syms;
                                    if computed == b.crc {
                                        return Some(Done {
                                            end,
                                            level,
                                            bytes: out,
                                            len,
                                            crc: b.crc,
                                        });
                                    }
                                    recycle_buf(out);
                                    return None;
                                }
                            }
                            // Non-Open or rare RetryFromRuns: reuse `b` from the fast Huffman lane
                            // and hand `out` directly to `decode_owned` when block is large.
                            dec.non_open_streak = dec.non_open_streak.wrapping_add(1).max(1);
                            if let Some(a) = shared_non_open {
                                a.fetch_add(1, Ordering::Relaxed);
                            }
                            let crc = b.crc;
                            let mut reuse = Some(out);
                            let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
                                dec.syms = s;
                                if n >= POOLED_FROM {
                                    reuse.take().unwrap_or_else(|| take_buf(n))
                                } else {
                                    if let Some(v) = reuse.take() {
                                        recycle_buf(v);
                                    }
                                    take_buf(n)
                                }
                            });
                            if let Some(v) = reuse {
                                recycle_buf(v);
                            }
                            if dec.syms.bytes.capacity() == 0 {
                                dec.syms = mem::take(&mut b.syms);
                            }
                            return bytes.ok().map(|bytes| {
                                let len = bytes.len();
                                Done {
                                    end,
                                    level,
                                    bytes,
                                    len,
                                    crc,
                                }
                            });
                        } else {
                            // Tiny block or sustained non-Open block read by fast Huffman lane
                            // without allocating ROOM or ranks.strips.
                            if full {
                                dec.non_open_streak = dec.non_open_streak.wrapping_add(1).max(2);
                                if let Some(a) = shared_non_open {
                                    a.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            let crc = b.crc;
                            let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
                                dec.syms = s;
                                take_buf(n)
                            });
                            if dec.syms.bytes.capacity() == 0 {
                                dec.syms = mem::take(&mut b.syms);
                            }
                            return bytes.ok().map(|bytes| {
                                let len = bytes.len();
                                Done {
                                    end,
                                    level,
                                    bytes,
                                    len,
                                    crc,
                                }
                            });
                        }
                    }
                    Err(syms) => {
                        dec.syms = syms;
                    }
                }
            }
        }

        // 2. Fallback: shipped Huffman reader + decode_owned
        let mut br = Bits::at(window, bit);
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
        bytes.ok().map(|bytes| {
            let len = bytes.len();
            Done {
                end,
                level,
                bytes,
                len,
                crc,
            }
        })
    }));
    res.unwrap_or_else(|_| {
        dec.scratch = Scratch::default();
        dec.scan = ScanScratch::default();
        dec.syms = SymBuf::default();
        dec.joined = None;
        dec.joined_init = false;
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
    stats: Stats,
}

struct Pool<D> {
    data: D,
    cands: Vec<u64>,
    levels: Vec<u32>,
    window: usize,
    floor: usize,
    free_cap: usize,
    stop: AtomicBool,
    state: Mutex<State>,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken only when `workers_waiting > 0` and the window/ready cap opens or `stop` is set.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    fn new(data: D, cores: usize, extra: &[u64]) -> Option<Self> {
        let cores = cores.max(1);
        let bytes = data.as_ref();
        let mut cands = candidates(bytes, cores)?;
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
        let n = cands.len();
        let window = (WINDOW_PER_CORE * cores).max(16);
        let floor = (cores + 2).min(window);
        let free_cap = (cores + 2).min(window);
        Some(Pool {
            data,
            cands,
            levels,
            window,
            floor,
            free_cap,
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                next: 0,
                base: 0,
                results: (0..n).map(|_| None).collect(),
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

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[inline]
    fn can_claim(&self, st: &State) -> bool {
        if st.next >= self.cands.len() {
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
        let mut st = self.lock();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if st.next >= self.cands.len() {
                return None;
            }
            if self.can_claim(&st) {
                let i = st.next;
                st.next += 1;
                return Some(i);
            }
            st.workers_waiting += 1;
            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
        }
    }

    /// Calling thread: claim one candidate without blocking if any is eligible.
    fn try_claim_work(&self) -> Option<usize> {
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let mut st = self.lock();
        if st.next < st.base {
            st.next = st.base;
        }
        if self.can_claim(&st) {
            let i = st.next;
            st.next += 1;
            Some(i)
        } else {
            None
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Blocks `< POOLED_FROM` use a fresh small buffer so hot pooled buffers keep their ~900 KiB
    /// initialized length (`pass1`'s `out.resize` avoids redundant zero-fill).
    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            self.lock().stats.small_blocks += 1;
            return Vec::new();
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
                #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
                if n == crate::runs::ranks::ROOM {
                    // Demand-zeroed (`calloc`): untouched tail pages never fault.
                    return vec![0u8; n];
                }
                Vec::with_capacity(n + n / 16 + 64)
            }
        }
    }

    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>) {
        if v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free.len() < self.free_cap
        {
            st.free.push(v);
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
                st.ready_bytes = st.ready_bytes.saturating_add(d.len);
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

    /// Advance `base` to `i` (discarding and recycling any skipped false-magic results in
    /// `base..i`) and take `results[i]` if already published.
    fn try_take(&self, i: usize) -> Option<Option<Done>> {
        let mut st = self.lock();
        let mut woke_workers = false;
        if st.base < i {
            let old = st.base;
            for j in old..i {
                if let Some(Some(d)) = st.results[j].take() {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.len);
                    self.recycle_locked(&mut st, d.bytes);
                }
            }
            st.base = i;
            if st.next < i {
                st.next = i;
            }
            woke_workers = st.workers_waiting > 0;
        }
        let taken = st.results[i].take();
        if let Some(ref inner) = taken {
            if let Some(ref d) = inner {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.len);
            }
            // Advance base past this delivered block so the window opens immediately.
            st.base = i + 1;
            if st.next < st.base {
                st.next = st.base;
            }
            if st.workers_waiting > 0 {
                woke_workers = true;
            }
        }
        drop(st);
        if woke_workers {
            self.work_cv.notify_all();
        }
        taken
    }

    /// Park the calling thread until candidate `i` is published (or `stop` is set).
    fn wait_for(&self, i: usize) {
        let mut st = self.lock();
        if st.results[i].is_some() || self.stop.load(Ordering::Acquire) {
            return;
        }
        st.wait_for = Some(i);
        while st.results[i].is_none() && !self.stop.load(Ordering::Acquire) {
            st = self.front_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.wait_for = None;
    }

    #[inline]
    fn until_for(&self, i: usize, data_len: usize) -> u64 {
        self.cands
            .get(i + 1)
            .copied()
            .unwrap_or((data_len as u64).saturating_mul(8))
    }

    fn worker_loop(&self, k: Kernels) {
        let mut dec = Decoder::default();
        let data = self.data.as_ref();
        while let Some(i) = self.claim_work_blocking() {
            let until = self.until_for(i, data.len());
            let res = decode_candidate_until(
                data,
                self.cands[i],
                until,
                self.levels[i],
                k,
                &mut dec,
                |n| self.take_buf(n),
                |v| self.recycle(v),
            );
            self.publish(i, res, false);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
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
    Waiting(usize),
    Fallback,
}

impl Walk {
    fn try_next<D: AsRef<[u8]>>(&mut self, pool: &Pool<D>) -> NextStep {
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
                    let Ok(i) = pool.cands.binary_search(&self.bit) else {
                        return NextStep::Fallback;
                    };
                    let Some(ready) = pool.try_take(i) else {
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
        for _ in 0..bg {
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker_loop(k))
                .is_err()
            {
                pool_ref.halt();
                return false;
            }
        }
        let mut walk = Walk::default();
        let mut dec = Decoder::default();
        loop {
            match walk.try_next(pool_ref) {
                NextStep::Done(done) => {
                    delivered += done.len as u64;
                    blocks_delivered += 1;
                    sink(done.slice());
                    pool_ref.recycle(done.bytes);
                }
                NextStep::Eof => return true,
                NextStep::Fallback => return false,
                NextStep::Waiting(need_i) => {
                    if let Some(j) = pool_ref.try_claim_work() {
                        let until = pool_ref.until_for(j, data.len());
                        let res = decode_candidate_until(
                            data,
                            pool_ref.cands[j],
                            until,
                            pool_ref.levels[j],
                            k,
                            &mut dec,
                            |n| pool_ref.take_buf(n),
                            |v| pool_ref.recycle(v),
                        );
                        pool_ref.publish(j, res, true);
                    } else {
                        pool_ref.wait_for(need_i);
                    }
                }
            }
        }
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
/// Spawns `workers` background threads and lets the calling thread cooperatively decode on
/// `next()` whenever the frontier block is in flight (`workers + 1` active cores total — e.g. 9
/// background + calling thread = 10 cores on a 10-core machine).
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
        for _ in 0..workers {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker_loop(k)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    break;
                }
            }
        }
        let mut lent = Lent {
            data,
            pool: Some(pool),
            workers: handles,
            walk: Walk::default(),
            decoder: Decoder::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: !spawn_ok,
        };
        if !spawn_ok {
            lent.stop();
        }
        lent
    }

    pub(crate) fn data(&self) -> &D {
        &self.data
    }

    pub(crate) fn cur(&self) -> &[u8] {
        self.cur.as_ref().map_or(&[], Done::slice)
    }

    /// Immediately recycle `cur` back to the LIFO pool once its bytes have been copied out
    /// (`Read::read`), keeping the hot buffer available while the caller consumes its own buffer.
    pub(crate) fn release_cur(&mut self) {
        if let Some(d) = self.cur.take() {
            if let Some(ref pool) = self.pool {
                pool.recycle(d.bytes);
            }
        }
    }

    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>, u64> {
        self.release_cur();
        if self.fell_back {
            return Err(self.delivered);
        }
        let Some(pool) = self.pool.as_ref() else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let k = self.kernels;
        loop {
            match self.walk.try_next(pool) {
                NextStep::Done(d) => {
                    self.delivered += d.len as u64;
                    return Ok(Some(self.cur.insert(d).slice()));
                }
                NextStep::Eof => {
                    self.stop();
                    return Ok(None);
                }
                NextStep::Fallback => {
                    self.fell_back = true;
                    self.stop();
                    return Err(self.delivered);
                }
                NextStep::Waiting(need_i) => {
                    if let Some(j) = pool.try_claim_work() {
                        let data = pool.data.as_ref();
                        let until = pool.until_for(j, data.len());
                        let res = decode_candidate_until(
                            data,
                            pool.cands[j],
                            until,
                            pool.levels[j],
                            k,
                            &mut self.decoder,
                            |n| pool.take_buf(n),
                            |v| pool.recycle(v),
                        );
                        pool.publish(j, res, true);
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
}
