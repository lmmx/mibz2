//! The equal-core whole-block pool: `decode_parallel`'s decoder at the measured i9's unpinned
//! cell from ten threads (`parallel::pool_workers`, #3296), and the research arm of
//! `pooled-division-equal-cores-i9` (its probes under `pooled-division`). No scanner thread and
//! no cross-thread symbol handover: a stride-4 finder locates every 48-bit block magic at any
//! bit offset, each worker reads and decodes whole blocks from those candidates with
//! production's own kernels (`block::read_item_with_scratch`, `decode_owned` with the
//! workers' `OpenCells`), and the calling thread follows the exact chain of blocks, checking
//! each stream's combined CRC and appending blocks in order. A candidate the chain does not
//! reach (a magic inside a block's payload) is wasted work and is dropped.
//!
//! Anything the chain does not accept as it stands (a gap, an error, a level the speculation
//! guessed wrong, trailing bytes) hands the whole input to the stream decoder
//! (`decode_parallel_stream`), so that every error, and every byte on an accepted input, is
//! exactly production's.
//!
//! The finder's completeness argument (from `research/parallel-bitstream-scan`, F4): a magic
//! starting at bit `b` (`b + 48 <= 8 * len`) holds the aligned bytes `data[q..q + 2]`, `q = 4 *
//! (1 + b / 32)`, at bit offset `d = 32 - b % 32` (1..=32) from its first bit, and each such `q`
//! owns the start bits `[8q - 32, 8q)`. Probing every `q` against the 64 (magic, `d`) 16-bit
//! patterns, and confirming all 48 bits, therefore finds every magic exactly once.
#![forbid(unsafe_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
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

/// Every block magic in `data`, ascending, found on `threads` threads in disjoint stripes
#[doc(hidden)]
pub fn block_magics(data: &[u8], threads: usize) -> Vec<u64> {
    let last = last_probe(data.len());
    let threads = threads.max(1);
    let stripe = last.div_ceil(threads).div_ceil(4).max(1) * 4;
    let bounds: Vec<(usize, usize)> = (0..threads)
        .map(|t| ((t * stripe).min(last), ((t + 1) * stripe).min(last)))
        .collect();
    let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
        let hs: Vec<_> = bounds
            .iter()
            .map(|&(a, b)| {
                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    v
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    parts.concat()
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

struct State {
    /// each candidate's result, once a worker has it (`None` in the inner option: it isn't
    /// a block of its level)
    results: Vec<Option<Option<Done>>>,
    /// the candidate the chain waits for (no worker starts past it plus the window)
    base: usize,
    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    reuse: ReuseStats,
}

struct Pool<'a> {
    data: &'a [u8],
    cands: &'a [u64],
    levels: &'a [u32],
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    affinity: bool,
    state: Mutex<State>,
    /// a result arrived, or the base moved
    moved: Condvar,
}

impl Pool<'_> {
    fn worker(&self, k: Kernels, worker: usize) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.cands.len() || self.stop.load(Ordering::Acquire) {
                return;
            }
            let mut out = {
                let mut st = self.state.lock().unwrap();
                while i >= st.base + self.window && !self.stop.load(Ordering::Acquire) {
                    st = self.moved.wait(st).unwrap();
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                if i < st.base {
                    continue; // (the chain has passed it: a magic inside a block's payload)
                }
                Self::take_buffer(&mut st, self.affinity, worker)
            };
            let (bit, level) = (self.cands[i], self.levels[i]);
            let res = catch_unwind(AssertUnwindSafe(|| {
                let mut br = Bits::at(self.data, bit);
                let item = block::read_item_with_scratch(
                    &mut br,
                    level,
                    std::mem::take(&mut syms),
                    &mut scan,
                );
                if br.overran() {
                    if let Ok(Item::Block(b)) = item {
                        syms = b.syms;
                    } else if let Err((_, s)) = item {
                        syms = s;
                    }
                    return None;
                }
                let end = br.bit_pos();
                let mut b = match item {
                    Ok(Item::Block(b)) => b,
                    Ok(Item::End(_)) => return None,
                    Err((_, s)) => {
                        syms = s;
                        return None;
                    }
                };
                let crc = b.crc;
                let given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });
                if syms.capacity() == 0 {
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
                scan = ScanScratch::default();
                None
            });
            let mut st = self.state.lock().unwrap();
            if i >= st.base {
                st.results[i] = Some(res);
            } else if let Some(d) = res {
                // (passed while it decoded: its buffer back, never kept)
                Self::recycle(&mut st, self.window, d.worker, d.bytes);
            }
            drop(st);
            self.moved.notify_all();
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
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.moved.wait(st).unwrap();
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

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        // (poisoned or not: this also runs while a panic unwinds)
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

/// Why the chain gave up: production then decodes the input itself
struct Fallback;

/// The chain of streams and blocks from the start of `data`, followed one block at a time: each
/// `next` gives the next block in output order, taken from the pool, once its stream header,
/// level and (at each stream's end) combined CRC have checked out
struct Chain<'d> {
    data: &'d [u8],
    bit: u64,
    first: bool,
    /// inside a stream: its level and the combined CRC of its blocks so far
    stream: Option<(u32, u32)>,
}

impl<'d> Chain<'d> {
    fn new(data: &'d [u8]) -> Self {
        Chain {
            data,
            bit: 0,
            first: true,
            stream: None,
        }
    }

    /// The next block, `None` at the input's end, or `Fallback` on anything the chain does not
    /// accept as it stands
    fn next(&mut self, pool: &Pool) -> Result<Option<Done>, Fallback> {
        let data = self.data;
        let len_bits = data.len() as u64 * 8;
        loop {
            let Some((level, combined)) = self.stream else {
                // a stream header, or the input's end after a stream
                let at = (self.bit / 8) as usize;
                if at == data.len() && !self.first {
                    return Ok(None);
                }
                let level = match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                    _ => return Err(Fallback),
                };
                self.first = false;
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

/// Follow the chain of streams and blocks from the start of `data`, each block from the
/// pool, `sink` given each block's bytes in order
fn chain(data: &[u8], pool: &Pool, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let mut cur = Chain::new(data);
    while let Some(done) = cur.next(pool)? {
        sink(&done.bytes);
        pool.give_back(done.worker, done.bytes);
    }
    Ok(())
}

/// `data` decoded by the pool on `threads` threads in all (`threads - 1` workers, at least
/// one, and the calling thread delivering), each block's bytes handed to `sink` in order.
/// On anything the chain does not accept, `data` is decoded by `decode_parallel_stream(data,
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
/// `threads` is only the fallback's (`decode_parallel_stream(data, threads)`)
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
    pooled(data, threads, workers, affinity, &[], sink)
}

/// The pool on `data` with `workers` workers (at least one), with `extra` candidate bits beside
/// the finder's (the tests' false magics), `deliver` run on the calling thread while the
/// workers decode; the workers are stopped however `deliver` ends (a panic in it included)
fn with_pool<R>(
    data: &[u8],
    workers: usize,
    affinity: bool,
    extra: &[u64],
    deliver: impl FnOnce(&Pool) -> R,
) -> (R, ReuseStats) {
    let workers = workers.max(1);
    let mut cands = block_magics(data, workers);
    if !extra.is_empty() {
        cands.extend_from_slice(extra);
        cands.sort_unstable();
        cands.dedup();
    }
    let mut last = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last = Some(l);
            }
            last.unwrap_or(9)
        })
        .collect();
    let pool = Pool {
        data,
        cands: &cands,
        levels: &levels,
        next: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        window: WINDOW_PER_WORKER * workers,
        affinity,
        state: Mutex::new(State {
            results: (0..cands.len()).map(|_| None).collect(),
            base: 0,
            free: Vec::new(),
            reuse: ReuseStats::default(),
        }),
        moved: Condvar::new(),
    };
    let k = Kernels::detect();
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for worker in 0..workers {
            s.spawn(move || pool_ref.worker(k, worker));
        }
        struct Halt<'p, 'a>(&'p Pool<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);
        deliver(&pool)
    });
    let reuse = pool.state.lock().unwrap().reuse;
    (res, reuse)
}

/// The pool, with `extra` candidate bits beside the finder's (the tests' false magics)
fn pooled(
    data: &[u8],
    threads: usize,
    workers: usize,
    affinity: bool,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<ReuseStats, Error> {
    let mut delivered = 0usize;
    let (res, mut reuse) = with_pool(data, workers, affinity, extra, |pool| {
        chain(data, pool, |b| {
            delivered += b.len();
            sink(b)
        })
    });
    match res {
        Ok(()) => Ok(reuse),
        Err(Fallback) => {
            reuse.fallback = true;
            let out = crate::decode_parallel_stream(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(reuse)
        }
    }
}

/// `data` decoded by the pool with `workers` workers beside the calling thread, its blocks
/// assembled into one `Vec` by `decode_parallel`'s first-touch assembly (`whole::assemble`,
/// at `whole::Shape::for_input`), each block's buffer given back to the pool once copied. On
/// anything the chain does not accept, the assembled part is dropped and `data` is decoded by
/// `decode_parallel_stream(data, threads)` instead, so the output and every error are its
pub(crate) fn decode_pooled_whole(
    data: &[u8],
    threads: usize,
    workers: usize,
) -> Result<Vec<u8>, Error> {
    decode_pooled_whole_extra(data, threads, workers, &[])
}

/// `decode_pooled_whole` with `extra` candidate bits (the tests' false magics)
fn decode_pooled_whole_extra(
    data: &[u8],
    threads: usize,
    workers: usize,
    extra: &[u64],
) -> Result<Vec<u8>, Error> {
    let (res, _) = with_pool(data, workers, false, extra, |pool| {
        let mut cur = Chain::new(data);
        let mut fell = false;
        // (the worker whose buffer `assemble` hands back as `spent` on the next call)
        let mut last_worker = 0usize;
        let out = crate::whole::assemble(
            crate::whole::Shape::for_input(data.len()),
            |spent: Vec<u8>| {
                if spent.capacity() > 0 {
                    pool.give_back(last_worker, spent);
                }
                match cur.next(pool) {
                    Ok(Some(done)) => {
                        last_worker = done.worker;
                        Some(Ok(done.bytes))
                    }
                    Ok(None) => None,
                    Err(Fallback) => {
                        fell = true;
                        None
                    }
                }
            },
        );
        (out, fell)
    });
    match res {
        (out, false) => out,
        (_, true) => crate::decode_parallel_stream(data, threads),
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
    let mut symss: Vec<Vec<u16>> = (0..workers).map(|_| Vec::new()).collect();
    let mut scan_other = ScanScratch::default();
    let mut slots: Vec<Vec<u16>> = (0..batch.max(1)).map(|_| Vec::new()).collect();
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
    let decode_one = |b: &mut block::Symbols,
                      back: &mut Vec<u16>,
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
        if back.capacity() == 0 {
            *back = std::mem::take(&mut b.syms);
        }
        (rows, out)
    };
    if interleaved {
        for (i, &(bit, level)) in spans.iter().enumerate() {
            let w = i % workers;
            let mut br = Bits::at(data, bit);
            let mut b = probe_read(&mut br, level, std::mem::take(&mut symss[w]), &mut scans[w]);
            let start = (bit, b.syms.len());
            let (rows, out) = decode_one(&mut b, &mut symss[w], &mut free, &mut scratches[w]);
            rows_out.push((br.bit_pos() - start.0, start.1, rows, out.len()));
            deliver(out, &mut held, &mut free, &mut fold);
        }
    } else {
        for chunk in spans.chunks(batch.max(1)) {
            let mut read: Vec<(block::Symbols, u64, usize)> = Vec::new();
            for (j, &(bit, level)) in chunk.iter().enumerate() {
                let mut br = Bits::at(data, bit);
                let b = probe_read(
                    &mut br,
                    level,
                    std::mem::take(&mut slots[j]),
                    &mut scan_other,
                );
                let n = b.syms.len();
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
    peak.push(("syms", symss[0].capacity() * 2));
    (rows_out, fold, peak)
}

#[cfg(feature = "pooled-division")]
#[doc(hidden)]
#[inline(never)]
pub fn probe_read(
    br: &mut Bits,
    level: u32,
    syms: Vec<u16>,
    scan: &mut ScanScratch,
) -> block::Symbols {
    match block::read_item_with_scratch(br, level, syms, scan) {
        Ok(Item::Block(b)) if !br.overran() => b,
        _ => panic!("probe span is not a block"),
    }
}

#[cfg(feature = "pooled-division")]
#[inline(never)]
fn probe_decode(
    b: &mut block::Symbols,
    k: Kernels,
    s: &mut Scratch<bwt::OpenCells>,
    take: impl FnOnce(usize, Vec<u16>) -> Vec<u8>,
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

/// `decode_pooled_into`, its bytes collected: exactly `decode_parallel_stream(data, threads)`'s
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

    /// `decode_parallel`'s dispatch: on the measured i9 unpinned from ten threads, for an input
    /// of `POOL_MIN_INPUT` or more, it runs the pool, its blocks through the first-touch
    /// assembly (no stream decoder built on an accepted input); the pool's output and every
    /// error are the stream decoder's (`decode_parallel_stream`) on whole, concatenated,
    /// trailing-garbage, truncated, bit-flipped, empty and false-candidate inputs at 1 to 9
    /// workers. Nowhere else does it run the pool: below the size gate, below ten threads,
    /// pinned, under any quota, without the kernels, under a forced plan
    #[test]
    fn the_dispatch_stays_exact() {
        use crate::parallel::{
            observe_builds, pool_workers, with_machine, with_plan, Machine, Plan, Quota,
            POOL_WORKERS_FROM_TEN,
        };
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let text: Vec<u8> = (0..300_000u32)
            .flat_map(|i| format!("{} {}\n", i % 613, i.wrapping_mul(40_503) % 29).into_bytes())
            .collect();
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
        let both = Kernels {
            avx2: true,
            clmul: true,
        };
        let i9 = Machine::service_target();
        // where it runs, and where it never does
        for t in 1..=64 {
            let want = (t >= 10).then_some(POOL_WORKERS_FROM_TEN);
            assert_eq!(pool_workers(t, both, &i9), want, "unpinned {t}");
            let quota = Machine {
                quota: Quota::Cpus(20.0),
                ..i9.clone()
            };
            assert_eq!(pool_workers(t, both, &quota), None, "quota {t}");
            for k in [
                Kernels {
                    avx2: false,
                    clmul: true,
                },
                Kernels {
                    avx2: true,
                    clmul: false,
                },
            ] {
                assert_eq!(pool_workers(t, k, &i9), None, "{k:?} {t}");
            }
            let forced = with_plan(Plan::Workers(10), || pool_workers(t, both, &i9));
            assert_eq!(forced, None, "forced {t}");
        }
        for n in 1..=10 {
            for t in [n, 10, 20] {
                assert_eq!(
                    pool_workers(t, both, &Machine::pinned_i9(n)),
                    None,
                    "pinned {n} {t}"
                );
            }
        }
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("whole", enc.clone()),
            ("two streams", [enc.clone(), enc.clone()].concat()),
            (
                "trailing garbage",
                [enc.clone(), b"not bzip2".to_vec()].concat(),
            ),
            ("trailing header", [enc.clone(), b"BZh9".to_vec()].concat()),
            ("truncated", enc[..enc.len() - 7].to_vec()),
            ("cut in a block", enc[..enc.len() / 2].to_vec()),
            ("empty", Vec::new()),
            ("header only", b"BZh9".to_vec()),
        ];
        for at in [40usize, 1_000, enc.len() / 3, enc.len() - 12] {
            let mut bad = enc.clone();
            bad[at] ^= 0x10;
            cases.push(("flipped", bad));
        }
        // the pool's first-touch assembly itself, at every worker count, with false
        // candidates every 97th bit (magics inside payloads): the output and every error are
        // the stream decoder's
        for (what, data) in &cases {
            let extra: Vec<u64> = (0..data.len() as u64 * 8).step_by(97).collect();
            for w in [1, 2, 4, 9] {
                let want = crate::decode_parallel_stream(data, w + 1);
                assert_eq!(
                    decode_pooled_whole_extra(data, w + 1, w, &[]),
                    want,
                    "{what}, {w} workers"
                );
                assert_eq!(
                    decode_pooled_whole_extra(data, w + 1, w, &extra),
                    want,
                    "{what}, {w} workers, false candidates"
                );
            }
        }
        // the dispatch, decoding (it needs this machine's kernels to be the measured i9's:
        // `decode_parallel` detects them): the pool from `POOL_MIN_INPUT` on, the stream
        // decoder below it, the same output and errors either way
        let k = Kernels::detect();
        let on = k.avx2 && k.clmul;
        let copies = crate::parallel::POOL_MIN_INPUT / enc.len() + 1;
        let big = enc.repeat(copies);
        let below = enc.repeat(copies - 1);
        assert!(big.len() >= crate::parallel::POOL_MIN_INPUT);
        assert!(below.len() < crate::parallel::POOL_MIN_INPUT);
        let mut flipped = big.clone();
        flipped[big.len() / 2] ^= 0x10;
        let big_cases: [(&str, &[u8], Option<usize>, bool); 4] = [
            ("at the gate", &big, Some(copies), on),
            ("below the gate", &below, Some(copies - 1), false),
            ("at the gate, flipped", &flipped, None, false),
            ("at the gate, truncated", &big[..big.len() - 7], None, false),
        ];
        for (what, data, n, pooled) in big_cases {
            for t in [10, 20] {
                let want = crate::decode_parallel_stream(data, t);
                let (got, b) =
                    observe_builds(|| with_machine(i9.clone(), || crate::decode_parallel(data, t)));
                assert_eq!(got, want, "{what} at {t}");
                if let Some(n) = n {
                    assert_eq!(got.unwrap(), text.repeat(n), "{what} at {t}");
                    // (no stream decoder where the pool took an accepted input)
                    assert_eq!(b.is_empty(), pooled, "{what} at {t}: {b:?}");
                }
            }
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
}
