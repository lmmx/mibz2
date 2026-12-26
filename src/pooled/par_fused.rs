//! Parallel-scan + L1-tiled fused `spell_settle` + recycled-buffer pool (`10t_par_fused`,
//! feature `par-fused`, investigation `decoder-composition--par-fused-10t`, cost planner rank 1
//! `#3759`).
//!
//! Composes:
//! 1. **Parallel magic scan across all `threads` cores** (including the calling thread as stripe
//!    0), reusing `pooled::find_blocks` with `MAX_BLOCKS` dense-magic bounding every 64 KiB. The
//!    threads that scan are the threads that decode: one generation, spawned and joined once;
//! 2. **Parallel Huffman scan + decode across all `threads` cores** (`threads - 1` background
//!    threads plus the calling thread cooperatively assisting whenever the ordered frontier block
//!    is still in flight);
//! 3. **L1-tiled fused `spell_settle`** (`decode_owned` with `OpenCells::invert_and_unrle_runs`,
//!    avoiding separate RLE1 and CRC passes over cold buffers);
//! 4. **`POOLED_FROM`-guarded shared LIFO recycled worker output buffers** (matching
//!    `StreamDecoder`'s buffer-length preservation so small `< 64 KiB` blocks never shorten a hot
//!    ~900 KiB pooled buffer and `pass1`'s `out.resize` avoids redundant zero-fills, and
//!    avoiding `10t_direct`'s demand-zero page-fault tax on a fresh 839 MB destination);
//! 5. **Counted condition-variable wakeups** (`front_cv` woken only when the awaited frontier
//!    block lands; `work_cv` woken at most once for each candidate that a delivery makes
//!    claimable, and for every parked worker once none are left to claim: `Pool::grant`).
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

/// How the stride-4 magic scan is divided: `active` stripes of `width` bytes up to `last`.
#[derive(Clone, Copy)]
struct Stripes {
    last: usize,
    width: usize,
    active: usize,
}

impl Stripes {
    fn new(len: usize, cores: usize) -> Option<Self> {
        (len as u64).checked_mul(8)?;
        let last = last_probe(len);
        let width = last.div_ceil(cores).div_ceil(4).max(1) * 4;
        // (an input too short to hold a magic is one empty stripe, the calling thread's)
        let active = last.div_ceil(width).clamp(1, cores);
        Some(Stripes {
            last,
            width,
            active,
        })
    }

    /// The magics of stripe `i`. Checks `MAX_BLOCKS` and `stop` every 64 KiB, so hostile dense
    /// magics refuse before large allocations and a halted pool's scan ends promptly.
    fn scan(&self, data: &[u8], i: usize, stop: &AtomicBool) -> Option<Vec<u64>> {
        let mut v = Vec::new();
        let mut start = i * self.width;
        let end = (start + self.width).min(self.last);
        while start < end {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let to = (start + (64 << 10)).min(end);
            find_blocks(data, start, to, &mut v);
            if v.len() > MAX_BLOCKS {
                return None;
            }
            start = to;
        }
        Some(v)
    }
}

/// What the scan found: every candidate block's bit, ascending, and the level it decodes at.
struct Plan {
    cands: Vec<u64>,
    levels: Vec<u32>,
}

impl Plan {
    /// The stripes' magics in order, with `extra` (tests) merged in; `None` past `MAX_BLOCKS`.
    fn new(data: &[u8], parts: Vec<Vec<u64>>, extra: &[u64]) -> Option<Self> {
        if parts.iter().map(Vec::len).sum::<usize>() > MAX_BLOCKS {
            return None;
        }
        let mut cands = parts.concat();
        if !extra.is_empty() {
            cands.extend_from_slice(extra);
            cands.sort_unstable();
            cands.dedup();
            if cands.len() > MAX_BLOCKS {
                return None;
            }
        }
        let mut last = None;
        let levels = cands
            .iter()
            .map(|&c| {
                if let Some(l) = header_level(data, c) {
                    last = Some(l);
                }
                last.unwrap_or(9)
            })
            .collect();
        Some(Plan { cands, levels })
    }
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

/// The scan's barrier. The thread that brings in the last stripe publishes the plan.
struct Scan {
    /// Each stripe's magics, once scanned.
    parts: Vec<Vec<u64>>,
    /// Stripes not yet in.
    missing: usize,
    /// The scan is over: `Pool::plan` is set, or `Pool::stop` is and there will be none.
    over: bool,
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
    /// Workers parked on `work_cv` that no permit has been granted to.
    parked: usize,
    /// Wakeups granted to parked workers and not yet taken up. A worker leaves `work_cv` only
    /// by taking one (or on `stop`).
    permits: usize,
    stats: Stats,
}

struct Pool<D> {
    data: D,
    stripes: Stripes,
    /// Candidates added to the scan's own (tests).
    extra: Vec<u64>,
    scan: Mutex<Scan>,
    /// Woken once, when the scan is over.
    scan_cv: Condvar,
    /// Set before `Scan::over`, by the thread that ends the scan.
    plan: OnceLock<Plan>,
    window: usize,
    floor: usize,
    free_cap: usize,
    stop: AtomicBool,
    state: Mutex<State>,
    /// Woken specifically when `results[wait_for]` lands or `stop` is set.
    front_cv: Condvar,
    /// Woken once for each permit granted (`grant`), or for all when `stop` is set.
    work_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    /// A pool whose input is not yet scanned. Every thread of it calls `scan` first.
    fn new(data: D, cores: usize, extra: &[u64]) -> Option<Self> {
        let cores = cores.max(1);
        let stripes = Stripes::new(data.as_ref().len(), cores)?;
        let window = (WINDOW_PER_CORE * cores).max(4);
        let floor = (cores + 4).min(window);
        let free_cap = window;
        Some(Pool {
            data,
            stripes,
            extra: extra.to_vec(),
            scan: Mutex::new(Scan {
                parts: vec![Vec::new(); stripes.active],
                missing: stripes.active,
                over: false,
            }),
            scan_cv: Condvar::new(),
            plan: OnceLock::new(),
            window,
            floor,
            free_cap,
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                next: 0,
                base: 0,
                results: Vec::new(),
                ready_bytes: 0,
                free: Vec::with_capacity(free_cap),
                wait_for: None,
                parked: 0,
                permits: 0,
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

    fn lock_scan(&self) -> MutexGuard<'_, Scan> {
        self.scan.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Thread `i`'s part of the scan (the calling thread is 0): its stripe, if it has one, then
    /// the wait for the rest. `None` when the pool halted or the input was refused.
    ///
    /// Never unwinds and always counts its stripe in or halts the pool, so no thread waits for
    /// a stripe that will not come.
    fn scan(&self, i: usize) -> Option<&Plan> {
        if i < self.stripes.active {
            let part = catch_unwind(AssertUnwindSafe(|| {
                self.stripes.scan(self.data.as_ref(), i, &self.stop)
            }));
            let ok = part.ok().flatten().is_some_and(|part| {
                let mut sc = self.lock_scan();
                sc.parts[i] = part;
                sc.missing -= 1;
                if sc.missing > 0 {
                    return true;
                }
                let parts = mem::take(&mut sc.parts);
                drop(sc);
                catch_unwind(AssertUnwindSafe(|| self.publish_plan(parts))).unwrap_or(false)
            });
            if !ok {
                self.halt();
            }
        }
        let mut sc = self.lock_scan();
        while !sc.over {
            sc = self.scan_cv.wait(sc).unwrap_or_else(|e| e.into_inner());
        }
        drop(sc);
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        self.plan.get()
    }

    /// The last stripe is in: set the plan and its result slots, then let every thread go.
    fn publish_plan(&self, parts: Vec<Vec<u64>>) -> bool {
        let Some(plan) = Plan::new(self.data.as_ref(), parts, &self.extra) else {
            return false;
        };
        self.lock().results.resize_with(plan.cands.len(), || None);
        let _ = self.plan.set(plan);
        self.lock_scan().over = true;
        self.scan_cv.notify_all();
        true
    }

    /// How many candidates may be claimed now: claiming one lowers this by one, and only a
    /// delivery (`try_take`) raises it.
    #[inline]
    fn claimable(&self, st: &State) -> usize {
        let ahead = st.next.saturating_sub(st.base);
        let limit = if st.ready_bytes < READY_BYTE_CAP {
            self.window
        } else {
            self.floor
        };
        limit
            .saturating_sub(ahead)
            .min(st.results.len().saturating_sub(st.next))
    }

    /// After a delivery: grant parked workers a permit for each claimable candidate that has
    /// none, or all of them one once every candidate is claimed, so that they finish. Returns
    /// how many to wake.
    ///
    /// The invariant, whenever `state` is unlocked and `stop` is not set: no worker is parked
    /// without a permit while more candidates are claimable than permits are out. A worker
    /// parks only when nothing is claimable; claims and publications only lower `claimable`;
    /// taking up a permit is followed, under the same lock, by a claim or by finding nothing
    /// (another thread may have claimed the candidate first).
    #[inline]
    fn grant(&self, st: &mut State) -> usize {
        let n = if st.next >= st.results.len() {
            st.parked
        } else {
            self.claimable(st).saturating_sub(st.permits).min(st.parked)
        };
        st.parked -= n;
        st.permits += n;
        n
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
            if st.next >= st.results.len() {
                return None;
            }
            if self.claimable(&st) > 0 {
                let i = st.next;
                st.next += 1;
                return Some(i);
            }
            st.parked += 1;
            while st.permits == 0 {
                if self.stop.load(Ordering::Acquire) {
                    return None;
                }
                st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            st.permits -= 1;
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
        if self.claimable(&st) > 0 {
            let i = st.next;
            st.next += 1;
            Some(i)
        } else {
            None
        }
    }

    /// Take an output buffer once the block's row count `n` is known.
    /// Blocks `< POOLED_FROM` use a fresh small buffer so hot pooled buffers keep their ~900 KiB
    /// initialized length (`pass1`'s `out.resize` avoids redundant zero-fill), and take no lock:
    /// `small` carries the count to `publish`.
    fn take_buf(&self, n: usize, small: &mut bool) -> Vec<u8> {
        if n < POOLED_FROM {
            *small = true;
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

    /// Keep `v` for the next large block, or give it back for the caller to free once it has
    /// unlocked `state`.
    #[inline]
    fn recycle_locked(&self, st: &mut State, v: Vec<u8>) -> Option<Vec<u8>> {
        if v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free.len() < self.free_cap
        {
            st.free.push(v);
            None
        } else {
            Some(v)
        }
    }

    /// Publish candidate `i`'s result, waking `front_cv` only if the calling thread waits on `i`.
    fn publish(&self, i: usize, res: Option<Done>, from_main: bool, small: bool) {
        let mut unkept = None;
        let mut st = self.lock();
        st.stats.small_blocks += u64::from(small);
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
                unkept = self.recycle_locked(&mut st, d.bytes);
            }
            false
        };
        drop(st);
        drop(unkept);
        if wake_front {
            self.front_cv.notify_one();
        }
    }

    /// One delivery step under one lock: recycle `spent` (the block delivered last), advance
    /// `base` to `i` (discarding and recycling any skipped false-magic results in `base..i`)
    /// and take `results[i]` if already published.
    fn try_take(&self, i: usize, spent: &mut Option<Vec<u8>>) -> Option<Option<Done>> {
        let mut _unkept = None;
        let mut skipped = Vec::new();
        let mut st = self.lock();
        if let Some(v) = spent.take() {
            _unkept = self.recycle_locked(&mut st, v);
        }
        for j in st.base..i {
            if let Some(Some(d)) = st.results[j].take() {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                skipped.extend(self.recycle_locked(&mut st, d.bytes));
            }
        }
        st.base = st.base.max(i);
        let taken = st.results[i].take();
        if let Some(ref inner) = taken {
            if let Some(ref d) = inner {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
            }
            // Advance base past this delivered block so the window opens immediately.
            st.base = i + 1;
        }
        st.next = st.next.max(st.base);
        let wake = self.grant(&mut st);
        drop(st);
        for _ in 0..wake {
            self.work_cv.notify_one();
        }
        // (`_unkept` and `skipped` are freed here, unlocked)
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

    /// Background worker `i`'s whole life: its part of the scan, then blocks until none are left.
    fn worker(&self, i: usize, k: Kernels) {
        let Some(plan) = self.scan(i) else {
            return;
        };
        let mut dec = Decoder::default();
        let data = self.data.as_ref();
        while let Some(i) = self.claim_work_blocking() {
            self.decode(data, plan, i, k, &mut dec, false);
        }
    }

    /// Decode claimed candidate `i` and publish what came of it. `data` is the pool's own: a
    /// claim must always be published, so nothing here may call the input's `as_ref`.
    #[inline]
    fn decode(
        &self,
        data: &[u8],
        plan: &Plan,
        i: usize,
        k: Kernels,
        dec: &mut Decoder,
        from_main: bool,
    ) {
        let mut small = false;
        let res = decode_candidate(data, plan.cands[i], plan.levels[i], k, dec, |n| {
            self.take_buf(n, &mut small)
        });
        self.publish(i, res, from_main, small);
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        self.lock_scan().over = true;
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
    Waiting(usize),
    Fallback,
}

impl Walk {
    /// `spent` is the block delivered last, recycled with the next one's `try_take`.
    fn try_next<D: AsRef<[u8]>>(
        &mut self,
        pool: &Pool<D>,
        plan: &Plan,
        spent: &mut Option<Vec<u8>>,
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
                    let Ok(i) = plan.cands.binary_search(&self.bit) else {
                        return NextStep::Fallback;
                    };
                    let Some(ready) = pool.try_take(i, spent) else {
                        return NextStep::Waiting(i);
                    };
                    let Some(done) = ready else {
                        return NextStep::Fallback;
                    };
                    if done.level != level {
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
        for i in 1..=bg {
            if std::thread::Builder::new()
                .spawn_scoped(s, move || pool_ref.worker(i, k))
                .is_err()
            {
                pool_ref.halt();
                return false;
            }
        }
        let Some(plan) = pool_ref.scan(0) else {
            return false;
        };
        let mut walk = Walk::default();
        let mut dec = Decoder::default();
        let mut spent = None;
        loop {
            match walk.try_next(pool_ref, plan, &mut spent) {
                NextStep::Done(done) => {
                    delivered += done.bytes.len() as u64;
                    blocks_delivered += 1;
                    sink(&done.bytes);
                    spent = Some(done.bytes);
                }
                NextStep::Eof => return true,
                NextStep::Fallback => return false,
                NextStep::Waiting(need_i) => {
                    if let Some(j) = pool_ref.try_claim_work() {
                        pool_ref.decode(data, plan, j, k, &mut dec, true);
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
        // (free the pool's buffers before the stream decoder allocates its own)
        drop(pool);
        stream_fallback(data, threads, k, delivered, sink)?;
        Ok(stats)
    }
}

/// Lending pull-based reader backing `BzReader::parallel_in_memory` under feature `par-fused`.
/// Spawns `workers` background threads, once, to scan and then decode, and lets the calling thread cooperatively decode on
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
        let mut lent = Lent {
            data,
            pool: Some(pool.clone()),
            workers: Vec::with_capacity(workers),
            walk: Walk::default(),
            decoder: Decoder::default(),
            kernels: k,
            cur: None,
            delivered: 0,
            fell_back: false,
        };
        for i in 1..=workers {
            let p = pool.clone();
            match std::thread::Builder::new().spawn(move || p.worker(i, k)) {
                Ok(h) => lent.workers.push(h),
                Err(_) => {
                    pool.halt();
                    break;
                }
            }
        }
        if pool.scan(0).is_none() {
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
        let mut spent = self.cur.take().map(|d| d.bytes);
        if self.fell_back {
            return Err(self.delivered);
        }
        let Some((pool, plan)) = self.pool.as_ref().and_then(|p| Some((p, p.plan.get()?))) else {
            self.fell_back = true;
            return Err(self.delivered);
        };
        let k = self.kernels;
        loop {
            match self.walk.try_next(pool, plan, &mut spent) {
                NextStep::Done(d) => {
                    self.delivered += d.bytes.len() as u64;
                    return Ok(Some(&self.cur.insert(d).bytes));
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
                    let data = pool.data.as_ref();
                    if let Some(j) = pool.try_claim_work() {
                        pool.decode(data, plan, j, k, &mut self.decoder, true);
                    } else {
                        pool.wait_for(need_i);
                    }
                }
            }
        }
    }
}

impl<D: AsRef<[u8]> + Send + Sync + 'static> Lent<D> {
    fn stop(&mut self) {
        if let Some(ref pool) = self.pool {
            pool.halt();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        if let Some(ref pool) = self.pool {
            // (a refused scan leaves the stripes that were in)
            pool.lock_scan().parts = Vec::new();
            let mut st = pool.lock();
            st.free = Vec::new();
            st.results.iter_mut().for_each(|r| *r = None);
            st.ready_bytes = 0;
        }
    }
}

impl<D: AsRef<[u8]> + Send + Sync + 'static> Drop for Lent<D> {
    fn drop(&mut self) {
        self.stop();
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

    /// Run `f` on its own thread and fail, rather than hang the suite, if it does not finish.
    fn finishes<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        let h = std::thread::spawn(move || tx.send(f()));
        match rx.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(v) => v,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("{what}: hung"),
            Err(_) => std::panic::resume_unwind(h.join().unwrap_err()),
        }
    }

    /// The bytes and the error of the public reader on `workers` pool workers, or `parallel`.
    fn read_all(data: &[u8], workers: Option<usize>) -> (Vec<u8>, Option<String>) {
        let mut r = crate::BzReader::parallel_in_memory_as(data.to_vec(), 4, workers);
        let mut out = Vec::new();
        loop {
            match r.fill_buf() {
                Ok([]) => return (out, None),
                Ok(b) => {
                    out.extend_from_slice(b);
                    let n = b.len();
                    r.consume(n);
                }
                Err(e) => return (out, Some(format!("{:?} {e}", e.kind()))),
            }
        }
    }

    /// Streams whose blocks fall on every side of the pool's size limits: empty, one byte,
    /// around `POOLED_FROM`, whole level-1 and level-9 blocks, and a run block above
    /// `MAX_POOLED_CAP`.
    fn mixed_sizes() -> (Vec<u8>, Vec<u8>) {
        let (mut raw, mut enc) = (Vec::new(), Vec::new());
        for (n, level) in [
            (900_000, "-9"),
            (1, "-1"),
            (0, "-1"),
            (POOLED_FROM - 1, "-1"),
            (POOLED_FROM, "-1"),
            (POOLED_FROM + 1, "-2"),
            (250_000, "-1"),
            (24, "-9"),
            (1_100_000, "-9"),
        ] {
            let part = if n % 2 == 0 {
                make_text(n)
            } else {
                make_noise(n)
            };
            enc.extend(compress(&part, level));
            raw.extend(part);
        }
        let runs = vec![b'r'; 5_000_000];
        enc.extend(compress(&runs, "-1"));
        raw.extend(runs);
        (raw, enc)
    }

    #[test]
    fn mixed_block_sizes_are_exact_at_every_width() {
        let (raw, enc) = mixed_sizes();
        let (raw, enc) = (raw.repeat(3), enc.repeat(3));
        for workers in [0, 1, 3, 9, 19] {
            let (enc, raw) = (enc.clone(), raw.clone());
            finishes("mixed sizes", move || {
                let (out, err) = read_all(&enc, Some(workers));
                assert_eq!(err, None, "workers={workers}");
                assert!(out == raw, "workers={workers}: output differs");
                let mut out = Vec::new();
                let stats = decode_into_with_stats(&enc, workers + 1, |b| out.extend_from_slice(b))
                    .unwrap();
                assert!(out == raw && !stats.fallback, "threads={}", workers + 1);
                assert_eq!(
                    stats.main_decoded + stats.worker_decoded,
                    stats.pool_hits + stats.pool_misses + stats.small_blocks,
                    "every block took one buffer: {stats:?}"
                );
            });
        }
    }

    /// Dropped after any number of blocks, whatever the workers are doing, the reader joins
    /// them all and frees the pool.
    #[test]
    fn dropping_at_any_block_joins_every_worker() {
        let (_, enc) = mixed_sizes();
        for workers in [1, 3, 9] {
            for blocks in 0..14 {
                for pause in [false, true] {
                    let enc = enc.clone();
                    finishes("drop", move || {
                        let mut lent = Lent::new(enc, workers);
                        for _ in 0..blocks {
                            assert!(lent.next().unwrap().is_some());
                        }
                        if pause {
                            // (time for the workers to fill the window and park)
                            std::thread::sleep(std::time::Duration::from_millis(3));
                        }
                        let pool = Arc::downgrade(lent.pool.as_ref().unwrap());
                        drop(lent);
                        assert!(pool.upgrade().is_none(), "a worker outlived the reader");
                    });
                }
            }
        }
    }

    #[test]
    fn end_of_input_joins_workers_and_repeats() {
        let (raw, enc) = mixed_sizes();
        finishes("eof", move || {
            let mut lent = Lent::new(enc, 4);
            let mut n = 0;
            while let Some(b) = lent.next().unwrap() {
                n += b.len();
            }
            assert_eq!(n, raw.len());
            let pool = lent.pool.clone().unwrap();
            assert!(lent.workers.is_empty());
            assert_eq!(Arc::strong_count(&pool), 2);
            assert!(pool.lock().free.is_empty());
            for _ in 0..3 {
                assert_eq!(lent.next(), Ok(None));
                assert!(lent.cur().is_empty());
            }
        });
    }

    /// Every truncation too short for a whole block, at more threads than there are stripes,
    /// and corruption in every part of a many-block stream.
    #[test]
    fn short_and_corrupt_inputs_match_the_stream_decoder() {
        let short = compress(b"a", "-1");
        let mut cases: Vec<Vec<u8>> = (0..=short.len()).map(|n| short[..n].to_vec()).collect();
        cases.push([short.clone(), b"B".to_vec()].concat());
        cases.push(compress(&[], "-9").repeat(3));
        let (_, long) = mixed_sizes();
        for i in 0..24 {
            let mut bad = long.clone();
            let at = (i * 2 + 1) * bad.len() / 48;
            bad[at] ^= 1 << (i % 8);
            cases.push(bad);
            cases.push(long[..at].to_vec());
        }
        let cases = Arc::new(cases);
        let lanes: Vec<_> = (0..4)
            .map(|lane| {
                let cases = cases.clone();
                std::thread::spawn(move || {
                    for (i, data) in cases.iter().enumerate().skip(lane).step_by(4) {
                        let want = read_all(data, None);
                        for workers in [0, 1, 9] {
                            let data = data.clone();
                            let got = finishes("corrupt", move || read_all(&data, Some(workers)));
                            assert!(
                                got == want,
                                "case {i} workers {workers}: {:?} for {:?}",
                                got.1,
                                want.1
                            );
                        }
                    }
                })
            })
            .collect();
        for lane in lanes {
            lane.join().unwrap();
        }
    }

    /// More magics than `MAX_BLOCKS`, whole or in one stripe, refuse the pool on every thread.
    #[test]
    fn dense_magics_refuse_without_a_hang() {
        let magic = &BLOCK_MAGIC.to_be_bytes()[2..];
        let mut one_stripe = compress(&make_noise(3_000_000), "-9");
        one_stripe.extend(magic.repeat(MAX_BLOCKS + 1));
        for data in [
            [b"BZh9".to_vec(), magic.repeat(MAX_BLOCKS + 1)].concat(),
            [b"BZh9".to_vec(), magic.repeat(8 * MAX_BLOCKS)].concat(),
            one_stripe,
        ] {
            for workers in [0, 1, 9] {
                let data = data.clone();
                finishes("dense", move || {
                    let mut lent = Lent::new(data.clone(), workers);
                    assert!(lent.fell_back && lent.workers.is_empty());
                    assert!(lent.pool.as_ref().unwrap().lock_scan().parts.is_empty());
                    assert_eq!(lent.next(), Err(0));
                    assert!(read_all(&data, Some(workers)) == read_all(&data, None));
                });
            }
        }
    }

    /// An input whose `as_ref` panics on its `n`th call: whichever thread of the scan it hits,
    /// or the caller, no thread is left waiting and no worker is left behind.
    #[test]
    fn a_panic_on_any_thread_ends_the_pool() {
        #[derive(Clone)]
        struct Bomb(Arc<(Vec<u8>, std::sync::atomic::AtomicUsize)>);
        impl AsRef<[u8]> for Bomb {
            fn as_ref(&self) -> &[u8] {
                if self.0 .1.fetch_sub(1, Ordering::Relaxed) == 1 {
                    panic!("as_ref (expected by this test)");
                }
                &self.0 .0
            }
        }
        let raw = make_text(600_000);
        let enc = compress(&raw, "-1");
        for workers in [1, 3, 6] {
            for n in 1..24 {
                let bomb = Arc::new((enc.clone(), std::sync::atomic::AtomicUsize::new(n)));
                let (input, raw) = (Bomb(bomb.clone()), raw.clone());
                finishes("panic", move || {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        let mut lent = Lent::new(input, workers);
                        let mut out = Vec::new();
                        while let Ok(Some(b)) = lent.next() {
                            out.extend_from_slice(b);
                        }
                        assert!(raw.starts_with(&out));
                    }));
                });
                assert_eq!(Arc::strong_count(&bomb), 1, "workers={workers} n={n}");
            }
        }
    }

    /// With the reader stopped, the workers fill the window and park: what is decoded and
    /// waiting, and what is kept for reuse, stay within the pool's limits, run blocks included.
    #[test]
    fn a_stalled_reader_bounds_memory() {
        const RUN: usize = 4_500_000;
        let runs = compress(&vec![b'z'; RUN], "-1").repeat(40);
        let text = compress(&make_text(6_000_000), "-1");
        for (enc, workers) in [(runs, 7), (text, 3)] {
            finishes("stall", move || {
                let mut lent = Lent::new(enc, workers);
                let pool = lent.pool.clone().unwrap();
                loop {
                    // Park every worker, look, then take one block. At most one worker can
                    // move for each candidate that taking it opened.
                    loop {
                        let st = pool.lock();
                        let idle = st.next == st.results.len() || st.parked == workers;
                        let held: usize = st.results.iter().flatten().flatten().count();
                        assert!(st.next - st.base <= pool.window && held <= pool.window);
                        assert!(st.free.len() <= pool.free_cap);
                        assert!(st.free.iter().all(|v| v.capacity() <= MAX_POOLED_CAP));
                        // (each thread may have claimed one block just before the cap closed;
                        // the whole window of run blocks would be twice this)
                        assert!(st.ready_bytes <= READY_BYTE_CAP + (workers + 1) * RUN);
                        assert!(st.permits <= workers && st.parked <= workers);
                        if idle {
                            break;
                        }
                        drop(st);
                        std::thread::yield_now();
                    }
                    if lent.next().unwrap().is_none() {
                        break;
                    }
                }
            });
        }
    }

    /// A reader slower than its workers parks them all. Once every block is claimed they are let
    /// go, before the last is read: a caller may stop at the length it expects.
    #[test]
    fn workers_finish_once_every_block_is_claimed() {
        let enc = compress(&make_text(4_000_000), "-1");
        finishes("tail", move || {
            let mut lent = Lent::new(enc, 3);
            let pool = lent.pool.clone().unwrap();
            let blocks = pool.lock().results.len();
            assert!(blocks > 2 * pool.window);
            for _ in 0..blocks - 1 {
                while {
                    let st = pool.lock();
                    st.parked < 3 && st.next < blocks
                } {
                    std::thread::yield_now();
                }
                assert!(lent.next().unwrap().is_some());
            }
            while !lent.workers.iter().all(JoinHandle::is_finished) {
                std::thread::yield_now();
            }
        });
    }

    /// A chain that breaks part way hands over with nothing of the pool's left behind.
    #[test]
    fn falling_back_mid_stream_frees_the_pool() {
        let raw = make_text(3_000_000);
        let mut enc = compress(&raw, "-1");
        let at = enc.len() / 3;
        enc[at] ^= 0x10;
        finishes("fallback", move || {
            let mut lent = Lent::new(enc, 3);
            let mut n = 0;
            let err = loop {
                match lent.next() {
                    Ok(Some(b)) => n += b.len() as u64,
                    Ok(None) => panic!("a damaged stream decoded"),
                    Err(delivered) => break delivered,
                }
            };
            assert_eq!(err, n);
            assert!(n > 0 && lent.workers.is_empty() && lent.cur().is_empty());
            let pool = lent.pool.as_ref().unwrap();
            let st = pool.lock();
            assert!(st.free.is_empty() && st.results.iter().all(Option::is_none));
            assert!(pool.lock_scan().parts.is_empty());
        });
    }

    /// `grant`'s count, over every small state: one wakeup for each candidate that is
    /// claimable and has no permit, and never more than there are workers to wake.
    #[test]
    fn grants_match_what_is_claimable() {
        let pool = Pool::new(&[][..], 4, &[]).unwrap();
        let (window, floor) = (pool.window, pool.floor);
        assert_eq!((window, floor), (16, 8));
        for len in [0, 5, 40] {
            for ahead in 0..=window {
                for capped in [false, true] {
                    for parked in 0..4 {
                        for permits in 0..4 {
                            let mut st = pool.lock();
                            st.results.clear();
                            st.results.resize_with(len, || None);
                            st.base = 3.min(len);
                            st.next = (st.base + ahead).min(len);
                            st.ready_bytes = if capped { READY_BYTE_CAP } else { 0 };
                            (st.parked, st.permits) = (parked, permits);
                            let ahead = st.next - st.base;
                            let open = (if capped { floor } else { window })
                                .saturating_sub(ahead)
                                .min(len - st.next);
                            assert_eq!(pool.claimable(&st), open);
                            let all_claimed = st.next == len;
                            let n = pool.grant(&mut st);
                            let want = if all_claimed {
                                parked
                            } else {
                                parked.min(open.saturating_sub(permits))
                            };
                            assert_eq!(n, want);
                            assert_eq!((st.parked, st.permits), (parked - n, permits + n));
                            assert!(st.parked == 0 || st.permits >= open);
                        }
                    }
                }
            }
        }
    }
}
