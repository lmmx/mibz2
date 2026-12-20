//! The equal-core whole-block pool: an in-memory `BzReader`'s decoder at the measured i9's
//! unpinned cell from ten threads (`BzReader::parallel_slice`, `parallel::pool_workers`, #3296),
//! and the research arm of `pooled-division-equal-cores-i9` (its probes under `pooled-division`). No scanner thread and
//! no cross-thread symbol handover: a stride-4 finder locates every 48-bit block magic at any
//! bit offset, each worker reads and decodes whole blocks from those candidates with
//! production's own kernels (`block::read_item_with_scratch`, `decode_owned` with the
//! workers' `OpenCells`), and the calling thread follows the exact chain of blocks, checking
//! each stream's combined CRC and appending blocks in order. A candidate the chain does not
//! reach (a magic inside a block's payload) is wasted work and is dropped.
//!
//! Anything the chain does not accept as it stands (a gap, an error, a level the speculation
//! guessed wrong, trailing bytes) hands the whole input to the stream decoder
//! (`decode_parallel`, or for the reader `BzReader::parallel`), so that every error, and every
//! byte on an accepted input, is exactly production's.
//!
//! The finder's completeness argument (from `research/parallel-bitstream-scan`, F4): a magic
//! starting at bit `b` (`b + 48 <= 8 * len`) holds the aligned bytes `data[q..q + 2]`, `q = 4 *
//! (1 + b / 32)`, at bit offset `d = 32 - b % 32` (1..=32) from its first bit, and each such `q`
//! owns the start bits `[8q - 32, 8q)`. Probing every `q` against the 64 (magic, `d`) 16-bit
//! patterns, and confirming all 48 bits, therefore finds every magic exactly once.
#![forbid(unsafe_code)]

#[cfg(feature = "par-fused")]
#[doc(hidden)]
pub mod par_fused;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::{bwt, decode_owned, Error, Kernels, Scratch};

/// Blocks a worker may run ahead of the block being delivered, per worker (as production's
/// `SLOTS_PER_THREAD`)
const WINDOW_PER_WORKER: usize = 4;

#[derive(Clone, Copy)]
struct Pattern {
    u_ne: u16,
    d: u8,
    end: bool,
}

const fn patterns() -> [Pattern; 64] {
    let mut p = [Pattern {
        u_ne: 0,
        d: 0,
        end: false,
    }; 64];
    let mut i = 0;
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = Pattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
            end: false,
        };
        let e = ((END_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i + 1] = Pattern {
            u_ne: u16::from_ne_bytes(e.to_be_bytes()),
            d,
            end: true,
        };
        i += 2;
        d += 1;
    }
    p
}

const PATTERNS: [Pattern; 64] = patterns();

const fn bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        let u = PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1 << (u & 63);
        i += 1;
    }
    s
}

static BITSET: [u64; 1024] = bitset();

#[inline(always)]
fn hit(u: u16) -> u64 {
    let u = u as usize;
    (BITSET[u >> 6] >> (u & 63)) & 1
}

/// The 48 bits from `bit`, if they are all in `data`
pub(crate) fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit % 8)) >> 16)
}

/// The block magics (not the end magics) whose probe `q` is in `(from, to]`, ascending
#[cold]
#[inline(never)]
fn confirm(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // (largest `d` first: the bits come out ascending)
    for d in (1..=32u8).rev() {
        for p in PATTERNS
            .iter()
            .filter(|p| p.d == d && p.u_ne == u && !p.end)
        {
            let bit = (q as u64) * 8 - p.d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// The last probe offset (`q + 2 <= len`, `q` a multiple of 4), or 0 if none
pub(crate) fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Every block magic whose probe `q` lies in `(from, to]` (both multiples of 4), ascending
pub(crate) fn find_blocks(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    let to = to.min(last_probe(data.len()));
    let mut q = from + 4;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit(w0 as u16)
            | hit((w0 >> 32) as u16)
            | hit(w1 as u16)
            | hit((w1 >> 32) as u16)
            | hit(w2 as u16)
            | hit((w2 >> 32) as u16)
            | hit(w3 as u16)
            | hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm(data, at, out);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm(data, q, out);
        }
        q += 4;
    }
}

/// Minimum compressed bytes per finder thread to amortize thread spawn and join.
const MIN_FINDER_STRIPE: usize = 2 << 20;

/// Maximum concurrent large `Segmented` (`n >= 250_000`, `tt >= 1 MiB`) inversions inside
/// the whole-block pool. Matches the shared-L3 / ring fill-rate optimum (6 walkers vs the
/// 8–9 walker cliff on text) without any CPU-specific gate.
pub(crate) const MAX_HEAVY_WORKERS: usize = 6;

/// Every block magic in `data`, ascending, found in disjoint stripes on at most `threads`
/// threads (scaled by `MIN_FINDER_STRIPE` so small inputs run inline without spawning a
/// thread pool).
#[doc(hidden)]
pub fn block_magics(data: &[u8], threads: usize) -> Vec<u64> {
    let last = last_probe(data.len());
    if last == 0 {
        return Vec::new();
    }
    let scan_threads = (data.len() / MIN_FINDER_STRIPE).clamp(1, threads.max(1));
    if scan_threads == 1 {
        let mut v = Vec::new();
        find_blocks(data, 0, last, &mut v);
        return v;
    }
    let stripe = last.div_ceil(scan_threads).div_ceil(4).max(1) * 4;
    let bounds: Vec<(usize, usize)> = (0..scan_threads)
        .map(|t| ((t * stripe).min(last), ((t + 1) * stripe).min(last)))
        .collect();
    std::thread::scope(|s| {
        let hs: Vec<_> = bounds[1..]
            .iter()
            .map(|&(a, b)| {
                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    v
                })
            })
            .collect();
        let mut out = Vec::new();
        find_blocks(data, bounds[0].0, bounds[0].1, &mut out);
        for h in hs {
            out.extend(h.join().unwrap());
        }
        out
    })
}

/// Choose the pool's active worker count from runtime stream properties alone (candidate
/// count, block levels, compressed spans — no CPU-specific gates):
/// - Never spawn more workers than candidate blocks (`0` when `cands.is_empty()`).
/// - Count "heavy" blocks: large block level (`level >= 4`, `tt >= 1.6 MiB`) with dense
///   compressed span (`span_bits > est_rows`, i.e., `> 1.0 bit/row`, the `Segmented`
///   regime; `OpenCells` streams such as Wikidata and structured JSON sit at `0.12–0.45`).
/// - When heavy blocks dominate (`heavy * 4 >= cands.len() * 3`), wave-balance workers
///   under `MAX_HEAVY_WORKERS` (the smallest count finishing in the same wave count
///   `ceil(n / min(requested, MAX_HEAVY_WORKERS))`). OpenCells-dominated, level-1, and
///   mixed streams retain full `requested.min(cands.len())` workers, with `WalkGate` still
///   capping concurrent large `Segmented` inversions dynamically.
pub(crate) fn plan_pool_workers(
    data_len: usize,
    cands: &[u64],
    levels: &[u32],
    requested: usize,
) -> (usize, usize) {
    let n = cands.len();
    if n == 0 || requested == 0 {
        return (0, 0);
    }
    let eof = (data_len as u64).saturating_mul(8);
    let mut heavy = 0usize;
    for (i, (&start, &level)) in cands.iter().zip(levels).enumerate() {
        let end = cands.get(i + 1).copied().unwrap_or(eof);
        if end <= start {
            continue;
        }
        let span_bits = end - start;
        let span_bytes = span_bits.div_ceil(8);
        let max_rows = (level as u64) * 100_000;
        let est_rows = max_rows.min(span_bytes.saturating_mul(24));
        if level >= 4 && span_bits > est_rows {
            heavy += 1;
        }
    }
    let w = if heavy * 4 >= n * 3 {
        let cap = requested.clamp(1, MAX_HEAVY_WORKERS);
        let waves = n.div_ceil(cap);
        n.div_ceil(waves).clamp(1, requested)
    } else {
        requested.clamp(1, n)
    };
    (w, heavy)
}

/// The level of the stream header (`BZh1`..`BZh9`) just before a candidate at `bit`, where
/// there is one: the level the speculation reads that candidate with. The chain checks it
/// against the true stream's.
pub(crate) fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    match data.get((bit / 8 - 4) as usize..(bit / 8) as usize)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

/// A decoded candidate: the bit after it, the level it was read at, its bytes, its CRC
struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
    worker: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ReuseStats {
    pub same_worker: u64,
    pub other_worker: u64,
    pub no_buffer: u64,
    pub fallback: bool,
}

/// Diagnostic telemetry of the pool's runtime data-driven worker sizing and `Segmented`
/// walk gate (tests and research probes only).
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct DispatchStats {
    pub requested_workers: usize,
    pub effective_workers: usize,
    pub candidates: usize,
    pub heavy_blocks: usize,
    pub gated_walks: u64,
    pub peak_gated_walks: usize,
    pub reuse: ReuseStats,
}

struct State {
    /// each candidate's result, once a worker has it (`None` in the inner option: it isn't
    /// a block of its level)
    results: Vec<Option<Option<Done>>>,
    /// the candidate the chain waits for (no worker starts past it plus the window)
    base: usize,
    /// workers currently blocked waiting for `base + window` to advance
    window_waiters: usize,
    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    reuse: ReuseStats,
}

/// The pool's shared state over its input `D` (borrowed for `pooled`'s scoped threads, shared
/// and owned for `Lent`'s)
struct Pool<D> {
    data: D,
    cands: Vec<u64>,
    levels: Vec<u32>,
    requested_workers: usize,
    effective_workers: usize,
    heavy_blocks: usize,
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    affinity: bool,
    walk_gate: Option<std::sync::Arc<bwt::WalkGate>>,
    state: Mutex<State>,
    /// the chain waits here for `results[base]`
    chain_cv: Condvar,
    /// workers wait here when `i >= base + window`
    window_cv: Condvar,
}

impl<D: AsRef<[u8]>> Pool<D> {
    /// The pool over `data`: every block magic's candidate, its level as the stream headers
    /// before it say, runtime data-driven worker count, and a window of `WINDOW_PER_WORKER`
    /// blocks per active worker.
    fn new(data: D, workers: usize, affinity: bool, extra: &[u64]) -> Self {
        let bytes = data.as_ref();
        let mut cands = block_magics(bytes, workers);
        if !extra.is_empty() {
            cands.extend_from_slice(extra);
            cands.sort_unstable();
            cands.dedup();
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
        let (effective_workers, heavy_blocks) =
            plan_pool_workers(bytes.len(), &cands, &levels, workers);
        let walk_gate = if effective_workers > MAX_HEAVY_WORKERS {
            Some(std::sync::Arc::new(bwt::WalkGate::new(MAX_HEAVY_WORKERS)))
        } else {
            None
        };
        let window = WINDOW_PER_WORKER * effective_workers.max(1);
        Pool {
            data,
            cands,
            levels,
            requested_workers: workers,
            effective_workers,
            heavy_blocks,
            next: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            window,
            affinity,
            walk_gate,
            state: Mutex::new(State {
                results: (0..n).map(|_| None).collect(),
                base: 0,
                window_waiters: 0,
                free: Vec::new(),
                reuse: ReuseStats::default(),
            }),
            chain_cv: Condvar::new(),
            window_cv: Condvar::new(),
        }
    }

    fn worker(&self, k: Kernels, worker: usize) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        scratch.set_walk_gate(self.walk_gate.clone());
        let mut scan: Option<ScanScratch> = None;
        let mut syms = block::SymBuf::default();
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.cands.len() || self.stop.load(Ordering::Acquire) {
                return;
            }
            let mut out = {
                let mut st = self.state.lock().unwrap();
                while i >= st.base + self.window && !self.stop.load(Ordering::Acquire) {
                    st.window_waiters += 1;
                    st = self.window_cv.wait(st).unwrap();
                    st.window_waiters -= 1;
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                if i < st.base {
                    continue; // (the chain has passed it: a magic inside a block's payload)
                }
                Self::take_buffer(&mut st, self.affinity, worker)
            };
            let scan_ref = scan.get_or_insert_with(ScanScratch::default);
            let (bit, level) = (self.cands[i], self.levels[i]);
            let res = catch_unwind(AssertUnwindSafe(|| {
                let mut br = Bits::at(self.data.as_ref(), bit);
                let item = block::read_item_compact_with_scratch(
                    &mut br,
                    level,
                    std::mem::take(&mut syms),
                    scan_ref,
                );
                if br.overran() {
                    if let Ok((CompactItem::Block(b), _)) = item {
                        syms = b.syms;
                    } else if let Ok((CompactItem::End(_), Some(s))) | Err((_, s)) = item {
                        syms = s;
                    }
                    return None;
                }
                let end = br.bit_pos();
                let mut b = match item {
                    Ok((CompactItem::Block(b), _)) => b,
                    Ok((CompactItem::End(_), s)) => {
                        if let Some(s) = s {
                            syms = s;
                        }
                        return None;
                    }
                    Err((_, s)) => {
                        syms = s;
                        return None;
                    }
                };
                let crc = b.crc;
                let given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    match given {
                        Some(mut v) => {
                            v.reserve(n.saturating_sub(v.len()));
                            v
                        }
                        None => Vec::with_capacity(n + n / 16 + 64),
                    }
                });
                if syms.bytes.capacity() == 0 {
                    syms = std::mem::take(&mut b.syms);
                }
                bytes.ok().map(|bytes| Done {
                    end,
                    level,
                    bytes,
                    crc,
                    worker,
                })
            }));
            let res = res.unwrap_or_else(|_| {
                scratch = Scratch::default();
                scratch.set_walk_gate(self.walk_gate.clone());
                scan = None;
                None
            });
            let mut st = self.state.lock().unwrap();
            let wake_chain = if i >= st.base {
                st.results[i] = Some(res);
                i == st.base
            } else {
                if let Some(d) = res {
                    // (passed while it decoded: its buffer back, never kept)
                    Self::recycle(&mut st, self.window, d.worker, d.bytes);
                }
                false
            };
            drop(st);
            if wake_chain {
                self.chain_cv.notify_one();
            }
        }
    }

    /// The decoded candidate `i`, once it is there
    fn take(&self, i: usize) -> Option<Done> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            // candidates the chain passed (magics inside a block's payload): their results
            // dropped, so skipped work never holds memory past the window
            for j in st.base..i {
                if let Some(Some(d)) = st.results[j].take() {
                    Self::recycle(&mut st, self.window, d.worker, d.bytes);
                }
            }
            st.base = i;
            if st.window_waiters > 0 {
                self.window_cv.notify_all();
            }
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.chain_cv.wait(st).unwrap();
        }
    }

    fn give_back(&self, worker: usize, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        Self::recycle(&mut st, self.window, worker, v);
    }

    /// A buffer kept for reuse, up to one a window slot; dropped beyond that
    fn recycle(st: &mut State, window: usize, worker: usize, v: Vec<u8>) {
        if st.free.len() < window {
            st.free.push((worker, v));
        }
    }

    // Prefer the newest buffer owned by this worker. On a miss use the shared
    // LIFO, so affinity never withholds a free buffer or increases the cap.
    fn take_buffer(st: &mut State, affinity: bool, worker: usize) -> Option<Vec<u8>> {
        let candidate = if affinity {
            st.free.iter().rposition(|&(owner, _)| owner == worker)
        } else {
            None
        };
        let item = match candidate {
            Some(i) => Some(st.free.remove(i)),
            None => st.free.pop(),
        };
        match item {
            Some((owner, bytes)) => {
                if owner == worker {
                    st.reuse.same_worker += 1;
                } else {
                    st.reuse.other_worker += 1;
                }
                Some(bytes)
            }
            None => {
                st.reuse.no_buffer += 1;
                None
            }
        }
    }

    fn dispatch_stats(&self) -> DispatchStats {
        let reuse = self.state.lock().unwrap_or_else(|e| e.into_inner()).reuse;
        let (peak_gated_walks, gated_walks) = self
            .walk_gate
            .as_deref()
            .map_or((0, 0), bwt::WalkGate::stats);
        DispatchStats {
            requested_workers: self.requested_workers,
            effective_workers: self.effective_workers,
            candidates: self.cands.len(),
            heavy_blocks: self.heavy_blocks,
            gated_walks,
            peak_gated_walks,
            reuse,
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        // (poisoned or not: this also runs while a panic unwinds)
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.chain_cv.notify_all();
        self.window_cv.notify_all();
    }
}

/// Why the chain gave up: production then decodes the input itself
struct Fallback;

/// Where the chain is: following it from the start of the input, one block at a time
#[derive(Default)]
struct Walk {
    bit: u64,
    /// past the first stream's header
    started: bool,
    /// inside a stream: its level and its blocks' combined CRC so far
    stream: Option<(u32, u32)>,
}

impl Walk {
    /// The chain's next block, from the pool, or `None` at the input's end after a stream.
    /// `Fallback` on anything the chain does not accept as it stands
    fn next<D: AsRef<[u8]>>(&mut self, pool: &Pool<D>) -> Result<Option<Done>, Fallback> {
        let data = pool.data.as_ref();
        let len_bits = data.len() as u64 * 8;
        loop {
            let Some((level, combined)) = self.stream else {
                // a stream header, or the input's end after a stream
                let at = (self.bit / 8) as usize;
                if at == data.len() && self.started {
                    return Ok(None);
                }
                let level = match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                    _ => return Err(Fallback),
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
                        return Err(Fallback);
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return Err(Fallback),
                    }
                    self.bit = br.bit_pos().div_ceil(8) * 8;
                    self.stream = None;
                }
                Some(BLOCK_MAGIC) => {
                    let Ok(i) = pool.cands.binary_search(&self.bit) else {
                        return Err(Fallback);
                    };
                    let Some(done) = pool.take(i) else {
                        return Err(Fallback);
                    };
                    if done.level != level {
                        return Err(Fallback);
                    }
                    self.stream = Some((level, combined.rotate_left(1) ^ done.crc));
                    self.bit = done.end;
                    return Ok(Some(done));
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// Follow the chain of streams and blocks from the start of the pool's input, each block from
/// the pool, `sink` given each block's bytes in order
fn chain<D: AsRef<[u8]>>(pool: &Pool<D>, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let mut walk = Walk::default();
    while let Some(done) = walk.next(pool)? {
        sink(&done.bytes);
        pool.give_back(done.worker, done.bytes);
    }
    Ok(())
}

/// `data` decoded by the pool on `threads` threads in all (`threads - 1` workers, at least
/// one, and the calling thread delivering), each block's bytes handed to `sink` in order.
/// On anything the chain does not accept, `data` is decoded by `decode_parallel(data,
/// threads)` instead, and `sink` is given the bytes it hasn't had yet (or the error is
/// production's).
#[doc(hidden)]
pub fn decode_pooled_into(
    data: &[u8],
    threads: usize,
    sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    decode_pooled_with(data, threads, threads.saturating_sub(1).max(1), sink)
}

/// `decode_pooled_into` with `workers` workers (at least one) beside the calling thread;
/// `threads` is only the fallback's (`decode_parallel(data, threads)`)
#[doc(hidden)]
pub fn decode_pooled_with(
    data: &[u8],
    threads: usize,
    workers: usize,
    sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    decode_pooled_with_reuse(data, threads, workers, false, sink).map(|_| ())
}

/// Research arm: prefer buffers recently written by the current decoding worker.
#[doc(hidden)]
pub fn decode_pooled_with_reuse(
    data: &[u8],
    threads: usize,
    workers: usize,
    affinity: bool,
    sink: impl FnMut(&[u8]),
) -> Result<ReuseStats, Error> {
    pooled(data, threads, workers, affinity, &[], sink).map(|s| s.reuse)
}

/// Research/diagnostic arm: `decode_pooled_with` returning runtime worker-sizing and
/// `Segmented` walk-gate telemetry.
#[doc(hidden)]
pub fn decode_pooled_with_stats(
    data: &[u8],
    threads: usize,
    workers: usize,
    sink: impl FnMut(&[u8]),
) -> Result<DispatchStats, Error> {
    pooled(data, threads, workers, false, &[], sink)
}

/// The pool, with `extra` candidate bits beside the finder's (the tests' false magics)
fn pooled(
    data: &[u8],
    threads: usize,
    workers: usize,
    affinity: bool,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<DispatchStats, Error> {
    let workers = workers.max(1);
    let pool = Pool::new(data, workers, affinity, extra);
    let active = pool.effective_workers;
    let k = Kernels::detect();
    let mut delivered = 0usize;
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for worker in 0..active {
            s.spawn(move || pool_ref.worker(k, worker));
        }
        // (the workers stopped however the chain ends, a panic in it or the sink included)
        struct Halt<'p, 'a>(&'p Pool<&'a [u8]>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);
        chain(&pool, |b| {
            delivered += b.len();
            sink(b)
        })
    });
    let mut stats = pool.dispatch_stats();
    match res {
        Ok(()) => Ok(stats),
        Err(Fallback) => {
            stats.reuse.fallback = true;
            let out = crate::decode_parallel(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(stats)
        }
    }
}

#[cfg(feature = "par-fused")]
pub(crate) use par_fused::Lent;

/// The pool over owned input, driven by its consumer a block at a time (`BzReader::
/// parallel_slice`): `workers` threads decode whole blocks ahead of the chain, as `pooled`'s
/// do, and the caller's thread follows the chain, in `next`, as it reads. A block is lent
/// until the next one is asked for, then its buffer goes back to the workers. Dropping it
/// stops the workers and waits for them (each finishes at most the block it is on).
#[cfg(not(feature = "par-fused"))]
pub(crate) struct Lent<D: AsRef<[u8]> + Send + Sync + 'static> {
    pool: std::sync::Arc<Pool<D>>,
    workers: Vec<std::thread::JoinHandle<()>>,
    walk: Walk,
    /// the block lent now
    cur: Option<Done>,
    /// bytes of the input's output handed out so far, the block lent now included
    delivered: u64,
    /// the chain did not accept the input: production decodes it, from `delivered` on
    fell_back: bool,
}

#[cfg(not(feature = "par-fused"))]
impl<D: AsRef<[u8]> + Send + Sync + 'static> Lent<D> {
    /// The pool on up to `workers` workers (sized from runtime stream properties) over `data`,
    /// started
    pub(crate) fn new(data: D, workers: usize) -> Self {
        let workers = workers.max(1);
        let pool = std::sync::Arc::new(Pool::new(data, workers, false, &[]));
        let active = pool.effective_workers;
        let k = Kernels::detect();
        let handles = (0..active)
            .map(|w| {
                let pool = pool.clone();
                std::thread::spawn(move || pool.worker(k, w))
            })
            .collect();
        Lent {
            pool,
            workers: handles,
            walk: Walk::default(),
            cur: None,
            delivered: 0,
            fell_back: false,
        }
    }

    /// The input
    pub(crate) fn data(&self) -> &D {
        &self.pool.data
    }

    /// The block lent now (empty before the first and after the last)
    pub(crate) fn cur(&self) -> &[u8] {
        self.cur.as_ref().map_or(&[], |d| &d.bytes)
    }

    /// The chain's next block, the one before it given back: `Some(bytes)` (never empty: a
    /// block decodes to at least one byte), `None` at the input's end, or `Err(delivered)`
    /// where the chain does not accept the input, `delivered` being the output's bytes handed
    /// out before (the workers then stopped); production must decode the rest
    pub(crate) fn next(&mut self) -> Result<Option<&[u8]>, u64> {
        if let Some(d) = self.cur.take() {
            self.pool.give_back(d.worker, d.bytes);
        }
        if self.fell_back {
            return Err(self.delivered);
        }
        match self.walk.next(&self.pool) {
            Ok(Some(d)) => {
                self.delivered += d.bytes.len() as u64;
                Ok(Some(&self.cur.insert(d).bytes))
            }
            Ok(None) => {
                self.stop();
                Ok(None)
            }
            Err(Fallback) => {
                self.fell_back = true;
                self.stop();
                Err(self.delivered)
            }
        }
    }

    fn stop(&mut self) {
        self.pool.halt();
        for h in self.workers.drain(..) {
            // (a worker catches its own decode's panics; one elsewhere is a bug, its output
            // never delivered: the chain then had no result for it and fell back or waited
            // for none)
            let _ = h.join();
        }
        // (its buffers freed: after a hand-over production's reader runs beside it, and the
        // pool's window must not stay resident meanwhile)
        let mut st = self.pool.state.lock().unwrap_or_else(|e| e.into_inner());
        st.free = Vec::new();
        st.results.iter_mut().for_each(|r| *r = None);
    }
}

#[cfg(not(feature = "par-fused"))]
impl<D: AsRef<[u8]> + Send + Sync + 'static> Drop for Lent<D> {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The probe's blocks (compressed bits, symbols, rows, decoded bytes), its fold of every
/// delivered byte, and a worker's buffers by name and capacity
#[cfg(feature = "pooled-division")]
type ProbeResult = (
    Vec<(u64, usize, usize, usize)>,
    u64,
    Vec<(&'static str, usize)>,
);

/// Research probe (pool-worker-live-set, lead 0): one worker's per-block loop on one thread, in
/// the pool's order (`interleaved`: each block's Huffman symbols read by the worker just before
/// it decodes them) or the stream decoder's (the symbols of `batch` blocks read first, with a
/// scanner's own scratch and slot buffers, as a scanner thread would, then decoded). Finished
/// blocks are held `hold` deep before a consumer folds every byte, their buffers then reused
/// LIFO as the pool's are. For a cache model (callgrind's `--toggle-collect`): `probe_read` and
/// `probe_decode` wrap the two phases. Returns per block (compressed bits, symbols, rows,
/// decoded bytes) and the fold, so the output is checked. Never a decoder.
#[cfg(feature = "pooled-division")]
#[doc(hidden)]
pub fn live_set_probe(
    data: &[u8],
    spans: &[(u64, u32)],
    interleaved: bool,
    batch: usize,
    hold: usize,
    workers: usize,
) -> ProbeResult {
    let k = Kernels::detect();
    let workers = workers.max(1);
    // (each worker's own buffers, the blocks dealt round-robin: their footprints share the one
    // modelled cache as concurrent workers' share a last-level cache)
    let mut scratches: Vec<Scratch<bwt::OpenCells>> =
        (0..workers).map(|_| Scratch::default()).collect();
    let mut scans: Vec<ScanScratch> = (0..workers).map(|_| ScanScratch::default()).collect();
    let mut symss: Vec<block::SymBuf> = (0..workers).map(|_| block::SymBuf::default()).collect();
    let mut scan_other = ScanScratch::default();
    let mut slots: Vec<block::SymBuf> = (0..batch.max(1))
        .map(|_| block::SymBuf::default())
        .collect();
    let mut free: Vec<Vec<u8>> = Vec::new();
    let mut held: std::collections::VecDeque<Vec<u8>> = std::collections::VecDeque::new();
    let mut rows_out = Vec::new();
    let mut fold = 0u64;
    let mut peak: Vec<(&'static str, usize)> = Vec::new();
    let deliver = |v: Vec<u8>,
                   held: &mut std::collections::VecDeque<Vec<u8>>,
                   free: &mut Vec<Vec<u8>>,
                   fold: &mut u64| {
        held.push_back(v);
        while held.len() > hold {
            let b = held.pop_front().unwrap();
            *fold = probe_fold(*fold, &b);
            free.push(b);
        }
    };
    let decode_one = |b: &mut block::CompactSymbols,
                      back: &mut block::SymBuf,
                      free: &mut Vec<Vec<u8>>,
                      scratch: &mut Scratch<bwt::OpenCells>|
     -> (usize, Vec<u8>) {
        let mut rows = 0;
        let given = free.pop();
        let out = probe_decode(b, k, scratch, |n, s| {
            rows = n;
            *back = s;
            let mut v = given.unwrap_or_default();
            v.reserve(n.saturating_sub(v.len()));
            v
        })
        .expect("probe input decodes");
        if back.bytes.capacity() == 0 {
            *back = std::mem::take(&mut b.syms);
        }
        (rows, out)
    };
    if interleaved {
        for (i, &(bit, level)) in spans.iter().enumerate() {
            let w = i % workers;
            let mut br = Bits::at(data, bit);
            let mut b = probe_read(&mut br, level, std::mem::take(&mut symss[w]), &mut scans[w]);
            let start = (bit, b.syms.bytes.len() + 1);
            let (rows, out) = decode_one(&mut b, &mut symss[w], &mut free, &mut scratches[w]);
            rows_out.push((br.bit_pos() - start.0, start.1, rows, out.len()));
            deliver(out, &mut held, &mut free, &mut fold);
        }
    } else {
        for chunk in spans.chunks(batch.max(1)) {
            let mut read: Vec<(block::CompactSymbols, u64, usize)> = Vec::new();
            for (j, &(bit, level)) in chunk.iter().enumerate() {
                let mut br = Bits::at(data, bit);
                let b = probe_read(
                    &mut br,
                    level,
                    std::mem::take(&mut slots[j]),
                    &mut scan_other,
                );
                let n = b.syms.bytes.len() + 1;
                read.push((b, br.bit_pos() - bit, n));
            }
            for (j, (mut b, bits, n)) in read.into_iter().enumerate() {
                let w = (rows_out.len()) % workers;
                let (rows, out) = decode_one(&mut b, &mut slots[j], &mut free, &mut scratches[w]);
                rows_out.push((bits, n, rows, out.len()));
                deliver(out, &mut held, &mut free, &mut fold);
            }
        }
    }
    while let Some(b) = held.pop_front() {
        fold = probe_fold(fold, &b);
    }
    #[cfg(feature = "trace")]
    for buf in scratches[0].buffers() {
        peak.push((buf.name, buf.cap));
    }
    peak.push(("syms", symss[0].byte_capacity()));
    (rows_out, fold, peak)
}

#[cfg(feature = "pooled-division")]
#[inline(never)]
fn probe_read(
    br: &mut Bits,
    level: u32,
    syms: block::SymBuf,
    scan: &mut ScanScratch,
) -> block::CompactSymbols {
    match block::read_item_compact_with_scratch(br, level, syms, scan) {
        Ok((CompactItem::Block(b), _)) if !br.overran() => b,
        _ => panic!("probe span is not a block"),
    }
}

#[cfg(feature = "pooled-division")]
#[inline(never)]
fn probe_decode(
    b: &mut block::CompactSymbols,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    take: impl FnOnce(usize, block::SymBuf) -> Vec<u8>,
) -> Result<Vec<u8>, crate::ErrorKind> {
    decode_owned(b, k, s, take)
}

#[cfg(feature = "pooled-division")]
#[inline(never)]
fn probe_fold(acc: u64, b: &[u8]) -> u64 {
    b.chunks(8).fold(acc, |a, c| {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        a.rotate_left(5) ^ u64::from_le_bytes(w)
    })
}

/// `decode_pooled_into`, its bytes collected: exactly `decode_parallel(data, threads)`'s
#[doc(hidden)]
pub fn decode_pooled(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    decode_pooled_into(data, threads, |b| out.extend_from_slice(b))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// False candidates everywhere (every 97th bit of a real stream, as magics inside
    /// payloads would be): the output and errors stay production's, and the chain's skipped
    /// results are dropped
    #[test]
    fn false_candidates_stay_exact() {
        let text: Vec<u8> = (0..400_000u32)
            .flat_map(|i| {
                format!("{} {}\n", i % 977, i.wrapping_mul(2_654_435_761) % 13).into_bytes()
            })
            .collect();
        // (stdin written from its own thread: bzip2's output must be read meanwhile)
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", "-1"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = text.clone();
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let enc = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        let extra: Vec<u64> = (0..enc.len() as u64 * 8).step_by(97).collect();
        for (t, affinity) in [1, 2, 4].into_iter().flat_map(|t| [(t, false), (t, true)]) {
            let mut out = Vec::new();
            pooled(&enc, t + 1, t, affinity, &extra, |b| {
                out.extend_from_slice(b)
            })
            .unwrap();
            assert_eq!(out, text, "threads {t}");
            let bad = &enc[..enc.len() - 7];
            let mut o = Vec::new();
            let got = pooled(bad, t + 1, t, affinity, &extra[..extra.len() / 2], |b| {
                o.extend_from_slice(b)
            })
            .map(|_| ());
            assert_eq!(
                got,
                crate::decode_parallel(bad, t + 1).map(|_| ()),
                "threads {t}"
            );
        }
    }

    /// Every block magic at every bit offset, against a bit-by-bit reference
    #[test]
    fn finder_matches_bitscan() {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        for len in [0usize, 5, 6, 7, 31, 32, 33, 63, 64, 65, 200, 1000] {
            for shift in 0..8u64 {
                let mut data: Vec<u8> = (0..len)
                    .map(|_| {
                        rng ^= rng << 13;
                        rng ^= rng >> 7;
                        rng ^= rng << 17;
                        rng as u8
                    })
                    .collect();
                // plant magics at bit offsets shift, shift + 61, ..
                let mut at = shift;
                while at + 48 <= data.len() as u64 * 8 {
                    let m = if (at / 61) % 3 == 2 {
                        END_MAGIC
                    } else {
                        BLOCK_MAGIC
                    };
                    for j in 0..48 {
                        let b = at + j;
                        let v = (m >> (47 - j)) & 1;
                        let byte = &mut data[(b / 8) as usize];
                        let mask = 0x80u8 >> (b % 8);
                        *byte = if v == 1 { *byte | mask } else { *byte & !mask };
                    }
                    at += 61 + shift;
                }
                let want: Vec<u64> = (0..(data.len() as u64 * 8).saturating_sub(47))
                    .filter(|&b| read48(&data, b) == Some(BLOCK_MAGIC))
                    .collect();
                for t in [1, 2, 3, 7] {
                    assert_eq!(
                        block_magics(&data, t),
                        want,
                        "len {len} shift {shift} t {t}"
                    );
                }
            }
        }
    }

    #[test]
    fn runtime_worker_plan_tracks_stream_properties() {
        // Empty input: 0 workers
        assert_eq!(plan_pool_workers(0, &[], &[], 9), (0, 0));

        // 8 heavy level-9 blocks (~1.3 Mbits/block > 900k est_rows): 2 waves -> 4 workers
        let cands8: Vec<u64> = (0..8).map(|i| 32 + i * 1_300_000).collect();
        let levels8 = vec![9u32; 8];
        let bytes8 = ((32 + 8 * 1_300_000) / 8) as usize;
        assert_eq!(plan_pool_workers(bytes8, &cands8, &levels8, 9), (4, 8));
        assert_eq!(plan_pool_workers(bytes8, &cands8, &levels8, 4), (4, 8));

        // 64 heavy level-9 blocks (text-x8 shape): capped at MAX_HEAVY_WORKERS (6)
        let cands64: Vec<u64> = (0..64).map(|i| 32 + i * 1_300_000).collect();
        let levels64 = vec![9u32; 64];
        let bytes64 = ((32 + 64 * 1_300_000) / 8) as usize;
        assert_eq!(
            plan_pool_workers(bytes64, &cands64, &levels64, 9),
            (MAX_HEAVY_WORKERS, 64)
        );

        // 200 OpenCells-like level-9 blocks (~350 kbits/block < 900k est_rows): keeps all 9
        let cands_open: Vec<u64> = (0..200).map(|i| 32 + i * 350_000).collect();
        let levels_open = vec![9u32; 200];
        let bytes_open = ((32 + 200 * 350_000) / 8) as usize;
        assert_eq!(
            plan_pool_workers(bytes_open, &cands_open, &levels_open, 9),
            (9, 0)
        );

        // Level-1 blocks (100k rows, tt <= 400 KiB): never counted as heavy -> keeps all 9
        let cands_l1: Vec<u64> = (0..69).map(|i| 32 + i * 180_000).collect();
        let levels_l1 = vec![1u32; 69];
        let bytes_l1 = ((32 + 69 * 180_000) / 8) as usize;
        assert_eq!(
            plan_pool_workers(bytes_l1, &cands_l1, &levels_l1, 9),
            (9, 0)
        );

        // Mixed stream (50% open, 50% heavy): keeps 9 workers; WalkGate caps Segmented at runtime
        let mut cands_mix = Vec::new();
        let mut bit = 32u64;
        for i in 0..20 {
            cands_mix.push(bit);
            bit += if i % 2 == 0 { 300_000 } else { 1_400_000 };
        }
        let levels_mix = vec![9u32; 20];
        assert_eq!(
            plan_pool_workers((bit / 8) as usize, &cands_mix, &levels_mix, 9),
            (9, 10)
        );

        // Small file: never spawns more workers than blocks
        let cands2 = vec![32, 1_300_032];
        assert_eq!(plan_pool_workers(350_000, &cands2, &[9, 9], 9), (2, 2));
    }

    #[test]
    fn walk_gate_bounds_concurrency_and_survives_unwind() {
        let gate = std::sync::Arc::new(bwt::WalkGate::new(2));
        // Unwind while holding a permit must release it cleanly
        let g_panic = gate.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _p = g_panic.acquire();
            panic!("simulated panic");
        }));
        // Concurrent threads must never exceed peak == 2
        std::thread::scope(|s| {
            for _ in 0..6 {
                let g = gate.clone();
                s.spawn(move || {
                    for _ in 0..8 {
                        let _p = g.acquire();
                        std::thread::yield_now();
                    }
                });
            }
        });
        let (peak, gated) = gate.stats();
        assert!(peak <= 2, "WalkGate peak {peak} exceeded limit 2");
        assert_eq!(gated, 1 + 6 * 8);
    }

    #[test]
    fn empty_and_invalid_inputs_spawn_zero_workers() {
        let mut out = Vec::new();
        let err = decode_pooled_with_stats(b"", 4, 9, |b| out.extend_from_slice(b));
        assert!(err.is_err());
        let err2 =
            decode_pooled_with_stats(b"not a bz2 stream", 4, 9, |b| out.extend_from_slice(b));
        assert!(err2.is_err());
    }
}
