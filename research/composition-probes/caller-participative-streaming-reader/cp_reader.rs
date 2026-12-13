//! Caller-participative zero-extra-thread streaming bzip2 reader (`#![forbid(unsafe_code)]`).
//!
//! Runs on **exactly `T` total OS threads** (`1` active calling thread + `T - 1` background
//! workers): zero feeder thread (`mibz2-read`), zero scanner thread (`mibz2-scan`), zero
//! cross-core `Vec<u16>` symbol handover on normal blocks, and zero upfront whole-file slice
//! requirement (accepts any non-seekable `R: Read`).
//!
//! Four caller-participation policies in one engine for controlled comparison:
//! - `Policy::Idle`: caller refills/verifies/delivers and sleeps when `base` is busy (`T - 1`
//!   compute threads, streaming analogue of `pooled.rs`).
//! - `Policy::BaseOnly`: caller decodes unclaimed head-of-line `base` locally, else waits.
//! - `Policy::FullHelp`: greedy caller work-helping — decodes unclaimed `base` or steals any
//!   unclaimed `j` in `[base + 1, base + window)` to completion (`T` full compute cores).
//! - `Policy::StagedHelp`: interruptible stage-yielding caller work-helping — runs Stage 1
//!   (Huffman scan) on stolen `j > base`, checks atomic `base_ready`: if ready, yields
//!   pre-scanned `Symbols` into a priority slot for workers and immediately delivers `base`;
//!   otherwise finishes Stage 2 (`decode_owned`) on the same core with L2-hot `syms`.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, Symbols, BLOCK_MAGIC, END_MAGIC};
use crate::pooled::{header_level, read48};
use crate::{bwt, decode_owned, Error, ErrorKind, Kernels, Scratch};

/// Default streaming input chunk size (matches `BzReader`'s `4 MiB` `CHUNK`).
pub const DEFAULT_CHUNK_BYTES: usize = 4 << 20;
/// Maximum single-block lookahead (matches `Scanner`'s `MAX_ITEM`).
const MAX_ITEM: usize = 64 << 20;
/// Overlap bytes carried from the tail of chunk `k` to the start of chunk `k + 1` so every
/// 48-bit `BLOCK_MAGIC` (and its preceding 4-byte `BZh[1-9]` header) straddling a chunk seam
/// is discovered cleanly.
const SEAM_OVERLAP: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Idle,
    BaseOnly,
    FullHelp,
    StagedHelp,
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Total OS threads (`1` caller + `threads - 1` background workers).
    pub threads: usize,
    /// Maximum decoded/in-flight speculative window ahead of `base`.
    pub window: usize,
    /// Streaming read chunk size in bytes.
    pub chunk_bytes: usize,
    /// Caller participation policy.
    pub policy: Policy,
}

impl Config {
    pub fn new(threads: usize, window: usize, policy: Policy) -> Self {
        let threads = threads.max(1);
        Self {
            threads,
            window: window.max(1),
            chunk_bytes: DEFAULT_CHUNK_BYTES,
            policy,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CpMetrics {
    pub blocks_delivered: u64,
    pub caller_base_blocks: u64,
    pub caller_full_helped: u64,
    pub caller_staged_yields: u64,
    pub caller_staged_completed: u64,
    pub worker_blocks: u64,
    pub worker_from_yield: u64,
    pub seam_fallbacks: u64,
    pub level_mismatches: u64,
    pub false_magics_skipped: u64,
    pub chunks_read: u64,
    pub cands_found: u64,
    pub finder_ns: u64,
    pub refill_read_ns: u64,
    pub caller_wait_ns: u64,
    pub seam_ns: u64,
    /// Per-block inter-delivery wall wait samples (nanoseconds spent waiting/working for `base`
    /// before calling `sink`) — populated only when `record_latencies` is true.
    pub delivery_waits_ns: Vec<u64>,
}

// ---------------------------------------------------------------------------
// Exact `#![forbid(unsafe_code)]` stride-4 `F4` BLOCK_MAGIC-only finder
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Pattern {
    u_ne: u16,
    d: u8,
}

const fn build_patterns() -> [Pattern; 32] {
    let mut p = [Pattern { u_ne: 0, d: 0 }; 32];
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[(d - 1) as usize] = Pattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
        };
        d += 1;
    }
    p
}

const PATTERNS: [Pattern; 32] = build_patterns();

const fn build_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static BITSET: [u64; 1024] = build_bitset();

#[inline(always)]
fn hit(u: u16) -> u64 {
    let u = u as usize;
    (BITSET[u >> 6] >> (u & 63)) & 1
}

#[cold]
#[inline(never)]
fn confirm_at(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // Largest `d` first so emitted bit offsets are strictly ascending.
    for p in PATTERNS.iter().rev() {
        if p.u_ne == u {
            let bit = (q as u64) * 8 - p.d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

#[cold]
#[inline(never)]
fn confirm_block32(data: &[u8], q: usize, out: &mut Vec<u64>) {
    for i in 0..8 {
        let at = q + 4 * i;
        if hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
            confirm_at(data, at, out);
        }
    }
}

/// Find every 48-bit `BLOCK_MAGIC` in `data`, returning local bit offsets in strictly
/// ascending order (`F4` zero-spill `chunks_exact(32)` + cold confirmation).
pub fn find_block_magics_local(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    if data.len() < 6 {
        return;
    }
    let to = ((data.len() - 2) / 4) * 4;
    let mut q = 4usize;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w0 = u64::from_ne_bytes(chunk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(chunk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(chunk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(chunk[24..32].try_into().unwrap());
        let any = hit(w0 as u16)
            | hit((w0 >> 32) as u16)
            | hit(w1 as u16)
            | hit((w1 >> 32) as u16)
            | hit(w2 as u16)
            | hit((w2 >> 32) as u16)
            | hit(w3 as u16)
            | hit((w3 >> 32) as u16);
        if any != 0 {
            confirm_block32(data, q, out);
        }
        q += 32;
    }
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_at(data, q, out);
        }
        q += 4;
    }
}

// ---------------------------------------------------------------------------
// Shared Ring State
// ---------------------------------------------------------------------------

struct Chunk {
    /// Absolute byte offset in the input stream corresponding to `bytes[0]`.
    start_byte: u64,
    /// Compressed bytes of this chunk (prefix may include `<= 6` overlap bytes from prev chunk).
    bytes: Vec<u8>,
}

struct Done {
    end_bit: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

enum Outcome {
    Block(Done),
    Overran,
    Failed,
}

enum SlotState {
    Unclaimed,
    Claimed,
    PreScanned {
        end_bit: u64,
        level: u32,
        symbols: Symbols,
    },
    Ready(Outcome),
}

struct CandEntry {
    abs_bit: u64,
    spec_level: u32,
    chunk: Arc<Chunk>,
    slot: SlotState,
}

struct SharedState {
    /// Sliding queue of candidates starting at `base_idx`.
    /// `cands[0]` always corresponds to monotonic candidate index `base_idx`.
    cands: VecDeque<CandEntry>,
    base_idx: usize,
    /// Next candidate index (relative to 0, always `>= base_idx`) that might be `Unclaimed`.
    next_claim_idx: usize,
    /// Recycled decoded block buffers (capped at `window`).
    free_out: Vec<Vec<u8>>,
    /// Recycled `Vec<u16>` symbol buffers (for Stage-1 yield recycling only, capped at `2`).
    free_syms: Vec<Vec<u16>>,
    /// Aggregate worker counters (updated once at worker exit to avoid hot-loop atomics).
    worker_blocks: u64,
    worker_from_yield: u64,
}

struct Shared {
    window: usize,
    stop: AtomicBool,
    /// True iff `cands[0]` (`base_idx`) is currently `SlotState::Ready(_)`.
    /// Written under `state` lock; read lock-free by caller at Stage-1 yield checkpoint.
    base_ready: AtomicBool,
    state: Mutex<SharedState>,
    moved: Condvar,
}

enum WorkerJob {
    Full {
        idx: usize,
        abs_bit: u64,
        level: u32,
        chunk: Arc<Chunk>,
        out: Option<Vec<u8>>,
    },
    Stage2 {
        idx: usize,
        end_bit: u64,
        level: u32,
        symbols: Symbols,
        out: Option<Vec<u8>>,
    },
}

impl Shared {
    fn new(window: usize) -> Self {
        Self {
            window,
            stop: AtomicBool::new(false),
            base_ready: AtomicBool::new(false),
            state: Mutex::new(SharedState {
                cands: VecDeque::with_capacity(window * 2 + 64),
                base_idx: 0,
                next_claim_idx: 0,
                free_out: Vec::with_capacity(window),
                free_syms: Vec::with_capacity(2),
                worker_blocks: 0,
                worker_from_yield: 0,
            }),
            moved: Condvar::new(),
        }
    }

    #[inline]
    fn recycle_out(st: &mut SharedState, window: usize, mut v: Vec<u8>) {
        if st.free_out.len() < window {
            v.clear();
            st.free_out.push(v);
        }
    }

    #[inline]
    fn recycle_syms(st: &mut SharedState, mut s: Vec<u16>) {
        if st.free_syms.len() < 2 {
            s.clear();
            st.free_syms.push(s);
        }
    }

    fn take_worker_job(&self) -> Option<WorkerJob> {
        let mut st = self.state.lock().unwrap();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            let lim = st.cands.len().min(self.window);
            // Priority 1: any caller-yielded Stage-1 `PreScanned` job inside the window.
            for off in 0..lim {
                if matches!(st.cands[off].slot, SlotState::PreScanned { .. }) {
                    let prev = std::mem::replace(&mut st.cands[off].slot, SlotState::Claimed);
                    if let SlotState::PreScanned {
                        end_bit,
                        level,
                        symbols,
                    } = prev
                    {
                        let out = st.free_out.pop();
                        return Some(WorkerJob::Stage2 {
                            idx: st.base_idx + off,
                            end_bit,
                            level,
                            symbols,
                            out,
                        });
                    }
                }
            }
            // Priority 2: next unclaimed candidate inside `[base_idx, base_idx + window)`.
            let start_off = st.next_claim_idx.saturating_sub(st.base_idx);
            let mut found = None;
            for off in start_off..lim {
                if matches!(st.cands[off].slot, SlotState::Unclaimed) {
                    found = Some(off);
                    break;
                }
            }
            if let Some(off) = found {
                st.cands[off].slot = SlotState::Claimed;
                let idx = st.base_idx + off;
                st.next_claim_idx = idx + 1;
                let abs_bit = st.cands[off].abs_bit;
                let level = st.cands[off].spec_level;
                let chunk = Arc::clone(&st.cands[off].chunk);
                let out = st.free_out.pop();
                return Some(WorkerJob::Full {
                    idx,
                    abs_bit,
                    level,
                    chunk,
                    out,
                });
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn finish_job(&self, idx: usize, outcome: Outcome) {
        let mut st = self.state.lock().unwrap();
        if idx >= st.base_idx {
            let off = idx - st.base_idx;
            if off < st.cands.len() {
                st.cands[off].slot = SlotState::Ready(outcome);
                if off == 0 {
                    self.base_ready.store(true, Ordering::Release);
                    self.moved.notify_all();
                }
                return;
            }
        }
        // Passed while decoding (false magic or already fallback-decoded): recycle buffer.
        if let Outcome::Block(d) = outcome {
            Self::recycle_out(&mut st, self.window, d.bytes);
        }
    }

    fn worker_loop(&self, k: Kernels) {
        #[cfg(traced)]
        let _tguard = crate::thread_stats::Guard::new("cp-worker");
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        let mut local_blocks = 0u64;
        let mut local_from_yield = 0u64;
        while let Some(job) = self.take_worker_job() {
            match job {
                WorkerJob::Full {
                    idx,
                    abs_bit,
                    level,
                    chunk,
                    out,
                } => {
                    let outcome =
                        decode_candidate_full(&chunk, abs_bit, level, k, &mut scratch, &mut scan, &mut syms, out);
                    local_blocks += 1;
                    self.finish_job(idx, outcome);
                }
                WorkerJob::Stage2 {
                    idx,
                    end_bit,
                    level,
                    mut symbols,
                    out,
                } => {
                    let outcome = decode_stage2_only(
                        &mut symbols,
                        end_bit,
                        level,
                        k,
                        &mut scratch,
                        out,
                        |returned_syms| {
                            let mut st = self.state.lock().unwrap();
                            Self::recycle_syms(&mut st, returned_syms);
                        },
                    );
                    if symbols.syms.capacity() > 0 {
                        let mut st = self.state.lock().unwrap();
                        Self::recycle_syms(&mut st, std::mem::take(&mut symbols.syms));
                    }
                    local_blocks += 1;
                    local_from_yield += 1;
                    self.finish_job(idx, outcome);
                }
            }
        }
        let mut st = self.state.lock().unwrap();
        st.worker_blocks += local_blocks;
        st.worker_from_yield += local_from_yield;
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

/// Stage 1 only: parse block header and Huffman symbols from `chunk` at `abs_bit`.
fn decode_stage1(
    chunk: &Chunk,
    abs_bit: u64,
    level: u32,
    scan: &mut ScanScratch,
    syms: &mut Vec<u16>,
) -> Result<(u64, Symbols), Outcome> {
    let chunk_base_bit = chunk.start_byte * 8;
    if abs_bit < chunk_base_bit {
        return Err(Outcome::Overran);
    }
    let local_bit = abs_bit - chunk_base_bit;
    let res = catch_unwind(AssertUnwindSafe(|| {
        let mut br = Bits::at(&chunk.bytes, local_bit);
        let item = block::read_item_with_scratch(&mut br, level, std::mem::take(syms), scan);
        if br.overran() {
            match item {
                Ok(Item::Block(b)) => *syms = b.syms,
                Ok(Item::End(_)) => {}
                Err((_, s)) => *syms = s,
            }
            return Err(Outcome::Overran);
        }
        let end_bit = chunk_base_bit + br.bit_pos();
        match item {
            Ok(Item::Block(b)) => Ok((end_bit, b)),
            Ok(Item::End(_)) => Err(Outcome::Failed),
            Err((_, s)) => {
                *syms = s;
                Err(Outcome::Failed)
            }
        }
    }));
    match res {
        Ok(r) => r,
        Err(_) => {
            *scan = ScanScratch::default();
            Err(Outcome::Failed)
        }
    }
}

/// Stage 2 only: MTF + OpenCells + RLE1 + CRC on already-scanned `Symbols`.
fn decode_stage2_only(
    b: &mut Symbols,
    end_bit: u64,
    level: u32,
    k: Kernels,
    scratch: &mut Scratch<bwt::OpenCells>,
    mut out: Option<Vec<u8>>,
    mut return_syms: impl FnMut(Vec<u16>),
) -> Outcome {
    let crc = b.crc;
    let res = catch_unwind(AssertUnwindSafe(|| {
        let given = out.take();
        decode_owned(b, k, scratch, |n, s| {
            return_syms(s);
            let mut v = given.unwrap_or_default();
            v.clear();
            v.reserve(n.saturating_sub(v.len()));
            v
        })
    }));
    match res {
        Ok(Ok(bytes)) => Outcome::Block(Done {
            end_bit,
            level,
            bytes,
            crc,
        }),
        Ok(Err(_)) => Outcome::Failed,
        Err(_) => {
            *scratch = Scratch::default();
            Outcome::Failed
        }
    }
}

fn decode_candidate_full(
    chunk: &Chunk,
    abs_bit: u64,
    level: u32,
    k: Kernels,
    scratch: &mut Scratch<bwt::OpenCells>,
    scan: &mut ScanScratch,
    syms: &mut Vec<u16>,
    out: Option<Vec<u8>>,
) -> Outcome {
    let (end_bit, mut b) = match decode_stage1(chunk, abs_bit, level, scan, syms) {
        Ok(v) => v,
        Err(out_err) => return out_err,
    };
    let outcome = decode_stage2_only(&mut b, end_bit, level, k, scratch, out, |s| {
        *syms = s;
    });
    if syms.capacity() == 0 && b.syms.capacity() > 0 {
        *syms = std::mem::take(&mut b.syms);
    }
    outcome
}

// ---------------------------------------------------------------------------
// Caller-Owned Streaming Chunk Ring
// ---------------------------------------------------------------------------

struct InputRing<R> {
    r: R,
    chunk_bytes: usize,
    eof: bool,
    chunks: VecDeque<Arc<Chunk>>,
    /// Absolute byte offset of the next byte to be read from `r`.
    stream_end_byte: u64,
    /// Last candidate absolute bit pushed into `SharedState::cands` (strictly ascending dedup).
    last_cand_bit: Option<u64>,
    /// Speculative stream level inferred from most recently observed `BZh[1-9]` header.
    last_header_level: u32,
    /// Scratch buffer for local `F4` candidate discovery.
    local_cands: Vec<u64>,
    /// Reusable contiguous buffer for seam-straddling reads / serial fallback.
    seam_buf: Vec<u8>,
}

impl<R: Read> InputRing<R> {
    fn new(r: R, chunk_bytes: usize) -> Self {
        Self {
            r,
            chunk_bytes: chunk_bytes.max(4096),
            eof: false,
            chunks: VecDeque::new(),
            stream_end_byte: 0,
            last_cand_bit: None,
            last_header_level: 9,
            local_cands: Vec::with_capacity(256),
            seam_buf: Vec::new(),
        }
    }

    /// Read one chunk (`chunk_bytes`) from `r`, carrying `<= SEAM_OVERLAP` tail bytes from
    /// the previous chunk so seam-straddling magics are discovered, run `F4` discovery, and
    /// push new candidates into `shared`. Returns `Ok(true)` if new bytes were read.
    fn read_and_discover_chunk(
        &mut self,
        shared: &Shared,
        metrics: &mut CpMetrics,
        track_time: bool,
    ) -> std::io::Result<bool> {
        if self.eof {
            return Ok(false);
        }
        let overlap = if let Some(prev) = self.chunks.back() {
            let take = prev.bytes.len().min(SEAM_OVERLAP);
            take
        } else {
            0
        };
        let mut buf = Vec::with_capacity(overlap + self.chunk_bytes);
        if overlap > 0 {
            let prev = self.chunks.back().unwrap();
            buf.extend_from_slice(&prev.bytes[prev.bytes.len() - overlap..]);
        }
        let t_read = if track_time {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let target = overlap + self.chunk_bytes;
        buf.resize(target, 0);
        let mut filled = overlap;
        while filled < target {
            match self.r.read(&mut buf[filled..]) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        if let Some(t) = t_read {
            metrics.refill_read_ns += t.elapsed().as_nanos() as u64;
        }
        let fresh = filled - overlap;
        if fresh == 0 {
            return Ok(false);
        }
        buf.truncate(filled);
        let start_byte = self.stream_end_byte - overlap as u64;
        self.stream_end_byte += fresh as u64;

        let t_find = if track_time {
            Some(std::time::Instant::now())
        } else {
            None
        };
        find_block_magics_local(&buf, &mut self.local_cands);
        if let Some(t) = t_find {
            metrics.finder_ns += t.elapsed().as_nanos() as u64;
        }

        let chunk = Arc::new(Chunk {
            start_byte,
            bytes: buf,
        });
        let chunk_base_bit = start_byte * 8;
        let mut new_entries = Vec::with_capacity(self.local_cands.len());
        for &local_bit in &self.local_cands {
            let abs_bit = chunk_base_bit + local_bit;
            if let Some(prev_bit) = self.last_cand_bit {
                if abs_bit <= prev_bit {
                    continue;
                }
            }
            if let Some(l) = header_level(&chunk.bytes, local_bit) {
                self.last_header_level = l;
            }
            self.last_cand_bit = Some(abs_bit);
            new_entries.push(CandEntry {
                abs_bit,
                spec_level: self.last_header_level,
                chunk: Arc::clone(&chunk),
                slot: SlotState::Unclaimed,
            });
        }
        metrics.chunks_read += 1;
        metrics.cands_found += new_entries.len() as u64;
        self.chunks.push_back(chunk);

        if !new_entries.is_empty() {
            let mut st = shared.state.lock().unwrap();
            st.cands.extend(new_entries);
            shared.moved.notify_all();
        }
        Ok(true)
    }

    /// Ensure at least `want` bytes are available in the ring starting at absolute byte `from`
    /// (unless `eof` is reached sooner). Never reads unboundedly past `from + want`.
    fn ensure_bytes(
        &mut self,
        from: u64,
        want: usize,
        shared: &Shared,
        metrics: &mut CpMetrics,
        track_time: bool,
    ) -> std::io::Result<()> {
        let need_end = from.saturating_add(want as u64);
        while !self.eof && self.stream_end_byte < need_end {
            if !self.read_and_discover_chunk(shared, metrics, track_time)? {
                break;
            }
        }
        Ok(())
    }

    /// Proactively read the next chunk if remaining candidates in `shared` fall below `window`
    /// and we haven't already buffered too far ahead of `cur_byte`.
    fn maybe_refill_ahead(
        &mut self,
        cur_byte: u64,
        shared: &Shared,
        metrics: &mut CpMetrics,
        track_time: bool,
    ) -> std::io::Result<()> {
        if self.eof {
            return Ok(());
        }
        // Bound ahead buffering to at most 2 full chunks beyond `cur_byte` so malformed or
        // zero-magic streams never buffer unbounded input.
        let max_ahead = (self.chunk_bytes as u64) * 2;
        if self.stream_end_byte.saturating_sub(cur_byte) >= max_ahead {
            return Ok(());
        }
        let rem_cands = {
            let st = shared.state.lock().unwrap();
            st.cands.len()
        };
        if rem_cands < shared.window {
            let _ = self.read_and_discover_chunk(shared, metrics, track_time)?;
        }
        Ok(())
    }

    /// Drop chunks whose entire byte range lies strictly before `upto_byte`.
    fn release_before(&mut self, upto_byte: u64) {
        while let Some(front) = self.chunks.front() {
            let front_end = front.start_byte + front.bytes.len() as u64;
            if front_end <= upto_byte {
                self.chunks.pop_front();
            } else {
                break;
            }
        }
    }

    /// Copy `[from .. min(from + max_len, stream_end_byte)]` into `self.seam_buf` without
    /// duplicating overlap bytes. Returns the length copied.
    fn materialize_slice(&mut self, from: u64, max_len: usize) -> usize {
        self.seam_buf.clear();
        if from >= self.stream_end_byte {
            return 0;
        }
        let avail = (self.stream_end_byte - from) as usize;
        let target = avail.min(max_len);
        self.seam_buf.reserve(target);
        let mut cur = from;
        let end = from + target as u64;
        for ch in &self.chunks {
            let ch_end = ch.start_byte + ch.bytes.len() as u64;
            if ch_end <= cur {
                continue;
            }
            if ch.start_byte >= end {
                break;
            }
            let lo = (cur - ch.start_byte) as usize;
            let hi = (end.min(ch_end) - ch.start_byte) as usize;
            if hi > lo {
                self.seam_buf.extend_from_slice(&ch.bytes[lo..hi]);
                cur += (hi - lo) as u64;
                if cur >= end {
                    break;
                }
            }
        }
        self.seam_buf.len()
    }

    /// Read 4 bytes at absolute byte `from` if available.
    fn peek4(&self, from: u64) -> Option<[u8; 4]> {
        if from + 4 > self.stream_end_byte {
            return None;
        }
        // Fast path: all 4 bytes live in one chunk.
        for ch in &self.chunks {
            let ch_end = ch.start_byte + ch.bytes.len() as u64;
            if from >= ch.start_byte && from + 4 <= ch_end {
                let o = (from - ch.start_byte) as usize;
                return Some([ch.bytes[o], ch.bytes[o + 1], ch.bytes[o + 2], ch.bytes[o + 3]]);
            }
        }
        // Cross-chunk fallback (byte by byte).
        let mut out = [0u8; 4];
        for i in 0..4u64 {
            out[i as usize] = self.byte_at(from + i)?;
        }
        Some(out)
    }

    fn byte_at(&self, pos: u64) -> Option<u8> {
        for ch in &self.chunks {
            let ch_end = ch.start_byte + ch.bytes.len() as u64;
            if pos >= ch.start_byte && pos < ch_end {
                return Some(ch.bytes[(pos - ch.start_byte) as usize]);
            }
        }
        None
    }

    /// Read 48 bits starting at absolute bit `abs_bit` if all 48 bits lie within buffered chunks.
    fn read48_abs(&self, abs_bit: u64) -> Option<u64> {
        if abs_bit.checked_add(48)? > self.stream_end_byte.checked_mul(8)? {
            return None;
        }
        let p = abs_bit / 8;
        // Fast path: 8 bytes (or remaining bytes) in one chunk.
        for ch in &self.chunks {
            let ch_end = ch.start_byte + ch.bytes.len() as u64;
            if p >= ch.start_byte && abs_bit + 48 <= ch_end * 8 {
                let local_bit = abs_bit - ch.start_byte * 8;
                return read48(&ch.bytes, local_bit);
            }
        }
        // Seam fallback: gather up to 8 bytes.
        let mut buf = [0u8; 8];
        let n = (self.stream_end_byte - p).min(8) as usize;
        for i in 0..n {
            buf[i] = self.byte_at(p + i as u64)?;
        }
        Some((u64::from_be_bytes(buf) << (abs_bit % 8)) >> 16)
    }
}

// ---------------------------------------------------------------------------
// Public Streaming Entry Point
// ---------------------------------------------------------------------------

/// Decode any streaming `R: Read` into `sink` (called in exact block order) using `cfg`
/// (`cfg.threads` total OS threads = `1` active caller + `cfg.threads - 1` background workers).
/// Preserves exact byte output and exact `Error { kind, block, bit }` parity with `BzReader`
/// (`Scanner`), including exact prefix delivery before any error.
pub fn decode_streaming_cp<R: Read>(
    r: R,
    cfg: Config,
    k: Kernels,
    track_diag: bool,
    mut sink: impl FnMut(&[u8]),
) -> Result<CpMetrics, Error> {
    let mut metrics = CpMetrics::default();
    let workers = cfg.threads.saturating_sub(1);
    let shared = Arc::new(Shared::new(cfg.window));

    let mut ring = InputRing::new(r, cfg.chunk_bytes);
    // Read chunk 0 before spawning or waking workers so workers start immediately with work.
    if let Err(io_err) = ring.read_and_discover_chunk(&shared, &mut metrics, track_diag) {
        return Err(Error {
            kind: ErrorKind::Internal(io_err.to_string()),
            block: None,
            bit: Some(0),
        });
    }

    let result = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let sh = Arc::clone(&shared);
            handles.push(scope.spawn(move || sh.worker_loop(k)));
        }

        let res = caller_chain(
            &mut ring,
            &shared,
            cfg,
            k,
            track_diag,
            &mut metrics,
            &mut sink,
        );

        shared.halt();
        for h in handles {
            let _ = h.join();
        }
        res
    });

    {
        let st = shared.state.lock().unwrap();
        metrics.worker_blocks = st.worker_blocks;
        metrics.worker_from_yield = st.worker_from_yield;
    }

    result.map(|()| metrics)
}

#[allow(clippy::too_many_arguments)]
fn caller_chain<R: Read>(
    ring: &mut InputRing<R>,
    shared: &Shared,
    cfg: Config,
    k: Kernels,
    track_diag: bool,
    metrics: &mut CpMetrics,
    sink: &mut impl FnMut(&[u8]),
) -> Result<(), Error> {
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut scan = ScanScratch::default();
    let mut syms: Vec<u16> = Vec::new();
    let mut caller_out: Vec<u8> = Vec::new();
    let mut bit: u64 = 0;
    let mut first_stream = true;
    let mut blocks: u64 = 0;

    // Effective policy when `threads == 1`: Idle would deadlock with 0 workers, so use BaseOnly.
    let policy = if cfg.threads <= 1 && cfg.policy == Policy::Idle {
        Policy::BaseOnly
    } else {
        cfg.policy
    };

    loop {
        let at_byte = bit / 8;
        let hdr_err = |kind| Error {
            kind,
            block: None,
            bit: Some(bit),
        };
        ring.ensure_bytes(at_byte, 4, shared, metrics, track_diag)
            .map_err(|e| hdr_err(ErrorKind::Internal(e.to_string())))?;

        if at_byte >= ring.stream_end_byte && ring.eof {
            if first_stream {
                return Err(hdr_err(ErrorKind::Empty));
            }
            return Ok(());
        }
        let hdr = ring.peek4(at_byte);
        let active_level = match hdr {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => {
                return Err(hdr_err(if first_stream {
                    ErrorKind::NotBz2
                } else {
                    ErrorKind::TrailingData
                }));
            }
        };
        first_stream = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let item_byte = bit / 8;
            let blk_err = |kind| Error {
                kind,
                block: Some(blocks),
                bit: Some(bit),
            };
            ring.ensure_bytes(item_byte, 11, shared, metrics, track_diag)
                .map_err(|e| blk_err(ErrorKind::Internal(e.to_string())))?;

            match ring.read48_abs(bit) {
                None => {
                    // Fewer than 48 bits remain before EOF -> Truncated (exact Scanner parity).
                    return Err(blk_err(ErrorKind::Truncated));
                }
                Some(END_MAGIC) => {
                    // Need 48 + 32 = 80 bits (up to 11 bytes from `item_byte`).
                    let len = ring.materialize_slice(item_byte, 16);
                    let mut br = Bits::at(&ring.seam_buf[..len], bit % 8);
                    let item = block::read_item_with_scratch(&mut br, active_level, Vec::new(), &mut scan);
                    if br.overran() {
                        return Err(blk_err(ErrorKind::Truncated));
                    }
                    let used = br.bit_pos() - (bit % 8);
                    let stored = match item {
                        Ok(Item::End(s)) => s,
                        Ok(Item::Block(_)) => return Err(blk_err(ErrorKind::BadBlockMagic)),
                        Err((kind, _)) => return Err(blk_err(kind)),
                    };
                    if stored != combined {
                        return Err(blk_err(ErrorKind::StreamCrc {
                            stored,
                            computed: combined,
                        }));
                    }
                    bit = (bit + used).div_ceil(8) * 8;
                    ring.release_before(bit / 8);
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let t_block_wait = if track_diag {
                        Some(std::time::Instant::now())
                    } else {
                        None
                    };
                    // Keep input ring fed ahead of the window.
                    ring.maybe_refill_ahead(item_byte, shared, metrics, track_diag)
                        .map_err(|e| blk_err(ErrorKind::Internal(e.to_string())))?;

                    // Advance `base_idx` past any false-positive candidates `< bit`.
                    let has_cand = advance_base_to(shared, bit, metrics);

                    let mut handled = false;
                    if has_cand {
                        let outcome = obtain_base_block(
                            shared,
                            policy,
                            k,
                            &mut scratch,
                            &mut scan,
                            &mut syms,
                            &mut caller_out,
                            metrics,
                            track_diag,
                        );
                        match outcome {
                            BaseResult::CallerLocal { end_bit, level, crc } => {
                                if level == active_level {
                                    combined = combined.rotate_left(1) ^ crc;
                                    if let Some(t) = t_block_wait {
                                        metrics.delivery_waits_ns.push(t.elapsed().as_nanos() as u64);
                                    }
                                    sink(&caller_out);
                                    bit = end_bit;
                                    blocks += 1;
                                    metrics.blocks_delivered += 1;
                                    pop_base_entry(shared);
                                    ring.release_before(bit / 8);
                                    handled = true;
                                } else {
                                    metrics.level_mismatches += 1;
                                    pop_base_entry(shared);
                                }
                            }
                            BaseResult::Outcome(Outcome::Block(done)) => {
                                if done.level == active_level {
                                    combined = combined.rotate_left(1) ^ done.crc;
                                    if let Some(t) = t_block_wait {
                                        metrics.delivery_waits_ns.push(t.elapsed().as_nanos() as u64);
                                    }
                                    sink(&done.bytes);
                                    bit = done.end_bit;
                                    blocks += 1;
                                    metrics.blocks_delivered += 1;
                                    {
                                        let mut st = shared.state.lock().unwrap();
                                        Shared::recycle_out(&mut st, shared.window, done.bytes);
                                    }
                                    pop_base_entry(shared);
                                    ring.release_before(bit / 8);
                                    handled = true;
                                } else {
                                    metrics.level_mismatches += 1;
                                    {
                                        let mut st = shared.state.lock().unwrap();
                                        Shared::recycle_out(&mut st, shared.window, done.bytes);
                                    }
                                    pop_base_entry(shared);
                                }
                            }
                            BaseResult::Outcome(Outcome::Overran)
                            | BaseResult::Outcome(Outcome::Failed) => {
                                pop_base_entry(shared);
                            }
                        }
                    }

                    if !handled {
                        // Exact in-ring non-rewinding serial fallback (seam-straddling block,
                        // level mismatch, or malformed block).
                        let t_seam = if track_diag {
                            Some(std::time::Instant::now())
                        } else {
                            None
                        };
                        metrics.seam_fallbacks += 1;
                        let (used_bits, crc) = decode_serial_in_ring(
                            ring,
                            shared,
                            bit,
                            blocks,
                            active_level,
                            k,
                            &mut scratch,
                            &mut scan,
                            &mut syms,
                            &mut caller_out,
                            metrics,
                            track_diag,
                        )?;
                        if let Some(t) = t_seam {
                            metrics.seam_ns += t.elapsed().as_nanos() as u64;
                        }
                        combined = combined.rotate_left(1) ^ crc;
                        if let Some(t) = t_block_wait {
                            metrics.delivery_waits_ns.push(t.elapsed().as_nanos() as u64);
                        }
                        sink(&caller_out);
                        bit += used_bits;
                        blocks += 1;
                        metrics.blocks_delivered += 1;
                        ring.release_before(bit / 8);
                    }
                }
                Some(_) => {
                    return Err(blk_err(ErrorKind::BadBlockMagic));
                }
            }
        }
    }
}

/// Discard all candidates strictly before `bit`, recycling any ready buffers, and return
/// whether `cands[0]` now matches `abs_bit == bit`.
fn advance_base_to(shared: &Shared, bit: u64, metrics: &mut CpMetrics) -> bool {
    let mut st = shared.state.lock().unwrap();
    let mut advanced = false;
    while let Some(front) = st.cands.front() {
        if front.abs_bit < bit {
            let popped = st.cands.pop_front().unwrap();
            st.base_idx += 1;
            metrics.false_magics_skipped += 1;
            advanced = true;
            match popped.slot {
                SlotState::Ready(Outcome::Block(d)) => {
                    Shared::recycle_out(&mut st, shared.window, d.bytes);
                }
                SlotState::PreScanned { symbols, .. } => {
                    Shared::recycle_syms(&mut st, symbols.syms);
                }
                _ => {}
            }
        } else {
            break;
        }
    }
    if st.next_claim_idx < st.base_idx {
        st.next_claim_idx = st.base_idx;
    }
    let ready = matches!(st.cands.front().map(|c| &c.slot), Some(SlotState::Ready(_)));
    shared.base_ready.store(ready, Ordering::Release);
    if advanced {
        shared.moved.notify_all();
    }
    matches!(st.cands.front(), Some(c) if c.abs_bit == bit)
}

fn pop_base_entry(shared: &Shared) {
    let mut st = shared.state.lock().unwrap();
    if !st.cands.is_empty() {
        st.cands.pop_front();
        st.base_idx += 1;
        if st.next_claim_idx < st.base_idx {
            st.next_claim_idx = st.base_idx;
        }
    }
    let ready = matches!(st.cands.front().map(|c| &c.slot), Some(SlotState::Ready(_)));
    shared.base_ready.store(ready, Ordering::Release);
    shared.moved.notify_all();
}

enum BaseResult {
    CallerLocal { end_bit: u64, level: u32, crc: u32 },
    Outcome(Outcome),
}

/// Wait for or actively help produce `cands[0]` (`base_idx`) according to `policy`.
#[allow(clippy::too_many_arguments)]
fn obtain_base_block(
    shared: &Shared,
    policy: Policy,
    k: Kernels,
    scratch: &mut Scratch<bwt::OpenCells>,
    scan: &mut ScanScratch,
    syms: &mut Vec<u16>,
    caller_out: &mut Vec<u8>,
    metrics: &mut CpMetrics,
    track_diag: bool,
) -> BaseResult {
    loop {
        enum CallerAction {
            GotReady(Outcome),
            DecodeBase {
                abs_bit: u64,
                level: u32,
                chunk: Arc<Chunk>,
            },
            FinishBaseStage2 {
                end_bit: u64,
                level: u32,
                symbols: Symbols,
            },
            HelpFull {
                idx: usize,
                abs_bit: u64,
                level: u32,
                chunk: Arc<Chunk>,
                out: Option<Vec<u8>>,
            },
            HelpStaged {
                idx: usize,
                abs_bit: u64,
                level: u32,
                chunk: Arc<Chunk>,
                out: Option<Vec<u8>>,
            },
            Wait,
        }

        let action = {
            let mut st = shared.state.lock().unwrap();
            match &st.cands[0].slot {
                SlotState::Ready(_) => {
                    let prev = std::mem::replace(&mut st.cands[0].slot, SlotState::Claimed);
                    if let SlotState::Ready(o) = prev {
                        CallerAction::GotReady(o)
                    } else {
                        unreachable!()
                    }
                }
                SlotState::Unclaimed if policy != Policy::Idle => {
                    st.cands[0].slot = SlotState::Claimed;
                    if st.next_claim_idx <= st.base_idx {
                        st.next_claim_idx = st.base_idx + 1;
                    }
                    CallerAction::DecodeBase {
                        abs_bit: st.cands[0].abs_bit,
                        level: st.cands[0].spec_level,
                        chunk: Arc::clone(&st.cands[0].chunk),
                    }
                }
                SlotState::PreScanned { .. } => {
                    let prev = std::mem::replace(&mut st.cands[0].slot, SlotState::Claimed);
                    if let SlotState::PreScanned {
                        end_bit,
                        level,
                        symbols,
                    } = prev
                    {
                        CallerAction::FinishBaseStage2 {
                            end_bit,
                            level,
                            symbols,
                        }
                    } else {
                        unreachable!()
                    }
                }
                SlotState::Claimed | SlotState::Unclaimed => {
                    // `base` is claimed by a worker (or policy is Idle).
                    match policy {
                        Policy::FullHelp | Policy::StagedHelp => {
                            let lim = st.cands.len().min(shared.window);
                            let start_off = st.next_claim_idx.saturating_sub(st.base_idx).max(1);
                            let mut found = None;
                            for off in start_off..lim {
                                if matches!(st.cands[off].slot, SlotState::Unclaimed) {
                                    found = Some(off);
                                    break;
                                }
                            }
                            if let Some(off) = found {
                                st.cands[off].slot = SlotState::Claimed;
                                let idx = st.base_idx + off;
                                st.next_claim_idx = idx + 1;
                                let abs_bit = st.cands[off].abs_bit;
                                let level = st.cands[off].spec_level;
                                let chunk = Arc::clone(&st.cands[off].chunk);
                                let out = st.free_out.pop();
                                if policy == Policy::FullHelp {
                                    CallerAction::HelpFull {
                                        idx,
                                        abs_bit,
                                        level,
                                        chunk,
                                        out,
                                    }
                                } else {
                                    CallerAction::HelpStaged {
                                        idx,
                                        abs_bit,
                                        level,
                                        chunk,
                                        out,
                                    }
                                }
                            } else {
                                CallerAction::Wait
                            }
                        }
                        Policy::Idle | Policy::BaseOnly => CallerAction::Wait,
                    }
                }
            }
        };

        match action {
            CallerAction::GotReady(o) => return BaseResult::Outcome(o),
            CallerAction::DecodeBase {
                abs_bit,
                level,
                chunk,
            } => {
                // Decode `base` straight into `caller_out` (L2-hot direct delivery!).
                let taken_out = std::mem::take(caller_out);
                match decode_candidate_full(
                    &chunk,
                    abs_bit,
                    level,
                    k,
                    scratch,
                    scan,
                    syms,
                    Some(taken_out),
                ) {
                    Outcome::Block(d) => {
                        *caller_out = d.bytes;
                        metrics.caller_base_blocks += 1;
                        return BaseResult::CallerLocal {
                            end_bit: d.end_bit,
                            level: d.level,
                            crc: d.crc,
                        };
                    }
                    other => return BaseResult::Outcome(other),
                }
            }
            CallerAction::FinishBaseStage2 {
                end_bit,
                level,
                mut symbols,
            } => {
                let taken_out = std::mem::take(caller_out);
                match decode_stage2_only(
                    &mut symbols,
                    end_bit,
                    level,
                    k,
                    scratch,
                    Some(taken_out),
                    |s| {
                        let mut st = shared.state.lock().unwrap();
                        Shared::recycle_syms(&mut st, s);
                    },
                ) {
                    Outcome::Block(d) => {
                        *caller_out = d.bytes;
                        metrics.caller_base_blocks += 1;
                        return BaseResult::CallerLocal {
                            end_bit: d.end_bit,
                            level: d.level,
                            crc: d.crc,
                        };
                    }
                    other => return BaseResult::Outcome(other),
                }
            }
            CallerAction::HelpFull {
                idx,
                abs_bit,
                level,
                chunk,
                out,
            } => {
                let outcome =
                    decode_candidate_full(&chunk, abs_bit, level, k, scratch, scan, syms, out);
                metrics.caller_full_helped += 1;
                shared.finish_job(idx, outcome);
            }
            CallerAction::HelpStaged {
                idx,
                abs_bit,
                level,
                chunk,
                out,
            } => {
                // Stage 1: Huffman scan into caller-local `syms`.
                let (end_bit, mut b) = match decode_stage1(&chunk, abs_bit, level, scan, syms) {
                    Ok(v) => v,
                    Err(err_out) => {
                        if let Some(v) = out {
                            let mut st = shared.state.lock().unwrap();
                            Shared::recycle_out(&mut st, shared.window, v);
                        }
                        shared.finish_job(idx, err_out);
                        continue;
                    }
                };
                // Stage-Yield Checkpoint: did `base` finish while we ran Stage 1?
                if shared.base_ready.load(Ordering::Acquire) {
                    let mut st = shared.state.lock().unwrap();
                    if let Some(v) = out {
                        Shared::recycle_out(&mut st, shared.window, v);
                    }
                    if idx >= st.base_idx {
                        let off = idx - st.base_idx;
                        if off < st.cands.len() {
                            st.cands[off].slot = SlotState::PreScanned {
                                end_bit,
                                level,
                                symbols: b,
                            };
                            // Pull a recycled `syms` buffer if available for caller's next scan.
                            if let Some(recycled) = st.free_syms.pop() {
                                *syms = recycled;
                            }
                            metrics.caller_staged_yields += 1;
                            shared.moved.notify_one();
                            continue;
                        }
                    }
                    // Candidate passed: reclaim `b.syms` locally.
                    *syms = b.syms;
                    continue;
                }
                // `base` still in flight -> continue straight into Stage 2 on the same core!
                let outcome = decode_stage2_only(&mut b, end_bit, level, k, scratch, out, |s| {
                    *syms = s;
                });
                if syms.capacity() == 0 && b.syms.capacity() > 0 {
                    *syms = std::mem::take(&mut b.syms);
                }
                metrics.caller_staged_completed += 1;
                shared.finish_job(idx, outcome);
            }
            CallerAction::Wait => {
                let t_w = if track_diag {
                    Some(std::time::Instant::now())
                } else {
                    None
                };
                let mut st = shared.state.lock().unwrap();
                while !matches!(st.cands[0].slot, SlotState::Ready(_)) {
                    // Re-check if helping became possible (rare) or wait for `base`.
                    st = shared.moved.wait(st).unwrap();
                }
                if let Some(t) = t_w {
                    metrics.caller_wait_ns += t.elapsed().as_nanos() as u64;
                }
            }
        }
    }
}

/// Exact non-rewinding serial block decode inside the live ring (identical to `Scanner::next`
/// lookahead doubling and error reporting).
#[allow(clippy::too_many_arguments)]
fn decode_serial_in_ring<R: Read>(
    ring: &mut InputRing<R>,
    shared: &Shared,
    bit: u64,
    block_index: u64,
    level: u32,
    k: Kernels,
    scratch: &mut Scratch<bwt::OpenCells>,
    scan: &mut ScanScratch,
    syms: &mut Vec<u16>,
    out: &mut Vec<u8>,
    metrics: &mut CpMetrics,
    track_diag: bool,
) -> Result<(u64, u32), Error> {
    let err = |kind| Error {
        kind,
        block: Some(block_index),
        bit: Some(bit),
    };
    let base_byte = bit / 8;
    let mut lookahead: usize = 2 << 20;
    loop {
        ring.ensure_bytes(base_byte, lookahead, shared, metrics, track_diag)
            .map_err(|e| err(ErrorKind::Internal(e.to_string())))?;
        let len = ring.materialize_slice(base_byte, lookahead);
        let mut br = Bits::at(&ring.seam_buf[..len], bit % 8);
        let item = block::read_item_with_scratch(&mut br, level, std::mem::take(syms), scan);
        let used = br.bit_pos() - (bit % 8);
        if br.overran() {
            match item {
                Ok(Item::Block(b)) => *syms = b.syms,
                Ok(Item::End(_)) => {}
                Err((_, s)) => *syms = s,
            }
            if ring.eof && base_byte + len as u64 >= ring.stream_end_byte {
                return Err(err(ErrorKind::Truncated));
            }
            if lookahead >= MAX_ITEM {
                return Err(err(ErrorKind::BlockTooLarge));
            }
            lookahead = (lookahead * 2).max(len + 1).min(MAX_ITEM);
            continue;
        }
        let mut b = match item {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return Err(err(ErrorKind::BadBlockMagic)),
            Err((kind, s)) => {
                *syms = s;
                return Err(err(kind));
            }
        };
        let crc = b.crc;
        let taken_out = std::mem::take(out);
        let bytes = decode_owned(&mut b, k, scratch, |n, s| {
            *syms = s;
            let mut v = taken_out;
            v.clear();
            v.reserve(n.saturating_sub(v.len()));
            v
        });
        if syms.capacity() == 0 && b.syms.capacity() > 0 {
            *syms = std::mem::take(&mut b.syms);
        }
        match bytes {
            Ok(v) => {
                *out = v;
                return Ok((used, crc));
            }
            Err(kind) => return Err(err(kind)),
        }
    }
}
