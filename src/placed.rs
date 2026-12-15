//! Research only (`pooled-division`, never default): the whole-block pool of `pooled.rs` with
//! direct placement (decoder-composition lead 0 P2, investigation
//! `decoder-composition--pool-direct-placement`, research/composition-probes/pool-direct-placement/).
//!
//! In `pooled.rs` a worker decodes each block into a buffer of its own and the finished buffer
//! waits, held, until the chain reaches it. Here no finished block is held in a buffer of its
//! own: a worker inverts the block into its reused scratch, plans the RLE1 (which gives the
//! block's decoded length without writing it), publishes that length, and once every earlier
//! candidate has published or failed it knows the block's final output offset (a prefix sum,
//! no second decode). It then undoes the RLE1 straight from its scratch into the block's final
//! place in a shared output ring, taking the CRC as it writes. The calling thread follows the
//! exact chain as `pooled.rs` does, checks that each block's offset is the number of bytes it
//! has delivered, and lends the placed bytes to `sink` in place (borrowed, one slice at a time:
//! the lending contract), then frees them for reuse.
//!
//! The ring is the output's only home: `ring` bytes in 64 KiB pages, each behind its own lock
//! (no unsafe code). A ring at least the output's size is the bulk `decode_into` cell (every
//! output line distinct); a small ring re-dirties its lines as the stream decoder's recycled
//! buffers do. A worker waits for the consumer before it overwrites bytes the consumer has not
//! finished with.
//!
//! Offsets are speculative and checked. A candidate's offset counts every earlier candidate
//! that decoded far enough to publish a length. A false candidate (a magic inside a payload)
//! that got that far, a CRC failure, a block longer than the ring or anything else the chain
//! does not accept as it stands hands the whole input to `decode_parallel`, as `pooled.rs`
//! does, so every error, and every byte on an accepted input, is exactly production's.
#![forbid(unsafe_code)]

pub mod contiguous;

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::pooled::{block_magics, header_level, read48};
use crate::rle::{self, Expand, Run};
use crate::{bwt, decode_inverted, Error, Inverted, Kernels, Scratch};

/// Blocks a worker may run ahead of the block being delivered, per worker (as `pooled.rs`)
pub const WINDOW_PER_WORKER: usize = 4;
/// The ring's page: the unit of locking, and of the CRC's tiles
pub const PAGE: usize = 64 << 10;

/// What a placed decode did: counts, and summed nanoseconds that workers spent waiting
#[derive(Clone, Copy, Debug, Default)]
pub struct PlacedStats {
    /// blocks placed (including any the chain did not reach)
    pub placed: u64,
    /// waiting for every earlier candidate's length (the offset)
    pub offset_wait_ns: u64,
    /// waiting for the consumer to free ring space
    pub ring_wait_ns: u64,
    /// waiting for the admission window
    pub window_wait_ns: u64,
    /// blocks left pending (their offset or ring space not there when planned)
    pub deferred: u64,
    /// placed bytes not yet consumed, at most (sampled as blocks are placed)
    pub max_unconsumed: u64,
    /// the chain did not accept the input as it stands: production decoded it
    pub fallback: bool,
}

/// A candidate's decoded length, as the offsets see it
#[derive(Clone, Copy, PartialEq, Eq)]
enum Len {
    Pending,
    /// not a block, or passed by the chain: it adds nothing
    Fail,
    Bytes(usize),
}

/// A placed candidate: the bit after it, the level it was read at, where its bytes are
struct Placed {
    end: u64,
    level: u32,
    off: usize,
    len: usize,
    crc: u32,
}

/// Where a pending block's inverted bytes are: one of the worker's buffers
#[derive(Clone, Copy)]
enum At {
    Pre(usize),
}

/// A block inverted and planned, its length published, not yet placed
#[derive(Clone, Copy)]
struct Pend {
    i: usize,
    end: u64,
    level: u32,
    stored: u32,
    len: usize,
    at: At,
}

/// A worker's own buffers, all reused from block to block
struct Worker {
    scratch: Scratch<bwt::OpenCells>,
    scan: ScanScratch,
    syms: Vec<u16>,
    /// `defer + 1` buffers of inverted bytes (a column-route block's swapped in), and the
    /// runs found in each
    pre: Vec<Vec<u8>>,
    runs: Vec<Vec<Run>>,
    /// blocks planned and published, not yet placed, oldest first
    pending: VecDeque<Pend>,
    mine: PlacedStats,
}

impl Worker {
    fn runs_of(&self, at: At) -> usize {
        let At::Pre(x) = at;
        x
    }

    fn bytes(&self, at: At) -> &[u8] {
        let At::Pre(x) = at;
        &self.pre[x]
    }
}

struct State {
    /// each candidate's result, once placed (`None` inside: not placed, for any reason)
    results: Vec<Option<Option<Placed>>>,
    lens: Vec<Len>,
    /// `offs[i]` is candidate `i`'s output offset once `frontier >= i`
    offs: Vec<usize>,
    frontier: usize,
    front_off: usize,
    /// the candidate the chain waits for
    base: usize,
    /// output bytes the consumer has finished with (the ring below them is free)
    consumed: usize,
    stats: PlacedStats,
}

impl State {
    /// Move the frontier over every resolved candidate
    fn advance(&mut self) {
        let n = self.lens.len();
        loop {
            if self.frontier < n {
                self.offs[self.frontier] = self.front_off;
            }
            match self.lens.get(self.frontier) {
                Some(Len::Bytes(l)) => self.front_off += l,
                Some(Len::Fail) => {}
                _ => return,
            }
            self.frontier += 1;
        }
    }

    /// Resolve candidate `i`'s length, unless the chain already has
    fn resolve(&mut self, i: usize, len: Len) -> bool {
        if self.lens[i] != Len::Pending {
            return false;
        }
        self.lens[i] = len;
        self.advance();
        true
    }
}

/// The output ring: `pages.len()` pages of `PAGE` bytes, output byte `p` at page
/// `(p / PAGE) % pages.len()`, offset `p % PAGE`
struct Ring {
    pages: Vec<Mutex<Vec<u8>>>,
}

impl Ring {
    fn new(bytes: usize) -> Self {
        let n = bytes.div_ceil(PAGE).max(1);
        Ring {
            pages: (0..n).map(|_| Mutex::new(Vec::new())).collect(),
        }
    }

    fn capacity(&self) -> usize {
        self.pages.len() * PAGE
    }

    /// Output bytes `off..off + len` as pieces within pages: (page, offset in it, length)
    fn pieces(&self, off: usize, len: usize) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        let end = off + len;
        let mut p = off;
        std::iter::from_fn(move || {
            if p >= end {
                return None;
            }
            let at = p % PAGE;
            let m = (PAGE - at).min(end - p);
            let page = (p / PAGE) % self.pages.len();
            p += m;
            Some((page, at, m))
        })
    }

    fn page(&self, i: usize) -> MutexGuard<'_, Vec<u8>> {
        let mut g = self.pages[i].lock().unwrap_or_else(|e| e.into_inner());
        if g.len() < PAGE {
            // (first touch: the page's faults are the placement's)
            g.resize(PAGE, 0);
        }
        g
    }
}

struct Pool<'a> {
    data: &'a [u8],
    cands: &'a [u64],
    levels: &'a [u32],
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    /// the most run-route blocks a worker leaves pending (planned, published, not yet
    /// placed) while it goes on to its next block; 0 places each block as soon as it is
    /// planned, waiting for its offset
    defer: usize,
    ring: Ring,
    state: Mutex<State>,
    /// anything moved: a length, a result, the base, the consumer, a stop
    moved: Condvar,
}

impl Pool<'_> {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    fn worker(&self, k: Kernels) {
        let d = self.defer;
        let mut w = Worker {
            scratch: Scratch::default(),
            scan: ScanScratch::default(),
            syms: Vec::new(),
            pre: (0..=d).map(|_| Vec::new()).collect(),
            runs: (0..=d).map(|_| Vec::new()).collect(),
            pending: VecDeque::with_capacity(d + 1),
            mine: PlacedStats::default(),
        };
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.cands.len() || self.stopped() {
                break;
            }
            let admitted = {
                let st = self.lock();
                i < st.base + self.window || self.stopped()
            };
            if !admitted {
                // (never wait for the window holding a block the chain may be waiting for)
                self.flush_all(&mut w, k);
                let mut st = self.lock();
                let t = Instant::now();
                while i >= st.base + self.window && !self.stopped() {
                    st = self.moved.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                w.mine.window_wait_ns += t.elapsed().as_nanos() as u64;
            }
            if self.stopped() {
                break;
            }
            if i < self.lock().base {
                continue; // (the chain has passed it: a magic inside a block's payload)
            }
            let res = catch_unwind(AssertUnwindSafe(|| self.decode(&mut w, i, k)));
            if res.is_err() {
                w.scratch = Scratch::default();
                w.scan = ScanScratch::default();
                // (blocks left pending are given up: the chain falls back at the first)
                for p in std::mem::take(&mut w.pending) {
                    self.finish(p.i, None);
                }
            }
            // (a candidate that failed before its length was known adds nothing)
            let mut st = self.lock();
            if st.resolve(i, Len::Fail) && i >= st.base {
                st.results[i] = Some(None);
            }
            drop(st);
            self.moved.notify_all();
        }
        self.flush_all(&mut w, k);
        let mut st = self.lock();
        let s = &mut st.stats;
        let mine = w.mine;
        s.placed += mine.placed;
        s.offset_wait_ns += mine.offset_wait_ns;
        s.ring_wait_ns += mine.ring_wait_ns;
        s.window_wait_ns += mine.window_wait_ns;
        s.deferred += mine.deferred;
        s.max_unconsumed = s.max_unconsumed.max(mine.max_unconsumed);
    }

    /// Candidate `i` read, inverted and planned, its length published, and placed at once
    /// (`defer` 0) or left pending until its offset is known
    fn decode(&self, w: &mut Worker, i: usize, k: Kernels) {
        let (bit, level) = (self.cands[i], self.levels[i]);
        let mut br = Bits::at(self.data, bit);
        let item =
            block::read_item_with_scratch(&mut br, level, std::mem::take(&mut w.syms), &mut w.scan);
        let mut b = match item {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return,
            Err((_, s)) => {
                w.syms = s;
                return;
            }
        };
        if br.overran() {
            w.syms = std::mem::take(&mut b.syms);
            return;
        }
        // pending blocks placed where their offsets are known; with the queue full, the
        // oldest placed whatever the wait
        self.flush_ready(w, k);
        while w.pending.len() >= self.defer.max(1) {
            self.flush_front(w, k, true);
        }
        let x = (0..w.pre.len())
            .find(|&x| {
                !w.pending
                    .iter()
                    .any(|p| matches!(p.at, At::Pre(y) if y == x))
            })
            .expect("a free buffer: at most `defer` pending");
        let end = br.bit_pos();
        let stored = b.crc;
        let inverted = decode_inverted(&mut b, k, &mut w.scratch, &mut w.pre[x]);
        w.syms = std::mem::take(&mut b.syms);
        let Ok(inverted) = inverted else {
            return;
        };
        // (a column-route block's bytes swapped into the free buffer, its old allocation
        // taking their place in the scratch: nothing copied, and the MTF stage can overwrite
        // its buffers while the block is pending)
        match inverted {
            Inverted::Pre => {}
            Inverted::Ll => std::mem::swap(&mut w.scratch.ll, &mut w.pre[x]),
            Inverted::Rle => std::mem::swap(&mut w.scratch.rle, &mut w.pre[x]),
        }
        let at = At::Pre(x);
        let r = w.runs_of(at);
        let mut runs = std::mem::take(&mut w.runs[r]);
        let len = rle::plan(w.bytes(at), &mut runs, k);
        w.runs[r] = runs;
        let Ok(len) = len else {
            return;
        };
        {
            let mut st = self.lock();
            if !st.resolve(i, Len::Bytes(len)) {
                return; // (the chain passed it meanwhile)
            }
        }
        self.moved.notify_all();
        w.pending.push_back(Pend {
            i,
            end,
            level,
            stored,
            len,
            at,
        });
        if self.defer == 0 {
            self.flush_all(w, k);
        } else {
            self.flush_ready(w, k);
            w.mine.deferred += w.pending.iter().any(|p| p.i == i) as u64;
        }
    }

    fn flush_all(&self, w: &mut Worker, k: Kernels) {
        while !w.pending.is_empty() {
            self.flush_front(w, k, true);
        }
    }

    /// Pending blocks placed, oldest first, while their offsets and ring space are there
    fn flush_ready(&self, w: &mut Worker, k: Kernels) {
        while !w.pending.is_empty() && self.flush_front(w, k, false) {}
    }

    /// The oldest pending block placed (or given up), waiting for its offset and ring space
    /// if `wait`; false if it was left pending
    fn flush_front(&self, w: &mut Worker, k: Kernels, wait: bool) -> bool {
        let Some(&p) = w.pending.front() else {
            return false;
        };
        let off = {
            let mut st = self.lock();
            let room = |st: &State, off: usize| st.consumed + self.ring.capacity() >= off + p.len;
            let fits = p.len <= self.ring.capacity();
            if !wait && (st.frontier < p.i || (fits && !room(&st, st.offs[p.i]))) {
                return false;
            }
            let t = Instant::now();
            let mut waited = false;
            while st.frontier < p.i && !self.stopped() {
                waited = true;
                st = self.moved.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            if waited {
                w.mine.offset_wait_ns += t.elapsed().as_nanos() as u64;
            }
            let off = st.offs[p.i];
            // ring space: the consumer done with the bytes this block overwrites
            let t = Instant::now();
            let mut waited = false;
            while fits && !room(&st, off) && !self.stopped() {
                waited = true;
                st = self.moved.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            if waited {
                w.mine.ring_wait_ns += t.elapsed().as_nanos() as u64;
            }
            w.pending.pop_front();
            if self.stopped() {
                return true;
            }
            if !fits || off < st.consumed {
                drop(st);
                self.finish(p.i, None);
                return true;
            }
            w.mine.max_unconsumed = w
                .mine
                .max_unconsumed
                .max((off + p.len - st.consumed) as u64);
            off
        };
        // straight into the ring, the CRC taken a piece at a time as it is written
        let r = w.runs_of(p.at);
        let mut exp = Expand::new(w.bytes(p.at), &w.runs[r]);
        let mut s = !0u32;
        let mut whole = true;
        for (page, at, m) in self.ring.pieces(off, p.len) {
            let mut g = self.ring.page(page);
            let dst = &mut g[at..at + m];
            if !exp.fill_next(dst) {
                whole = false;
                break;
            }
            s = crate::crc::update_with(s, dst, k);
        }
        let crc = !s;
        if !whole || crc != p.stored {
            self.finish(p.i, None);
            return true;
        }
        w.mine.placed += 1;
        self.finish(
            p.i,
            Some(Placed {
                end: p.end,
                level: p.level,
                off,
                len: p.len,
                crc,
            }),
        );
        true
    }

    /// Candidate `i`'s result, for the chain
    fn finish(&self, i: usize, r: Option<Placed>) {
        let mut st = self.lock();
        if i >= st.base {
            st.results[i] = Some(r);
        }
        drop(st);
        self.moved.notify_all();
    }

    /// The placed candidate `i`, once it is there; the candidates the chain passed resolved
    /// as adding nothing
    fn take(&self, i: usize) -> Option<Placed> {
        let mut st = self.lock();
        if st.base != i {
            for j in st.base..i {
                st.resolve(j, Len::Fail);
                st.results[j] = None;
            }
            st.base = i;
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.moved.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Lend output bytes `off..off + len` to `sink` in place, then free them
    fn lend(&self, off: usize, len: usize, sink: &mut impl FnMut(&[u8])) {
        for (page, at, m) in self.ring.pieces(off, len) {
            let g = self.ring.page(page);
            sink(&g[at..at + m]);
        }
        let mut st = self.lock();
        st.consumed = off + len;
        drop(st);
        self.moved.notify_all();
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.moved.notify_all();
    }
}

/// Why the chain gave up: production then decodes the input itself
struct Fallback;

/// Follow the chain of streams and blocks from the start of `data`, each block lent from the
/// ring at the offset the chain expects, `sink` given each block's bytes in order
fn chain(data: &[u8], pool: &Pool, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut first = true;
    let mut delivered = 0usize;
    loop {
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
                    let Some(p) = pool.take(i) else {
                        return Err(Fallback);
                    };
                    if p.level != level || p.off != delivered {
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ p.crc;
                    pool.lend(p.off, p.len, &mut sink);
                    delivered += p.len;
                    bit = p.end;
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// `data` decoded by the placed pool: `workers` workers (at least one) beside the calling
/// thread, a `ring`-byte output ring (rounded up to whole pages), each block's bytes lent to
/// `sink` in order, in pieces of at most a page; `defer` as `Pool::defer` (2 here).
/// On anything the chain does not accept,
/// `data` is decoded by `decode_parallel(data, threads)` instead, and `sink` is given the
/// bytes it hasn't had yet (or the error is production's).
#[doc(hidden)]
pub fn decode_placed_with(
    data: &[u8],
    threads: usize,
    workers: usize,
    ring: usize,
    defer: usize,
    sink: impl FnMut(&[u8]),
) -> Result<PlacedStats, Error> {
    placed(data, threads, workers, ring, defer, &[], sink)
}

/// The placed pool, with `extra` candidate bits beside the finder's (the tests' false magics)
fn placed(
    data: &[u8],
    threads: usize,
    workers: usize,
    ring: usize,
    defer: usize,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<PlacedStats, Error> {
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
    let n = cands.len();
    let pool = Pool {
        data,
        cands: &cands,
        levels: &levels,
        next: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        window: WINDOW_PER_WORKER * workers,
        defer,
        ring: Ring::new(ring),
        state: Mutex::new(State {
            results: (0..n).map(|_| None).collect(),
            lens: vec![Len::Pending; n],
            offs: vec![0; n],
            frontier: 0,
            front_off: 0,
            base: 0,
            consumed: 0,
            stats: PlacedStats::default(),
        }),
        moved: Condvar::new(),
    };
    let k = Kernels::detect();
    let mut delivered = 0usize;
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(move || pool_ref.worker(k));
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
    let mut stats = pool.lock().stats;
    match res {
        Ok(()) => Ok(stats),
        Err(Fallback) => {
            stats.fallback = true;
            let out = crate::decode_parallel(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(stats)
        }
    }
}

/// `decode_placed_with`, its bytes collected: exactly `decode_parallel(data, threads)`'s
#[doc(hidden)]
pub fn decode_placed(data: &[u8], threads: usize, ring: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    decode_placed_with(
        data,
        threads,
        threads.saturating_sub(1).max(1),
        ring,
        2,
        |b| out.extend_from_slice(b),
    )?;
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn bzip2(text: &[u8], level: &str) -> Vec<u8> {
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", level])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = text.to_vec();
        // (stdin written from its own thread: bzip2's output must be read meanwhile)
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let enc = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        enc
    }

    pub(crate) fn text(n: u32) -> Vec<u8> {
        (0..n)
            .flat_map(|i| {
                format!("{} {}\n", i % 977, i.wrapping_mul(2_654_435_761) % 13).into_bytes()
            })
            .collect()
    }

    fn run(
        enc: &[u8],
        workers: usize,
        ring: usize,
        defer: usize,
        extra: &[u64],
    ) -> (Vec<u8>, PlacedStats) {
        let mut out = Vec::new();
        let mut biggest = 0;
        let stats = placed(enc, workers + 1, workers, ring, defer, extra, |b| {
            biggest = biggest.max(b.len());
            out.extend_from_slice(b)
        })
        .unwrap();
        assert!(stats.fallback || biggest <= PAGE, "lent piece over a page");
        (out, stats)
    }

    /// Placed bytes equal production's at every worker count and ring size, the ring smaller
    /// than the output included (so its pages are reused), with no fallback
    #[test]
    fn placed_is_exact() {
        let text = text(400_000);
        let enc = bzip2(&text, "-1");
        for workers in [1, 2, 4] {
            for ring in [1 << 20, 3 * PAGE / 2 + (100 << 10) * 4, 64 << 20] {
                for defer in 0..=2 {
                    let (out, stats) = run(&enc, workers, ring, defer, &[]);
                    let at = format!("workers {workers} ring {ring} defer {defer}");
                    assert_eq!(out, text, "{at}");
                    assert!(!stats.fallback, "{at}");
                    assert!(defer > 0 || stats.deferred == 0, "{at}");
                }
            }
        }
    }

    /// Runs (RLE1 at its longest, a block of one byte) and several streams concatenated
    #[test]
    fn runs_and_streams() {
        let mut text = vec![b'a'; 300_000];
        text.extend(std::iter::repeat_n(b'b', 7));
        text.extend(super::tests::text(20_000));
        let mut enc = bzip2(&text, "-1");
        let second = super::tests::text(50_000);
        enc.extend(bzip2(&second, "-2"));
        let mut want = text.clone();
        want.extend(&second);
        for workers in [1, 3] {
            for defer in 0..=2 {
                let (out, stats) = run(&enc, workers, 64 << 20, defer, &[]);
                assert_eq!(out, want, "workers {workers} defer {defer}");
                assert!(!stats.fallback);
            }
        }
        // a block longer than the ring: production's bytes through the fallback
        for defer in 0..=2 {
            let (out, stats) = run(&enc, 2, PAGE, defer, &[]);
            assert_eq!(out, want);
            assert!(stats.fallback);
        }
    }

    /// False candidates everywhere (every 97th bit, as magics inside payloads would be): the
    /// output and errors stay production's
    #[test]
    fn false_candidates_stay_exact() {
        let text = text(400_000);
        let enc = bzip2(&text, "-1");
        let extra: Vec<u64> = (0..enc.len() as u64 * 8).step_by(97).collect();
        for (workers, defer) in [1, 2, 4]
            .into_iter()
            .flat_map(|w| (0..=2).map(move |d| (w, d)))
        {
            let (out, _) = run(&enc, workers, 4 << 20, defer, &extra);
            assert_eq!(out, text, "workers {workers} defer {defer}");
            let bad = &enc[..enc.len() - 7];
            let mut o = Vec::new();
            let got = placed(
                bad,
                workers + 1,
                workers,
                4 << 20,
                defer,
                &extra[..extra.len() / 2],
                |b| o.extend_from_slice(b),
            )
            .map(|_| ());
            assert_eq!(
                got,
                crate::decode_parallel(bad, workers + 1).map(|_| ()),
                "workers {workers}"
            );
        }
    }

    /// Corrupted inputs: the placed pool's result is production's, byte for byte or error
    #[test]
    fn corruption_is_productions() {
        let text = text(200_000);
        let enc = bzip2(&text, "-1");
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        for round in 0..60usize {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let mut bad = enc.clone();
            let at = (rng as usize) % bad.len();
            bad[at] ^= 1 << ((rng >> 32) % 8);
            let mut o = Vec::new();
            let got = placed(&bad, 3, 2, 2 << 20, round % 3, &[], |b| {
                o.extend_from_slice(b)
            })
            .map(|_| o);
            assert_eq!(got, crate::decode_parallel(&bad, 3), "flip at {at}");
        }
    }

    /// The expander against `unrle` on runs of every count, at piece boundaries everywhere
    #[test]
    fn expand_matches_unrle() {
        let mut rle = Vec::new();
        for c in 0..=255u8 {
            rle.extend_from_slice(&[c, c, c, c, c]);
            rle.extend_from_slice(b"xy");
        }
        rle.extend_from_slice(b"tail");
        let k = Kernels::detect();
        let mut want = Vec::new();
        rle::unrle(&rle, &mut want, k).unwrap();
        let mut runs = Vec::new();
        assert_eq!(rle::plan(&rle, &mut runs, k).unwrap(), want.len());
        for piece in [1, 2, 3, 7, 64, 259, 4096] {
            let mut exp = Expand::new(&rle, &runs);
            let mut got = vec![0u8; want.len()];
            for c in got.chunks_mut(piece) {
                assert!(exp.fill_next(c));
            }
            assert_eq!(got, want, "piece {piece}");
            assert!(!exp.fill_next(&mut [0u8; 1]), "output ends");
        }
    }
}
