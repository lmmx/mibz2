//! The whole-block pool over any `Read` (`BzReader::parallel` where `parallel::stream_pool_plan`
//! holds), without the serial Huffman scanner that the stream decoder puts in front of its workers.
//!
//! Three owners, one direction of flow:
//!
//! - **The feeder** (one thread, as production's `mibz2-read`) reads the source and looks for
//!   block magics in the bytes it has just read. It cuts the input into `Segment`s at block
//!   magics: a segment's bytes after its last magic are copied to the front of the next one, so
//!   every candidate block but the last lies whole in its segment and no worker meets a seam.
//! - **The workers** read and decode whole candidate blocks out of their segment, speculatively
//!   (a magic can occur inside a block's payload), with production's kernels.
//! - **The caller** owns the only state that is serial by the format: where the next block
//!   starts and each stream's combined CRC. It is production's own `Scanner`, which steps over a
//!   block whose decode is at hand (`accept`) and otherwise reads that one block itself (`next_compact`).
//!   A candidate is only ever a cache of the chain's next answer. So a missing or refused one costs
//!   one block's decode, not a fallback decoder, and every error is raised by production's code
//!   at production's place. While the next block is being decoded the caller decodes another.
//!
//! A block the open kernel refuses is inverted by a walk over a table, and ten of those at once
//! cost more on a shared cache than the stream decoder's six. Headers tell such blocks apart
//! (predict.rs), so the feeder looks at them. Where the first blocks are such, the source goes back, with
//! the bytes read, to the stream decoder's own reader. Where a run of them starts later, the
//! chain passes to a stream decoder that reads on from the same feeder. It never passes back.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use super::par_fused::{decode_candidate, Decoder, Done};
use super::predict;
use crate::parallel::{StreamDecoder, SLOTS_PER_THREAD};
use crate::pooled::{find_blocks, header_level, last_probe};
use crate::read::Par;
use crate::stream::{CompactEvent, Scanner, Source};
use crate::{decode_owned, Error, ErrorKind, Kernels};

/// Source bytes a segment adds (production's reader takes 4 MiB at a time)
const CHUNK: usize = 1 << 20;
/// Blocks that may be started ahead of the one being delivered, per decoding thread
const WINDOW_PER_CORE: usize = 4;
/// Compressed bytes held past which the feeder waits, while it has blocks to hand out
const HELD_CAP: usize = 8 << 20;
/// Decoded bytes waiting past which only the blocks nearest the chain are started
const READY_CAP: usize = 32 << 20;
/// The most candidates taken from one segment: hostile input can hold a magic every 6 bytes.
/// (The chain reads for itself the blocks past them.)
const MAX_SEGMENT_CANDIDATES: usize = 1 << 16;
/// Past this a segment is published whole though its last block may be cut (`stream.rs`'s
/// `MAX_ITEM`)
const MAX_SEGMENT: usize = 64 << 20;
/// The bytes kept for a magic across a cut where no candidate names the place to keep from
const TAIL: usize = 64;
/// The blocks in a row whose headers say they walk, for the stream decoder to take over at the
/// first. It costs the pool's threads their work for about a block's decode, so a few are left to the pool.
const RUN: usize = 16;
/// Output buffers kept: production's `POOLED_FROM`, and `par_fused`'s ceiling
const POOLED: std::ops::RangeInclusive<usize> = (64 << 10)..=(4 << 20);

struct Segment {
    /// the source offset of `bytes[0]` (a multiple of 4)
    base: u64,
    /// (its length is the buffer's: `len` of it are input)
    bytes: Vec<u8>,
    len: usize,
    /// the source ends with this segment
    last: bool,
}

impl Segment {
    fn end(&self) -> u64 {
        self.base + self.len as u64
    }
    fn data(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

enum Slot {
    Open,
    Claimed,
    Ready(Option<Done>),
}

struct Cand {
    bit: u64,
    level: u32,
    /// its header says it will be inverted by a table walk (predict.rs)
    walks: bool,
    seg: Arc<Segment>,
    slot: Slot,
}

/// What a run did (for the harness and the tests)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub blocks: u64,
    /// blocks the caller decoded because the pool had no usable result
    pub repaired: u64,
    pub caller_decoded: u64,
    pub segments: u64,
    /// bytes copied from one segment's end to the next one's start
    pub carried: u64,
    pub candidates: u64,
    pub fresh_out: u64,
    /// blocks delivered before the stream decoder took over, if it did
    pub handed_over: Option<u64>,
}

struct State {
    segs: VecDeque<Arc<Segment>>,
    held: usize,
    cands: VecDeque<Cand>,
    /// the number of `cands[0]`, and the next to start
    first: u64,
    next: u64,
    /// every candidate before this bit is, or was, in `cands`
    known: u64,
    /// the source offset the chain needs bytes up to
    want: u64,
    eof: bool,
    source_error: Option<io::Error>,
    source_failed: bool,
    /// the source and the bytes read of it, where the stream decoder's own reader is to have it all
    back: Option<Box<dyn Read + Send>>,
    ready_bytes: usize,
    free_out: Vec<Vec<u8>>,
    free_in: Vec<Vec<u8>>,
    caller_waits: bool,
    workers_waiting: usize,
    /// spawned by the feeder, once it knows that blocks are theirs to decode
    workers: Vec<JoinHandle<()>>,
    feeder_waits: bool,
    /// no more blocks are started: the stream decoder takes over at the first one not begun
    closing: bool,
    /// it has: the feeder only reads, and the workers end
    passing: bool,
    stats: Stats,
}

struct Shared {
    /// `CHUNK` (the tests put a seam anywhere)
    chunk: usize,
    /// (tests) a false candidate every so many bits, as magics inside payloads would be
    #[cfg(test)]
    lie_every: Option<u64>,
    window: usize,
    floor: usize,
    /// the threads of the stream decoder that takes over where every block walks, if one does
    hand_over: Option<usize>,
    stop: AtomicBool,
    state: Mutex<State>,
    caller_cv: Condvar,
    work_cv: Condvar,
    feed_cv: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
        self.feed_cv.notify_all();
    }

    fn feeder_full(&self, st: &State) -> bool {
        if st.passing {
            return st.held >= HELD_CAP && st.want <= st.segs.back().map_or(0, |s| s.end());
        }
        st.want <= st.segs.back().map_or(0, |s| s.end())
            && (st.cands.len() >= 2 * self.window
                || (st.held >= HELD_CAP && st.cands.len() > self.floor))
    }

    fn claim(&self, st: &mut State) -> Option<(u64, u64, u32, Arc<Segment>)> {
        let ahead = (st.next - st.first) as usize;
        if st.closing || self.closes(st, ahead) {
            st.closing = true;
            if st.caller_waits {
                self.caller_cv.notify_one();
            }
            return None;
        }
        if ahead >= self.window.min(st.cands.len())
            || (ahead >= self.floor && st.ready_bytes >= READY_CAP)
        {
            return None;
        }
        let (n, c) = (st.next, &mut st.cands[ahead]);
        c.slot = Slot::Claimed;
        st.next += 1;
        Some((n, c.bit, c.level, c.seg.clone()))
    }

    /// Whether the stream decoder is to take over at the `ahead`th candidate, the next to start:
    /// it and the `RUN - 1` after it have the headers of blocks that walk. (Told before any of them is
    /// started, so that none is decoded twice.)
    fn closes(&self, st: &State, ahead: usize) -> bool {
        // (the feeder waits once two windows are known)
        let run = RUN.min(self.window);
        self.hand_over.is_some()
            && st.cands.len() >= ahead + run
            && st.cands.range(ahead..ahead + run).all(|c| c.walks)
    }

    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < *POOLED.start() {
            return Vec::new();
        }
        let mut st = self.lock();
        let v = st.free_out.pop();
        st.stats.fresh_out += u64::from(v.is_none());
        drop(st);
        let mut v = v.unwrap_or_default();
        if v.capacity() < n + 16 {
            v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
        }
        v
    }

    fn recycle(&self, st: &mut State, v: Vec<u8>) {
        if v.len() >= *POOLED.start()
            && POOLED.contains(&v.capacity())
            && st.free_out.len() < self.window
        {
            st.free_out.push(v);
        }
    }

    fn decode(&self, dec: &mut Decoder, k: Kernels, job: (u64, u64, u32, Arc<Segment>)) {
        let (n, bit, level, seg) = job;
        let res = decode_candidate(seg.data(), bit - seg.base * 8, level, k, dec, |n| {
            self.take_buf(n)
        })
        .map(|mut d| {
            d.end += seg.base * 8;
            d
        });
        drop(seg);
        let mut st = self.lock();
        let Some(at) = n.checked_sub(st.first) else {
            // (the chain passed it: a magic inside a block)
            if let Some(d) = res {
                self.recycle(&mut st, d.bytes);
            }
            return;
        };
        st.ready_bytes += res.as_ref().map_or(0, |d| d.bytes.len());
        st.cands[at as usize].slot = Slot::Ready(res);
        let wake = at == 0 && st.caller_waits;
        drop(st);
        if wake {
            self.caller_cv.notify_one();
        }
    }

    fn worker(&self, k: Kernels) {
        let mut dec = Decoder::default();
        let mut st = self.lock();
        loop {
            if self.stop.load(Ordering::Acquire) || st.passing {
                return;
            }
            if let Some(job) = self.claim(&mut st) {
                drop(st);
                self.decode(&mut dec, k, job);
                st = self.lock();
            } else if st.eof && st.next == st.first + st.cands.len() as u64 {
                return;
            } else {
                st.workers_waiting += 1;
                st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                st.workers_waiting -= 1;
            }
        }
    }

    /// Read `r` to its end, or its error, or the decode's
    fn feed(self: &Arc<Self>, mut r: impl Read + Send + 'static, workers: usize, k: Kernels) {
        let mut buf: Vec<u8> = Vec::new();
        let (mut base, mut len, mut scanned) = (0u64, 0usize, 0usize);
        // the segment's candidates (absolute bits), the last of them perhaps cut
        let mut found: Vec<(u64, u32)> = Vec::new();
        let mut fresh: Vec<u64> = Vec::new();
        let mut level = 9;
        let (mut first, mut told) = (true, self.hand_over.is_none());
        let mut filled = false;
        let chunk = self.chunk;
        loop {
            {
                let mut st = self.lock();
                while !self.stop.load(Ordering::Acquire) && self.feeder_full(&st) {
                    st.feeder_waits = true;
                    st = self.feed_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                st.feeder_waits = false;
            }
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            if buf.is_empty() {
                // (allocator-zeroed: a short input touches only its pages)
                buf = vec![0; chunk + chunk / 4];
            }
            if buf.len() < len + chunk {
                buf.resize(len + chunk, 0);
            }
            // (until the verdict, the head alone: an input given back is read again from here, so more
            // would delay it by the time to read and copy it)
            let ask = if told {
                chunk
            } else {
                chunk.min(predict::HEAD)
            };
            let n = match catch_unwind(AssertUnwindSafe(|| {
                // (nothing after a whole chunk may be a pause, as within one: ask again)
                match crate::read::read_full(&mut r, &mut buf[len..len + ask]) {
                    Ok(0) if filled => crate::read::read_full(&mut r, &mut buf[len..len + ask]),
                    n => n,
                }
            })) {
                Ok(Ok(n)) => n,
                Ok(Err(e)) => return self.source_failed(e),
                Err(_) => {
                    return self.source_failed(io::Error::other("the input's reader panicked"))
                }
            };
            len += n;
            // (a source that gives nothing once may give more, and what it gave is not kept waiting)
            let last = n == 0;
            filled = n == ask;
            if !told {
                if len < predict::HEAD && !last {
                    continue;
                }
                told = true;
                if !predict::suits_pool(&buf[..len.min(predict::HEAD)]) {
                    buf.truncate(len);
                    let mut st = self.lock();
                    st.stats.handed_over = Some(0);
                    st.back = Some(Box::new(io::Cursor::new(buf).chain(r)));
                    drop(st);
                    self.caller_cv.notify_all();
                    return;
                }
                if !last {
                    continue;
                }
            }
            let passing = self.lock().passing;
            if passing {
                found.clear();
            }
            let to = last_probe(len);
            if to > scanned && !passing {
                fresh.clear();
                find_blocks(&buf[..len], scanned, to, &mut fresh);
                #[cfg(test)]
                if let Some(every) = self.lie_every {
                    let (a, b) = (scanned as u64 * 8, to as u64 * 8 - 32);
                    fresh.extend((a..b).filter(|x| (base * 8 + x) % every == 0));
                    fresh.sort_unstable();
                    fresh.dedup();
                }
                scanned = to;
                for &b in &fresh {
                    if let Some(l) = header_level(&buf[..len], b) {
                        level = l;
                    }
                    found.push((base * 8 + b, level));
                }
            }
            let whole = n < chunk || passing || len >= MAX_SEGMENT;
            if found.len() < 2 && !whole {
                // (no block is whole yet: read on, unless this is what the chain asked for.
                // It doubles what it asks for, so what is published twice stays bounded)
                let st = self.lock();
                let shown = st.segs.back().map_or(0, |s| s.end());
                if st.want <= shown || base + (len as u64) < st.want {
                    continue;
                }
            }
            let cut = if whole { None } else { found.pop() };
            // the bytes the next segment starts with: from the block cut, or enough for a magic
            let from = match cut {
                Some((bit, _)) => (bit / 8 - base) as usize & !3,
                None => len.saturating_sub(TAIL) & !3,
            };
            let mut next = if last {
                Vec::new()
            } else {
                self.lock().free_in.pop().unwrap_or_default()
            };
            let carry = len - from;
            if !last {
                if next.len() < carry + chunk {
                    next = vec![0; carry + chunk + chunk / 4];
                }
                next[..carry].copy_from_slice(&buf[from..len]);
            }
            let seg = Arc::new(Segment {
                base,
                bytes: std::mem::replace(&mut buf, next),
                len,
                last,
            });
            let known = match cut {
                Some((bit, _)) => bit,
                None => (base + scanned as u64) * 8,
            };
            found.truncate(MAX_SEGMENT_CANDIDATES);
            let walks: Vec<bool> = match self.hand_over {
                Some(_) => found
                    .iter()
                    .map(|&(b, l)| predict::suits(seg.data(), b - base * 8, l) != Some(true))
                    .collect(),
                None => vec![false; found.len()],
            };
            let mut st = self.lock();
            if first && !self.stop.load(Ordering::Acquire) {
                // (one that can't be spawned is one fewer: the caller decodes whatever is left)
                st.workers = (0..workers)
                    .map_while(|_| {
                        let s = self.clone();
                        std::thread::Builder::new()
                            .name("mibz2-block".into())
                            .spawn(move || s.worker(k))
                            .ok()
                    })
                    .collect();
            }
            first = false;
            st.stats.segments += 1;
            st.stats.candidates += found.len() as u64;
            st.stats.carried += if last { 0 } else { carry as u64 };
            st.held += seg.len;
            if st.passing {
                found.clear();
            }
            for ((bit, level), walks) in found.drain(..).zip(walks) {
                st.cands.push_back(Cand {
                    bit,
                    level,
                    walks,
                    seg: seg.clone(),
                    slot: Slot::Open,
                });
            }
            st.segs.push_back(seg);
            st.known = known;
            st.eof = last;
            let (caller, workers) = (st.caller_waits, st.workers_waiting > 0);
            drop(st);
            if caller {
                self.caller_cv.notify_one();
            }
            if workers {
                self.work_cv.notify_all();
            }
            if last {
                return;
            }
            found.extend(cut);
            (base, len, scanned) = (base + from as u64, carry, scanned.saturating_sub(from));
        }
    }

    fn source_failed(&self, e: io::Error) {
        let mut st = self.lock();
        st.source_error = Some(e);
        st.source_failed = true;
        drop(st);
        self.caller_cv.notify_all();
    }
}

/// The chain's input: the segments, one after another, as one stream of bytes
pub(crate) struct Segments {
    shared: Arc<Shared>,
    cur: Option<Arc<Segment>>,
    /// bytes asked for across a segment's end
    across: Vec<u8>,
    /// for the stream decoder's scanner, which reads every byte in order: `across` as one window
    /// that each segment is appended to once
    window: Option<Window>,
}

struct Window {
    /// the source offset of `across[0]`
    base: u64,
    released: u64,
    last: bool,
}

impl Segments {
    fn in_window(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let w = self.window.as_mut().expect("the caller's");
        let end = |w: &Window, b: &[u8]| w.base + b.len() as u64;
        while !w.last && end(w, &self.across) < from + want as u64 {
            let at = end(w, &self.across);
            let mut st = self.shared.lock();
            let seg = loop {
                while st.segs.len() > 1 && st.segs[0].end() <= at {
                    let s = st.segs.pop_front().expect("two at least");
                    st.held -= s.len;
                    if let Some(s) = Arc::into_inner(s) {
                        if st.free_in.len() < 2 && s.bytes.len() <= 4 * self.shared.chunk {
                            st.free_in.push(s.bytes);
                        }
                    }
                }
                match st
                    .segs
                    .iter()
                    .find(|s| s.base <= at && (at < s.end() || s.last))
                {
                    Some(s) => break s.clone(),
                    None if self.shared.stop.load(Ordering::Acquire) => {
                        return Err(ErrorKind::Cancelled)
                    }
                    None if st.source_failed => {
                        return Err(match &st.source_error {
                            Some(e) => ErrorKind::Io(e.kind(), e.to_string()),
                            None => ErrorKind::Cancelled,
                        })
                    }
                    None => {
                        st.want = st.want.max(at + 1);
                        st = self.shared.wait_caller(st);
                    }
                }
            };
            if st.feeder_waits && !self.shared.feeder_full(&st) {
                self.shared.feed_cv.notify_one();
            }
            drop(st);
            let spent = (w.released - w.base) as usize;
            if spent >= self.across.len() / 2 {
                self.across.drain(..spent);
                w.base = w.released;
            }
            self.across
                .extend_from_slice(&seg.data()[(at - seg.base) as usize..]);
            w.last = seg.last;
        }
        let i = (from - w.base) as usize;
        Ok((self.across.get(i..).unwrap_or(&[]), w.last))
    }
}

impl Source for Segments {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        if self.window.is_some() {
            return self.in_window(from, want);
        }
        let upto = from + want as u64;
        let serves = |s: &Segment| s.base <= from && (upto <= s.end() || s.last);
        if !self.cur.as_deref().is_some_and(serves) {
            let mut st = self.shared.lock();
            self.cur = loop {
                if let Some(s) = st.segs.iter().find(|s| serves(s)) {
                    break Some(s.clone());
                }
                if st.segs.back().is_some_and(|s| s.last || s.end() >= upto) {
                    // (held, but in no one segment)
                    self.across.clear();
                    for s in &st.segs {
                        let at = from + self.across.len() as u64;
                        if s.base <= at && at < s.end() {
                            self.across
                                .extend_from_slice(&s.data()[(at - s.base) as usize..]);
                        }
                    }
                    break None;
                }
                if self.shared.stop.load(Ordering::Acquire) {
                    return Err(ErrorKind::Cancelled);
                }
                if st.source_failed {
                    return Err(match &st.source_error {
                        Some(e) => ErrorKind::Io(e.kind(), e.to_string()),
                        None => ErrorKind::Cancelled,
                    });
                }
                st.want = st.want.max(upto);
                st = self.shared.wait_caller(st);
            };
            if self.cur.is_none() {
                let last = st.segs.back().is_some_and(|s| s.last);
                return Ok((&self.across, last));
            }
        }
        let s = self.cur.as_deref().expect("set above");
        Ok((
            s.data().get((from - s.base) as usize..).unwrap_or(&[]),
            s.last,
        ))
    }

    fn release(&mut self, upto: u64) {
        if let Some(w) = &mut self.window {
            w.released = w.released.max(upto.min(w.base + self.across.len() as u64));
            return;
        }
        let mut st = self.shared.lock();
        // (the last stays: `end` is read from it)
        while st.segs.len() > 1 && st.segs[0].end() <= upto {
            let s = st.segs.pop_front().expect("two at least");
            st.held -= s.len;
            if self.cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, &s)) {
                self.cur = None;
            }
            if let Some(s) = Arc::into_inner(s) {
                if st.free_in.len() < 2 && s.bytes.len() <= 4 * self.shared.chunk {
                    st.free_in.push(s.bytes);
                }
            }
        }
    }
}

impl Shared {
    fn wait_caller<'a>(&self, mut st: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        st.caller_waits = true;
        if st.feeder_waits && !self.feeder_full(&st) {
            self.feed_cv.notify_one();
        }
        let mut st = self.caller_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        st.caller_waits = false;
        st
    }
}

/// A .bz2 from any `Read`, its blocks decoded by `threads - 1` workers and the caller, and
/// lent in order
pub struct StreamPool {
    shared: Arc<Shared>,
    /// (none once the stream decoder has it)
    chain: Option<Scanner<Segments>>,
    after: Option<StreamDecoder>,
    /// today's reader, where the first blocks do not suit the pool: it has the source from its first byte
    whole: Option<Par>,
    asked: bool,
    k: Kernels,
    dec: Decoder,
    cur: Vec<u8>,
    failed: Option<Error>,
    done: bool,
    feeder: Option<JoinHandle<()>>,
}

impl StreamPool {
    /// `r` on `threads` threads. Where the headers say the input does not suit the pool
    /// (predict.rs), from its first block or from a later one on, the stream decoder of `hand_over` threads
    /// takes it, if that is given.
    pub fn new(
        r: impl Read + Send + 'static,
        threads: usize,
        k: Kernels,
        hand_over: Option<usize>,
    ) -> Self {
        Self::build(
            r,
            threads,
            k,
            CHUNK,
            hand_over,
            #[cfg(test)]
            None,
        )
    }

    fn build(
        r: impl Read + Send + 'static,
        threads: usize,
        k: Kernels,
        chunk: usize,
        hand_over: Option<usize>,
        #[cfg(test)] lie_every: Option<u64>,
    ) -> Self {
        let threads = threads.max(1);
        let window = WINDOW_PER_CORE * threads;
        let shared = Arc::new(Shared {
            chunk,
            #[cfg(test)]
            lie_every,
            window,
            floor: (threads + 4).min(window),
            hand_over,
            stop: AtomicBool::new(false),
            state: Mutex::new(State {
                segs: VecDeque::new(),
                held: 0,
                cands: VecDeque::new(),
                first: 0,
                next: 0,
                known: 0,
                want: 0,
                eof: false,
                source_error: None,
                source_failed: false,
                back: None,
                ready_bytes: 0,
                free_out: Vec::new(),
                free_in: Vec::new(),
                caller_waits: false,
                workers_waiting: 0,
                workers: Vec::new(),
                feeder_waits: false,
                closing: false,
                passing: false,
                stats: Stats::default(),
            }),
            caller_cv: Condvar::new(),
            work_cv: Condvar::new(),
            feed_cv: Condvar::new(),
        });
        let dec = Decoder::default();
        let s = shared.clone();
        let feeder = std::thread::Builder::new()
            .name("mibz2-read".into())
            .spawn(move || s.feed(r, threads - 1, k))
            .expect("spawn the bz2 reader thread");
        StreamPool {
            chain: Some(Scanner::new(Segments {
                shared: shared.clone(),
                cur: None,
                across: Vec::new(),
                window: None,
            })),
            after: None,
            whole: None,
            asked: false,
            shared,
            k,
            dec,
            cur: Vec::new(),
            failed: None,
            done: false,
            feeder: Some(feeder),
        }
    }

    pub fn stats(&self) -> Stats {
        self.shared.lock().stats
    }

    /// The block lent
    pub fn cur(&self) -> &[u8] {
        &self.cur
    }

    /// The next block (never empty), or none at the end. Errors as `StreamDecoder::read`'s:
    /// after every byte before them, and the same one every time after
    pub fn next_block(&mut self) -> io::Result<Option<&[u8]>> {
        if !std::mem::replace(&mut self.asked, true) {
            self.whole = self.whole();
        }
        if let Some(par) = &self.whole {
            let next = par.next_block(std::mem::take(&mut self.cur))?;
            return Ok(next.map(|v| {
                self.cur = v;
                &self.cur[..]
            }));
        }
        if self.after.is_none() && self.cur.capacity() > 0 {
            let spent = std::mem::take(&mut self.cur);
            self.shared.recycle(&mut self.shared.lock(), spent);
        }
        while self.failed.is_none() && !self.done {
            match self.advance() {
                Ok(true) if self.cur.is_empty() => {}
                Ok(true) => return Ok(Some(&self.cur)),
                Ok(false) => self.done = true,
                Err(e) => {
                    let of_source = matches!(e.kind, ErrorKind::Io(..));
                    self.failed = Some(e);
                    self.shared.halt();
                    // (the source's own error first, then its kind and text: an `io::Error`
                    // can't be cloned)
                    let own = self.shared.lock().source_error.take();
                    if let Some(e) = own.filter(|_| of_source) {
                        return Err(e);
                    }
                }
            }
        }
        match &self.failed {
            Some(e) => Err(e.clone().into()),
            None => Ok(None),
        }
    }

    /// The stream decoder's own reader, built as `BzReader::parallel_with` builds it, if the first
    /// header read says it is to have the whole input. So such an input is decoded by the threads, and
    /// through the buffers, that it was without the pool, once the head of the input is read.
    fn whole(&mut self) -> Option<Par> {
        let threads = self.shared.hand_over?;
        // (started before the verdict, so that an input given back does not wait for its threads. An
        // input that suits the pool drops it unused)
        let slots = SLOTS_PER_THREAD * threads.max(1);
        let dec = StreamDecoder::new(threads, slots, self.k);
        let mut st = self.shared.lock();
        while st.segs.is_empty() && st.back.is_none() && !st.source_failed {
            st.caller_waits = true;
            st = self
                .shared
                .caller_cv
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            st.caller_waits = false;
        }
        let r = st.back.take()?;
        drop(st);
        Some(Par::new(r, dec))
    }

    /// The next block into `cur`, or false at the input's end
    fn advance(&mut self) -> Result<bool, Error> {
        if let Some(after) = &self.after {
            let next = after.read_block(std::mem::take(&mut self.cur))?;
            return Ok(match next {
                Some(v) => {
                    self.cur = v;
                    true
                }
                None => false,
            });
        }
        let at = self.chain.as_mut().expect("not handed over").at_block()?;
        if let Some((bit, level)) = at {
            let ready = self.ready(bit);
            if ready.is_none() && self.leaves() {
                self.hand_over();
                return self.advance();
            }
            if let Some(d) = ready {
                let mut st = self.shared.lock();
                if d.level == level {
                    st.stats.blocks += 1;
                    drop(st);
                    self.chain.as_mut().expect("above").accept(d.end, d.crc);
                    self.cur = d.bytes;
                    return Ok(true);
                }
                self.shared.recycle(&mut st, d.bytes);
            }
        }
        // the chain's own read: the end, an error, or a block the pool has no result for
        let syms = std::mem::take(&mut self.dec.syms);
        let internal = |_| Err(Error::new(ErrorKind::Internal("the scan panicked".into())));
        let chain = self.chain.as_mut().expect("not handed over");
        let next = catch_unwind(AssertUnwindSafe(|| chain.next_compact(syms)));
        match next.unwrap_or_else(internal)? {
            CompactEvent::Done => Ok(false),
            CompactEvent::Block {
                index,
                bit,
                mut symbols,
                ..
            } => {
                let (k, shared, dec) = (self.k, &self.shared, &mut self.dec);
                let res = catch_unwind(AssertUnwindSafe(|| {
                    decode_owned(&mut symbols, k, &mut dec.scratch, |n, _| shared.take_buf(n))
                }))
                .unwrap_or_else(|_| Err(ErrorKind::Internal("the block's decode panicked".into())));
                let mut st = self.shared.lock();
                st.stats.blocks += 1;
                st.stats.repaired += 1;
                drop(st);
                self.cur = res.map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(bit),
                })?;
                Ok(true)
            }
        }
    }

    /// Whether the stream decoder takes over here: every block begun is delivered, and no more
    /// are to be
    fn leaves(&self) -> bool {
        let st = self.shared.lock();
        st.closing && st.next == st.first
    }

    /// Give the chain, which stands at a block, to the stream decoder, with the output buffers. The feeder goes on
    /// reading, and the workers end.
    fn hand_over(&mut self) {
        let threads = self
            .shared
            .hand_over
            .expect("`closing` is only set with it");
        let mut st = self.shared.lock();
        st.passing = true;
        st.first += st.cands.len() as u64;
        st.next = st.first;
        st.cands.clear();
        st.stats.handed_over = Some(st.stats.blocks);
        let spare = std::mem::take(&mut st.free_out);
        self.shared.work_cv.notify_all();
        self.shared.feed_cv.notify_one();
        drop(st);
        let mut chain = self.chain.take().expect("once");
        let at = chain.at() / 8;
        let src = chain.source();
        (src.cur, src.across) = (None, Vec::new());
        src.window = Some(Window {
            base: at,
            released: at,
            last: false,
        });
        // (glibc maps a large buffer anew each time until one as large has been freed. The stream decoder's own
        // reader frees its 4 MiB early on, and the workers' buffers are then reused: likewise here.
        // It is never touched, so it costs a call or two)
        drop(std::hint::black_box(Vec::<u8>::with_capacity(4 << 20)));
        self.after = Some(StreamDecoder::over(chain, threads, self.k, spare));
    }

    /// The pool's result for the block at `bit`, decoding others while it is under way, or
    /// none where the pool has no candidate there or could not decode it
    fn ready(&mut self, bit: u64) -> Option<Done> {
        let shared = self.shared.clone();
        let mut st = shared.lock();
        loop {
            // (magics the chain has passed: they were inside a block)
            while st.cands.front().is_some_and(|c| c.bit < bit) {
                if let Some(d) = self.pop(&mut st) {
                    shared.recycle(&mut st, d.bytes);
                }
            }
            if st.closing && st.next == st.first {
                return None;
            }
            let here = match st.cands.front() {
                Some(c) if c.bit > bit => return None,
                Some(c) => Some(matches!(c.slot, Slot::Ready(_))),
                None if bit < st.known || st.eof || st.source_failed => return None,
                None => None,
            };
            if here == Some(true) {
                return self.pop(&mut st);
            }
            let job = shared.claim(&mut st);
            if job.is_none() && st.closing && st.next == st.first {
                return None;
            }
            if let Some(job) = job {
                st.stats.caller_decoded += 1;
                drop(st);
                shared.decode(&mut self.dec, self.k, job);
                st = shared.lock();
            } else {
                st = shared.wait_caller(st);
            }
        }
    }

    /// Drop the first candidate, giving its result if it has one, and wake whoever waited for
    /// the room
    fn pop(&self, st: &mut State) -> Option<Done> {
        let c = st.cands.pop_front()?;
        st.first += 1;
        st.next = st.next.max(st.first);
        if st.workers_waiting > 0 {
            self.shared.work_cv.notify_one();
        }
        if st.feeder_waits && !self.shared.feeder_full(st) {
            self.shared.feed_cv.notify_one();
        }
        match c.slot {
            Slot::Ready(Some(d)) => {
                st.ready_bytes -= d.bytes.len();
                Some(d)
            }
            _ => None,
        }
    }
}

impl Drop for StreamPool {
    fn drop(&mut self) {
        self.shared.halt();
        (self.after, self.whole) = (None, None);
        // (the feeder spawns none once it is halted)
        let workers = std::mem::take(&mut self.shared.lock().workers);
        for h in workers {
            let _ = h.join();
        }
        // (a feeder inside its source's `read` is left to finish it, as `BzReader`'s is)
        if let Some(h) = self.feeder.take().filter(|h| h.is_finished()) {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BzReader;
    use std::io::Cursor;

    fn bzip2(data: &[u8], level: u32) -> Vec<u8> {
        use std::io::Write;
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn text(n: u32) -> Vec<u8> {
        (0..n)
            .flat_map(|i| {
                format!("{} {}\n", i % 977, i.wrapping_mul(2_654_435_761) % 13).into_bytes()
            })
            .collect()
    }

    /// (every byte before the end or the error, and the error)
    fn drain(mut p: StreamPool) -> (Vec<u8>, Option<String>, Stats) {
        let mut out = Vec::new();
        let e = loop {
            match p.next_block() {
                Ok(Some(b)) => out.extend_from_slice(b),
                Ok(None) => break None,
                Err(e) => break Some(e.to_string()),
            }
        };
        // (the end and the error stay)
        assert_eq!(
            p.next_block()
                .map(|b| b.is_some())
                .map_err(|e| e.to_string())
                .err(),
            e
        );
        (out, e, p.stats())
    }

    fn production(z: &[u8]) -> (Vec<u8>, Option<String>) {
        let mut r = BzReader::parallel_with(Cursor::new(z.to_vec()), 2, 8, Kernels::detect());
        let mut out = Vec::new();
        let e = r.read_to_end(&mut out).err().map(|e| e.to_string());
        (out, e)
    }

    fn pool(
        z: &[u8],
        t: usize,
        chunk: usize,
        lie: Option<u64>,
        over: Option<usize>,
    ) -> (Vec<u8>, Option<String>, Stats) {
        let r = Cursor::new(z.to_vec());
        drain(StreamPool::build(r, t, Kernels::detect(), chunk, over, lie))
    }

    fn agrees(z: &[u8], what: &str) {
        let want = production(z);
        for (t, chunk, lie) in [
            (1, 1 << 20, None),
            (3, 64, None),
            (4, 4096, None),
            (2, 1000, Some(97)),
            (4, 65_536, Some(8191)),
        ] {
            for over in [None, Some(t)] {
                let got = pool(z, t, chunk, lie, over);
                assert!(
                    got.0 == want.0 && got.1 == want.1,
                    "{what}: {t} threads, chunk {chunk}, lies {lie:?}, over {over:?}: {} bytes {:?}, production {} bytes {:?}",
                    got.0.len(), got.1, want.0.len(), want.1
                );
            }
        }
    }

    fn sample() -> Vec<u8> {
        let mut z = bzip2(&text(60_000), 1);
        z.extend(bzip2(b"", 1));
        z.extend(bzip2(b"one", 9));
        z.extend(bzip2(&text(30_000), 2));
        z.extend(bzip2(&vec![0; 3_000_000], 3));
        z
    }

    #[test]
    fn good_streams() {
        let z = sample();
        agrees(&z, "sample");
        agrees(&bzip2(b"", 9), "an empty stream");
        let st = pool(&z, 4, 1 << 20, None, None).2;
        assert_eq!((st.repaired, st.blocks), (0, st.candidates));
        assert!(pool(&z, 4, 4096, Some(97), None).2.candidates > 1000);
    }

    /// Blocks that suit the pool, then more than `RUN` that walk, then a few of the first again
    fn mixed() -> Vec<u8> {
        let suits: Vec<u8> = (0..500_000u32)
            .map(|i| {
                if i % 500 < 4 {
                    (i / 500 * 7 % 251) as u8
                } else {
                    (i % 500 % 97) as u8
                }
            })
            .collect();
        let mut x = 1u64;
        let walks: Vec<u8> = (0..2_200_000)
            .map(|_| {
                x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (x >> 60) as u8
            })
            .collect();
        [bzip2(&suits, 1), bzip2(&walks, 1), bzip2(&suits, 1)].concat()
    }

    #[test]
    fn hands_over() {
        let z = mixed();
        agrees(&z, "mixed");
        for t in [1, 2, 5] {
            // (read whole, so that no thread can start a block before those after it are known)
            let st = pool(&z, t, z.len() + 1, None, Some(t)).2;
            assert_eq!(st.handed_over, Some(5), "{t} threads: {st:?}");
            assert_eq!(pool(&z, t, 1 << 16, None, None).2.handed_over, None);
        }
        // (the end, damage and the source's error, each met by the decoder that took over)
        for at in [z.len() / 4, z.len() / 2, z.len() - 3] {
            agrees(&z[..at], "mixed, cut");
            let mut bad = z.clone();
            bad[at] ^= 16;
            agrees(&bad, "mixed, damaged");
        }
        for (end, want) in [(1, "gone"), (2, "the input's reader panicked")] {
            let r = Slow(Cursor::new(z[..z.len() * 9 / 10].to_vec()), 0, end);
            let over = Some(3);
            let k = Kernels::detect();
            // (the first chunk has the run that hands over, and the source fails in the second)
            let mut p = StreamPool::build(r, 3, k, z.len() * 4 / 5, over, None);
            let e = loop {
                match p.next_block() {
                    Ok(b) => assert!(b.is_some(), "the source fails first"),
                    Err(e) => break e.to_string(),
                }
            };
            assert!(
                e.contains(want) && p.stats().handed_over.is_some(),
                "{e} {:?}",
                p.stats()
            );
            assert!(p.next_block().is_err());
        }
        for n in (0..40).step_by(3) {
            let r = Cursor::new(z.clone());
            let mut p = StreamPool::new(r, 4, Kernels::detect(), Some(4));
            for _ in 0..n {
                let _ = p.next_block();
            }
        }
    }

    /// An input whose first block walks goes back whole: the pool publishes and decodes nothing
    #[test]
    fn goes_back() {
        let walks = mixed();
        let from = (0..walks.len() - 10)
            .filter(|&i| walks[i..].starts_with(b"BZh1\x31\x41\x59"))
            .nth(1)
            .expect("its second stream");
        let z = &walks[from..];
        for (t, chunk) in [(1, 64), (3, 5000), (4, CHUNK)] {
            let st = pool(z, t, chunk, None, Some(t)).2;
            assert_eq!((st.handed_over, st.segments, st.blocks), (Some(0), 0, 0));
        }
        agrees(z, "walks");
        for at in [10, 5000, z.len() / 2, z.len() - 3] {
            agrees(&z[..at], "walks, cut");
            let mut bad = z.to_vec();
            bad[at] ^= 16;
            agrees(&bad, "walks, damaged");
        }
        for (end, want) in [(1, "gone"), (2, "the input's reader panicked")] {
            for n in [2000, z.len() / 2] {
                let r = Slow(Cursor::new(z[..n].to_vec()), 0, end);
                let mut p = StreamPool::build(r, 3, Kernels::detect(), 8192, Some(3), None);
                let e = loop {
                    match p.next_block() {
                        Ok(b) => assert!(b.is_some(), "the source fails first"),
                        Err(e) => break e.to_string(),
                    }
                };
                assert!(e.contains(want), "{e}");
                assert!(p.next_block().is_err());
            }
        }
        for n in 0..4 {
            let mut p = StreamPool::new(Cursor::new(z.to_vec()), 4, Kernels::detect(), Some(4));
            (0..n).for_each(|_| drop(p.next_block().map(|_| ())));
        }
    }

    #[test]
    fn cut_and_followed() {
        let z = sample();
        agrees(b"", "nothing");
        agrees(b"BZ", "half a header");
        agrees(&vec![7; 300_000], "not a bz2");
        for n in (0..12)
            .chain([14, 15, 100, 5000])
            .chain((1..8).map(|i| z.len() * i / 8))
        {
            agrees(&z[..n], &format!("cut to {n}"));
            agrees(&z[..z.len() - n.min(z.len())], &format!("cut by {n}"));
        }
        for tail in [&b"x"[..], b"BZh", b"BZh9", b"BZh91AY&SY", &[0; 70_000]] {
            agrees(&[&z[..], tail].concat(), "trailing bytes");
        }
    }

    #[test]
    fn flipped_bits() {
        let z = sample();
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for i in 0..150 {
            let mut bad = z.clone();
            for _ in 0..1 + i % 3 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let at = if i % 2 == 0 {
                    x as usize % 200
                } else {
                    x as usize % z.len()
                };
                bad[at] ^= 1 << (x >> 61);
            }
            agrees(&bad, &format!("flip {i}"));
        }
    }

    /// Reads a few bytes at a time, interrupted, then ends as told
    struct Slow(Cursor<Vec<u8>>, u32, u8);
    impl Read for Slow {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.1 += 1;
            if self.1 % 5 == 0 {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = b.len().min(1 + self.1 as usize % 7919);
            match (self.0.read(&mut b[..n])?, self.2) {
                (0, 1) => Err(io::Error::new(io::ErrorKind::TimedOut, "gone")),
                (0, 2) => panic!("the source panicked, as this test asks"),
                (n, _) => Ok(n),
            }
        }
    }

    #[test]
    fn sources() {
        let t = text(60_000);
        let z = bzip2(&t, 1);
        for (end, want) in [
            (0, None),
            (1, Some("gone")),
            (2, Some("the input's reader panicked")),
        ] {
            // (cut inside the last block where the source fails)
            let z = if end == 0 {
                z.clone()
            } else {
                z[..z.len() - 50].to_vec()
            };
            let r = Slow(Cursor::new(z), 0, end);
            let mut p = StreamPool::build(r, 3, Kernels::detect(), 8192, None, None);
            let mut out = Vec::new();
            let got = loop {
                match p.next_block() {
                    Ok(Some(b)) => out.extend_from_slice(b),
                    Ok(None) => break None,
                    Err(e) => break Some(e.to_string()),
                }
            };
            assert_eq!(got.as_deref(), want);
            assert!(t.starts_with(&out) && (end != 0 || out == t));
            if end == 1 {
                for _ in 0..2 {
                    let again = p.next_block().unwrap_err();
                    assert_eq!(again.kind(), io::ErrorKind::TimedOut);
                    assert!(again.to_string().contains("gone"));
                }
            }
            assert!(end == 0 || p.next_block().is_err());
        }
    }

    /// Gives nothing once at each of these places, and then the rest
    struct Pauses(Cursor<Vec<u8>>, Vec<u64>);
    impl Read for Pauses {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let at = self.0.position();
            let Some(&next) = self.1.first() else {
                return self.0.read(b);
            };
            if at == next {
                self.1.remove(0);
                return Ok(0);
            }
            let n = b.len().min((next - at) as usize);
            self.0.read(&mut b[..n])
        }
    }

    /// A source that gives nothing and later more is read to its end, as the stream decoder's is
    #[test]
    fn sources_that_pause() {
        for z in [sample(), mixed()] {
            let len = z.len() as u64;
            let every: Vec<u64> = (1..len).step_by(len as usize / 37).collect();
            for pauses in [
                vec![1],
                vec![3000],
                vec![len / 2],
                vec![len - 5],
                vec![65_536],
                every,
            ] {
                for (t, chunk, over) in [(1, 4096, None), (4, 65_536, Some(4)), (4, CHUNK, Some(4))]
                {
                    let r = Pauses(Cursor::new(z.clone()), pauses.clone());
                    let k = Kernels::detect();
                    let got = drain(StreamPool::build(r, t, k, chunk, over, None));
                    let r = Pauses(Cursor::new(z.clone()), pauses.clone());
                    let mut want = Vec::new();
                    let e = BzReader::parallel_with(r, 2, 8, k).read_to_end(&mut want);
                    assert!(
                        e.is_ok() && got.1.is_none(),
                        "{pauses:?}: {e:?}, {:?}",
                        got.1
                    );
                    assert!(got.0 == want, "{pauses:?}, {t} threads, chunk {chunk}");
                }
            }
        }
    }

    /// Dropped at any point, the threads end (a hang here is the failure)
    #[test]
    fn dropped_early() {
        let z = sample();
        for n in 0..12 {
            let mut p = StreamPool::build(
                Cursor::new(z.clone()),
                4,
                Kernels::detect(),
                4096,
                None,
                None,
            );
            for _ in 0..n {
                let _ = p.next_block();
            }
        }
    }
}
