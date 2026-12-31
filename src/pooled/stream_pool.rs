//! Unified progressive streaming whole-block pool (`BzReader::parallel` on admitted parallel
//! placements).
//!
//! Removes the serial Huffman scanner bottleneck from ordinary streaming `Read` / `BufRead`
//! while preserving bounded streaming memory, exact bytes, exact `Error { kind, block, bit }`
//! parity, and L3 residency across both Open-kernel (Wikidata) and table-walk (`text`, `pattern`)
//! corpora:
//!
//! 1. **Progressive chunked feeder (`mibz2-read`)**: reads a 256 KiB first chunk so workers begin
//!    decoding within ~0.1 ms, then 1 MiB steady-state chunks with recycled input buffers and an
//!    8 MiB held-input cap, scanning block magics with AVX2 stride-2 `find_blocks` and cutting
//!    segments at block boundaries so every candidate carries an exact `until` bit bound.
//! 2. **Fused `joined::Front` + zero-truncate `queues`-in-`out` overlay**: reuses
//!    `par_fused::decode_candidate_until_gated` so Open blocks execute fused AVX2/BMI2 Huffman +
//!    dense ranks straight into recycled demand-zeroed `ROOM`-sized output buffers without
//!    truncating or re-zeroing tail pages.
//! 3. **Unified `FallbackGate` (zero sacrificial `StreamDecoder`)**: caps concurrent background
//!    non-Open (`Segmented` table-walk) decodes at `MAX_FALLBACK_WALKS = 6` so L3 never thrashes
//!    on walk-heavy inputs (`text`, `pattern`) while keeping full parallel Huffman decoding and
//!    zero handover delay.
//! 4. **Exact ordered chain delivery + fast EOF exit**: `Scanner<Segments>` verifies every stream
//!    header, block chain link, and combined CRC, falling back seamlessly to `next_compact` +
//!    `decode_owned` on any refused, missing, or malformed item. Background workers exit as soon
//!    as EOF is reached and all candidates are claimed, overlapping teardown with final delivery.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::pooled::par_fused::{
    decode_candidate_until_gated, Decoder, Done, MAX_POOLED_CAP, POOLED_FROM,
};
use crate::pooled::{find_blocks, header_level, last_probe};
use crate::stream::{CompactEvent, Scanner, Source};
use crate::{decode_owned, Error, ErrorKind, Kernels};

/// First chunk size read from the source so workers begin decoding immediately.
const FIRST_CHUNK: usize = 256 << 10;
/// Steady-state chunk size read from the source (1 MiB keeps first-touch fast and L3-friendly).
const CHUNK: usize = 1 << 20;
/// Maximum compressed input bytes held in flight before the feeder pauses.
const HELD_CAP: usize = 8 << 20;
/// Slot window per participating core (wide enough that bursts of tiny runt blocks never stall
/// workers, while `READY_BYTE_CAP` independently bounds L3-resident decoded bytes).
const WINDOW_PER_CORE: usize = 4;
/// Soft cap on unread decoded bytes waiting in `cands` before throttling new claims above floor.
const READY_BYTE_CAP: usize = 8 << 20;
/// Maximum concurrent background non-Open (`Segmented` table-walk) decodes so 20 MiB L3 does not
/// thrash on `text`/`pattern` while Open blocks bypass this gate completely.
const MAX_FALLBACK_WALKS: usize = 6;
/// Bound speculative candidate metadata per segment on adversarial dense false magics.
const MAX_SEGMENT_CANDIDATES: usize = 1 << 16;
/// Past this size a segment is published whole even if its last block straddles the boundary.
const MAX_SEGMENT: usize = 64 << 20;
/// Bytes carried across an uncut segment boundary so a 48-bit magic cannot be split.
const TAIL: usize = 64;

/// Concurrency cap for background non-Open (`Segmented`) decodes.
struct FallbackGate {
    limit: usize,
    active: Mutex<usize>,
    cv: Condvar,
}

struct FallbackPermit<'a>(&'a FallbackGate);

impl Drop for FallbackPermit<'_> {
    fn drop(&mut self) {
        let mut a = self.0.active.lock().unwrap_or_else(|e| e.into_inner());
        *a = a.saturating_sub(1);
        drop(a);
        self.0.cv.notify_one();
    }
}

impl FallbackGate {
    fn new(limit: usize) -> Self {
        FallbackGate {
            limit: limit.max(1),
            active: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    fn acquire(&self, stop: &AtomicBool) -> Option<FallbackPermit<'_>> {
        let mut a = self.active.lock().unwrap_or_else(|e| e.into_inner());
        while *a >= self.limit && !stop.load(Ordering::Acquire) {
            a = self.cv.wait(a).unwrap_or_else(|e| e.into_inner());
        }
        if stop.load(Ordering::Acquire) {
            return None;
        }
        *a += 1;
        Some(FallbackPermit(self))
    }

    fn notify_all(&self) {
        let _a = self.active.lock().unwrap_or_else(|e| e.into_inner());
        self.cv.notify_all();
    }
}

struct Segment {
    /// Absolute source byte offset of `bytes[0]` (always a multiple of 4).
    base: u64,
    bytes: Vec<u8>,
    len: usize,
    /// True iff the source ended with this segment.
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
    seq: u64,
    bit: u64,
    until: u64,
    level: u32,
    seg: Arc<Segment>,
}

/// Diagnostic counters from one `StreamPool` run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub blocks: u64,
    pub repaired: u64,
    pub caller_decoded: u64,
    pub segments: u64,
    pub carried: u64,
    pub candidates: u64,
    pub fresh_out: u64,
    pub pool_hits: u64,
}

struct State {
    segs: VecDeque<Arc<Segment>>,
    held: usize,
    cands: VecDeque<Cand>,
    /// Sequence number of `cands[0]`, and sequence number of next unclaimed candidate.
    first: u64,
    next: u64,
    /// Every candidate strictly before this absolute bit is, or was, in `cands`.
    known: u64,
    /// Source byte offset the chain currently needs bytes up to.
    want: u64,
    eof: bool,
    source_error: Option<io::Error>,
    source_failed: bool,
    ready_bytes: usize,
    free_out: Vec<Vec<u8>>,
    free_in: Vec<Vec<u8>>,
    caller_waits: bool,
    workers_waiting: usize,
    feeder_waits: bool,
    stats: Stats,
}

struct Shared {
    first_chunk: usize,
    chunk: usize,
    window: usize,
    floor: usize,
    free_cap: usize,
    #[cfg(test)]
    lie_every: Option<u64>,
    stop: AtomicBool,
    fallback_gate: FallbackGate,
    state: Mutex<State>,
    caller_cv: Condvar,
    work_cv: Condvar,
    feed_cv: Condvar,
}

impl Shared {
    #[inline]
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
        self.feed_cv.notify_all();
        drop(_st);
        self.fallback_gate.notify_all();
    }

    #[inline]
    fn feeder_full(&self, st: &State) -> bool {
        st.want <= st.segs.back().map_or(0, |s| s.end())
            && (st.cands.len() >= 2 * self.window
                || (st.held >= HELD_CAP && st.cands.len() > self.floor))
    }

    #[inline]
    fn claim_locked(&self, st: &mut State) -> Option<Job> {
        if st.next < st.first {
            st.next = st.first;
        }
        let ahead = (st.next - st.first) as usize;
        if ahead >= self.window.min(st.cands.len())
            || (ahead >= self.floor && st.ready_bytes >= READY_BYTE_CAP)
        {
            return None;
        }
        let seq = st.next;
        let c = &mut st.cands[ahead];
        c.slot = Slot::Claimed;
        st.next += 1;
        Some(Job {
            seq,
            bit: c.bit,
            until: c.until,
            level: c.level,
            seg: c.seg.clone(),
        })
    }

    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            return Vec::new();
        }
        let mut st = self.lock();
        match st.free_out.pop() {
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
                st.stats.fresh_out += 1;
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
    fn recycle_out_locked(&self, st: &mut State, v: Vec<u8>) {
        if !(st.eof && (st.next.saturating_sub(st.first) as usize) >= st.cands.len())
            && v.len() >= POOLED_FROM
            && v.capacity() >= POOLED_FROM
            && v.capacity() <= MAX_POOLED_CAP
            && st.free_out.len() < self.free_cap
        {
            st.free_out.push(v);
        }
    }

    fn recycle_out(&self, v: Vec<u8>) {
        if v.len() < POOLED_FROM || v.capacity() < POOLED_FROM || v.capacity() > MAX_POOLED_CAP {
            return;
        }
        let mut st = self.lock();
        self.recycle_out_locked(&mut st, v);
    }

    #[inline]
    fn recycle_in_locked(&self, st: &mut State, seg: Arc<Segment>) {
        if let Some(s) = Arc::into_inner(seg) {
            if !st.eof && st.free_in.len() < 3 && s.bytes.len() <= 4 * self.chunk {
                st.free_in.push(s.bytes);
            }
        }
    }

    fn decode_job(&self, dec: &mut Decoder, k: Kernels, job: Job, gate_fallback: bool) {
        let seg_base_bits = job.seg.base * 8;
        let rel_bit = job.bit - seg_base_bits;
        let rel_until = job.until.saturating_sub(seg_base_bits);
        let res = decode_candidate_until_gated(
            job.seg.data(),
            rel_bit,
            rel_until,
            job.level,
            k,
            dec,
            |n| self.take_buf(n),
            |v| self.recycle_out(v),
            || {
                if gate_fallback {
                    self.fallback_gate.acquire(&self.stop)
                } else {
                    None
                }
            },
        )
        .map(|mut d| {
            d.end += seg_base_bits;
            d
        });

        let mut st = self.lock();
        self.recycle_in_locked(&mut st, job.seg);
        let Some(at) = job.seq.checked_sub(st.first) else {
            if let Some(d) = res {
                self.recycle_out_locked(&mut st, d.bytes);
            }
            return;
        };
        let at = at as usize;
        if at >= st.cands.len() {
            if let Some(d) = res {
                self.recycle_out_locked(&mut st, d.bytes);
            }
            return;
        }
        if let Some(ref d) = res {
            st.ready_bytes = st.ready_bytes.saturating_add(d.len);
        }
        st.cands[at].slot = Slot::Ready(res);
        let wake_caller = st.caller_waits && at == 0;
        drop(st);
        if wake_caller {
            self.caller_cv.notify_one();
        }
    }

    fn worker(&self, k: Kernels) {
        let mut dec = Decoder::default();
        loop {
            let job = {
                let mut st = self.lock();
                loop {
                    if self.stop.load(Ordering::Acquire) {
                        return;
                    }
                    if let Some(job) = self.claim_locked(&mut st) {
                        break job;
                    }
                    // Fast EOF exit: once the source has ended and every candidate has been
                    // claimed, drain a couple of idle pooled buffers on this worker core and
                    // exit immediately so teardown overlaps with final block delivery.
                    if st.eof && (st.next.saturating_sub(st.first) as usize) >= st.cands.len() {
                        let d1 = st.free_out.pop();
                        let d2 = st.free_out.pop();
                        let i1 = st.free_in.pop();
                        drop(st);
                        drop((d1, d2, i1));
                        return;
                    }
                    st.workers_waiting += 1;
                    st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    st.workers_waiting -= 1;
                }
            };
            self.decode_job(&mut dec, k, job, true);
        }
    }

    fn source_failed(&self, e: io::Error) {
        let mut st = self.lock();
        if st.source_error.is_none() {
            st.source_error = Some(e);
        }
        st.source_failed = true;
        st.eof = true;
        drop(st);
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
    }

    fn feed<R: Read>(&self, mut r: R) {
        struct UnwindGuard<'a>(&'a Shared);
        impl Drop for UnwindGuard<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    self.0
                        .source_failed(io::Error::other("the input's reader panicked"));
                }
            }
        }
        let _guard = UnwindGuard(self);

        let mut first = true;
        let mut cur_chunk = self.chunk;
        let mut base: u64 = 0;
        let mut len: usize = 0;
        let mut scanned: usize = 0;
        let mut level: u32 = 9;
        let mut buf: Vec<u8> = Vec::new();
        let mut found: Vec<(u64, u32)> = Vec::new();
        let mut fresh: Vec<u64> = Vec::new();

        loop {
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            {
                let mut st = self.lock();
                while self.feeder_full(&st) && !self.stop.load(Ordering::Acquire) {
                    st.feeder_waits = true;
                    st = self.feed_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    st.feeder_waits = false;
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
            }

            let ask = if first { self.first_chunk } else { cur_chunk };
            if buf.len() < len + ask {
                if buf.is_empty() {
                    // Demand-zeroed fresh input buffer: only read bytes fault.
                    buf = vec![0u8; len + ask];
                } else {
                    buf.resize(len + ask, 0);
                }
            }
            let n = match catch_unwind(AssertUnwindSafe(|| {
                crate::read::read_full(&mut r, &mut buf[len..len + ask])
            })) {
                Ok(Ok(n)) => n,
                Ok(Err(e)) => {
                    self.source_failed(e);
                    return;
                }
                Err(_) => {
                    self.source_failed(io::Error::other("the input's reader panicked"));
                    return;
                }
            };
            len += n;
            let last = n < ask;
            let whole = last || len >= MAX_SEGMENT;

            let to = last_probe(len);
            if to > scanned {
                fresh.clear();
                find_blocks(&buf[..len], scanned, to, &mut fresh);
                #[cfg(test)]
                if let Some(every) = self.lie_every {
                    let a = scanned as u64 * 8;
                    let b = (to as u64 * 8).saturating_sub(32);
                    if a < b {
                        fresh.extend((a..b).filter(|x| (base * 8 + x) % every == 0));
                        fresh.sort_unstable();
                        fresh.dedup();
                    }
                }
                scanned = to;
                for &b in &fresh {
                    if let Some(l) = header_level(&buf[..len], b) {
                        level = l;
                    }
                    found.push((base * 8 + b, level));
                }
            }

            if found.len() < 2 && !whole {
                if !first && cur_chunk < (2 << 20) {
                    cur_chunk = (cur_chunk * 2).min(2 << 20);
                }
                let st = self.lock();
                let shown = st.segs.back().map_or(0, |s| s.end());
                if st.want <= shown || base + (len as u64) < st.want {
                    first = false;
                    continue;
                }
            }

            let cut = if whole { None } else { found.pop() };
            let from = match cut {
                Some((bit, _)) => (bit / 8 - base) as usize & !3,
                None => len.saturating_sub(TAIL) & !3,
            };
            let carry = len - from;
            let mut next = if last {
                Vec::new()
            } else {
                let mut v = self.lock().free_in.pop().unwrap_or_default();
                let need = carry + cur_chunk;
                if v.len() < need {
                    if v.is_empty() {
                        v = vec![0u8; need + cur_chunk / 4];
                    } else {
                        v.resize(need, 0);
                    }
                }
                v[..carry].copy_from_slice(&buf[from..len]);
                v
            };

            let seg_end_bits = (base + len as u64) * 8;
            let seg = Arc::new(Segment {
                base,
                bytes: std::mem::replace(&mut buf, std::mem::take(&mut next)),
                len,
                last,
            });
            let known = match cut {
                Some((bit, _)) => bit,
                None => (base + scanned as u64) * 8,
            };
            found.truncate(MAX_SEGMENT_CANDIDATES);

            let mut st = self.lock();
            st.stats.segments += 1;
            st.stats.candidates += found.len() as u64;
            st.stats.carried += if last { 0 } else { carry as u64 };
            st.held += seg.len;
            let fc = found.len();
            for idx in 0..fc {
                let (bit, lvl) = found[idx];
                let until = if idx + 1 < fc {
                    found[idx + 1].0
                } else {
                    cut.map_or(seg_end_bits, |(b, _)| b)
                };
                st.cands.push_back(Cand {
                    bit,
                    until,
                    level: lvl,
                    seg: seg.clone(),
                    slot: Slot::Open,
                });
            }
            found.clear();
            st.segs.push_back(seg);
            st.known = known;
            if last {
                st.eof = true;
            }
            let (wake_caller, wake_workers) = (st.caller_waits, st.workers_waiting > 0);
            drop(st);
            if wake_caller {
                self.caller_cv.notify_one();
            }
            if wake_workers {
                self.work_cv.notify_all();
            }
            if last {
                return;
            }
            first = false;
            found.extend(cut);
            base += from as u64;
            len = carry;
            scanned = scanned.saturating_sub(from);
        }
    }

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

/// Ordered `Source` view over the progressive segments for `Scanner<Segments>`.
struct Segments {
    shared: Arc<Shared>,
    cur: Option<Arc<Segment>>,
    across: Vec<u8>,
}

impl Source for Segments {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let upto = from.saturating_add(want as u64);
        let serves = |s: &Segment| s.base <= from && (upto <= s.end() || s.last);
        if !self.cur.as_deref().is_some_and(serves) {
            let mut st = self.shared.lock();
            self.cur = loop {
                if let Some(s) = st.segs.iter().find(|s| serves(s)) {
                    break Some(s.clone());
                }
                if st.segs.back().is_some_and(|s| s.last || s.end() >= upto) {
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
        let mut st = self.shared.lock();
        // Keep the last segment so `end` remains readable until EOF.
        while st.segs.len() > 1 && st.segs[0].end() <= upto {
            let s = st.segs.pop_front().expect("at least two");
            st.held -= s.len;
            if self.cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, &s)) {
                self.cur = None;
            }
            self.shared.recycle_in_locked(&mut st, s);
        }
        if st.feeder_waits && !self.shared.feeder_full(&st) {
            self.shared.feed_cv.notify_one();
        }
    }
}

/// Progressive streaming whole-block pool backing `BzReader::parallel` on admitted placements.
pub(crate) struct StreamPool {
    shared: Arc<Shared>,
    chain: Scanner<Segments>,
    k: Kernels,
    dec: Decoder,
    cur: Option<Done>,
    failed: Option<Error>,
    done: bool,
    workers: Vec<JoinHandle<()>>,
    feeder: Option<JoinHandle<()>>,
}

impl StreamPool {
    pub(crate) fn new(r: impl Read + Send + 'static, workers: usize, k: Kernels) -> Self {
        Self::build(
            r,
            workers,
            k,
            FIRST_CHUNK,
            CHUNK,
            #[cfg(test)]
            None,
        )
    }

    fn build(
        r: impl Read + Send + 'static,
        workers: usize,
        k: Kernels,
        first_chunk: usize,
        chunk: usize,
        #[cfg(test)] lie_every: Option<u64>,
    ) -> Self {
        let total_cores = workers.saturating_add(1).max(1);
        let window = (WINDOW_PER_CORE * total_cores).max(16);
        let floor = (total_cores + 2).min(window);
        let free_cap = (total_cores + 2).min(window);
        let shared = Arc::new(Shared {
            first_chunk: first_chunk.max(64),
            chunk: chunk.max(64),
            window,
            floor,
            free_cap,
            #[cfg(test)]
            lie_every,
            stop: AtomicBool::new(false),
            fallback_gate: FallbackGate::new(MAX_FALLBACK_WALKS),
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
                ready_bytes: 0,
                free_out: Vec::with_capacity(free_cap),
                free_in: Vec::with_capacity(3),
                caller_waits: false,
                workers_waiting: 0,
                feeder_waits: false,
                stats: Stats::default(),
            }),
            caller_cv: Condvar::new(),
            work_cv: Condvar::new(),
            feed_cv: Condvar::new(),
        });

        // Spawn the feeder first so chunk-0 I/O overlaps with worker thread creation.
        let s_feed = shared.clone();
        let feeder = std::thread::Builder::new()
            .name("mibz2-read".into())
            .spawn(move || s_feed.feed(r))
            .expect("spawn the bz2 reader thread");

        let mut handles = Vec::with_capacity(workers);
        for i in 0..workers {
            let s = shared.clone();
            match std::thread::Builder::new()
                .name(format!("mibz2-{i}"))
                .spawn(move || s.worker(k))
            {
                Ok(h) => handles.push(h),
                Err(_) => break,
            }
        }

        StreamPool {
            chain: Scanner::new(Segments {
                shared: shared.clone(),
                cur: None,
                across: Vec::new(),
            }),
            shared,
            k,
            dec: Decoder::default(),
            cur: None,
            failed: None,
            done: false,
            workers: handles,
            feeder: Some(feeder),
        }
    }

    #[cfg(test)]
    pub(crate) fn stats(&self) -> Stats {
        self.shared.lock().stats
    }

    #[inline]
    pub(crate) fn cur(&self) -> &[u8] {
        self.cur.as_ref().map_or(&[], Done::slice)
    }

    /// Immediately recycle `cur` back to the LIFO pool once copied out (`Read::read`).
    #[inline]
    pub(crate) fn release_cur(&mut self) {
        if let Some(d) = self.cur.take() {
            self.shared.recycle_out(d.bytes);
        }
    }

    /// Advance to the next non-empty decoded block, or `Ok(None)` at clean EOF.
    /// Errors preserve exact `Error { kind, block, bit }` and sticky semantics.
    pub(crate) fn next_block(&mut self) -> io::Result<Option<&[u8]>> {
        self.release_cur();
        while self.failed.is_none() && !self.done {
            match self.advance() {
                Ok(true) if self.cur().is_empty() => {
                    self.release_cur();
                }
                Ok(true) => return Ok(Some(self.cur())),
                Ok(false) => {
                    self.done = true;
                    self.shared.halt();
                }
                Err(e) => {
                    let of_source = matches!(e.kind, ErrorKind::Io(..));
                    self.failed = Some(e);
                    self.shared.halt();
                    let own = self.shared.lock().source_error.take();
                    if let Some(io_err) = own.filter(|_| of_source) {
                        return Err(io_err);
                    }
                }
            }
        }
        match &self.failed {
            Some(e) => Err(e.clone().into()),
            None => Ok(None),
        }
    }

    fn advance(&mut self) -> Result<bool, Error> {
        if let Some((bit, level)) = self.chain.at_block()? {
            if let Some(d) = self.ready(bit) {
                if d.level == level {
                    self.shared.lock().stats.blocks += 1;
                    self.chain.accept(d.end, d.crc);
                    self.cur = Some(d);
                    return Ok(true);
                }
                self.shared.recycle_out(d.bytes);
            }
        }

        // Exact fallback for stream end, EOF, errors, false magics, or missed candidates.
        let syms = std::mem::take(&mut self.dec.syms);
        let internal = |_| Err(Error::new(ErrorKind::Internal("the scan panicked".into())));
        let next = catch_unwind(AssertUnwindSafe(|| self.chain.next_compact(syms)));
        match next.unwrap_or_else(internal)? {
            CompactEvent::Done => Ok(false),
            CompactEvent::Block {
                index,
                bit,
                end,
                level,
                mut symbols,
                ..
            } => {
                let (k, shared, dec) = (self.k, &self.shared, &mut self.dec);
                let crc = symbols.crc;
                let res = catch_unwind(AssertUnwindSafe(|| {
                    decode_owned(&mut symbols, k, &mut dec.scratch, |n, s| {
                        dec.syms = s;
                        shared.take_buf(n)
                    })
                }))
                .unwrap_or_else(|_| Err(ErrorKind::Internal("the block's decode panicked".into())));
                if dec.syms.bytes.capacity() == 0 {
                    dec.syms = std::mem::take(&mut symbols.syms);
                }
                {
                    let mut st = self.shared.lock();
                    st.stats.blocks += 1;
                    st.stats.repaired += 1;
                }
                let bytes = res.map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(bit),
                })?;
                let len = bytes.len();
                self.cur = Some(Done {
                    end,
                    level,
                    bytes,
                    len,
                    crc,
                });
                Ok(true)
            }
        }
    }

    fn ready(&mut self, bit: u64) -> Option<Done> {
        let shared = self.shared.clone();
        let mut st = shared.lock();
        loop {
            while st.cands.front().is_some_and(|c| c.bit < bit) {
                if let Some(d) = self.pop_locked(&mut st) {
                    shared.recycle_out_locked(&mut st, d.bytes);
                }
            }
            let here = match st.cands.front() {
                Some(c) if c.bit > bit => return None,
                Some(c) => Some(matches!(c.slot, Slot::Ready(_))),
                None if bit < st.known || st.eof || st.source_failed => return None,
                None => None,
            };
            if here == Some(true) {
                return self.pop_locked(&mut st);
            }
            if let Some(job) = shared.claim_locked(&mut st) {
                st.stats.caller_decoded += 1;
                drop(st);
                shared.decode_job(&mut self.dec, self.k, job, false);
                st = shared.lock();
            } else {
                st = shared.wait_caller(st);
            }
        }
    }

    fn pop_locked(&self, st: &mut State) -> Option<Done> {
        let c = st.cands.pop_front()?;
        st.first += 1;
        st.next = st.next.max(st.first);
        let wake_workers = st.workers_waiting > 0;
        let wake_feeder = st.feeder_waits && !self.shared.feeder_full(st);
        let done = match c.slot {
            Slot::Ready(Some(d)) => {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.len);
                Some(d)
            }
            _ => None,
        };
        if wake_workers {
            self.shared.work_cv.notify_one();
        }
        if wake_feeder {
            self.shared.feed_cv.notify_one();
        }
        done
    }
}

impl Drop for StreamPool {
    fn drop(&mut self) {
        self.shared.halt();
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
        // Leave a feeder blocked inside its source's `read` to finish it, matching `BzReader`.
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

    fn sample_open(n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        let phrases: &[&[u8]] = &[
            b"{\"id\":\"Q42\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"Douglas Adams\"}}}\n",
            b"{\"id\":\"Q1\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"Universe\"}}}\n",
            b"{\"id\":\"Q5\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"human\"}}}\n",
        ];
        let mut i = 0usize;
        while out.len() < n {
            out.extend_from_slice(phrases[i % phrases.len()]);
            i += 1;
        }
        out.truncate(n);
        out
    }

    fn drain_pool(mut p: StreamPool) -> (Vec<u8>, Option<String>, Stats) {
        let mut out = Vec::new();
        let e = loop {
            match p.next_block() {
                Ok(Some(b)) => out.extend_from_slice(b),
                Ok(None) => break None,
                Err(e) => break Some(e.to_string()),
            }
        };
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

    #[test]
    fn exact_multiblock_multistream_and_small_chunks() {
        let p1 = sample_open(1_200_000);
        let p2: Vec<u8> = (0..400_000u32)
            .map(|i| (i.wrapping_mul(2654435761) >> 24) as u8)
            .collect();
        let mut z = bzip2(&p1, 9);
        z.extend_from_slice(&bzip2(&[], 1));
        z.extend_from_slice(&bzip2(&p2, 2));
        let mut want = p1;
        want.extend_from_slice(&p2);

        for (first_chunk, chunk, workers) in [
            (256 << 10, 1 << 20, 3),
            (4096, 8192, 3),
            (128, 256, 2),
            (64 << 10, 64 << 10, 0),
        ] {
            let p = StreamPool::build(
                Cursor::new(z.clone()),
                workers,
                Kernels::detect(),
                first_chunk,
                chunk,
                None,
            );
            let (got, err, stats) = drain_pool(p);
            assert_eq!(err, None, "chunk={chunk} workers={workers}");
            assert_eq!(got, want, "chunk={chunk} workers={workers}");
            assert!(stats.blocks >= 2);
        }
    }

    #[test]
    fn false_magics_preserve_exactness() {
        let plain = sample_open(1_500_000);
        let z = bzip2(&plain, 9);
        let p = StreamPool::build(
            Cursor::new(z),
            3,
            Kernels::detect(),
            16 << 10,
            32 << 10,
            Some(997),
        );
        let (got, err, _stats) = drain_pool(p);
        assert_eq!(err, None);
        assert_eq!(got, plain);
    }

    #[test]
    fn malformed_and_truncated_parity() {
        let plain = sample_open(600_000);
        let valid = bzip2(&plain, 9);
        let mut bad_crc = valid.clone();
        bad_crc[10] ^= 0xFF;
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"junk");
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bz2", b"hello world".to_vec()),
            ("trunc_hdr", b"BZh".to_vec()),
            ("trunc_mid", valid[..valid.len() / 2].to_vec()),
            ("trunc_end", valid[..valid.len() - 2].to_vec()),
            ("bad_crc", bad_crc),
            ("trailing", trailing),
        ];
        for (name, z) in cases {
            let (want_out, want_err) = production(&z);
            let p = StreamPool::new(Cursor::new(z), 3, Kernels::detect());
            let (got_out, got_err, _) = drain_pool(p);
            assert_eq!(got_err, want_err, "{name}: err mismatch");
            assert_eq!(got_out, want_out, "{name}: out mismatch");
        }
    }
}
