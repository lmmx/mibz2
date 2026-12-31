//! Unified progressive streaming whole-block pool (`BzReader::parallel` on admitted parallel
//! placements, `threads >= 4`).
//!
//! Removes the serial Huffman scanner bottleneck from ordinary streaming `Read` / `BufRead`
//! while preserving bounded streaming memory, exact bytes, exact `Error { kind, block, bit }`
//! parity, and L3 cache residency across both Open-kernel (Wikidata) and table-walk (`text`,
//! `pattern`, `records`, `random`) corpora:
//!
//! 1. **Lazy startup + synchronous first chunk (`FIRST_CHUNK = 256 KiB`)**: no threads are
//!    spawned until the first read. Inputs that fit within `FIRST_CHUNK` (`pattern`, `runs`,
//!    `onebyte`) spawn zero feeder thread and at most `ncands - 1` workers (zero workers for
//!    single-block inputs). Larger inputs spawn the feeder (`mibz2-read`) and scale workers
//!    strictly on pending block backlog (`pending - 1`, capped at `max_workers`), so short
//!    multi-block files (`text`, `records`, `random`) never spawn excess idle workers.
//! 2. **Fused `joined::Front::read_lazy` + zero-truncate `queues`-in-`out` overlay**: delegates
//!    to `par_fused::decode_candidate_until_shared` so Open blocks run fused AVX2/BMI2 Huffman +
//!    dense ranks straight into recycled demand-zeroed `ROOM` buffers without truncating tail
//!    pages, while non-Open and tiny blocks pay zero `Front::new`, `ROOM`, or `ranks.strips`
//!    allocation.
//! 3. **Strict L3-resident ready byte cap (`4 MiB`) + bounded caller stealing (`2 MiB`)**:
//!    throttles worker claims above one in-flight head block whenever unread decoded bytes reach
//!    `READY_BYTE_CAP`, keeping ready buffers hot in L3 for `Read::read`'s copy and bounding peak
//!    RSS. The calling thread always claims an `Open` head block and only steals a future block
//!    while `ready_bytes < STEAL_BYTE_CAP`.
//! 4. **Zero-repair concatenated-stream delivery + fast EOF exit**: `Scanner<Segments>` advances
//!    directly across valid `END_MAGIC` stream boundaries (`at_block`), falling back to
//!    `next_compact` + `decode_owned` only on malformed, truncated, or missed items. Background
//!    workers exit as soon as EOF is reached and all candidates are claimed, freeing idle pooled
//!    buffers in parallel with final delivery.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::pooled::par_fused::{
    decode_candidate_until_shared, Decoder, Done, MAX_POOLED_CAP, POOLED_FROM,
};
use crate::pooled::{find_blocks, header_level, last_probe};
use crate::stream::{CompactEvent, Scanner, Source};
use crate::{decode_owned, Error, ErrorKind, Kernels};

/// First chunk size read synchronously on the first block request.
const FIRST_CHUNK: usize = 256 << 10;
/// Steady-state chunk size read from the source (1 MiB keeps first-touch fast and L3-friendly).
const CHUNK: usize = 1 << 20;
/// Maximum compressed input bytes held in flight before the feeder pauses.
const HELD_CAP: usize = 8 << 20;
/// Slot window per participating core (wide enough that bursts of tiny runt blocks never stall
/// workers, while `READY_BYTE_CAP` independently bounds L3-resident decoded bytes).
const WINDOW_PER_CORE: usize = 4;
/// Strict cap on unread decoded bytes waiting in `cands` so ready buffers stay L3-resident.
const READY_BYTE_CAP: usize = 4 << 20;
/// Caller steals a future block only while unread ready bytes stay below this threshold.
const STEAL_BYTE_CAP: usize = 2 << 20;
/// Upper bound on recycled idle output buffers kept in `free_out`.
const MAX_FREE_OUT: usize = 8;
/// Bound speculative candidate metadata per segment on adversarial dense false magics.
const MAX_SEGMENT_CANDIDATES: usize = 1 << 16;
/// Past this size a segment is published whole even if its last block straddles the boundary.
const MAX_SEGMENT: usize = 64 << 20;
/// Bytes carried across an uncut segment boundary so a 48-bit magic cannot be split.
const TAIL: usize = 64;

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
    /// Absolute bit offset of this candidate's 48-bit block magic.
    bit: u64,
    /// Absolute bit offset of the next candidate (or segment end): exact upper bound for
    /// `joined::Front`.
    until: u64,
    /// Guessed stream block-size level (`1..=9`).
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

/// Diagnostic counters (tests only; zero overhead in release hot paths).
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Stats {
    pub(crate) blocks: u64,
    pub(crate) repaired: u64,
    pub(crate) caller_decoded: u64,
    pub(crate) segments: u64,
    pub(crate) candidates: u64,
    pub(crate) carried: u64,
    pub(crate) pool_hits: u64,
    pub(crate) fresh_out: u64,
    pub(crate) workers_spawned: usize,
    pub(crate) feeder_spawned: bool,
}

struct State {
    segs: VecDeque<Arc<Segment>>,
    held: usize,
    cands: VecDeque<Cand>,
    /// Sequence index of `cands[0]`.
    first: u64,
    /// Sequence index of the next `Open` candidate to claim.
    next: u64,
    /// All true block magics at bit offsets `< known` have already been pushed into `cands`.
    known: u64,
    /// Highest byte offset the consumer (`Segments::view`) currently needs.
    want: u64,
    eof: bool,
    source_error: Option<io::Error>,
    source_failed: bool,
    /// Unread decoded output bytes currently stored in `cands`.
    ready_bytes: usize,
    /// LIFO pool of recycled output buffers (`Vec<u8>`), reused hot in L2/L3.
    free_out: Vec<Vec<u8>>,
    /// Recycled feeder input buffers (`Vec<u8>`), eliminating steady-state `mmap` page faults.
    free_in: Vec<Vec<u8>>,
    caller_waits: bool,
    workers_waiting: usize,
    feeder_waits: bool,
    #[cfg(test)]
    stats: Stats,
}

struct Shared {
    first_chunk: usize,
    chunk: usize,
    window: usize,
    floor: usize,
    free_cap: usize,
    max_workers: usize,
    k: Kernels,
    #[cfg(test)]
    lie_every: Option<u64>,
    stop: AtomicBool,
    non_open_streak: AtomicUsize,
    workers: Mutex<Vec<JoinHandle<()>>>,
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

    fn ensure_workers(self: &Arc<Self>, target: usize) {
        let target = target.min(self.max_workers);
        if target == 0 || self.stop.load(Ordering::Acquire) {
            return;
        }
        let mut ws = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        while ws.len() < target {
            if self.stop.load(Ordering::Acquire) {
                break;
            }
            let i = ws.len();
            let s = self.clone();
            let k = self.k;
            match std::thread::Builder::new()
                .name(format!("mibz2-{i}"))
                .spawn(move || s.worker(k))
            {
                Ok(h) => ws.push(h),
                Err(_) => break,
            }
        }
        #[cfg(test)]
        {
            let spawned = ws.len();
            drop(ws);
            self.lock().stats.workers_spawned = spawned;
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.lock();
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
        self.feed_cv.notify_all();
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
            || (ahead >= 1 && st.ready_bytes >= READY_BYTE_CAP)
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

    #[inline]
    fn claim_head_or_steal_locked(&self, st: &mut State) -> Option<Job> {
        if st.next < st.first {
            st.next = st.first;
        }
        // Always decode an unclaimed head block directly so the caller never waits for a worker
        // to pick up `cands[0]`.
        if st.next == st.first && !st.cands.is_empty() {
            return self.claim_locked(st);
        }
        // Only steal a future block while the ready queue is below STEAL_BYTE_CAP.
        if st.ready_bytes < STEAL_BYTE_CAP {
            return self.claim_locked(st);
        }
        None
    }

    fn take_buf(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            return Vec::new();
        }
        let mut st = self.lock();
        match st.free_out.pop() {
            Some(mut v) => {
                #[cfg(test)]
                {
                    st.stats.pool_hits += 1;
                }
                drop(st);
                let want = n + 16;
                if v.capacity() < want {
                    v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                }
                v
            }
            None => {
                #[cfg(test)]
                {
                    st.stats.fresh_out += 1;
                }
                drop(st);
                #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
                if n == crate::runs::ranks::ROOM {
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

    fn decode_job(&self, dec: &mut Decoder, k: Kernels, job: Job) {
        let seg_base_bits = job.seg.base * 8;
        let rel_bit = job.bit - seg_base_bits;
        let rel_until = job.until.saturating_sub(seg_base_bits);
        let res = decode_candidate_until_shared(
            job.seg.data(),
            rel_bit,
            rel_until,
            job.level,
            k,
            dec,
            |n| self.take_buf(n),
            |v| self.recycle_out(v),
            Some(&self.non_open_streak),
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
                    // All blocks claimed and EOF reached: shed pooled buffers in parallel
                    // with final delivery and exit immediately so `Drop::join` is near-instant.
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
            self.decode_job(&mut dec, k, job);
        }
    }

    fn source_failed(&self, e: io::Error) {
        let mut st = self.lock();
        if !st.source_failed {
            st.source_failed = true;
            st.source_error = Some(e);
            st.eof = true;
        }
        self.caller_cv.notify_all();
        self.work_cv.notify_all();
        self.feed_cv.notify_all();
    }

    #[allow(clippy::too_many_arguments)]
    fn publish_segment(
        &self,
        buf: Vec<u8>,
        len: usize,
        base: u64,
        last: bool,
        scanned: usize,
        found: &mut Vec<(u64, u32)>,
        cut: Option<(u64, u32)>,
        carry: usize,
    ) -> usize {
        let seg_end_bits = (base + len as u64) * 8;
        let seg = Arc::new(Segment {
            base,
            bytes: buf,
            len,
            last,
        });
        let known = match cut {
            Some((bit, _)) => bit,
            None => (base + scanned as u64) * 8,
        };
        found.truncate(MAX_SEGMENT_CANDIDATES);
        let mut st = self.lock();
        #[cfg(test)]
        {
            st.stats.segments += 1;
            st.stats.candidates += found.len() as u64;
            st.stats.carried += if last { 0 } else { carry as u64 };
        }
        #[cfg(not(test))]
        let _ = carry;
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
        let pending = st
            .cands
            .iter()
            .filter(|c| !matches!(c.slot, Slot::Ready(_)))
            .count();
        let (wake_caller, wake_workers) = (st.caller_waits, st.workers_waiting > 0);
        drop(st);
        if wake_caller {
            self.caller_cv.notify_one();
        }
        if wake_workers {
            self.work_cv.notify_all();
        }
        pending
    }

    #[allow(clippy::too_many_arguments)]
    fn feed_rest(
        self: &Arc<Self>,
        mut r: Box<dyn Read + Send>,
        mut base: u64,
        mut len: usize,
        mut scanned: usize,
        mut level: u32,
        mut buf: Vec<u8>,
        mut found: Vec<(u64, u32)>,
    ) {
        let mut fresh: Vec<u64> = Vec::new();
        let mut cur_chunk = self.chunk;
        #[cfg(test)]
        let mut next_lie = self.lie_every.map(|step| (base * 8).max(step));

        loop {
            {
                let mut st = self.lock();
                while !self.stop.load(Ordering::Acquire) && self.feeder_full(&st) {
                    st.feeder_waits = true;
                    st = self.feed_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    st.feeder_waits = false;
                }
                if self.stop.load(Ordering::Acquire) {
                    return;
                }
            }

            let ask = cur_chunk;
            if buf.len() < len + ask {
                buf.resize(len + ask, 0);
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
                scanned = to;
                for &b in &fresh {
                    if let Some(l) = header_level(&buf[..len], b) {
                        level = l;
                    }
                    found.push((base * 8 + b, level));
                }
            }

            #[cfg(test)]
            if let (Some(step), Some(at)) = (self.lie_every, next_lie.as_mut()) {
                let end_bits = (base + scanned as u64) * 8;
                while *at < end_bits && found.len() < MAX_SEGMENT_CANDIDATES {
                    if *at >= base * 8 {
                        found.push((*at, level));
                    }
                    *at += step;
                }
                found.sort_unstable_by_key(|&(b, _)| b);
                found.dedup_by_key(|x| x.0);
            }

            // Hold back publishing while fewer than 2 candidates exist so the active block's
            // exact `until` bit bound is known; adapt chunk size up to 2 MiB on large blocks
            // (e.g., high-entropy/text streams).
            if found.len() < 2 && !whole {
                if cur_chunk < (2 << 20) {
                    cur_chunk = (cur_chunk * 2).min(2 << 20);
                }
                let st = self.lock();
                let shown = st.segs.back().map_or(0, |s| s.end());
                if st.want <= shown || base + (len as u64) < st.want {
                    continue;
                }
            }

            let cut = if whole { None } else { found.pop() };
            let from = match cut {
                Some((bit, _)) => (bit / 8 - base) as usize & !3,
                None => len.saturating_sub(TAIL) & !3,
            };
            let carry = len - from;
            let next = if last {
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

            let publish_buf = std::mem::replace(&mut buf, next);
            let pending = self.publish_segment(
                publish_buf,
                len,
                base,
                last,
                scanned,
                &mut found,
                cut,
                carry,
            );
            if pending > 1 {
                self.ensure_workers(pending - 1);
            }
            if last {
                return;
            }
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

struct Segments {
    shared: Arc<Shared>,
    cur: Option<Arc<Segment>>,
    across: Vec<u8>,
}

impl Source for Segments {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let upto = from.saturating_add(want as u64);
        let serves = |s: &Segment| s.base <= from && (upto <= s.end() || s.last);
        let mut across_eof = false;
        if !self.cur.as_deref().is_some_and(serves) {
            let mut st = self.shared.lock();
            self.cur = loop {
                if let Some(s) = st.segs.iter().find(|s| serves(s)) {
                    break Some(s.clone());
                }
                if let Some(back) = st.segs.back() {
                    if back.last || back.end() >= upto {
                        across_eof = back.last;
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
                }
                if self.shared.stop.load(Ordering::Acquire) {
                    return Err(ErrorKind::Cancelled);
                }
                if st.source_failed {
                    let kind = st
                        .source_error
                        .as_ref()
                        .map_or(io::ErrorKind::Other, io::Error::kind);
                    let msg = st
                        .source_error
                        .as_ref()
                        .map_or_else(|| "the input failed".into(), ToString::to_string);
                    return Err(ErrorKind::Io(kind, msg));
                }
                if st.eof {
                    self.across.clear();
                    across_eof = true;
                    break None;
                }
                st.want = st.want.max(upto);
                st = self.shared.wait_caller(st);
            };
        }
        Ok(match &self.cur {
            Some(s) => (&s.data()[(from - s.base) as usize..], s.last),
            None => (&self.across, across_eof),
        })
    }

    fn release(&mut self, upto: u64) {
        if self.cur.as_ref().is_some_and(|s| s.end() <= upto) {
            self.cur = None;
        }
        let mut st = self.shared.lock();
        let mut freed = false;
        while st.segs.front().is_some_and(|s| s.end() <= upto) {
            if let Some(seg) = st.segs.pop_front() {
                st.held = st.held.saturating_sub(seg.len);
                self.shared.recycle_in_locked(&mut st, seg);
                freed = true;
            }
        }
        if freed && st.feeder_waits && !self.shared.feeder_full(&st) {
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
    feeder: Option<JoinHandle<()>>,
    source: Option<Box<dyn Read + Send>>,
    started: bool,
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
        let free_cap = (total_cores + 2).min(MAX_FREE_OUT).min(window);
        let shared = Arc::new(Shared {
            first_chunk: first_chunk.max(64),
            chunk: chunk.max(64),
            window,
            floor,
            free_cap,
            max_workers: workers,
            k,
            #[cfg(test)]
            lie_every,
            stop: AtomicBool::new(false),
            non_open_streak: AtomicUsize::new(0),
            workers: Mutex::new(Vec::with_capacity(workers)),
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
                #[cfg(test)]
                stats: Stats::default(),
            }),
            caller_cv: Condvar::new(),
            work_cv: Condvar::new(),
            feed_cv: Condvar::new(),
        });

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
            feeder: None,
            source: Some(Box::new(r)),
            started: false,
        }
    }

    /// Perform the synchronous first chunk read (`FIRST_CHUNK`), sizing workers to the actual
    /// input backlog and skipping the feeder thread altogether when EOF is already reached.
    fn ensure_started(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let Some(mut r) = self.source.take() else {
            return;
        };

        let ask = self.shared.first_chunk;
        let mut buf = vec![0u8; ask];
        let n = match catch_unwind(AssertUnwindSafe(|| {
            crate::read::read_full(&mut r, &mut buf[..ask])
        })) {
            Ok(Ok(n)) => n,
            Ok(Err(e)) => {
                self.shared.source_failed(e);
                return;
            }
            Err(_) => {
                self.shared
                    .source_failed(io::Error::other("the input's reader panicked"));
                return;
            }
        };
        let len = n;
        let last = n < ask;
        let to = last_probe(len);
        let mut fresh = Vec::new();
        let mut found: Vec<(u64, u32)> = Vec::new();
        let mut level = 9u32;
        if to > 0 {
            find_blocks(&buf[..len], 0, to, &mut fresh);
            for &b in &fresh {
                if let Some(l) = header_level(&buf[..len], b) {
                    level = l;
                }
                found.push((b, level));
            }
        }

        #[cfg(test)]
        if let Some(step) = self.shared.lie_every {
            let end_bits = (to as u64) * 8;
            let mut at = step;
            while at < end_bits && found.len() < MAX_SEGMENT_CANDIDATES {
                found.push((at, level));
                at += step;
            }
            found.sort_unstable_by_key(|&(b, _)| b);
            found.dedup_by_key(|x| x.0);
        }

        if last {
            // Entire input fit in FIRST_CHUNK: zero feeder thread and exact block-matched workers.
            let ncands = found.len();
            let _ = self
                .shared
                .publish_segment(buf, len, 0, true, to, &mut found, None, 0);
            if ncands > 1 {
                self.shared.ensure_workers(ncands - 1);
            }
            return;
        }

        // Input continues past FIRST_CHUNK: publish any complete leading blocks and start feeder.
        let (next_base, next_len, next_scanned, next_buf, next_found) = if found.len() >= 2 {
            let cut = found.pop();
            let from = match cut {
                Some((bit, _)) => (bit / 8) as usize & !3,
                None => len.saturating_sub(TAIL) & !3,
            };
            let carry = len - from;
            let mut next = vec![0u8; carry + self.shared.chunk + self.shared.chunk / 4];
            next[..carry].copy_from_slice(&buf[from..len]);
            let pending = self
                .shared
                .publish_segment(buf, len, 0, false, to, &mut found, cut, carry);
            let mut nf = Vec::new();
            nf.extend(cut);
            if pending > 1 {
                self.shared.ensure_workers(pending - 1);
            }
            (from as u64, carry, to.saturating_sub(from), next, nf)
        } else {
            (0u64, len, to, buf, found)
        };

        let s_feed = self.shared.clone();
        self.feeder = match std::thread::Builder::new()
            .name("mibz2-read".into())
            .spawn(move || {
                s_feed.feed_rest(
                    r,
                    next_base,
                    next_len,
                    next_scanned,
                    level,
                    next_buf,
                    next_found,
                )
            }) {
            Ok(h) => Some(h),
            Err(e) => {
                self.shared.source_failed(e);
                None
            }
        };
        #[cfg(test)]
        {
            self.shared.lock().stats.feeder_spawned = self.feeder.is_some();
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
        self.ensure_started();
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
                    self.chain.accept(d.end, d.crc);
                    self.cur = Some(d);
                    return Ok(true);
                }
                self.shared.recycle_out(d.bytes);
            }
        }

        // Exact fallback for EOF, errors, false magics, or missed candidates.
        self.release_cur();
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
                #[cfg(test)]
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
        let spent = self.cur.take();
        let mut st = shared.lock();
        if let Some(d) = spent {
            shared.recycle_out_locked(&mut st, d.bytes);
        }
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
                let d = self.pop_locked(&mut st);
                #[cfg(test)]
                if d.is_some() {
                    st.stats.blocks += 1;
                }
                return d;
            }
            if let Some(job) = shared.claim_head_or_steal_locked(&mut st) {
                #[cfg(test)]
                {
                    st.stats.caller_decoded += 1;
                }
                drop(st);
                shared.decode_job(&mut self.dec, self.k, job);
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
            self.shared.work_cv.notify_all();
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
        // Leave a feeder blocked inside its source's `read` to finish it, matching `BzReader`.
        if let Some(h) = self.feeder.take().filter(|h| h.is_finished()) {
            let _ = h.join();
        }
        // `stop` is already set (`Release`), so `ensure_workers` cannot spawn past this drain.
        let ws: Vec<_> = {
            let mut g = self
                .shared
                .workers
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            g.drain(..).collect()
        };
        for h in ws {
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
    fn concatenated_streams_zero_repair() {
        // Three concatenated non-empty streams (level 9 + level 9 + level 9): Scanner::at_block
        // must cross every valid END_MAGIC boundary with zero serial repairs.
        let p1 = sample_open(200_000);
        let p2 = sample_open(220_000);
        let p3 = sample_open(180_000);
        let mut z = bzip2(&p1, 9);
        z.extend_from_slice(&bzip2(&p2, 9));
        z.extend_from_slice(&bzip2(&p3, 9));
        let mut want = p1;
        want.extend_from_slice(&p2);
        want.extend_from_slice(&p3);

        let p = StreamPool::new(Cursor::new(z), 3, Kernels::detect());
        let (got, err, stats) = drain_pool(p);
        assert_eq!(err, None);
        assert_eq!(got, want);
        assert_eq!(stats.blocks, 3);
        assert_eq!(stats.repaired, 0, "EOS boundaries must not trigger repair");
    }

    #[test]
    fn short_inputs_avoid_excess_threads_and_feeder() {
        // Single-block input inside FIRST_CHUNK: zero workers, zero feeder.
        let one = bzip2(&sample_open(50_000), 9);
        let (got, err, stats) = drain_pool(StreamPool::new(Cursor::new(one), 9, Kernels::detect()));
        assert_eq!(err, None);
        assert_eq!(got.len(), 50_000);
        assert_eq!(stats.workers_spawned, 0);
        assert!(!stats.feeder_spawned);

        // 4-block short input inside FIRST_CHUNK with max_workers=9: at most 3 workers, zero feeder.
        let mut four = Vec::new();
        for _ in 0..4 {
            four.extend_from_slice(&bzip2(&vec![b'a'; 120_000], 1));
        }
        assert!(four.len() < FIRST_CHUNK);
        let (got4, err4, stats4) =
            drain_pool(StreamPool::new(Cursor::new(four), 9, Kernels::detect()));
        assert_eq!(err4, None);
        assert_eq!(got4.len(), 480_000);
        assert!(
            stats4.workers_spawned <= 3,
            "got {}",
            stats4.workers_spawned
        );
        assert!(!stats4.feeder_spawned);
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
        let mut bad_stream_crc = valid.clone();
        let n = bad_stream_crc.len();
        bad_stream_crc[n - 1] ^= 0xFF;
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"junk");
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bz2", b"hello world".to_vec()),
            ("trunc_hdr", b"BZh".to_vec()),
            ("trunc_mid", valid[..valid.len() / 2].to_vec()),
            ("trunc_end", valid[..valid.len() - 2].to_vec()),
            ("bad_crc", bad_crc),
            ("bad_stream_crc", bad_stream_crc),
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

    #[test]
    fn source_error_across_stitched_segments() {
        struct FailAt {
            data: Vec<u8>,
            pos: usize,
            fail_at: usize,
        }
        impl io::Read for FailAt {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.pos >= self.fail_at {
                    return Err(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "injected stream error",
                    ));
                }
                let take = buf.len().min(self.fail_at - self.pos);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                Ok(take)
            }
        }

        // Large enough to span FIRST_CHUNK + CHUNK + a third segment so Segments::view stitches
        // across segments when repairing the interrupted trailing block.
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let plain: Vec<u8> = (0..1_600_000)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s >> 56) as u8
            })
            .collect();
        let z = bzip2(&plain, 9);
        assert!(
            z.len() > FIRST_CHUNK + CHUNK + 100_000,
            "need compressed stream > FIRST_CHUNK + CHUNK, got {}",
            z.len()
        );
        let fail_at = FIRST_CHUNK + CHUNK + 40_000;

        let make = || FailAt {
            data: z.clone(),
            pos: 0,
            fail_at,
        };

        // Direct StreamPool::build with small segments to force stitched self.across views.
        let mut p = StreamPool::build(make(), 3, Kernels::detect(), 16 << 10, 32 << 10, None);
        let err = loop {
            match p.next_block() {
                Ok(Some(_)) => {}
                Ok(None) => panic!("expected BrokenPipe error from StreamPool::build"),
                Err(e) => break e,
            }
        };
        assert_eq!(
            err.kind(),
            io::ErrorKind::BrokenPipe,
            "expected BrokenPipe from StreamPool::build, got {err:?}"
        );

        // Public BzReader::parallel parity with BzReader::new.
        let mut ref_out = Vec::new();
        let ref_err = crate::BzReader::new(make())
            .read_to_end(&mut ref_out)
            .unwrap_err();
        assert_eq!(ref_err.kind(), io::ErrorKind::BrokenPipe);

        let mut out = Vec::new();
        let par_err = crate::BzReader::parallel(make(), 10)
            .read_to_end(&mut out)
            .unwrap_err();
        assert_eq!(
            par_err.kind(),
            io::ErrorKind::BrokenPipe,
            "BzReader::parallel must propagate BrokenPipe, got {par_err:?}"
        );
    }
}
