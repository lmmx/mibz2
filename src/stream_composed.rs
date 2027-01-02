//! Chunk-indexed composed streaming decoder for `BzReader::parallel` (`#![forbid(unsafe_code)]`).
//!
//! Eliminates the serial Huffman decoding bottleneck and the cross-core `SymBuf` + separate
//! `runs::ranks::try_front` double pass of `StreamDecoder`:
//!
//! 1. **Self-feeding progressive chunk index (zero dedicated scanner or feeder thread):**
//!    The first chunk (`FIRST_CHUNK = 512 KiB`) is read synchronously on the first `read()` /
//!    `fill_buf()`. Inputs that fit in `FIRST_CHUNK` with a single block (`onebyte`, `runs`)
//!    decode synchronously on the calling thread with zero background threads. Larger inputs
//!    spawn `workers = min(threads, phys) - 1` workers (at most `min(threads, phys)` total
//!    threads including the caller, zero SMT oversubscription). Whenever unclaimed candidates
//!    drop below the pull watermark, one worker atomically pulls the next `1 MiB` chunk from
//!    `R`, runs AVX2 stride-2 `find_blocks` inline (~0.14 ms/MiB), carries only the seam tail
//!    from the last candidate, and publishes an `Arc<Segment>` + candidate spans in one lock.
//! 2. **Single-pass composed front-end (`joined::Front::read_lazy`) with LIFO buffer `Shelf`:**
//!    Workers borrow `syms` and (lazily after `perhaps()`) `queues` (`1.36 MiB`) from a bounded
//!    LIFO `Shelf`, fuse Huffman decoding + dense rank queuing in one L1-hot pass, immediately
//!    return `syms` before rank construction, and release `queues` back to the LIFO `Shelf` via
//!    `OpenCells::invert_ranks_release` immediately after `construct_ranks` (before borrowing
//!    the exact-size `~900 KiB` output buffer or running chase/spell). Non-Open blocks (`text`)
//!    skip `queues`/`strips` completely while still gaining the faster Huffman lane.
//! 3. **Exact ordered chain verification & exact error parity:**
//!    The calling thread advances along the exact bzip2 stream/block/CRC chain, handling
//!    concatenated `END_MAGIC` + `BZh[1-9]` stream boundaries directly with zero repairs on
//!    valid streams. Any false-positive magic, level mismatch, dense-magic segment, truncated,
//!    or malformed block falls back to shipped `block::read_item_compact_with_scratch` +
//!    `decode_owned` over the exact immutable `Arc<Segment>` window, preserving byte-exact
//!    output and identical `Error { kind, block, bit }`.
#![forbid(unsafe_code)]

use crate::bits::Bits;
use crate::block::{self, CompactItem, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::OpenCells;
use crate::pooled::{find_blocks, header_level, last_probe, read48};
use crate::rle::DeferredRle;
use crate::{decode_owned_output, BlockOutput, Error, ErrorKind, Kernels, Scratch};
use std::collections::VecDeque;
use std::io::{self, Read};
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{JoinHandle, ThreadId};

/// First chunk size (`512 KiB`): holds ~19 complete Wikidata blocks and ~2–3 `text` blocks
/// while fitting `pattern`, `runs`, and `onebyte` completely without spawning a feeder.
const FIRST_CHUNK: usize = 512 << 10;
/// Steady-state chunk size (`1 MiB`): ~38 complete Wikidata blocks, ~11 seam crossings per x1.
const STEADY_CHUNK: usize = 1 << 20;
/// Adaptive upper bound for incompressible streams (`records`, `random`, ~800 KiB/block) so
/// each pull yields multiple complete blocks instead of copying one seam per block.
const MAX_STEADY_CHUNK: usize = 4 << 20;
/// Soft cap on bytes held in unread compressed segments before pausing pulls.
const HELD_CAP: usize = 6 << 20;
/// Hard cap on unread compressed segments when blocks are incompressible (~800 KiB/block) so
/// all workers still stay fed without unbounded buffering.
const HELD_HARD_CAP: usize = 16 << 20;
/// Maximum single segment size (matches `stream.rs::MAX_ITEM`).
const MAX_SEGMENT: usize = 64 << 20;
/// Dense-magic DoS bound per segment: segments exceeding this fall back to exact serial scan.
const MAX_SEGMENT_CANDIDATES: usize = 65_536;
/// Bytes kept when carrying a candidate-less tail across chunks so no 48-bit magic is split.
const TAIL_KEEP: usize = 64;

/// Blocks workers may claim ahead of the chain frontier, per core.
const WINDOW_PER_CORE: usize = 4;
/// Unread decoded byte cap matching shipped `StreamDecoder::READY_BYTES` (`12 MiB`).
const READY_BYTE_CAP: usize = 12 << 20;
/// Caller steals a speculative future block while ready bytes are below this threshold.
const STEAL_BYTE_CAP: usize = 6 << 20;
/// Minimum buffer size eligible for LIFO output buffer recycling (matches `parallel::POOLED_FROM`).
const POOLED_FROM: usize = 64 << 10;
/// Maximum capacity retained in the recycled output pool (prevents 46 MiB run bombs staying resident).
const MAX_POOLED_CAP: usize = 4 << 20;
/// Maximum total capacity bytes retained in `free_out`.
const MAX_FREE_OUT_BYTES: usize = 16 << 20;
/// Maximum recycled compressed input buffers.
const MAX_FREE_IN: usize = 6;
/// Coalesce consecutive tiny ready blocks in `Read::read` up to this threshold (`64 KiB`).
const COALESCE_MIN: usize = 64 << 10;
/// Chunk size for lending deferred high-expansion blocks through `BufRead::fill_buf`.
const DEFERRED_CHUNK: usize = 256 << 10;
/// Minimum compressed span in bits to attempt `joined::Front`.
#[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
const FRONT_MIN_BITS: u64 = 4096;

struct Segment {
    /// Absolute byte offset of `bytes[0]` in the input stream.
    base: u64,
    bytes: Vec<u8>,
    len: usize,
    last: bool,
}

impl Segment {
    #[inline]
    fn end(&self) -> u64 {
        self.base + self.len as u64
    }
    #[inline]
    fn data(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

struct Done {
    end: u64,
    output: BlockOutput,
    crc: u32,
}

enum Slot {
    Open,
    Claimed,
    Ready(Option<Done>),
}

struct Cand {
    bit: u64,
    until: u64,
    level: u32,
    seg: Arc<Segment>,
    slot: Slot,
}

struct Job {
    id: u64,
    bit: u64,
    until: u64,
    level: u32,
    seg: Arc<Segment>,
}

/// Shared bounded LIFO shelves for short-lived front-end buffers (`queues` and `syms`).
/// Workers borrow `queues` only inside `Front::read_lazy` (when `perhaps()` accepts) and return
/// it immediately after `construct_ranks` before `chase`/`spell`, so at most ~4–5 `queues` and
/// ~2–3 `syms` buffers are live across 10 cores.
struct Shelf {
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    queues: Mutex<Vec<Vec<u8>>>,
    syms: Mutex<Vec<SymBuf>>,
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    queues_cap: usize,
    syms_cap: usize,
}

impl Shelf {
    fn new(queues_cap: usize, syms_cap: usize) -> Self {
        #[cfg(not(all(feature = "settled-ranks", target_arch = "x86_64")))]
        let _ = queues_cap;
        Self {
            #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
            queues: Mutex::new(Vec::with_capacity(queues_cap)),
            syms: Mutex::new(Vec::with_capacity(syms_cap)),
            #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
            queues_cap,
            syms_cap,
        }
    }

    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn take_queues(&self) -> Vec<u8> {
        let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
        q.pop()
            .unwrap_or_else(|| vec![0u8; crate::runs::ranks::ROOM])
    }

    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn put_queues(&self, v: Vec<u8>) {
        if v.len() >= crate::runs::ranks::ROOM {
            let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
            if q.len() < self.queues_cap {
                q.push(v);
            }
        }
    }

    fn take_syms(&self) -> SymBuf {
        let mut s = self.syms.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = s.pop().unwrap_or_default();
        v.clear();
        v
    }

    fn put_syms(&self, mut v: SymBuf) {
        if v.bytes.capacity() > 0 && v.bytes.capacity() <= (2 << 20) {
            v.clear();
            let mut s = self.syms.lock().unwrap_or_else(|e| e.into_inner());
            if s.len() < self.syms_cap {
                s.push(v);
            }
        }
    }
}

/// Per-thread reusable decode state (zero cross-thread sharing).
#[derive(Default)]
struct WorkerDec {
    scratch: Scratch<OpenCells>,
    scan: Option<Box<ScanScratch>>,
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    front: Option<Box<crate::joined::Front>>,
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    front_init: bool,
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: crate::runs::ranks::Ranks,
}

struct SourceSlot {
    r: Option<Box<dyn Read + Send>>,
    next_offset: u64,
    carry: Vec<u8>,
    carry_base: u64,
    last_level: u32,
    chunk_size: usize,
    eof: bool,
    started: bool,
}

struct State {
    segs: VecDeque<Arc<Segment>>,
    held: usize,
    cands: VecDeque<Cand>,
    /// Sequence id of `cands[0]`
    first: u64,
    /// Sequence id of next unclaimed candidate
    next: u64,
    /// Absolute byte offset up to which all candidates have been published (or `eof` reached)
    known_end: u64,
    /// Chain's requested byte offset when waiting for more input
    want: u64,
    eof: bool,
    /// I/O error from `R::read` (reported once chain reaches EOF of available bytes)
    source_error: Option<(io::ErrorKind, String)>,
    /// Set immediately if `R::read` panicked (cancels decode immediately per `reader_panic` contract)
    source_panicked: bool,
    ready_bytes: usize,
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
    free_in: Vec<Vec<u8>>,
    caller_waits: bool,
    workers_waiting: usize,
    /// Whether workers have been spawned for the current stream
    workers_spawned: bool,
}

struct Shared {
    max_workers: usize,
    window: usize,
    floor: usize,
    ready_byte_cap: usize,
    free_out_cap: usize,
    free_out_bytes_cap: usize,
    kernels: Kernels,
    stop: AtomicBool,
    pulling: AtomicBool,
    puller_tid: Mutex<Option<ThreadId>>,
    source: Mutex<SourceSlot>,
    shelf: Shelf,
    state: Mutex<State>,
    caller_cv: Condvar,
    work_cv: Condvar,
}

/// RAII guard for single-threaded chunk pulling: clears `pulling` and `puller_tid` on exit,
/// and turns any panic inside `R::read` into an immediate cancellation + panic error.
struct PullGuard<'a>(&'a Shared);

impl Drop for PullGuard<'_> {
    fn drop(&mut self) {
        *self.0.puller_tid.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.0.pulling.store(false, Ordering::Release);
        if std::thread::panicking() {
            let mut st = self.0.lock();
            st.source_panicked = true;
            st.eof = true;
            self.0.stop.store(true, Ordering::Release);
            drop(st);
            self.0.caller_cv.notify_all();
            self.0.work_cv.notify_all();
        }
    }
}

impl Shared {
    fn new(r: Box<dyn Read + Send>, max_workers: usize, k: Kernels) -> Self {
        let total_cores = max_workers + 1;
        let window = (WINDOW_PER_CORE * total_cores).max(16);
        let floor = (total_cores + 2).min(window);
        let ready_byte_cap = READY_BYTE_CAP;
        let free_out_cap = total_cores + 2;
        let free_out_bytes_cap = MAX_FREE_OUT_BYTES;
        Self {
            max_workers,
            window,
            floor,
            ready_byte_cap,
            free_out_cap,
            free_out_bytes_cap,
            kernels: k,
            stop: AtomicBool::new(false),
            pulling: AtomicBool::new(false),
            puller_tid: Mutex::new(None),
            source: Mutex::new(SourceSlot {
                r: Some(r),
                next_offset: 0,
                carry: Vec::new(),
                carry_base: 0,
                last_level: 9,
                chunk_size: STEADY_CHUNK,
                eof: false,
                started: false,
            }),
            shelf: Shelf::new(total_cores, total_cores),
            state: Mutex::new(State {
                segs: VecDeque::new(),
                held: 0,
                cands: VecDeque::new(),
                first: 0,
                next: 0,
                known_end: 0,
                want: 0,
                eof: false,
                source_error: None,
                source_panicked: false,
                ready_bytes: 0,
                free_out: Vec::with_capacity(free_out_cap),
                free_out_bytes: 0,
                free_in: Vec::with_capacity(MAX_FREE_IN),
                caller_waits: false,
                workers_waiting: 0,
                workers_spawned: false,
            }),
            caller_cv: Condvar::new(),
            work_cv: Condvar::new(),
        }
    }

    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
    }

    fn take_out(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            return Vec::new();
        }
        let mut st = self.lock();
        let popped = st.free_out.pop().inspect(|v| {
            st.free_out_bytes = st.free_out_bytes.saturating_sub(v.capacity());
        });
        drop(st);
        let target = n + n / 16 + 64;
        match popped {
            Some(mut v) => {
                let want = n + 16;
                if v.capacity() < want {
                    v.reserve_exact(target.saturating_sub(v.len()));
                }
                v
            }
            None => Vec::with_capacity(target),
        }
    }

    #[inline]
    fn recycle_out_locked(&self, st: &mut State, v: Vec<u8>) {
        let cap = v.capacity();
        if v.len() >= POOLED_FROM
            && (POOLED_FROM..=MAX_POOLED_CAP).contains(&cap)
            && st.free_out.len() < self.free_out_cap
            && st.free_out_bytes.saturating_add(cap) <= self.free_out_bytes_cap
        {
            st.free_out_bytes += cap;
            st.free_out.push(v);
        }
    }

    fn recycle_out(&self, v: Vec<u8>) {
        let cap = v.capacity();
        if v.len() < POOLED_FROM || !(POOLED_FROM..=MAX_POOLED_CAP).contains(&cap) {
            return;
        }
        let mut st = self.lock();
        self.recycle_out_locked(&mut st, v);
    }

    fn take_in_buf(&self, target_len: usize) -> Vec<u8> {
        let popped = {
            let mut st = self.lock();
            st.free_in.pop()
        };
        match popped {
            Some(mut v) => {
                if v.capacity() < target_len {
                    v.reserve(target_len - v.len());
                }
                v.resize(target_len, 0);
                v
            }
            None => vec![0u8; target_len],
        }
    }

    fn recycle_seg_locked(&self, st: &mut State, seg: Arc<Segment>) {
        if let Ok(seg) = Arc::try_unwrap(seg) {
            if seg.bytes.capacity() >= FIRST_CHUNK
                && seg.bytes.capacity() <= MAX_STEADY_CHUNK + (1 << 20)
                && st.free_in.len() < MAX_FREE_IN
            {
                st.free_in.push(seg.bytes);
            }
        }
    }

    /// Whether a thread should pull another chunk from `R` right now.
    #[inline]
    fn should_pull(&self, st: &State) -> bool {
        if st.eof || self.stop.load(Ordering::Acquire) {
            return false;
        }
        let last_end = st.segs.back().map_or(0, |s| s.end());
        if st.want > last_end || st.want > st.known_end {
            return true;
        }
        if st.held >= HELD_HARD_CAP {
            return false;
        }
        let unclaimed = (st.first + st.cands.len() as u64).saturating_sub(st.next) as usize;
        if st.held >= HELD_CAP && unclaimed > self.max_workers {
            return false;
        }
        unclaimed <= self.max_workers + 4
    }

    /// Non-blocking attempt to pull one chunk from `R`, scan it with AVX2 `find_blocks`,
    /// and publish its `Arc<Segment>` and candidate jobs. Returns `true` if this thread pulled.
    fn try_pull_chunk(&self, force: bool) -> bool {
        if self.stop.load(Ordering::Acquire) {
            return false;
        }
        if !force {
            let st = self.lock();
            if !self.should_pull(&st) {
                return false;
            }
        }
        if self
            .pulling
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        *self.puller_tid.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(std::thread::current().id());
        let _guard = PullGuard(self);

        let mut src = self.source.lock().unwrap_or_else(|e| e.into_inner());
        if src.eof || self.stop.load(Ordering::Acquire) {
            return false;
        }
        let is_first = !src.started;
        let chunk_target = if is_first {
            src.started = true;
            FIRST_CHUNK
        } else {
            src.chunk_size
        };
        let base = if src.carry.is_empty() {
            src.next_offset
        } else {
            src.carry_base
        };
        let carry_len = src.carry.len();
        let mut buf = self.take_in_buf(carry_len + chunk_target);
        if carry_len > 0 {
            buf[..carry_len].copy_from_slice(&src.carry);
            src.carry.clear();
        }
        let mut len = carry_len;
        let mut hit_eof = false;
        let mut io_err: Option<(io::ErrorKind, String)> = None;
        let mut panicked = false;
        let mut raw_cands: Vec<u64> = Vec::new();
        let mut scanned_to = 0usize;

        loop {
            let read_res = {
                let r = src.r.as_mut().expect("source present before eof");
                catch_unwind(AssertUnwindSafe(|| read_full(r, &mut buf[len..])))
            };
            match read_res {
                Ok((n, err)) => {
                    let want_more = buf.len() - len;
                    len += n;
                    src.next_offset += n as u64;
                    if let Some(e) = err {
                        io_err = Some((e.kind(), e.to_string()));
                        hit_eof = true;
                    } else if n < want_more {
                        hit_eof = true;
                    }
                }
                Err(_) => {
                    panicked = true;
                    hit_eof = true;
                }
            }
            if panicked {
                break;
            }
            let probe_end = last_probe(len);
            if probe_end > scanned_to {
                if raw_cands.len() <= MAX_SEGMENT_CANDIDATES {
                    find_blocks(&buf[..len], scanned_to, probe_end, &mut raw_cands);
                }
                scanned_to = probe_end;
            }
            // Publish as soon as we have EOF, >= 2 candidates (at least 1 complete block),
            // dense-magic overflow, or >= FIRST_CHUNK with 0 candidates (non-bz2 fast fail).
            if hit_eof
                || raw_cands.len() >= 2
                || raw_cands.len() > MAX_SEGMENT_CANDIDATES
                || (raw_cands.is_empty() && len >= FIRST_CHUNK)
                || len >= MAX_SEGMENT
            {
                break;
            }
            // Block larger than current chunk: grow aggressively so incompressible streams
            // (`records`, `random`, ~800 KiB/block) immediately uncover multiple blocks at once.
            let add = (2 << 20).min(MAX_SEGMENT - len);
            if add == 0 {
                break;
            }
            buf.resize(len + add, 0);
        }

        if panicked {
            src.eof = true;
            src.r = None;
            drop(src);
            let mut st = self.lock();
            st.source_panicked = true;
            st.eof = true;
            self.stop.store(true, Ordering::Release);
            drop(st);
            self.caller_cv.notify_all();
            self.work_cv.notify_all();
            return true;
        }

        let dense_overflow = raw_cands.len() > MAX_SEGMENT_CANDIDATES;
        if dense_overflow {
            raw_cands.clear();
        }

        // Adapt steady chunk size to block density: incompressible streams (~800 KiB/block)
        // scale up to 4 MiB chunks (~5 blocks/pull), while dense streams (`wikidata`) stay at 1 MiB.
        if !hit_eof && !dense_overflow && raw_cands.len() < 5 {
            src.chunk_size = if is_first && raw_cands.len() <= 2 {
                MAX_STEADY_CHUNK
            } else {
                (src.chunk_size * 2).min(MAX_STEADY_CHUNK)
            };
        }

        // Determine carried seam tail and complete candidate spans.
        let mut carried_until_bit: Option<u64> = None;
        let known_end = if hit_eof {
            src.eof = true;
            src.r = None;
            base + len as u64
        } else if !dense_overflow && raw_cands.len() >= 2 {
            // Last candidate may cross chunk boundary: keep it (and its 4-byte aligned header)
            // for the next segment, while using its bit offset as `until` for the previous one.
            let last_rel_bit = raw_cands.pop().unwrap();
            carried_until_bit = Some(last_rel_bit);
            let cut = ((last_rel_bit / 8) as usize).saturating_sub(4) & !3;
            src.carry.extend_from_slice(&buf[cut..len]);
            src.carry_base = base + cut as u64;
            src.carry_base
        } else {
            // 0 or 1 candidate and not EOF (e.g., dense magic, huge block, or non-bz2 garbage):
            // keep last TAIL_KEEP bytes aligned to 4 bytes so no magic straddles the cut.
            let cut = len.saturating_sub(TAIL_KEEP) & !3;
            if cut < len {
                src.carry.extend_from_slice(&buf[cut..len]);
                src.carry_base = base + cut as u64;
                src.carry_base
            } else {
                base + len as u64
            }
        };

        // Propagate stream level hints for each complete candidate.
        let mut level = src.last_level;
        let mut cand_meta: Vec<(u64, u64, u32)> = Vec::with_capacity(raw_cands.len());
        for i in 0..raw_cands.len() {
            let rel_bit = raw_cands[i];
            if let Some(l) = header_level(&buf[..len], rel_bit) {
                level = l;
            }
            let rel_until = if i + 1 < raw_cands.len() {
                raw_cands[i + 1]
            } else {
                carried_until_bit.unwrap_or((len as u64).saturating_mul(8))
            };
            cand_meta.push((base * 8 + rel_bit, base * 8 + rel_until, level));
        }
        if let Some(last_rel) = carried_until_bit {
            if let Some(l) = header_level(&buf[..len], last_rel) {
                level = l;
            }
        }
        src.last_level = level;
        drop(src);

        let seg = Arc::new(Segment {
            base,
            bytes: buf,
            len,
            last: hit_eof,
        });

        let mut st = self.lock();
        if len > 0 || hit_eof {
            st.held += seg.len;
            st.segs.push_back(seg.clone());
        }
        for (bit, until, lvl) in cand_meta {
            st.cands.push_back(Cand {
                bit,
                until,
                level: lvl,
                seg: seg.clone(),
                slot: Slot::Open,
            });
        }
        st.known_end = st.known_end.max(known_end);
        if hit_eof {
            st.eof = true;
            if st.source_error.is_none() {
                st.source_error = io_err;
            }
        }
        let wake_caller = st.caller_waits;
        let wake_workers = st.workers_waiting > 0;
        drop(st);
        if wake_caller {
            self.caller_cv.notify_one();
        }
        if wake_workers {
            self.work_cv.notify_all();
        }
        true
    }

    #[inline]
    fn can_claim_locked(&self, st: &State) -> bool {
        let ahead = st.next.saturating_sub(st.first) as usize;
        if ahead >= st.cands.len() || ahead >= self.window {
            return false;
        }
        ahead < self.floor || st.ready_bytes < self.ready_byte_cap
    }

    /// Whether to wake waiting workers after a block with `charged` held bytes and `delivered`
    /// expanded output bytes has left the window. Behind a run of tiny blocks they wait until
    /// half the window is free: a wake-up for each costs more than the block. They are woken at
    /// once when a large or far-expanding block leaves, when the held ready bytes fall below
    /// their cap, or when input is to be read. No block depends on a wake-up: the caller takes
    /// an unclaimed head block itself, and a claimed one is a running thread's.
    fn wakes(&self, st: &State, charged: usize, delivered: usize) -> bool {
        let ahead = st.next.saturating_sub(st.first) as usize;
        let cap = self.ready_byte_cap;
        delivered >= COALESCE_MIN
            || ahead * 2 <= self.window
            || (st.ready_bytes < cap && st.ready_bytes.saturating_add(charged) >= cap)
            || (self.should_pull(st) && !self.pulling.load(Ordering::Acquire))
    }

    #[inline]
    fn wake_after_locked(&self, st: &State, charged: usize, delivered: usize) {
        if st.workers_waiting > 0 && self.wakes(st, charged, delivered) {
            self.work_cv.notify_all();
        }
    }

    fn claim_worker_locked(&self, st: &mut State) -> Option<Job> {
        if st.next < st.first {
            st.next = st.first;
        }
        if !self.can_claim_locked(st) {
            return None;
        }
        let idx = (st.next - st.first) as usize;
        let c = &mut st.cands[idx];
        c.slot = Slot::Claimed;
        let id = st.next;
        st.next += 1;
        Some(Job {
            id,
            bit: c.bit,
            until: c.until,
            level: c.level,
            seg: c.seg.clone(),
        })
    }

    /// Calling thread: claim head block if `Open`, or steal a future block if ready bytes are low.
    fn claim_caller_locked(&self, st: &mut State) -> Option<Job> {
        if let Some(front) = st.cands.front_mut() {
            if matches!(front.slot, Slot::Open) {
                front.slot = Slot::Claimed;
                let id = st.first;
                if st.next <= id {
                    st.next = id + 1;
                }
                return Some(Job {
                    id,
                    bit: front.bit,
                    until: front.until,
                    level: front.level,
                    seg: front.seg.clone(),
                });
            }
        }
        if st.ready_bytes >= STEAL_BYTE_CAP {
            return None;
        }
        self.claim_worker_locked(st)
    }

    fn publish(&self, id: u64, res: Option<Done>) {
        let mut st = self.lock();
        let Some(at) = id.checked_sub(st.first) else {
            if let Some(d) = res {
                self.recycle_out_locked(&mut st, d.output.into_recyclable_buf());
            }
            return;
        };
        let at = at as usize;
        if at >= st.cands.len() {
            if let Some(d) = res {
                self.recycle_out_locked(&mut st, d.output.into_recyclable_buf());
            }
            return;
        }
        if let Some(ref d) = res {
            st.ready_bytes = st.ready_bytes.saturating_add(d.output.mem_bytes());
        }
        st.cands[at].slot = Slot::Ready(res);
        let wake_caller = at == 0 && st.caller_waits;
        drop(st);
        if wake_caller {
            self.caller_cv.notify_one();
        }
    }

    fn decode_job(&self, dec: &mut WorkerDec, job: Job) {
        let rel_bit = job.bit - job.seg.base * 8;
        let seg_bits = (job.seg.len as u64).saturating_mul(8);
        let rel_until = job.until.saturating_sub(job.seg.base * 8).min(seg_bits);
        let res = decode_candidate(
            job.seg.data(),
            rel_bit,
            rel_until,
            job.level,
            self.kernels,
            dec,
            &self.shelf,
            self,
        )
        .map(|mut d| {
            d.end += job.seg.base * 8;
            d
        });
        drop(job.seg);
        self.publish(job.id, res);
    }

    fn worker_loop(self: Arc<Self>) {
        let mut dec = WorkerDec::default();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            // Opportunistically pull next chunk if unclaimed work is running low.
            if self.try_pull_chunk(false) {
                continue;
            }
            let job = {
                let mut st = self.lock();
                loop {
                    if self.stop.load(Ordering::Acquire) {
                        return;
                    }
                    if let Some(job) = self.claim_worker_locked(&mut st) {
                        break Some(job);
                    }
                    if self.should_pull(&st) && !self.pulling.load(Ordering::Acquire) {
                        break None;
                    }
                    if st.eof && st.next >= st.first + st.cands.len() as u64 {
                        return;
                    }
                    st.workers_waiting += 1;
                    st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    st.workers_waiting -= 1;
                }
            };
            if let Some(job) = job {
                self.decode_job(&mut dec, job);
            }
        }
    }

    /// Release any input segments strictly before byte offset `upto`.
    fn release_segs_locked(&self, st: &mut State, upto: u64) -> bool {
        let mut freed = false;
        while let Some(front) = st.segs.front() {
            if front.end() <= upto {
                let seg = st.segs.pop_front().unwrap();
                st.held = st.held.saturating_sub(seg.len);
                self.recycle_seg_locked(st, seg);
                freed = true;
            } else {
                break;
            }
        }
        freed
    }
}

/// Decode one speculative candidate block using `joined::Front::read_lazy` + `Shelf` +
/// `OpenCells::invert_ranks_release`, falling back cleanly to shipped `read_item_compact` +
/// `decode_owned` on tiny blocks, `all_bytes` blocks, or rare `RetryFromRuns`.
#[allow(clippy::too_many_arguments)]
fn decode_candidate(
    data: &[u8],
    bit: u64,
    until: u64,
    level: u32,
    k: Kernels,
    dec: &mut WorkerDec,
    shelf: &Shelf,
    shared: &Shared,
) -> Option<Done> {
    let res = catch_unwind(AssertUnwindSafe(|| {
        let window_end = ((bit / 8) as usize)
            .saturating_add(MAX_SEGMENT)
            .min(data.len());
        let window = &data[..window_end];
        #[cfg_attr(
            not(all(feature = "settled-ranks", target_arch = "x86_64")),
            allow(unused_variables)
        )]
        let until_clamped = until.min((window.len() as u64).saturating_mul(8));

        // 1. Composed front-end path (`joined::Front::read_lazy` + `Shelf` + `invert_ranks_release`).
        #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
        if until_clamped.saturating_sub(bit) >= FRONT_MIN_BITS
            && !crate::joined::all_bytes(window, bit)
        {
            if !dec.front_init {
                dec.front_init = true;
                dec.front = crate::joined::Front::new(k).map(Box::new);
            }
            if let Some(front) = dec.front.as_mut() {
                let job = crate::joined::Job {
                    data: window,
                    bit,
                    until: until_clamped,
                    level,
                };
                let syms = shelf.take_syms();
                let mut borrowed_q: Option<Vec<u8>> = None;
                let read_res = front.read_lazy(
                    job,
                    syms,
                    &mut dec.ranks,
                    &mut borrowed_q,
                    |max_len, ranks| {
                        let need_strips = crate::joined::Front::strip_words(max_len);
                        if ranks.strips.capacity() < need_strips {
                            ranks.strips.reserve(need_strips - ranks.strips.len());
                        }
                        Some(shelf.take_queues())
                    },
                );
                match read_res {
                    Ok((mut b, end)) => {
                        let front_ok = borrowed_q.is_some()
                            && b.max_len >= 65_536
                            && crate::runs::takes_runs_compact(&b)
                            && front
                                .front(&b, &mut dec.ranks, borrowed_q.as_mut().unwrap(), k)
                                .is_some_and(|n| n >= 65_536);
                        if front_ok {
                            // `syms` is dead before rank construction; return immediately to shelf.
                            shelf.put_syms(mem::take(&mut b.syms));
                            let crc = b.crc;
                            let inv = dec.scratch.inverse.invert_ranks_release(
                                &dec.ranks,
                                &mut borrowed_q,
                                &mut dec.scratch.rle_runs,
                                k,
                                |q| shelf.put_queues(q),
                                &mut |n| shared.take_out(n),
                                |o| shared.recycle_out(o),
                            );
                            if let Some(q) = borrowed_q.take() {
                                shelf.put_queues(q);
                            }
                            if let Some((out, computed)) = inv {
                                if computed == crc {
                                    return Some(Done {
                                        end,
                                        output: BlockOutput::Expanded(out),
                                        crc,
                                    });
                                }
                                shared.recycle_out(out);
                                return None;
                            }
                            // Ultra-rare RetryFromRuns / NotApplied: fall through to step 2
                            // (re-reading from immutable `window`, zero stale reads).
                        } else {
                            // Non-Open block (e.g. `text`): `Lane` already decoded symbols fast!
                            if let Some(q) = borrowed_q.take() {
                                shelf.put_queues(q);
                            }
                            let crc = b.crc;
                            let output =
                                decode_owned_output(&mut b, k, &mut dec.scratch, |n, s| {
                                    shelf.put_syms(s);
                                    shared.take_out(n)
                                });
                            if b.syms.bytes.capacity() > 0 {
                                shelf.put_syms(mem::take(&mut b.syms));
                            }
                            return output.ok().map(|output| Done { end, output, crc });
                        }
                    }
                    Err(s) => {
                        shelf.put_syms(s);
                        if let Some(q) = borrowed_q.take() {
                            shelf.put_queues(q);
                        }
                    }
                }
            }
        }

        // 2. Shipped Huffman + `decode_owned_output` (for `< 4096`-bit blocks, `all_bytes`, or fallback).
        let scan = dec
            .scan
            .get_or_insert_with(|| Box::new(ScanScratch::default()));
        let syms = shelf.take_syms();
        let mut br = Bits::at(window, bit);
        let item = block::read_item_compact_with_scratch(&mut br, level, syms, scan);
        if br.overran() {
            match item {
                Ok((CompactItem::Block(b), _)) => shelf.put_syms(b.syms),
                Ok((CompactItem::End(_), Some(s))) | Err((_, s)) => shelf.put_syms(s),
                _ => {}
            }
            return None;
        }
        let end = br.bit_pos();
        let mut b = match item {
            Ok((CompactItem::Block(b), _)) => b,
            Ok((CompactItem::End(_), s)) => {
                if let Some(s) = s {
                    shelf.put_syms(s);
                }
                return None;
            }
            Err((_, s)) => {
                shelf.put_syms(s);
                return None;
            }
        };
        let crc = b.crc;
        let output = decode_owned_output(&mut b, k, &mut dec.scratch, |n, s| {
            shelf.put_syms(s);
            shared.take_out(n)
        });
        if b.syms.bytes.capacity() > 0 {
            shelf.put_syms(mem::take(&mut b.syms));
        }
        output.ok().map(|output| Done { end, output, crc })
    }));
    res.unwrap_or_else(|_| {
        *dec = WorkerDec::default();
        None
    })
}

/// Fill `buf` as far as `r` goes, preserving valid prefix bytes if `r.read` errors mid-chunk.
fn read_full(r: &mut dyn Read, buf: &mut [u8]) -> (usize, Option<io::Error>) {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return (n, Some(e)),
        }
    }
    (n, None)
}

type ByteView = (Option<Arc<Segment>>, usize, usize, bool);

enum ChainState {
    Header { first: bool },
    Stream { level: u32, combined: u32 },
    Done,
}

/// Ordered public reader backed by the self-feeding chunk-indexed composed engine.
pub(crate) struct ComposedStream {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    caller_dec: WorkerDec,
    /// Temporary contiguous scratch used only when reading header/magic/repair across a segment seam.
    seam: Vec<u8>,
    chain: ChainState,
    bit: u64,
    blocks: u64,
    streams: u64,
    started: bool,
    /// Current decoded block lent by `fill_buf` / drained by `read`.
    cur: Vec<u8>,
    at: usize,
    /// Compact high-expansion block expanded directly into caller buffers.
    deferred: Option<DeferredRle>,
    failed: Option<(io::ErrorKind, String, Option<Error>)>,
}

impl ComposedStream {
    pub(crate) fn new<R: Read + Send + 'static>(r: R, max_workers: usize, k: Kernels) -> Self {
        Self {
            shared: Arc::new(Shared::new(Box::new(r), max_workers, k)),
            workers: Vec::new(),
            caller_dec: WorkerDec::default(),
            seam: Vec::new(),
            chain: ChainState::Header { first: true },
            bit: 0,
            blocks: 0,
            streams: 0,
            started: false,
            cur: Vec::new(),
            at: 0,
            deferred: None,
            failed: None,
        }
    }

    fn record_err(&mut self, e: Error) -> io::Error {
        let io_err: io::Error = e.clone().into();
        self.failed = Some((io_err.kind(), io_err.to_string(), Some(e)));
        self.shared.halt();
        io_err
    }

    fn record_io_err(&mut self, kind: io::ErrorKind, msg: String) -> io::Error {
        self.failed = Some((kind, msg.clone(), None));
        self.shared.halt();
        io::Error::new(kind, msg)
    }

    fn replay_failed(&self) -> Option<io::Error> {
        self.failed.as_ref().map(|(kind, msg, err)| match err {
            Some(e) => e.clone().into(),
            None => io::Error::new(*kind, msg.clone()),
        })
    }

    /// Perform synchronous first chunk read (`FIRST_CHUNK = 512 KiB`) and spawn only as many
    /// workers as the input needs (0 for 1-block files like `onebyte`/`runs`, `<= cands - 1`
    /// for small multi-block files like `pattern`, full `max_workers` for streaming inputs).
    fn ensure_started(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.shared.try_pull_chunk(true);
        let target_workers = {
            let mut st = self.shared.lock();
            if st.source_panicked || st.workers_spawned {
                0
            } else {
                st.workers_spawned = true;
                if st.eof {
                    st.cands
                        .len()
                        .saturating_sub(1)
                        .min(self.shared.max_workers)
                } else {
                    self.shared.max_workers
                }
            }
        };
        if target_workers > 0 {
            self.workers.reserve(target_workers);
            for i in 0..target_workers {
                let s = Arc::clone(&self.shared);
                self.workers.push(
                    std::thread::Builder::new()
                        .name(format!("mibz2-{i}"))
                        .spawn(move || s.worker_loop())
                        .expect("spawn a bz2 worker"),
                );
            }
        }
    }

    /// Ensure at least `want` bytes from absolute byte offset `from` are available across `segs`
    /// (or EOF is reached), returning a contiguous slice in `self.seam` (if spanning segments) or
    /// borrowing directly from the covering `Arc<Segment>`.
    fn view_bytes(&mut self, from: u64, want: usize) -> io::Result<ByteView> {
        let need = from.saturating_add(want as u64);
        loop {
            let (ready, eof, panicked, io_err) = {
                let mut st = self.shared.lock();
                if st.source_panicked {
                    (false, true, true, None)
                } else {
                    let avail_end = st.segs.back().map_or(0, |s| s.end());
                    if avail_end >= need || st.eof {
                        (
                            true,
                            st.eof,
                            false,
                            if avail_end <= from {
                                st.source_error.clone()
                            } else {
                                None
                            },
                        )
                    } else {
                        st.want = st.want.max(need);
                        if st.workers_waiting > 0 {
                            self.shared.work_cv.notify_all();
                        }
                        (false, false, false, None)
                    }
                }
            };
            if panicked {
                return Err(
                    self.record_io_err(io::ErrorKind::Other, "the input's reader panicked".into())
                );
            }
            if ready {
                if let Some((kind, msg)) = io_err {
                    return Err(self.record_io_err(kind, msg));
                }
                let st = self.shared.lock();
                // Fast path: single segment covers `from..need` (or `from..eof`).
                for seg in &st.segs {
                    if seg.base <= from && (seg.end() >= need || (eof && seg.last)) {
                        let off = (from - seg.base) as usize;
                        let avail = seg.len.saturating_sub(off);
                        return Ok((Some(seg.clone()), off, avail, eof && seg.last));
                    }
                }
                // Seam path: copy covering bytes across segments into `self.seam`.
                self.seam.clear();
                let mut cursor = from;
                for seg in &st.segs {
                    if seg.end() <= cursor {
                        continue;
                    }
                    if seg.base > cursor {
                        break;
                    }
                    let start = (cursor - seg.base) as usize;
                    let take = ((need.saturating_sub(cursor)) as usize).min(seg.len - start);
                    let take = if eof && seg.last {
                        seg.len - start
                    } else {
                        take
                    };
                    self.seam
                        .extend_from_slice(&seg.data()[start..start + take]);
                    cursor += take as u64;
                    if !eof && cursor >= need {
                        break;
                    }
                }
                return Ok((None, 0, self.seam.len(), eof));
            }
            // Pull directly on caller if no worker is currently pulling, else wait.
            if !self.shared.try_pull_chunk(true) {
                let mut st = self.shared.lock();
                let avail_end = st.segs.back().map_or(0, |s| s.end());
                if avail_end < need && !st.eof && !st.source_panicked {
                    st.caller_waits = true;
                    let mut st = self
                        .shared
                        .caller_cv
                        .wait(st)
                        .unwrap_or_else(|e| e.into_inner());
                    st.caller_waits = false;
                }
            }
        }
    }

    /// Exact fallback decode of one item (block or stream end) at `self.bit` using shipped
    /// `block::read_item_compact_with_scratch` + `decode_owned_output`, growing lookahead identically
    /// to `stream::Scanner`. Guarantees bit-for-bit output and `Error { kind, block, bit }` parity.
    fn repair_item(&mut self, level: u32, combined: u32) -> Result<Option<BlockOutput>, io::Error> {
        let at = self.bit;
        let index = self.blocks;
        let mk_err = |kind| Error {
            kind,
            block: Some(index),
            bit: Some(at),
        };
        let mut lookahead: usize = 128 << 10;
        loop {
            let base = at / 8;
            let (seg_opt, off, avail, eof) = self.view_bytes(base, lookahead)?;
            let slice: &[u8] = match &seg_opt {
                Some(seg) => &seg.data()[off..off + avail],
                None => &self.seam[..avail],
            };
            let syms = self.shared.shelf.take_syms();
            let scan = self
                .caller_dec
                .scan
                .get_or_insert_with(|| Box::new(ScanScratch::default()));
            let mut br = Bits::at(slice, at % 8);
            let item = block::read_item_compact_with_scratch(&mut br, level, syms, scan);
            let used = br.bit_pos() - (at % 8);
            if br.overran() {
                match item {
                    Ok((CompactItem::Block(b), _)) => self.shared.shelf.put_syms(b.syms),
                    Ok((CompactItem::End(_), Some(s))) | Err((_, s)) => {
                        self.shared.shelf.put_syms(s)
                    }
                    _ => {}
                }
                if eof {
                    let src_err = self.shared.lock().source_error.clone();
                    if let Some((kind, msg)) = src_err {
                        return Err(self.record_io_err(kind, msg));
                    }
                    return Err(self.record_err(mk_err(ErrorKind::Truncated)));
                }
                if lookahead >= MAX_SEGMENT {
                    return Err(self.record_err(mk_err(ErrorKind::BlockTooLarge)));
                }
                lookahead = (lookahead * 2).max(avail + 1).clamp(1 << 20, MAX_SEGMENT);
                continue;
            }
            match item {
                Ok((CompactItem::End(stored), returned_syms)) => {
                    if let Some(s) = returned_syms {
                        self.shared.shelf.put_syms(s);
                    }
                    if stored != combined {
                        return Err(self.record_err(mk_err(ErrorKind::StreamCrc {
                            stored,
                            computed: combined,
                        })));
                    }
                    self.bit = (at + used).div_ceil(8) * 8;
                    self.chain = ChainState::Header { first: false };
                    self.streams += 1;
                    let mut st = self.shared.lock();
                    self.shared.release_segs_locked(&mut st, self.bit / 8);
                    return Ok(None);
                }
                Ok((CompactItem::Block(mut b), _)) => {
                    let crc = b.crc;
                    let shared = &self.shared;
                    let res = decode_owned_output(
                        &mut b,
                        shared.kernels,
                        &mut self.caller_dec.scratch,
                        |n, s| {
                            shared.shelf.put_syms(s);
                            shared.take_out(n)
                        },
                    );
                    if b.syms.bytes.capacity() > 0 {
                        self.shared.shelf.put_syms(mem::take(&mut b.syms));
                    }
                    let output = res.map_err(|kind| self.record_err(mk_err(kind)))?;
                    self.bit = at + used;
                    self.chain = ChainState::Stream {
                        level,
                        combined: combined.rotate_left(1) ^ crc,
                    };
                    self.blocks += 1;
                    let mut st = self.shared.lock();
                    self.shared.release_segs_locked(&mut st, self.bit / 8);
                    return Ok(Some(output));
                }
                Err((kind, s)) => {
                    self.shared.shelf.put_syms(s);
                    return Err(self.record_err(mk_err(kind)));
                }
            }
        }
    }

    /// Deliver the next verified block in exact stream order, recycling `spent`.
    fn next_block_output(&mut self, spent: Vec<u8>) -> io::Result<Option<BlockOutput>> {
        if let Some(err) = self.replay_failed() {
            return Err(err);
        }
        if !spent.is_empty() || spent.capacity() >= POOLED_FROM {
            self.shared.recycle_out(spent);
        }
        self.ensure_started();

        loop {
            match self.chain {
                ChainState::Done => return Ok(None),
                ChainState::Header { first } => {
                    let at = self.bit;
                    let (seg_opt, off, avail, eof) = self.view_bytes(at / 8, 4)?;
                    let data: &[u8] = match &seg_opt {
                        Some(seg) => &seg.data()[off..off + avail],
                        None => &self.seam[..avail],
                    };
                    if data.is_empty() && eof {
                        if first {
                            return Err(self.record_err(Error {
                                kind: ErrorKind::Empty,
                                block: None,
                                bit: Some(at),
                            }));
                        }
                        self.chain = ChainState::Done;
                        return Ok(None);
                    }
                    match data {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                            self.chain = ChainState::Stream {
                                level: (l - b'0') as u32,
                                combined: 0,
                            };
                            self.bit += 32;
                            let mut st = self.shared.lock();
                            self.shared.release_segs_locked(&mut st, self.bit / 8);
                        }
                        _ => {
                            if eof && data.len() < 4 {
                                let src_err = self.shared.lock().source_error.clone();
                                if let Some((kind, msg)) = src_err {
                                    return Err(self.record_io_err(kind, msg));
                                }
                            }
                            return Err(self.record_err(Error {
                                kind: if first {
                                    ErrorKind::NotBz2
                                } else {
                                    ErrorKind::TrailingData
                                },
                                block: None,
                                bit: Some(at),
                            }));
                        }
                    }
                }
                ChainState::Stream { level, combined } => {
                    // Single-block sync bypass (no workers spawned): decode directly on caller.
                    if self.workers.is_empty() && self.shared.lock().eof {
                        if let Some(output) = self.repair_item(level, combined)? {
                            return Ok(Some(output));
                        }
                        continue;
                    }

                    // Peek 11 bytes at `self.bit / 8` to check `BLOCK_MAGIC` vs `END_MAGIC`.
                    let (seg_opt, off, avail, eof) = self.view_bytes(self.bit / 8, 11)?;
                    let data: &[u8] = match &seg_opt {
                        Some(seg) => &seg.data()[off..off + avail],
                        None => &self.seam[..avail],
                    };
                    let magic = read48(data, self.bit % 8);
                    match magic {
                        Some(END_MAGIC) => {
                            // Verify we have all 80 bits (48 magic + 32 stored CRC).
                            let rem_bits = (data.len() as u64).saturating_mul(8) - (self.bit % 8);
                            if rem_bits < 80 {
                                if eof {
                                    let src_err = self.shared.lock().source_error.clone();
                                    if let Some((kind, msg)) = src_err {
                                        return Err(self.record_io_err(kind, msg));
                                    }
                                    return Err(self.record_err(Error {
                                        kind: ErrorKind::Truncated,
                                        block: Some(self.blocks),
                                        bit: Some(self.bit),
                                    }));
                                }
                                // Fall through to exact repair if somehow short before EOF.
                                if let Some(output) = self.repair_item(level, combined)? {
                                    return Ok(Some(output));
                                }
                                continue;
                            }
                            let mut br = Bits::at(data, self.bit % 8 + 48);
                            let stored = br.bits(32);
                            if stored != combined {
                                return Err(self.record_err(Error {
                                    kind: ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    },
                                    block: Some(self.blocks),
                                    bit: Some(self.bit),
                                }));
                            }
                            self.bit = (self.bit + 80).div_ceil(8) * 8;
                            self.chain = ChainState::Header { first: false };
                            self.streams += 1;
                            let mut st = self.shared.lock();
                            self.shared.release_segs_locked(&mut st, self.bit / 8);
                            continue;
                        }
                        Some(BLOCK_MAGIC) => {}
                        _ => {
                            // Truncated or BadBlockMagic: delegate to exact repair_item.
                            if let Some(output) = self.repair_item(level, combined)? {
                                return Ok(Some(output));
                            }
                            continue;
                        }
                    }

                    // Match `self.bit` against speculative worker queue.
                    enum Action {
                        Deliver(Done),
                        Repair,
                        Assist(Job),
                        Pull,
                        Wait,
                        Panicked,
                    }
                    let action = {
                        let mut st = self.shared.lock();
                        if st.source_panicked {
                            Action::Panicked
                        } else {
                            // Discard any false-magic candidates strictly before `self.bit`.
                            let mut woke = false;
                            while let Some(front) = st.cands.front() {
                                if front.bit < self.bit {
                                    let old = st.cands.pop_front().unwrap();
                                    st.first += 1;
                                    if st.next < st.first {
                                        st.next = st.first;
                                    }
                                    if let Slot::Ready(Some(d)) = old.slot {
                                        let charged = d.output.mem_bytes();
                                        st.ready_bytes = st.ready_bytes.saturating_sub(charged);
                                        self.shared.recycle_out_locked(
                                            &mut st,
                                            d.output.into_recyclable_buf(),
                                        );
                                    }
                                    woke = true;
                                } else {
                                    break;
                                }
                            }
                            if woke && st.workers_waiting > 0 {
                                self.shared.work_cv.notify_all();
                            }

                            match st.cands.front() {
                                Some(c) if c.bit == self.bit && c.level == level => match &c.slot {
                                    Slot::Ready(Some(_)) => {
                                        let c = st.cands.pop_front().unwrap();
                                        st.first += 1;
                                        if st.next < st.first {
                                            st.next = st.first;
                                        }
                                        let Slot::Ready(Some(done)) = c.slot else {
                                            unreachable!()
                                        };
                                        let charged = done.output.mem_bytes();
                                        let delivered = done.output.expanded_len();
                                        st.ready_bytes = st.ready_bytes.saturating_sub(charged);
                                        self.shared.release_segs_locked(&mut st, done.end / 8);
                                        self.shared.wake_after_locked(&st, charged, delivered);
                                        Action::Deliver(done)
                                    }
                                    Slot::Ready(None) => {
                                        let _ = st.cands.pop_front();
                                        st.first += 1;
                                        if st.next < st.first {
                                            st.next = st.first;
                                        }
                                        if st.workers_waiting > 0 {
                                            self.shared.work_cv.notify_all();
                                        }
                                        Action::Repair
                                    }
                                    Slot::Open | Slot::Claimed => {
                                        if let Some(job) = self.shared.claim_caller_locked(&mut st)
                                        {
                                            Action::Assist(job)
                                        } else {
                                            st.caller_waits = true;
                                            let mut st = self
                                                .shared
                                                .caller_cv
                                                .wait(st)
                                                .unwrap_or_else(|e| e.into_inner());
                                            st.caller_waits = false;
                                            Action::Wait
                                        }
                                    }
                                },
                                Some(c) if c.bit == self.bit => {
                                    // Wrong level hint: pop and repair.
                                    let old = st.cands.pop_front().unwrap();
                                    st.first += 1;
                                    if st.next < st.first {
                                        st.next = st.first;
                                    }
                                    if let Slot::Ready(Some(d)) = old.slot {
                                        let charged = d.output.mem_bytes();
                                        st.ready_bytes = st.ready_bytes.saturating_sub(charged);
                                        self.shared.recycle_out_locked(
                                            &mut st,
                                            d.output.into_recyclable_buf(),
                                        );
                                    }
                                    if st.workers_waiting > 0 {
                                        self.shared.work_cv.notify_all();
                                    }
                                    Action::Repair
                                }
                                _ => {
                                    // Candidate not yet indexed (wait/pull) or absent (dense magic / seam).
                                    if !st.eof && st.known_end <= self.bit / 8 + 6 {
                                        st.want = st.want.max(self.bit / 8 + 64);
                                        if st.workers_waiting > 0 {
                                            self.shared.work_cv.notify_all();
                                        }
                                        Action::Pull
                                    } else {
                                        Action::Repair
                                    }
                                }
                            }
                        }
                    };

                    match action {
                        Action::Panicked => {
                            return Err(self.record_io_err(
                                io::ErrorKind::Other,
                                "the input's reader panicked".into(),
                            ));
                        }
                        Action::Deliver(done) => {
                            self.bit = done.end;
                            self.chain = ChainState::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ done.crc,
                            };
                            self.blocks += 1;
                            return Ok(Some(done.output));
                        }
                        Action::Assist(job) => {
                            self.shared.decode_job(&mut self.caller_dec, job);
                        }
                        Action::Pull => {
                            if !self.shared.try_pull_chunk(true) {
                                let mut st = self.shared.lock();
                                if !st.eof
                                    && st.known_end <= self.bit / 8 + 6
                                    && !st.source_panicked
                                {
                                    st.caller_waits = true;
                                    let mut st = self
                                        .shared
                                        .caller_cv
                                        .wait(st)
                                        .unwrap_or_else(|e| e.into_inner());
                                    st.caller_waits = false;
                                }
                            }
                        }
                        Action::Wait => {}
                        Action::Repair => {
                            if let Some(output) = self.repair_item(level, combined)? {
                                return Ok(Some(output));
                            }
                        }
                    }
                }
            }
        }
    }

    /// Non-blocking check: if the very next block in exact stream order is already `Ready(Some)`
    /// (for coalescing tiny flush blocks in `Read::read` without stalling progressive streaming).
    fn try_next_ready_block(&mut self, spent: Vec<u8>) -> Option<BlockOutput> {
        let ChainState::Stream { level, combined } = self.chain else {
            return None;
        };
        let mut st = self.shared.lock();
        if st.source_panicked {
            return None;
        }
        if !spent.is_empty() || spent.capacity() >= POOLED_FROM {
            self.shared.recycle_out_locked(&mut st, spent);
        }
        let front = st.cands.front()?;
        if front.bit != self.bit
            || front.level != level
            || !matches!(front.slot, Slot::Ready(Some(_)))
        {
            return None;
        }
        let c = st.cands.pop_front().unwrap();
        st.first += 1;
        if st.next < st.first {
            st.next = st.first;
        }
        let Slot::Ready(Some(done)) = c.slot else {
            unreachable!()
        };
        let charged = done.output.mem_bytes();
        let delivered = done.output.expanded_len();
        st.ready_bytes = st.ready_bytes.saturating_sub(charged);
        self.shared.release_segs_locked(&mut st, done.end / 8);
        self.shared.wake_after_locked(&st, charged, delivered);
        drop(st);
        self.bit = done.end;
        self.chain = ChainState::Stream {
            level,
            combined: combined.rotate_left(1) ^ done.crc,
        };
        self.blocks += 1;
        Some(done.output)
    }

    pub(crate) fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.at >= self.cur.len() {
            self.at = 0;
            if let Some(d) = &mut self.deferred {
                let chunk = d.remaining().min(DEFERRED_CHUNK);
                self.cur.resize(chunk, 0);
                let n = d.expand_into_slice(&mut self.cur[..chunk]);
                self.cur.truncate(n);
                if d.remaining() == 0 {
                    if let Some(done) = self.deferred.take() {
                        self.shared.recycle_out(done.into_parts().0);
                    }
                }
                if n > 0 {
                    break;
                }
                continue;
            }
            let spent = mem::take(&mut self.cur);
            match self.next_block_output(spent)? {
                Some(BlockOutput::Expanded(v)) => {
                    self.cur = v;
                    break;
                }
                Some(BlockOutput::Deferred(d)) => {
                    self.deferred = Some(d);
                }
                None => break,
            }
        }
        Ok(&self.cur[self.at..])
    }

    #[inline]
    pub(crate) fn consume(&mut self, amt: usize) {
        self.at = self.at.saturating_add(amt).min(self.cur.len());
    }

    pub(crate) fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(err) = self.replay_failed() {
            return Err(err);
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let mut total = 0usize;
        // First, drain any unread tail of `self.cur`, then any active deferred block,
        // or fetch the next verified block.
        if self.at < self.cur.len() {
            let n = buf.len().min(self.cur.len() - self.at);
            buf[..n].copy_from_slice(&self.cur[self.at..self.at + n]);
            self.at += n;
            total += n;
            if self.at >= self.cur.len() {
                let spent = mem::take(&mut self.cur);
                self.at = 0;
                self.shared.recycle_out(spent);
            }
        } else {
            let mut spent = mem::take(&mut self.cur);
            self.at = 0;
            loop {
                if let Some(d) = &mut self.deferred {
                    let n = d.expand_into_slice(buf);
                    if d.remaining() == 0 {
                        if let Some(done) = self.deferred.take() {
                            self.shared.recycle_out(done.into_parts().0);
                        }
                    }
                    if n > 0 {
                        total += n;
                        break;
                    }
                    continue;
                }
                match self.next_block_output(mem::take(&mut spent))? {
                    Some(BlockOutput::Expanded(v)) if v.is_empty() => {
                        self.shared.recycle_out(v);
                    }
                    Some(BlockOutput::Expanded(v)) => {
                        let n = buf.len().min(v.len());
                        buf[..n].copy_from_slice(&v[..n]);
                        total += n;
                        if n < v.len() {
                            self.cur = v;
                            self.at = n;
                        } else {
                            self.shared.recycle_out(v);
                        }
                        break;
                    }
                    Some(BlockOutput::Deferred(mut d)) => {
                        let n = d.expand_into_slice(buf);
                        if d.remaining() > 0 {
                            self.deferred = Some(d);
                        } else {
                            self.shared.recycle_out(d.into_parts().0);
                        }
                        if n > 0 {
                            total += n;
                            break;
                        }
                    }
                    None => return Ok(0),
                }
            }
        }

        // Coalesce consecutive tiny already-ready blocks (e.g. Wikidata's 13-byte flush blocks)
        // without ever blocking, so `Read::read` avoids 197 tiny round-trips while preserving
        // progressive streaming and L3 locality.
        while total < COALESCE_MIN
            && total < buf.len()
            && self.cur.is_empty()
            && self.deferred.is_none()
        {
            let Some(out) = self.try_next_ready_block(Vec::new()) else {
                break;
            };
            match out {
                BlockOutput::Expanded(v) => {
                    let n = (buf.len() - total).min(v.len());
                    buf[total..total + n].copy_from_slice(&v[..n]);
                    total += n;
                    if n < v.len() {
                        self.cur = v;
                        self.at = n;
                        break;
                    } else {
                        self.shared.recycle_out(v);
                    }
                }
                BlockOutput::Deferred(mut d) => {
                    let n = d.expand_into_slice(&mut buf[total..]);
                    total += n;
                    if d.remaining() > 0 {
                        self.deferred = Some(d);
                        break;
                    } else {
                        self.shared.recycle_out(d.into_parts().0);
                    }
                }
            }
        }
        Ok(total)
    }

    pub(crate) fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        if let Some(err) = self.replay_failed() {
            return Err(err);
        }
        let start = buf.len();
        if self.at < self.cur.len() {
            if buf.is_empty() && buf.capacity() == 0 && self.at == 0 {
                *buf = mem::take(&mut self.cur);
            } else {
                buf.extend_from_slice(&self.cur[self.at..]);
            }
        }
        self.at = 0;
        let mut spent = mem::take(&mut self.cur);
        if let Some(mut d) = self.deferred.take() {
            d.expand_rest_into(buf);
            self.shared.recycle_out(d.into_parts().0);
        }
        loop {
            match self.next_block_output(spent)? {
                Some(BlockOutput::Expanded(v)) => {
                    if buf.is_empty() && buf.capacity() == 0 {
                        *buf = v;
                        spent = Vec::new();
                    } else {
                        buf.extend_from_slice(&v);
                        spent = v;
                    }
                }
                Some(BlockOutput::Deferred(mut d)) => {
                    d.expand_rest_into(buf);
                    spent = d.into_parts().0;
                }
                None => return Ok(buf.len() - start),
            }
        }
    }
}

impl Drop for ComposedStream {
    fn drop(&mut self) {
        self.shared.halt();
        let blocked_tid = *self
            .shared
            .puller_tid
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for h in self.workers.drain(..) {
            // Never hang Drop if a worker is blocked inside an infinite user `R::read`
            // (matches `BzReader::parallel`'s documented Drop contract).
            if Some(h.thread().id()) == blocked_tid && !h.is_finished() {
                continue;
            }
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::mpsc;
    use std::time::Duration;

    fn compress(raw: &[u8], level: &str) -> Vec<u8> {
        crate::placed::tests::bzip2(raw, level)
    }

    fn unwrap_err(e: io::Error) -> Error {
        e.get_ref()
            .and_then(|x| x.downcast_ref::<Error>())
            .cloned()
            .unwrap_or_else(|| Error::new(ErrorKind::Io(e.kind(), e.to_string())))
    }

    fn decode_composed(data: Vec<u8>, workers: usize) -> (Vec<u8>, Result<(), Error>) {
        let mut s = ComposedStream::new(Cursor::new(data), workers, Kernels::detect());
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match s.read(&mut buf) {
                Ok(0) => return (out, Ok(())),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) => return (out, Err(unwrap_err(e))),
            }
        }
    }

    fn decode_seq(data: &[u8]) -> (Vec<u8>, Result<(), Error>) {
        let mut r = crate::BzReader::new(Cursor::new(data));
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match r.read(&mut buf) {
                Ok(0) => return (out, Ok(())),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) => return (out, Err(unwrap_err(e))),
            }
        }
    }

    #[test]
    fn mixed_levels_empty_streams_and_odd_chunks() {
        let mut z = Vec::new();
        let mut want = Vec::new();
        let parts: Vec<(Vec<u8>, &str)> = vec![
            (Vec::new(), "-1"),
            (
                (0..250_000usize).map(|i| (i * 31 % 251) as u8).collect(),
                "-1",
            ),
            (b"tiny".to_vec(), "-9"),
            (Vec::new(), "-5"),
            (
                (0..600_000usize)
                    .map(|i| b"the quick brown fox jumps over the lazy dog\n"[i % 44])
                    .collect(),
                "-5",
            ),
            (vec![b'A'; 400_000], "-9"),
        ];
        for (raw, lvl) in &parts {
            z.extend_from_slice(&compress(raw, lvl));
            want.extend_from_slice(raw);
        }
        // Small trickle reader + Interrupted retries
        struct Trickle {
            data: Vec<u8>,
            pos: usize,
            step: usize,
            n: usize,
        }
        impl Read for Trickle {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.n += 1;
                if self.n % 5 == 0 {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "retry"));
                }
                let take = (self.data.len() - self.pos).min(self.step).min(buf.len());
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                Ok(take)
            }
        }
        for step in [1usize, 7, 1024, 131_072] {
            let mut s = ComposedStream::new(
                Trickle {
                    data: z.clone(),
                    pos: 0,
                    step,
                    n: 0,
                },
                3,
                Kernels::detect(),
            );
            let mut got = Vec::new();
            s.read_to_end(&mut got).unwrap();
            assert_eq!(got, want, "step={step}");
        }
        // Interleaved fill_buf / consume / read
        let mut s = ComposedStream::new(Cursor::new(z), 3, Kernels::detect());
        let mut got = Vec::new();
        let mut i = 0usize;
        loop {
            i += 1;
            if i % 2 == 0 {
                let b = s.fill_buf().unwrap();
                if b.is_empty() {
                    break;
                }
                let k = b.len().min(7919);
                got.extend_from_slice(&b[..k]);
                s.consume(k);
            } else {
                let mut tmp = [0u8; 3001];
                let n = s.read(&mut tmp).unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&tmp[..n]);
            }
        }
        assert_eq!(got, want);
    }

    /// Each reason to wake a worker behind tiny blocks, one at a time
    #[test]
    fn tiny_blocks_wake_workers_only_for_work() {
        let s = ComposedStream::new(Cursor::new(Vec::new()), 9, Kernels::detect());
        let (w, tiny) = (&s.shared, 600);
        let mut st = w.lock();
        st.eof = true;
        st.first = 1000;
        st.next = st.first + w.window as u64 - 1;
        assert!(!w.wakes(&st, tiny, tiny), "the window is nearly full");
        assert!(
            w.wakes(&st, COALESCE_MIN, COALESCE_MIN),
            "a large block left"
        );
        assert!(
            w.wakes(&st, tiny, DEFERRED_CHUNK),
            "a compact deferred block with large expanded output wakes immediately"
        );
        st.ready_bytes = w.ready_byte_cap - 1;
        assert!(
            w.wakes(&st, tiny, tiny),
            "the ready bytes fell below the cap"
        );
        st.ready_bytes = w.ready_byte_cap;
        assert!(!w.wakes(&st, tiny, tiny), "they are still at it");
        st.ready_bytes = w.ready_byte_cap - tiny;
        assert!(
            !w.wakes(&st, tiny - 1, tiny - 1),
            "still below cap before this pop"
        );
        assert!(
            w.wakes(&st, tiny, tiny),
            "charged bytes crossed the ready-byte cap"
        );
        st.ready_bytes = 0;
        st.eof = false;
        assert!(
            w.should_pull(&st) && w.wakes(&st, tiny, tiny),
            "input is wanted"
        );
        w.pulling.store(true, Ordering::Release);
        assert!(!w.wakes(&st, tiny, tiny), "another thread is reading it");
        w.pulling.store(false, Ordering::Release);
        st.eof = true;
        st.next = st.first + w.window as u64 / 2;
        assert!(w.wakes(&st, tiny, tiny), "half the window is free");
    }

    /// Workers sleep behind runs of tiny blocks and are woken by half a window or a large block
    #[test]
    fn runs_of_tiny_streams_between_large_ones() {
        let tiny = compress(&b"abcde".repeat(120), "-9");
        let large = compress(
            &(0..200_000u32)
                .flat_map(|i| i.wrapping_mul(0x9e37_79b9).to_le_bytes())
                .collect::<Vec<_>>(),
            "-2",
        );
        let mut data = Vec::new();
        for run in [1, 7, 15, 16, 17, 40, 300, 2000] {
            data.extend(tiny.repeat(run));
            data.extend(&large);
        }
        data.extend(tiny.repeat(3000));
        let want = decode_seq(&data);
        assert!(want.1.is_ok());
        for workers in [1, 2, 3, 7, 9] {
            for _ in 0..4 {
                let got = decode_composed(data.clone(), workers);
                assert!(got.1.is_ok() && got.0 == want.0, "{workers} workers");
            }
        }
    }

    #[test]
    fn error_parity_malformed_and_truncated() {
        let raw: Vec<u8> = (0..450_000usize)
            .map(|i| b"alpha beta gamma delta epsilon\n"[i % 31])
            .collect();
        let good = compress(&raw, "-1");
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("not_bz2_short", b"BZ".to_vec()),
            ("not_bz2_bad", b"BZh0xxxx".to_vec()),
            ("trailing", [good.as_slice(), b"junk"].concat()),
            ("trunc_3", good[..3].to_vec()),
            ("trunc_10", good[..10].to_vec()),
            ("trunc_half", good[..good.len() / 2].to_vec()),
            ("trunc_tail3", good[..good.len() - 3].to_vec()),
        ];
        // Corrupt CRC, block magic, stream CRC
        for off in [6usize, 12, good.len() / 3, good.len() - 5, good.len() - 2] {
            let mut bad = good.clone();
            bad[off] ^= 0x55;
            cases.push(("corrupt", bad));
        }
        for (name, z) in cases {
            let (want_bytes, want_res) = decode_seq(&z);
            let (got_bytes, got_res) = decode_composed(z, 3);
            assert_eq!(got_res, want_res, "{name}: error mismatch");
            assert_eq!(got_bytes, want_bytes, "{name}: prefix mismatch");
        }
    }

    #[test]
    fn dense_false_magic_overflow_exact() {
        // Construct a valid stream with >65,536 fake BLOCK_MAGIC occurrences embedded in raw input
        // plus a concatenated valid stream, ensuring MAX_SEGMENT_CANDIDATES fallback stays exact.
        let mut raw = Vec::with_capacity(500_000);
        let magic = [0x31u8, 0x41, 0x59, 0x26, 0x53, 0x59];
        for _ in 0..70_000 {
            raw.extend_from_slice(&magic);
        }
        let z = compress(&raw, "-1");
        let (got, res) = decode_composed(z, 3);
        res.unwrap();
        assert_eq!(got, raw);
    }

    #[test]
    fn io_error_preserves_prefix_and_surfaces_io_kind() {
        let raw: Vec<u8> = (0..350_000usize).map(|i| (i % 199) as u8).collect();
        let z = compress(&raw, "-1");
        struct FailAt {
            data: Vec<u8>,
            pos: usize,
            limit: usize,
        }
        impl Read for FailAt {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.pos >= self.limit {
                    return Err(io::Error::new(io::ErrorKind::BrokenPipe, "boom"));
                }
                let take = (self.limit - self.pos).min(buf.len()).min(1024);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                Ok(take)
            }
        }
        let cut = z.len() / 2;
        let mut s = ComposedStream::new(
            FailAt {
                data: z.clone(),
                pos: 0,
                limit: cut,
            },
            3,
            Kernels::detect(),
        );
        let mut got = Vec::new();
        let err = s.read_to_end(&mut got).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(raw.starts_with(&got));
        assert!(
            !got.is_empty(),
            "valid prefix blocks before I/O error must be delivered"
        );
        // Subsequent reads replay the error
        let err2 = s.read(&mut [0u8; 16]).unwrap_err();
        assert_eq!(err2.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn early_drop_with_blocking_reader_does_not_hang() {
        // Generate >600 KiB compressed payload so FIRST_CHUNK (512 KiB) completes and delivers
        // bytes, then a background worker blocks inside `R::read` on chunk 2 before `Drop`.
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut raw = vec![0u8; 700_000];
        for b in &mut raw {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        let z = compress(&raw, "-1");
        assert!(
            z.len() > FIRST_CHUNK + 16_384,
            "compressed size {}",
            z.len()
        );
        let (tx, rx) = mpsc::channel::<()>();
        struct BlockAfter {
            data: Vec<u8>,
            pos: usize,
            rx: mpsc::Receiver<()>,
        }
        impl Read for BlockAfter {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.pos < self.data.len() {
                    let take = (self.data.len() - self.pos).min(buf.len());
                    buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                    self.pos += take;
                    return Ok(take);
                }
                let _ = self.rx.recv();
                Ok(0)
            }
        }
        let (done_tx, done_rx) = mpsc::channel();
        let h = std::thread::spawn(move || {
            let mut s = ComposedStream::new(
                BlockAfter {
                    data: z[..FIRST_CHUNK + 4096].to_vec(),
                    pos: 0,
                    rx,
                },
                3,
                Kernels::detect(),
            );
            let mut buf = [0u8; 64];
            let n = s.read(&mut buf).unwrap();
            assert!(n > 0);
            assert_eq!(&buf[..n], &raw[..n]);
            drop(s);
            let _ = done_tx.send(());
        });
        assert!(
            done_rx.recv_timeout(Duration::from_secs(5)).is_ok(),
            "Drop hung on blocking reader"
        );
        drop(tx);
        let _ = h.join();
    }

    fn flip_block_crc_bit(z: &[u8], block_index: usize) -> Vec<u8> {
        let total_bits = z.len() * 8;
        let get_bit = |i: usize| -> u64 { ((z[i >> 3] >> (7 - (i & 7))) & 1) as u64 };
        let (mut seen, mut pos, mut acc, mut crc_bit) = (0usize, 0usize, 0u64, None);
        while pos < total_bits {
            acc = ((acc << 1) | get_bit(pos)) & 0xFFFF_FFFF_FFFF;
            pos += 1;
            if pos >= 48 && acc == BLOCK_MAGIC {
                if seen == block_index {
                    crc_bit = Some(pos + 31);
                    break;
                }
                seen += 1;
            }
        }
        let b = crc_bit.expect("block magic not found");
        let mut out = z.to_vec();
        out[b >> 3] ^= 1 << (7 - (b & 7));
        out
    }

    fn gen_varied_runs(seed: u64, len: usize) -> Vec<u8> {
        let mut x = seed;
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let run = 1 + (x as usize % 4096);
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let b = x as u8;
            out.resize((out.len() + run).min(len), b);
        }
        out
    }

    fn gen_mixed_intrablock(dense: bool) -> Vec<u8> {
        let sample = b"fn sample(x: usize) -> usize { x.wrapping_mul(2654435761) }\n";
        let mut out = Vec::new();
        if dense {
            for i in 0..24 {
                out.resize(out.len() + (32 << 10), 0);
                for j in 0..1500 {
                    out.push(sample[(i * 13 + j) % sample.len()]);
                }
            }
        } else {
            for i in 0..8 {
                out.resize(out.len() + (128 << 10), b'A' + (i % 3) as u8);
                for _ in 0..4 {
                    out.extend_from_slice(sample);
                }
            }
        }
        out
    }

    #[test]
    fn deferred_blocks_exact_across_workers_and_delivery_modes() {
        let onebyte_raw = vec![b'Z'; 1 << 20];
        let onebyte = compress(&onebyte_raw, "-9");
        let onebyte_multi = onebyte.repeat(4);
        let onebyte_multi_raw = onebyte_raw.repeat(4);

        let runs_raw = gen_varied_runs(0x5EED_CAFE_1234, 1 << 20);
        let runs = compress(&runs_raw, "-9");

        let text_raw = b"ordinary line of text for mixed composition check\n".repeat(4_000);
        let text = compress(&text_raw, "-1");
        let tiny_raw = b"abcde".repeat(120);
        let tiny = compress(&tiny_raw, "-9");

        let mut mixed_raw = Vec::new();
        let mut mixed = Vec::new();
        for _ in 0..2 {
            mixed_raw.extend_from_slice(&text_raw);
            mixed.extend_from_slice(&text);
            mixed_raw.extend_from_slice(&runs_raw);
            mixed.extend_from_slice(&runs);
            mixed_raw.extend_from_slice(&tiny_raw);
            mixed.extend_from_slice(&tiny);
            mixed_raw.extend_from_slice(&onebyte_raw);
            mixed.extend_from_slice(&onebyte);
        }

        let intra_dense_raw = gen_mixed_intrablock(true);
        let intra_dense = compress(&intra_dense_raw, "-9");
        let intra_sparse_raw = gen_mixed_intrablock(false);
        let intra_sparse = compress(&intra_sparse_raw, "-9");

        let cases: Vec<(&str, &[u8], &[u8])> = vec![
            ("onebyte_single", &onebyte, &onebyte_raw),
            ("onebyte_multi", &onebyte_multi, &onebyte_multi_raw),
            ("runs4k", &runs, &runs_raw),
            ("mixed_inter", &mixed, &mixed_raw),
            ("mixed_intra_dense", &intra_dense, &intra_dense_raw),
            ("mixed_intra_sparse", &intra_sparse, &intra_sparse_raw),
        ];

        for (name, z, want) in cases {
            for workers in [1usize, 2, 3, 4, 9, 19] {
                // read_to_end
                let mut s =
                    ComposedStream::new(Cursor::new(z.to_vec()), workers, Kernels::detect());
                let mut got = Vec::new();
                s.read_to_end(&mut got).unwrap();
                assert_eq!(got, want, "{name} read_to_end w={workers}");
                assert_eq!(s.shared.lock().ready_bytes, 0, "{name} ready_bytes leak");
            }
            // Partial reads including 0-byte read, tiny reads, and DEFERRED_CHUNK boundary sizes
            for step in [1usize, 7, 13, 64, 4096, 65_536, 262_144, 300_000] {
                let mut s = ComposedStream::new(Cursor::new(z.to_vec()), 3, Kernels::detect());
                assert_eq!(s.read(&mut []).unwrap(), 0);
                let mut got = Vec::with_capacity(want.len());
                let mut buf = vec![0u8; step];
                loop {
                    let n = s.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&buf[..n]);
                }
                assert_eq!(got, want, "{name} read step={step}");
                assert_eq!(s.shared.lock().ready_bytes, 0, "{name} ready_bytes leak");
            }
            // Interleaved fill_buf (partial consume) + read + read_to_end
            let mut s = ComposedStream::new(Cursor::new(z.to_vec()), 9, Kernels::detect());
            let mut got = Vec::with_capacity(want.len());
            let mut round = 0usize;
            loop {
                round += 1;
                if round % 3 == 0 {
                    let b = s.fill_buf().unwrap();
                    if b.is_empty() {
                        break;
                    }
                    let take = b.len().min(37_313);
                    got.extend_from_slice(&b[..take]);
                    s.consume(take);
                } else if round % 3 == 1 {
                    let mut tmp = [0u8; 19_997];
                    let n = s.read(&mut tmp).unwrap();
                    if n == 0 {
                        break;
                    }
                    got.extend_from_slice(&tmp[..n]);
                } else if round > 12 {
                    s.read_to_end(&mut got).unwrap();
                    break;
                }
            }
            assert_eq!(got, want, "{name} interleaved");
            assert_eq!(s.shared.lock().ready_bytes, 0, "{name} ready_bytes leak");
        }
    }

    #[test]
    fn deferred_crc_and_error_prefix_parity() {
        let text_raw = b"valid prefix text block line\n".repeat(4_000);
        let text = compress(&text_raw, "-1");
        let onebyte_raw = vec![b'Q'; 1 << 20];
        let onebyte = compress(&onebyte_raw, "-9");
        let runs_raw = gen_varied_runs(0xABCD_1234, 1 << 20);
        let runs = compress(&runs_raw, "-9");

        // 1. Single-block far-expanding CRC corruption (sync bypass -> repair_item).
        let bad_single = flip_block_crc_bit(&onebyte, 0);
        let (want_bytes, want_err) = decode_seq(&bad_single);
        assert!(want_bytes.is_empty() && want_err.is_err());
        for workers in [1, 3, 9, 19] {
            let mut s =
                ComposedStream::new(Cursor::new(bad_single.clone()), workers, Kernels::detect());
            let mut got = Vec::new();
            let err = unwrap_err(s.read_to_end(&mut got).unwrap_err());
            assert!(got.is_empty(), "zero bytes before failing deferred CRC");
            assert_eq!(Err(err), want_err, "single CRC w={workers}");
            // Empty-buf read and fill_buf after error both replay the error.
            assert_eq!(
                unwrap_err(s.read(&mut []).unwrap_err()),
                want_err.clone().unwrap_err(),
                "empty read replays error"
            );
            assert_eq!(
                unwrap_err(s.fill_buf().unwrap_err()),
                want_err.clone().unwrap_err(),
                "fill_buf replays error"
            );
            s.consume(usize::MAX);
            assert_eq!(s.shared.lock().ready_bytes, 0);
        }

        // 2. Multi-stream: valid text + valid deferred onebyte + corrupt deferred runs.
        let mut concat_bad = Vec::new();
        concat_bad.extend_from_slice(&text);
        concat_bad.extend_from_slice(&onebyte);
        concat_bad.extend_from_slice(&flip_block_crc_bit(&runs, 0));
        let (want_bytes, want_err) = decode_seq(&concat_bad);
        assert_eq!(want_bytes.len(), text_raw.len() + onebyte_raw.len());
        assert!(want_err.is_err());
        for workers in [1, 3, 9, 19] {
            let (got_bytes, got_err) = decode_composed(concat_bad.clone(), workers);
            assert_eq!(got_bytes, want_bytes, "concat CRC prefix w={workers}");
            assert_eq!(got_err, want_err, "concat CRC error w={workers}");
        }

        // 3. Stream CRC corruption after deferred blocks.
        let mut bad_end = onebyte.clone();
        let last = bad_end.len() - 1;
        bad_end[last] ^= 0x01;
        let (want_bytes, want_err) = decode_seq(&bad_end);
        let (got_bytes, got_err) = decode_composed(bad_end, 9);
        assert_eq!(got_bytes, want_bytes);
        assert_eq!(got_err, want_err);

        // 4. Truncation inside deferred block and trailing garbage after deferred block.
        let mut trunc = onebyte[..onebyte.len() - 4].to_vec();
        let (wb, we) = decode_seq(&trunc);
        let (gb, ge) = decode_composed(trunc.clone(), 9);
        assert_eq!(gb, wb);
        assert_eq!(ge, we);
        trunc = [onebyte.as_slice(), b"junk"].concat();
        let (wb, we) = decode_seq(&trunc);
        let (gb, ge) = decode_composed(trunc, 9);
        assert_eq!(gb, wb);
        assert_eq!(ge, we);
    }

    #[test]
    fn slow_reader_deferred_drains_cleanly_without_starvation() {
        let onebyte_raw = vec![b'M'; 1 << 20];
        let onebyte = compress(&onebyte_raw, "-9");
        let text_raw = b"slow consumer interleaved text block\n".repeat(3_000);
        let text = compress(&text_raw, "-1");
        let mut stream = Vec::new();
        let mut want = Vec::new();
        for _ in 0..4 {
            stream.extend_from_slice(&onebyte);
            want.extend_from_slice(&onebyte_raw);
            stream.extend_from_slice(&text);
            want.extend_from_slice(&text_raw);
        }
        for workers in [3usize, 9, 19] {
            let mut s =
                ComposedStream::new(Cursor::new(stream.clone()), workers, Kernels::detect());
            let mut got = Vec::with_capacity(want.len());
            let mut buf = vec![0u8; 64 << 10];
            loop {
                let n = s.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
                if got.len() % (256 << 10) < (64 << 10) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            assert_eq!(got, want, "slow reader w={workers}");
            assert_eq!(
                s.shared.lock().ready_bytes,
                0,
                "ready_bytes drained w={workers}"
            );
        }
    }

    #[test]
    fn deferred_route_matrix_across_topologies() {
        let k = Kernels::detect();
        for phys in [2usize, 4, 10, 20] {
            let t = crate::parallel::Topology {
                phys,
                logical: phys * 2,
                l3: 20 << 20,
            };
            let m = crate::parallel::Machine {
                phys: Some(phys),
                l3: Some(20 << 20),
                target: Some(t.clone()),
                machine: Some(t),
                quota: crate::parallel::Quota::Unlimited,
            };
            for threads in 1..=20 {
                let got = crate::parallel::composed_workers(threads, k, &m);
                let has_general =
                    k.avx2 && k.clmul && cfg!(all(target_os = "linux", target_arch = "x86_64"));
                let expected = if has_general && phys >= 4 && threads >= 4 {
                    Some(threads.min(phys).saturating_sub(1).max(1))
                } else {
                    None
                };
                if !cfg!(any(
                    feature = "scan-oracle",
                    feature = "ideal-construction",
                    feature = "ideal-mtf",
                    feature = "ideal-rle1",
                    feature = "ideal-delivery",
                    feature = "phase-counters",
                    feature = "census",
                    feature = "trace",
                    feature = "walk-stats",
                    feature = "wait-stats",
                    feature = "kernel-hits",
                    feature = "memory-lever",
                )) {
                    assert_eq!(got, expected, "phys={phys} threads={threads}");
                }
            }
            // Quota-limited always declines ComposedStream.
            let mut limited = m;
            limited.quota = crate::parallel::Quota::Cpus(4.0);
            assert_eq!(crate::parallel::composed_workers(10, k, &limited), None);
        }
    }
}
