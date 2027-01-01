//! Parallel-scan + joined-front + L1-tiled fused `spell_settle` + recycled-buffer pool
//! (`10t_par_fused`, feature `par-fused`, investigation `decoder-composition--par-fused-10t`,
//! cost planner rank 1 `#3759`, updated with safe `joined::Front` + single-generation worker
//! lifecycle + shared LIFO scratch shelf + fused recycle/take + counted wakeups).
//!
//! Composes:
//! 1. **Single-generation parallel magic scan + Huffman/rank decode across all `threads` cores**:
//!    background threads scan their stride-4 magic stripes in parallel with the calling thread,
//!    synchronize once on a panic-safe barrier, and transition directly into block decoding with no
//!    second thread-pool spawn/join (empty/1-block inputs skip worker decoding immediately);
//! 2. **Joined front-end (`crate::joined::Front`)** under `front-ranks` on x86-64: fuses Huffman
//!    decoding with the dense retained-rank front and executes `OpenCells::invert_ranks_with_words`
//!    directly into `POOLED_FROM`-guarded recycled buffers using a shared LIFO scratch `Shelf`
//!    (leaving `b.syms` intact on any refusal and falling back cleanly on false magics);
//! 3. **L1-tiled fused `spell_settle`** (`decode_owned` / `invert_ranks_with_words`);
//! 4. **Fused recycle-and-take**, lock-free small-block counting, off-lock buffer dropping, and
//!    counted targeted `work_cv` wakeups.
//!
//! Every delivered block is verified along the exact stream/block/CRC chain before delivery. On
//! any refusal (false magic on the chain, gap, error, level mismatch, trailing bytes, dense magic
//! cap, or panic), workers halt cleanly and production `StreamDecoder` finishes from the exact
//! delivered byte offset, preserving byte-exact output and identical `Error { kind, block, bit }`
//! without allocating a whole-file contiguous buffer.
#![forbid(unsafe_code)]

use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::bits::Bits;
use crate::block::{
    self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC, MAX_SYMS,
};
use crate::bwt::OpenCells;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
use crate::joined::Job;
use crate::joined::{self, tally, Front};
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

/// A decoded candidate ready for ordered chain verification and delivery.
struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

/// Shared LIFO scratch buffers borrowed per block and returned as soon as their stage completes,
/// keeping active working sets hot in L2/L3 and bounding idle per-worker RSS.
#[derive(Default)]
struct Shelf {
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    queues: Mutex<Vec<Vec<u8>>>,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    strips: Mutex<Vec<Vec<u32>>>,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    words: Mutex<Vec<Vec<u8>>>,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    links: Mutex<Vec<Vec<u32>>>,
}

impl Shelf {
    /// Free what is on it, once no worker is left to borrow it
    fn clear(&self) {
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        {
            *self.queues.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
            *self.strips.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
            *self.words.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
            *self.links.lock().unwrap_or_else(|e| e.into_inner()) = Vec::new();
        }
    }
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[inline]
fn borrow_buf<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {
    if own.capacity() == 0 {
        if let Some(v) = shelf.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            *own = v;
        }
    }
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[inline]
fn give_buf<T>(shelf: &Mutex<Vec<Vec<T>>>, own: &mut Vec<T>) {
    if own.capacity() != 0 {
        let v = mem::take(own);
        shelf.lock().unwrap_or_else(|e| e.into_inner()).push(v);
    }
}

/// Per-thread reusable decode scratch (zero cross-thread sharing except via `Shelf`).
#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    /// Mutually exclusive with `scan` for ordinary fallback blocks: holds `joined::Front` tables
    /// on Open-eligible streams, or `ScanScratch` on 256-byte/non-Open streams.
    joined: Option<Box<Front>>,
    scan: Option<ScanScratch>,
    syms: SymBuf,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: crate::runs::ranks::Ranks,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    queues: Vec<u8>,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    words: Vec<u8>,
}

/// Scan one disjoint stripe of `data` in 64 KiB tiles, checking `MAX_BLOCKS` and `stop`.
fn scan_stripe(
    data: &[u8],
    i: usize,
    width: usize,
    last: usize,
    stop: &AtomicBool,
) -> Option<Vec<u64>> {
    let mut v = Vec::new();
    let mut start = i * width;
    let stop_at = (start + width).min(last);
    while start < stop_at {
        if stop.load(Ordering::Acquire) {
            return None;
        }
        let end = (start + (64 << 10)).min(stop_at);
        find_blocks(data, start, end, &mut v);
        if v.len() > MAX_BLOCKS {
            return None;
        }
        start = end;
    }
    Some(v)
}

/// Match `stream::Scanner`'s 64 MiB compressed-block limit even on padded Huffman tables.
#[inline]
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = ((bit / 8) as usize).saturating_add(64 << 20);
    &data[..until.min(data.len())]
}

/// Return any `Shelf`-borrowed scratch held on `dec` before leaving `decode_candidate`.
#[inline]
fn return_shelf(dec: &mut Decoder, shelf: &Shelf) {
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    {
        give_buf(&shelf.queues, &mut dec.queues);
        give_buf(&shelf.strips, &mut dec.ranks.strips);
        give_buf(&shelf.words, &mut dec.words);
        give_buf(&shelf.links, dec.scratch.inverse.links());
    }
    #[cfg(not(all(feature = "front-ranks", target_arch = "x86_64")))]
    {
        let _ = (dec, shelf);
    }
}

/// Decode one candidate block using `joined::Front` + `OpenCells::invert_ranks_with_words` when
/// eligible (zero `unsafe`, intact `b.syms` on refusal, seamless fallback to shipped reader on
/// false-magic `until` truncation), otherwise `decode_owned`. Returns `None` on any decode error,
/// overrun, or caught panic.
#[allow(clippy::too_many_arguments)]
fn decode_candidate(
    data: &[u8],
    bit: u64,
    until: u64,
    level: u32,
    k: Kernels,
    dec: &mut Decoder,
    shelf: &Shelf,
    mut take_buf: impl FnMut(usize) -> Vec<u8>,
) -> Option<Done> {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let win = item_window(data, bit);
        #[cfg_attr(
            not(all(feature = "front-ranks", target_arch = "x86_64")),
            allow(unused_mut)
        )]
        let mut by_lane = false;
        #[cfg_attr(
            not(all(feature = "front-ranks", target_arch = "x86_64")),
            allow(unused_mut)
        )]
        let mut read_ok: Option<(block::CompactSymbols, u64)> = None;

        if joined::all_bytes(win, bit) {
            tally!(Wide);
            dec.joined = None;
        } else if until.saturating_sub(bit) < joined::FULL {
            tally!(Tiny);
        } else {
            if dec.joined.is_none() && Front::able(k) {
                dec.scan = None;
                dec.joined = Front::new(k).map(Box::new);
            }
            if let Some(front) = dec.joined.as_mut() {
                #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
                {
                    borrow_buf(&shelf.strips, &mut dec.ranks.strips);
                    borrow_buf(&shelf.queues, &mut dec.queues);
                    let job = Job {
                        data: win,
                        bit,
                        until,
                        level,
                    };
                    let to = joined::Place {
                        queues: &mut dec.queues,
                        ranks: &mut dec.ranks,
                    };
                    match front.read(job, mem::take(&mut dec.syms), to) {
                        Ok((b, end)) => {
                            by_lane = true;
                            read_ok = Some((b, end));
                        }
                        Err(syms) => {
                            // Do not abort the pool on a false magic shortening `until`;
                            // fall through to the shipped reader over `win`.
                            dec.syms = syms;
                            give_buf(&shelf.queues, &mut dec.queues);
                            give_buf(&shelf.strips, &mut dec.ranks.strips);
                        }
                    }
                }
                #[cfg(not(all(feature = "front-ranks", target_arch = "x86_64")))]
                {
                    let _ = front;
                }
            }
        }

        let (mut b, end) = match read_ok {
            Some(pair) => pair,
            None => {
                if dec.syms.bytes.capacity() < MAX_SYMS {
                    dec.syms = SymBuf::default();
                }
                let mut br = Bits::at(win, bit);
                let item = block::read_item_compact_with_scratch(
                    &mut br,
                    level,
                    mem::take(&mut dec.syms),
                    dec.scan.get_or_insert_with(ScanScratch::default),
                );
                if br.overran() {
                    if let Ok((CompactItem::Block(b), _)) = item {
                        dec.syms = b.syms;
                    } else if let Ok((CompactItem::End(_), Some(s))) | Err((_, s)) = item {
                        dec.syms = s;
                    }
                    return_shelf(dec, shelf);
                    return None;
                }
                let end = br.bit_pos();
                let b = match item {
                    Ok((CompactItem::Block(b), _)) => b,
                    Ok((CompactItem::End(_), s)) => {
                        if let Some(s) = s {
                            dec.syms = s;
                        }
                        return_shelf(dec, shelf);
                        return None;
                    }
                    Err((_, s)) => {
                        dec.syms = s;
                        return_shelf(dec, shelf);
                        return None;
                    }
                };
                (b, end)
            }
        };

        let crc = b.crc;

        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        if by_lane && b.max_len >= 65_536 && crate::runs::takes_runs_compact(&b) {
            if let Some(front) = dec.joined.as_mut() {
                if let Some(n) = front.front(&b, &mut dec.ranks, &mut dec.queues, k) {
                    if n >= 65_536 && (b.orig_ptr as usize) < n {
                        borrow_buf(&shelf.links, dec.scratch.inverse.links());
                        borrow_buf(&shelf.words, &mut dec.words);
                        if dec.words.len() < crate::placed::contiguous::WORDS {
                            dec.words = vec![0; crate::placed::contiguous::WORDS];
                        }
                        let mut taken = false;
                        let done = dec.scratch.inverse.invert_ranks_with_words(
                            &dec.ranks,
                            &dec.queues,
                            &mut dec.words,
                            &mut dec.scratch.rle_runs,
                            k,
                            true,
                            &mut |rows| {
                                taken = true;
                                dec.syms = mem::take(&mut b.syms);
                                take_buf(rows)
                            },
                        );
                        return_shelf(dec, shelf);
                        if let Some((mut out, settled)) = done {
                            let computed = match settled {
                                Some(c) => Ok(c),
                                None => crate::rle::unrle_in_place(
                                    &mut out,
                                    &mut dec.scratch.rle_runs,
                                    &mut dec.scratch.ll,
                                    k,
                                ),
                            };
                            if let Ok(computed) = computed {
                                if computed == crc {
                                    return Some(Done {
                                        end,
                                        level,
                                        bytes: out,
                                        crc,
                                    });
                                }
                            }
                            return None;
                        }
                        debug_assert!(!taken, "refused before taking output buffer");
                    }
                }
            }
        }
        let _ = by_lane;
        return_shelf(dec, shelf);
        // This route builds in `links` too: one off the shelf, and back after, or every block
        // here would leave one more on it
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        borrow_buf(&shelf.links, dec.scratch.inverse.links());

        let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
            dec.syms = s;
            take_buf(n)
        });
        return_shelf(dec, shelf);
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
        return_shelf(dec, shelf);
        dec.scratch = Scratch::default();
        dec.joined = None;
        dec.scan = None;
        dec.syms = SymBuf::default();
        #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
        {
            dec.ranks = crate::runs::ranks::Ranks::default();
            dec.queues = Vec::new();
            dec.words = Vec::new();
        }
        None
    })
}

struct ScanState {
    width: usize,
    last: usize,
    active: usize,
    remaining: usize,
    stripes: Vec<Option<Vec<u64>>>,
    failed: bool,
    done: bool,
}

struct State {
    scan: ScanState,
    /// Candidate bit offsets and speculated stream levels, populated when scan barrier finishes.
    cands: Vec<u64>,
    levels: Vec<u32>,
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
    window: usize,
    floor: usize,
    free_cap: usize,
    stop: AtomicBool,
    small_blocks: AtomicU64,
    shelf: Shelf,
    state: Mutex<State>,
    /// Woken when all parallel scan stripes complete or `stop` is set.
    scan_cv: Condvar,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken with counted `notify_one` calls when claimable slots open, or `notify_all` on EOF/stop.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    fn new_single_gen(data: D, cores: usize) -> Option<(Self, usize, usize)> {
        let cores = cores.max(1);
        let bytes = data.as_ref();
        (bytes.len() as u64).checked_mul(8)?;
        let last = last_probe(bytes.len());
        let (width, active) = if last == 0 {
            (0, 0)
        } else {
            let w = last.div_ceil(cores).div_ceil(4).max(1) * 4;
            let a = last.div_ceil(w).clamp(1, cores);
            (w, a)
        };
        let window = (WINDOW_PER_CORE * cores).max(4);
        let floor = (cores + 4).min(window);
        let free_cap = window;
        let done = last == 0;
        let pool = Pool {
            data,
            window,
            floor,
            free_cap,
            stop: AtomicBool::new(false),
            small_blocks: AtomicU64::new(0),
            shelf: Shelf::default(),
            state: Mutex::new(State {
                scan: ScanState {
                    width,
                    last,
                    active,
                    remaining: active,
                    stripes: (0..active).map(|_| None).collect(),
                    failed: false,
                    done,
                },
                cands: Vec::new(),
                levels: Vec::new(),
                next: 0,
                base: 0,
                results: Vec::new(),
                ready_bytes: 0,
                free: Vec::with_capacity(free_cap),
                wait_for: None,
                workers_waiting: 0,
                stats: Stats::default(),
            }),
            scan_cv: Condvar::new(),
            front_cv: Condvar::new(),
            work_cv: Condvar::new(),
        };
        Some((pool, active, cores.saturating_sub(1)))
    }

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Submit stripe `id`'s scan result and, if this is the final stripe, merge all candidates.
    fn finish_stripe(&self, id: usize, part: Option<Vec<u64>>, extra: &[u64]) -> bool {
        let mut st = self.lock();
        if st.scan.done {
            return !st.scan.failed && !self.stop.load(Ordering::Acquire);
        }
        match part {
            Some(v) => st.scan.stripes[id] = Some(v),
            None => st.scan.failed = true,
        }
        st.scan.remaining = st.scan.remaining.saturating_sub(1);
        if st.scan.remaining == 0 {
            if st.scan.failed || self.stop.load(Ordering::Acquire) {
                st.scan.failed = true;
                st.scan.done = true;
                st.scan.stripes.clear();
                self.stop.store(true, Ordering::Release);
                drop(st);
                self.scan_cv.notify_all();
                self.front_cv.notify_all();
                self.work_cv.notify_all();
                return false;
            }
            let total: usize = st
                .scan
                .stripes
                .iter()
                .map(|s| s.as_ref().map_or(0, Vec::len))
                .sum();
            if total > MAX_BLOCKS {
                st.scan.failed = true;
                st.scan.done = true;
                st.scan.stripes.clear();
                self.stop.store(true, Ordering::Release);
                drop(st);
                self.scan_cv.notify_all();
                self.front_cv.notify_all();
                self.work_cv.notify_all();
                return false;
            }
            let mut cands = Vec::with_capacity(total + extra.len());
            for v in st.scan.stripes.drain(..).flatten() {
                cands.extend(v);
            }
            if !extra.is_empty() {
                cands.extend_from_slice(extra);
                cands.sort_unstable();
                cands.dedup();
                if cands.len() > MAX_BLOCKS {
                    st.scan.failed = true;
                    st.scan.done = true;
                    self.stop.store(true, Ordering::Release);
                    drop(st);
                    self.scan_cv.notify_all();
                    self.front_cv.notify_all();
                    self.work_cv.notify_all();
                    return false;
                }
            }
            let bytes = self.data.as_ref();
            let mut last_lvl = None;
            let levels: Vec<u32> = cands
                .iter()
                .map(|&c| {
                    if let Some(l) = header_level(bytes, c) {
                        last_lvl = Some(l);
                    }
                    last_lvl.unwrap_or(9)
                })
                .collect();
            let n = cands.len();
            st.cands = cands;
            st.levels = levels;
            st.results = (0..n).map(|_| None).collect();
            st.scan.done = true;
            drop(st);
            self.scan_cv.notify_all();
            return true;
        }
        true
    }

    /// Wait until all parallel scan stripes complete (or `stop` is set). Returns `true` if scan succeeded.
    fn wait_scan(&self) -> bool {
        let mut st = self.lock();
        while !st.scan.done && !self.stop.load(Ordering::Acquire) {
            st = self.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.scan.done && !st.scan.failed && !self.stop.load(Ordering::Acquire)
    }

    /// Scan stripe `id` (panic-safe) and submit it to the barrier.
    fn run_scan_stripe(&self, id: usize, extra: &[u64]) -> bool {
        let (width, last, should_scan) = {
            let st = self.lock();
            (st.scan.width, st.scan.last, id < st.scan.active)
        };
        if !should_scan {
            return true;
        }
        struct AbortGuard<'p, D: AsRef<[u8]>>(&'p Pool<D>, bool);
        impl<D: AsRef<[u8]>> Drop for AbortGuard<'_, D> {
            fn drop(&mut self) {
                if !self.1 {
                    self.0.halt();
                }
            }
        }
        let mut guard = AbortGuard(self, false);
        let part = catch_unwind(AssertUnwindSafe(|| {
            scan_stripe(self.data.as_ref(), id, width, last, &self.stop)
        }))
        .unwrap_or(None);
        // (the merge reads the caller's input too: the guard stays armed until it is over)
        let ok = self.finish_stripe(id, part, extra);
        guard.1 = true;
        ok
    }

    #[inline]
    fn can_claim(&self, st: &State) -> bool {
        if st.next >= st.cands.len() {
            return false;
        }
        let ahead = st.next.saturating_sub(st.base);
        if ahead >= self.window {
            return false;
        }
        ahead < self.floor || st.ready_bytes < READY_BYTE_CAP
    }

    /// Count how many workers to wake after `base`/`ready_bytes` moved.
    #[inline]
    fn wake_count(&self, st: &State) -> (usize, bool) {
        if st.workers_waiting == 0 {
            return (0, false);
        }
        if st.next >= st.cands.len() {
            return (0, true);
        }
        if !self.can_claim(st) {
            return (0, false);
        }
        let rem = st.cands.len() - st.next;
        let ahead = st.next.saturating_sub(st.base);
        let win_room = self.window.saturating_sub(ahead);
        let open = if st.ready_bytes < READY_BYTE_CAP {
            win_room.min(rem)
        } else {
            self.floor.saturating_sub(ahead).min(win_room).min(rem)
        };
        if open >= st.workers_waiting {
            (0, true)
        } else {
            (open, false)
        }
    }

    /// Background worker: claim the next eligible candidate, sleeping on `work_cv` if throttled.
    fn claim_work_blocking(&self) -> Option<(usize, u64, u64, u32)> {
        let mut st = self.lock();
        let len_bits = (self.data.as_ref().len() as u64) * 8;
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if st.next < st.base {
                st.next = st.base;
            }
            if st.next >= st.cands.len() {
                return None;
            }
            if self.can_claim(&st) {
                let i = st.next;
                st.next += 1;
                let bit = st.cands[i];
                let until = st.cands.get(i + 1).copied().unwrap_or(len_bits);
                let level = st.levels[i];
                return Some((i, bit, until, level));
            }
            st.workers_waiting += 1;
            st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.workers_waiting -= 1;
        }
    }

    /// Calling thread: claim one candidate without blocking if any is eligible.
    fn try_claim_work(&self) -> Option<(usize, u64, u64, u32)> {
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let len_bits = (self.data.as_ref().len() as u64) * 8;
        let mut st = self.lock();
        if st.next < st.base {
            st.next = st.base;
        }
        if self.can_claim(&st) {
            let i = st.next;
            st.next += 1;
            let bit = st.cands[i];
            let until = st.cands.get(i + 1).copied().unwrap_or(len_bits);
            let level = st.levels[i];
            Some((i, bit, until, level))
        } else {
            None
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Blocks `< POOLED_FROM` use a fresh small buffer without locking so hot pooled buffers keep
    /// their ~900 KiB initialized length.
    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            self.small_blocks.fetch_add(1, Ordering::Relaxed);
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
                Vec::with_capacity(n + n / 16 + 64)
            }
        }
    }

    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>, discarded: &mut Vec<Vec<u8>>) {
        if v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free.len() < self.free_cap
        {
            st.free.push(v);
        } else if v.capacity() > 0 {
            discarded.push(v);
        }
    }

    fn recycle(&self, v: Vec<u8>) {
        if v.len() < POOLED_FROM || v.capacity() < POOLED_FROM || v.capacity() > MAX_POOLED_CAP {
            return;
        }
        let mut discarded = None;
        let mut st = self.lock();
        if st.free.len() < self.free_cap {
            st.free.push(v);
        } else {
            discarded = Some(v);
        }
        drop(st);
        drop(discarded);
    }

    /// Publish candidate `i`'s result, waking `front_cv` only if the calling thread waits on `i`.
    fn publish(&self, i: usize, res: Option<Done>, from_main: bool) {
        let mut discarded = None;
        let mut st = self.lock();
        if from_main {
            st.stats.main_decoded += 1;
        } else {
            st.stats.worker_decoded += 1;
        }
        let wake_front = if i >= st.base {
            if let Some(ref d) = res {
                st.ready_bytes = st.ready_bytes.saturating_add(d.bytes.len());
            }
            st.results[i] = Some(res);
            st.wait_for == Some(i)
        } else {
            if let Some(d) = res {
                let v = d.bytes;
                if v.len() >= POOLED_FROM
                    && v.capacity() >= POOLED_FROM
                    && v.capacity() <= MAX_POOLED_CAP
                    && st.free.len() < self.free_cap
                {
                    st.free.push(v);
                } else {
                    discarded = Some(v);
                }
            }
            false
        };
        drop(st);
        drop(discarded);
        if wake_front {
            self.front_cv.notify_one();
        }
    }

    /// Recycle `prev` (if any), advance `base` to `i` (discarding any skipped false-magic results
    /// in `base..i`), and take `results[i]` if already published — all in one lock acquisition.
    /// Rejected/oversized buffers are dropped outside the lock.
    fn recycle_and_take(&self, prev: Option<Vec<u8>>, i: usize) -> Option<Option<Done>> {
        let mut discarded = Vec::new();
        let prev = prev.and_then(|v| {
            if v.len() >= POOLED_FROM
                && v.capacity() >= POOLED_FROM
                && v.capacity() <= MAX_POOLED_CAP
            {
                Some(v)
            } else {
                drop(v);
                None
            }
        });
        let mut st = self.lock();
        if let Some(v) = prev {
            self.recycle_locked(&mut st, v, &mut discarded);
        }
        let mut moved = false;
        if st.base < i {
            let old = st.base;
            for j in old..i {
                if let Some(Some(d)) = st.results[j].take() {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                    self.recycle_locked(&mut st, d.bytes, &mut discarded);
                }
            }
            st.base = i;
            if st.next < i {
                st.next = i;
            }
            moved = true;
        }
        let taken = st.results[i].take();
        if let Some(ref inner) = taken {
            if let Some(ref d) = inner {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
            }
            st.base = i + 1;
            if st.next < st.base {
                st.next = st.base;
            }
            moved = true;
        }
        let (wake_n, wake_all) = if moved {
            self.wake_count(&st)
        } else {
            (0, false)
        };
        drop(st);
        drop(discarded);
        if wake_all {
            self.work_cv.notify_all();
        } else {
            for _ in 0..wake_n {
                self.work_cv.notify_one();
            }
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

    fn worker_loop(&self, id: usize, k: Kernels) {
        if !self.run_scan_stripe(id, &[]) {
            return;
        }
        if !self.wait_scan() {
            return;
        }
        if id >= self.lock().cands.len() {
            return;
        }
        let mut dec = Decoder::default();
        let data = self.data.as_ref();
        while let Some((i, bit, until, level)) = self.claim_work_blocking() {
            let res = decode_candidate(data, bit, until, level, k, &mut dec, &self.shelf, |n| {
                self.take_buf(n)
            });
            self.publish(i, res, false);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        {
            let mut st = self.lock();
            st.scan.failed = true;
            st.scan.done = true;
        }
        self.scan_cv.notify_all();
        self.front_cv.notify_all();
        self.work_cv.notify_all();
    }
}

/// Exact stream/block chain walker (non-blocking so the calling thread can assist with decoding
/// whenever the next frontier block is still in flight).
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
    fn try_next<D: AsRef<[u8]>>(&mut self, pool: &Pool<D>, prev: &mut Option<Vec<u8>>) -> NextStep {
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
                    let idx = {
                        let st = pool.lock();
                        st.cands.binary_search(&self.bit).ok()
                    };
                    let Some(i) = idx else {
                        return NextStep::Fallback;
                    };
                    let Some(ready) = pool.recycle_and_take(prev.take(), i) else {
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
/// single-generation parallel `magic_scan` + `joined::Front` + `OpenCells` L1-tiled fused
/// `spell_settle` and `POOLED_FROM`-guarded LIFO recycled buffers, delivering each verified block
/// in order to `sink`.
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
    let Some((pool, active, bg)) = Pool::new_single_gen(data, cores) else {
        stream_fallback(data, threads, k, 0, sink)?;
        return Ok(Stats {
            fallback: true,
            ..Stats::default()
        });
    };
    let mut delivered = 0u64;
    let mut blocks_delivered = 0u64;
    let pool_ref = &pool;
    let spawn_bg = if active == 0 { 0 } else { bg };
    let ok = std::thread::scope(|s| {
        struct Halt<'p, 'a>(&'p Pool<&'a [u8]>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(pool_ref);
        for id in 1..=spawn_bg {
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker_loop(id, k))
                .is_err()
            {
                pool_ref.halt();
                return false;
            }
        }
        if active > 0 {
            if !pool_ref.run_scan_stripe(0, extra) || !pool_ref.wait_scan() {
                return false;
            }
        } else if !extra.is_empty() {
            return false;
        }
        let mut walk = Walk::default();
        let mut dec = Decoder::default();
        let mut prev: Option<Vec<u8>> = None;
        let ret = loop {
            match walk.try_next(pool_ref, &mut prev) {
                NextStep::Done(done) => {
                    delivered += done.bytes.len() as u64;
                    blocks_delivered += 1;
                    sink(&done.bytes);
                    prev = Some(done.bytes);
                }
                NextStep::Eof => break true,
                NextStep::Fallback => break false,
                NextStep::Waiting(need_i) => {
                    if let Some(v) = prev.take() {
                        pool_ref.recycle(v);
                    }
                    if let Some((j, bit, until, level)) = pool_ref.try_claim_work() {
                        let res = decode_candidate(
                            data,
                            bit,
                            until,
                            level,
                            k,
                            &mut dec,
                            &pool_ref.shelf,
                            |n| pool_ref.take_buf(n),
                        );
                        pool_ref.publish(j, res, true);
                    } else {
                        pool_ref.wait_for(need_i);
                    }
                }
            }
        };
        if let Some(v) = prev.take() {
            pool_ref.recycle(v);
        }
        ret
    });
    let mut stats = pool.lock().stats;
    stats.small_blocks = pool.small_blocks.load(Ordering::Relaxed);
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
/// Spawns `workers` background threads once: they run parallel magic scanning, synchronize on a
/// single barrier, and immediately enter block decoding (`workers + 1` active cores total).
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
        let Some((pool, active, bg)) = Pool::new_single_gen(data.clone(), total_cores) else {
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
        let spawn_bg = if active == 0 { 0 } else { bg };
        let mut handles = Vec::with_capacity(spawn_bg);
        let mut spawn_ok = true;
        for id in 1..=spawn_bg {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker_loop(id, k)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    break;
                }
            }
        }
        // (the reader owns the workers before the caller's own stripe runs, so that a panic in the
        // input here joins them)
        let mut lent = Lent {
            data,
            pool: Some(pool.clone()),
            workers: handles,
            walk: Walk::default(),
            decoder: Decoder::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: false,
        };
        let scan_ok = if spawn_ok && active > 0 {
            pool.run_scan_stripe(0, &[]) && pool.wait_scan()
        } else {
            spawn_ok
        };
        if !scan_ok {
            lent.fell_back = true;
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
        let mut prev = self.cur.take().map(|d| d.bytes);
        if self.fell_back {
            return Err(self.delivered);
        }
        let Some(pool) = self.pool.as_ref() else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let k = self.kernels;
        loop {
            match self.walk.try_next(pool, &mut prev) {
                NextStep::Done(d) => {
                    self.delivered += d.bytes.len() as u64;
                    return Ok(Some(&self.cur.insert(d).bytes));
                }
                NextStep::Eof => {
                    if let Some(v) = prev.take() {
                        pool.recycle(v);
                    }
                    self.stop();
                    return Ok(None);
                }
                NextStep::Fallback => {
                    if let Some(v) = prev.take() {
                        pool.recycle(v);
                    }
                    self.fell_back = true;
                    self.stop();
                    return Err(self.delivered);
                }
                NextStep::Waiting(need_i) => {
                    if let Some(v) = prev.take() {
                        pool.recycle(v);
                    }
                    if let Some((j, bit, until, level)) = pool.try_claim_work() {
                        let res = decode_candidate(
                            pool.data.as_ref(),
                            bit,
                            until,
                            level,
                            k,
                            &mut self.decoder,
                            &pool.shelf,
                            |n| pool.take_buf(n),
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
            drop(st);
            pool.shelf.clear();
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
            drop(st);
            pool.shelf.clear();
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
        let big = make_text(420_000);
        let big_enc = compress(&big, "-1");
        let tiny = b"tiny runt block".to_vec();
        let mut enc = big_enc.clone();
        enc.extend(compress(&tiny, "-1"));
        enc.extend(big_enc.clone());
        enc.extend(big_enc.clone());
        enc.extend(big_enc);
        let want = [big.clone(), tiny, big.clone(), big.clone(), big].concat();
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
            assert!(
                stats.pool_hits >= 1,
                "large blocks reused pooled buffer: t={t} stats={stats:?}"
            );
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

    /// An input whose `as_ref` panics once, at its `at`-th call
    #[derive(Clone)]
    struct Panicky(Arc<Vec<u8>>, Arc<AtomicU64>, u64);
    impl AsRef<[u8]> for Panicky {
        fn as_ref(&self) -> &[u8] {
            if self.1.fetch_add(1, Ordering::SeqCst) == self.2 {
                panic!("the input panics at call {}", self.2);
            }
            &self.0
        }
    }

    /// Wherever the input panics, the merge of the scan's stripes included, the reader ends
    #[test]
    fn a_panicking_input_never_hangs_the_scan_barrier() {
        let enc = Arc::new(compress(&make_text(600_000), "-1"));
        for at in 0..32 {
            let (tx, rx) = std::sync::mpsc::channel();
            let data = Panicky(enc.clone(), Arc::default(), at);
            std::thread::spawn(move || {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    let mut lent = Lent::new(data, 3);
                    while let Ok(Some(_)) = lent.next() {}
                }));
                let _ = tx.send(());
            });
            rx.recv_timeout(std::time::Duration::from_secs(20))
                .unwrap_or_else(|_| panic!("call {at}: hung"));
        }
    }

    /// The blocks that the rank route declines return what they borrow: the shelf holds no more
    /// buffers than there are threads, however long the file
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[test]
    fn the_shelf_does_not_grow_with_the_file() {
        let enc = compress(&make_text(4_000_000), "-9").repeat(12);
        let mut lent = Lent::new(enc, 3);
        let mut blocks = 0;
        while lent.next().unwrap().is_some() {
            blocks += 1;
            let shelf = &lent.pool.as_ref().unwrap().shelf;
            for held in [
                shelf.links.lock().unwrap().len(),
                shelf.strips.lock().unwrap().len(),
                shelf.queues.lock().unwrap().len(),
                shelf.words.lock().unwrap().len(),
            ] {
                assert!(held <= 4, "{held} buffers after {blocks} blocks");
            }
        }
        assert!(blocks >= 48, "{blocks} blocks");
    }

    #[test]
    fn bzreader_parallel_in_memory_uses_par_fused_lent_exact_and_early_drop() {
        let raw = make_text(320_000);
        let enc = compress(&raw, "-1");
        for workers in [0, 1, 3] {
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

            let mut r2 = crate::BzReader::parallel_in_memory_as(enc.clone(), 4, Some(workers));
            let mut head = [0u8; 16];
            r2.read_exact(&mut head).unwrap();
            assert_eq!(&head, &raw[..16]);
            drop(r2);
        }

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
    fn full_open_and_wide_blocks_joined_front_and_false_magics() {
        // Large repetitive JSON blocks trigger joined::Front + Dense::beside + invert_ranks_with_words,
        // interleaved with a 256-byte-alphabet block and injected false magics.
        let mut full = Vec::with_capacity(1_900_000);
        for i in 0..35_000u32 {
            full.extend_from_slice(
                format!(
                    "  <page><id>{}</id><ns>{}</ns><title>Item_{}</title></page>\n",
                    i * 7 % 99_991,
                    i % 14,
                    i % 521
                )
                .as_bytes(),
            );
        }
        let mut wide = full[..200_000].to_vec();
        wide.extend(0u8..=255);
        let mut enc = compress(&full, "-9");
        enc.extend(compress(&wide, "-9"));
        enc.extend(compress(&full[..900_000], "-9"));
        let want = [full.clone(), wide, full[..900_000].to_vec()].concat();
        // Inject false candidates inside compressed payload bytes (shortening `until`).
        let extra: Vec<u64> = (64..(enc.len() as u64) * 8).step_by(4099).collect();
        for t in [1, 2, 4] {
            let mut out = Vec::new();
            let stats = decode_into_inner(&enc, t, Kernels::detect(), &extra, |b| {
                out.extend_from_slice(b)
            })
            .unwrap();
            assert!(!stats.fallback, "threads={t}");
            assert_eq!(out, want, "threads={t}");
        }
    }

    #[test]
    fn panicking_as_ref_does_not_hang_or_leak() {
        use std::sync::atomic::AtomicUsize;
        #[derive(Clone)]
        struct Flaky(Vec<u8>, Arc<AtomicUsize>);
        impl AsRef<[u8]> for Flaky {
            fn as_ref(&self) -> &[u8] {
                if self.1.fetch_add(1, Ordering::Relaxed) >= 4 {
                    panic!("injected AsRef panic");
                }
                &self.0
            }
        }
        let raw = make_text(200_000);
        let enc = compress(&raw, "-1");
        let calls = Arc::new(AtomicUsize::new(0));
        let res = catch_unwind(AssertUnwindSafe(|| {
            let mut l = Lent::new(Flaky(enc, calls), 3);
            let _ = l.next();
        }));
        // Either cleanly fell back or unwound without hanging.
        let _ = res;
    }
}
