//! Research only (`pooled-division`, never default): an equal-core whole-block pool, the
//! arm of `pooled-division-equal-cores-i9` (frontier/claims/). No scanner thread and no
//! cross-thread symbol handover: a stride-4 finder locates every 48-bit block magic at any
//! bit offset, each worker reads and decodes whole blocks from those candidates with
//! production's own kernels (`block::read_item_with_scratch`, `decode_owned` with the
//! workers' `OpenCells`), and the calling thread follows the exact chain of blocks, checking
//! each stream's combined CRC and appending blocks in order. A candidate the chain does not
//! reach (a magic inside a block's payload) is wasted work and is dropped.
//!
//! Anything the chain does not accept as it stands (a gap, an error, a level the speculation
//! guessed wrong, trailing bytes) hands the whole input to `decode_parallel`, so that every
//! error, and every byte on an accepted input, is exactly production's.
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
use std::time::{Duration, Instant};

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::{bwt, decode_owned, Error, Kernels, Scratch};

/// Blocks a worker may run ahead of the block being delivered, per worker (as production's
/// `SLOTS_PER_THREAD`)
const WINDOW_PER_WORKER: usize = 4;

/// (research, `trace` feature, counted only while the trace is on) What the pool did with its
/// output buffers and its finished blocks, for the pool timeline probe
#[cfg(feature = "trace")]
pub mod stats {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// `[fresh output buffers, reused, bytes of capacity freshly allocated, bytes of capacity
    /// grown in reused buffers, buffers recycled, buffers dropped past the window, results held
    /// for in-order delivery at most (blocks), bytes held at most, results passed by the chain,
    /// symbol buffers grown (each a fresh allocation), bytes of symbol capacity grown]`
    pub(crate) static C: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
    pub(crate) static HELD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    #[inline]
    pub(crate) fn on() -> bool {
        crate::trace::level() > 0
    }
    pub(crate) fn add(i: usize, v: u64) {
        C[i].fetch_add(v, Relaxed);
    }
    pub(crate) fn hold(blocks: i64, bytes: i64) {
        let b = HELD[0]
            .fetch_add(blocks as u64, Relaxed)
            .wrapping_add(blocks as u64);
        let y = HELD[1]
            .fetch_add(bytes as u64, Relaxed)
            .wrapping_add(bytes as u64);
        C[6].fetch_max(b, Relaxed);
        C[7].fetch_max(y, Relaxed);
    }

    /// The counters since the last call, zeroed
    pub fn take() -> [u64; 11] {
        HELD[0].store(0, Relaxed);
        HELD[1].store(0, Relaxed);
        std::array::from_fn(|i| C[i].swap(0, Relaxed))
    }
}

#[cfg(feature = "trace")]
macro_rules! pmark {
    ($kind:ident, $place:expr) => {
        crate::trace::mark(crate::trace::Kind::$kind, $place as u64)
    };
}
#[cfg(not(feature = "trace"))]
macro_rules! pmark {
    ($kind:ident, $place:expr) => {{
        let _ = $place;
    }};
}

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
fn read48(data: &[u8], bit: u64) -> Option<u64> {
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
fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Every block magic whose probe `q` lies in `(from, to]` (both multiples of 4), ascending
fn find_blocks(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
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
fn header_level(data: &[u8], bit: u64) -> Option<u32> {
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
    /// when it was ready (the delivery-delay probe only; `None` otherwise)
    ready: Option<Instant>,
}

struct State {
    /// each candidate's result, once a worker has it (`None` in the inner option: it isn't
    /// a block of its level)
    results: Vec<Option<Option<Done>>>,
    /// the candidate the chain waits for (no worker starts past it plus the window)
    base: usize,
    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<Vec<u8>>,
    /// the first candidate at or past `base` with no result yet: the delivery-delay probe
    /// admits workers from here instead of from `base`, so delaying delivery does not throttle
    /// them (research/composition-probes/pool-delivery-delay/)
    frontier: usize,
}

struct Pool<'a> {
    data: &'a [u8],
    cands: &'a [u64],
    levels: &'a [u32],
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    /// buffers kept for reuse at most (the window, or the seeded buffers if more)
    keep: usize,
    /// the delivery-delay probe: each finished block is delivered no sooner than this after
    /// it was ready, and workers are admitted from the frontier; `None`: production
    delay: Option<Duration>,
    state: Mutex<State>,
    /// a result arrived, or the base moved
    moved: Condvar,
}

impl Pool<'_> {
    fn worker(&self, k: Kernels) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.cands.len() || self.stop.load(Ordering::Acquire) {
                return;
            }
            pmark!(SlotWait, u64::MAX);
            let mut out = {
                let mut st = self.state.lock().unwrap();
                while i >= self.admitted_from(&st) + self.window
                    && !self.stop.load(Ordering::Acquire)
                {
                    st = self.moved.wait(st).unwrap();
                }
                pmark!(SlotGot, i);
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
                if i < st.base {
                    continue; // (the chain has passed it: a magic inside a block's payload)
                }
                st.free.pop()
            };
            pmark!(JobGot, i);
            #[cfg(feature = "trace")]
            let given_cap = out.as_ref().map(|v| v.capacity());
            #[cfg(feature = "trace")]
            let syms_cap = syms.capacity();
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
                // (research oracles: the candidate's rank is its block index when every
                // candidate is a block, as on Wikidata; a false magic makes the replayed
                // stores disagree with the real block, so the output check refuses it)
                #[cfg(any(
                    feature = "scan-oracle",
                    feature = "ideal-construction",
                    feature = "ideal-mtf",
                    feature = "ideal-rle1",
                ))]
                let _block = crate::ideal::enter_block(i as u64);
                pmark!(DecodeStart, i);
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });
                if syms.capacity() == 0 {
                    syms = std::mem::take(&mut b.syms);
                }
                pmark!(DecodeEnd, i);
                #[cfg(feature = "trace")]
                if stats::on() && syms.capacity() > syms_cap {
                    stats::add(9, 1);
                    stats::add(10, (syms.capacity() - syms_cap) as u64 * 2);
                }
                #[cfg(feature = "trace")]
                if stats::on() {
                    if let Ok(v) = &bytes {
                        match given_cap {
                            None => {
                                stats::add(0, 1);
                                stats::add(2, v.capacity() as u64);
                            }
                            Some(c) => {
                                stats::add(1, 1);
                                stats::add(3, v.capacity().saturating_sub(c) as u64);
                            }
                        }
                    }
                }
                let ready = self.delay.map(|_| Instant::now());
                bytes.ok().map(|bytes| Done {
                    end,
                    level,
                    bytes,
                    crc,
                    ready,
                })
            }));
            let res = res.unwrap_or_else(|_| {
                scratch = Scratch::default();
                scan = ScanScratch::default();
                None
            });
            let mut st = self.state.lock().unwrap();
            if i >= st.base {
                #[cfg(feature = "trace")]
                if stats::on() {
                    if let Some(d) = &res {
                        stats::hold(1, d.bytes.len() as i64);
                    }
                }
                st.results[i] = Some(res);
                pmark!(Ready, i);
                if self.delay.is_some() {
                    Self::advance(&mut st);
                }
            } else if let Some(d) = res {
                // (passed while it decoded: its buffer back, never kept)
                Self::recycle(&mut st, self.keep, d.bytes);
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
                    #[cfg(feature = "trace")]
                    if stats::on() {
                        stats::hold(-1, -(d.bytes.len() as i64));
                        stats::add(8, 1);
                    }
                    Self::recycle(&mut st, self.keep, d.bytes);
                }
            }
            st.base = i;
            if self.delay.is_some() {
                Self::advance(&mut st);
            }
            self.moved.notify_all();
        }
        pmark!(ReadWait, u64::MAX);
        loop {
            // (the delivery-delay probe: a ready block is held until its delay has passed)
            if let (Some(delay), Some(Some(d))) = (self.delay, &st.results[i]) {
                let due = d.ready.map_or_else(Instant::now, |at| at + delay);
                let now = Instant::now();
                if now < due {
                    st = self.moved.wait_timeout(st, due - now).unwrap().0;
                    continue;
                }
            }
            if let Some(r) = st.results[i].take() {
                #[cfg(feature = "trace")]
                if stats::on() {
                    if let Some(d) = &r {
                        stats::hold(-1, -(d.bytes.len() as i64));
                    }
                }
                pmark!(Taken, i);
                return r;
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        Self::recycle(&mut st, self.keep, v);
    }

    /// The candidate the window counts from: the block being delivered, or (the
    /// delivery-delay probe) the first one at or past it with no result yet
    fn admitted_from(&self, st: &State) -> usize {
        if self.delay.is_some() {
            st.frontier
        } else {
            st.base
        }
    }

    /// The frontier moved past every candidate at or past `base` that has its result
    fn advance(st: &mut State) {
        st.frontier = st.frontier.max(st.base);
        while st.results.get(st.frontier).is_some_and(|r| r.is_some()) {
            st.frontier += 1;
        }
    }

    /// A buffer kept for reuse, up to `keep` (one a window slot, or the seeded buffers);
    /// dropped beyond that
    fn recycle(st: &mut State, keep: usize, v: Vec<u8>) {
        if st.free.len() < keep {
            #[cfg(feature = "trace")]
            if stats::on() {
                stats::add(4, 1);
            }
            st.free.push(v);
        } else {
            #[cfg(feature = "trace")]
            if stats::on() {
                stats::add(5, 1);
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

/// Follow the chain of streams and blocks from the start of `data`, each block from the
/// pool, `sink` given each block's bytes in order
fn chain(data: &[u8], pool: &Pool, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut first = true;
    loop {
        // a stream header, or the input's end after a stream
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            return Ok(());
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(Fallback),
        };
        first = false;
        bit += 32;
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits {
                        return Err(Fallback);
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return Err(Fallback),
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Ok(i) = pool.cands.binary_search(&bit) else {
                        return Err(Fallback);
                    };
                    let Some(done) = pool.take(i) else {
                        return Err(Fallback);
                    };
                    if done.level != level {
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ done.crc;
                    sink(&done.bytes);
                    bit = done.end;
                    pool.give_back(done.bytes);
                }
                _ => return Err(Fallback),
            }
        }
    }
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
    pooled(
        data,
        threads,
        workers,
        WINDOW_PER_WORKER * workers.max(1),
        None,
        Vec::new(),
        &[],
        sink,
    )
}

/// `decode_pooled_with` with the pool's window given: candidates a worker may start past the
/// block being delivered, in all (at least one; `decode_pooled_with` uses four a worker). For
/// the admission-window probe (research/composition-probes/pool-admission-window/)
#[doc(hidden)]
pub fn decode_pooled_window(
    data: &[u8],
    threads: usize,
    workers: usize,
    window: usize,
    sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    pooled(data, threads, workers, window, None, Vec::new(), &[], sink)
}

/// The delivery-delay probe (research/composition-probes/pool-delivery-delay/): the pool with
/// its window given, each finished block delivered no sooner than `delay` after it was ready,
/// and workers admitted from the first candidate without a result rather than from the block
/// being delivered, so the delay lengthens how long finished blocks wait without throttling
/// the workers. `seed` is the workers' first buffers (the caller allocates and touches them
/// before its clock); as many buffers as it holds, or the window if more, are kept for reuse.
/// The output is exactly `decode_pooled_window`'s; with `delay` zero only the admission
/// differs
#[doc(hidden)]
pub fn decode_pooled_delay(
    data: &[u8],
    threads: usize,
    workers: usize,
    window: usize,
    delay: Duration,
    seed: Vec<Vec<u8>>,
    sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    pooled(data, threads, workers, window, Some(delay), seed, &[], sink)
}

/// The pool, with `extra` candidate bits beside the finder's (the tests' false magics)
#[allow(clippy::too_many_arguments)]
fn pooled(
    data: &[u8],
    threads: usize,
    workers: usize,
    window: usize,
    delay: Option<Duration>,
    seed: Vec<Vec<u8>>,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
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
        window: window.max(1),
        keep: window.max(1).max(seed.len()),
        delay,
        state: Mutex::new(State {
            results: (0..cands.len()).map(|_| None).collect(),
            base: 0,
            free: seed,
            frontier: 0,
        }),
        moved: Condvar::new(),
    };
    let k = Kernels::detect();
    let mut delivered = 0usize;
    let res = std::thread::scope(|s| {
        for w in 0..workers {
            std::thread::Builder::new()
                .name(format!("pool-{w}"))
                .spawn_scoped(s, || pool.worker(k))
                .expect("spawn a pool worker");
        }
        // (the workers stopped however the chain ends, a panic in it or the sink included)
        struct Halt<'p, 'a>(&'p Pool<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);
        chain(data, &pool, |b| {
            delivered += b.len();
            sink(b)
        })
    });
    match res {
        Ok(()) => Ok(()),
        Err(Fallback) => {
            let out = crate::decode_parallel(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(())
        }
    }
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
        // (every window the admission-window probe uses, scaled: one, one a worker, the
        // default four a worker, eight a worker)
        // and the delivery-delay probe's modes: production, the frontier admission without a
        // delay and with seeded buffers, and a delay with seeded buffers
        let delays = [None, Some(Duration::ZERO), Some(Duration::from_micros(300))];
        for ((t, window), delay) in [1usize, 2, 4]
            .into_iter()
            .flat_map(|t| [1, t, WINDOW_PER_WORKER * t, 8 * t].map(|w| (t, w)))
            .flat_map(|tw| delays.map(|d| (tw, d)))
        {
            let seed = || match delay {
                Some(_) => (0..3).map(|_| Vec::with_capacity(1 << 10)).collect(),
                None => Vec::new(),
            };
            let mut out = Vec::new();
            pooled(&enc, t + 1, t, window, delay, seed(), &extra, |b| {
                out.extend_from_slice(b)
            })
            .unwrap();
            assert_eq!(out, text, "threads {t} window {window} delay {delay:?}");
            let bad = &enc[..enc.len() - 7];
            let mut o = Vec::new();
            let got = pooled(
                bad,
                t + 1,
                t,
                window,
                delay,
                seed(),
                &extra[..extra.len() / 2],
                |b| o.extend_from_slice(b),
            );
            assert_eq!(
                got,
                crate::decode_parallel(bad, t + 1).map(|_| ()),
                "threads {t} window {window} delay {delay:?}"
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
}
