//! Re-organised public streaming `impl Read` decoder (`reader-responsibility-reorg`).
//! Zero unsafe code, zero magic-finder pre-pass, zero speculation, exact streaming `Read`
//! and exact `Error { kind, block, bit }` + pre-error byte prefix parity with `BzReader`.
#![forbid(unsafe_code)]

use crate::bits::Bits;
use crate::block::{
    self, BlockU8, ItemU8, ScanScratch, SymU8, Symbols, END_MAGIC,
};
use crate::bwt::OpenCells;
use crate::stream::Source;
use crate::{decode_block, decode_owned, Error, ErrorKind, Kernels, Scratch};
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// Compacting input window constants for `DirectSource` (no separate feeder thread).
const DIRECT_CHUNK: usize = 512 << 10;
const DIRECT_COMPACT: usize = 512 << 10;
const DIRECT_LOOKAHEAD: usize = 1 << 20;
const MAX_ITEM: usize = 64 << 20;

/// Ready-bytes memory cap matching production `src/parallel.rs` (`#1129`).
const READY_BYTES: usize = 12 << 20;
/// Output buffer pooling threshold matching `src/parallel.rs`.
const POOLED_FROM: usize = 64 << 10;
/// Cap on recycled output buffer bytes.
const FREE_OUT_BYTES: usize = 48 << 20;

/// Exact run-bomb-immune thresholds for `ReaderRunt` offloading.
const RUNT_MAX_SYMS: usize = 1024;
const RUNT_MAX_ROWS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReorgMode {
    /// W + 2 threads: DirectSource scanner + W workers + ordered caller (ReaderRunt + SymU8 + piggyback).
    Lean,
    /// W + 2 threads: Lean + caller steals queued Jobs (preferring `taken`) when waiting on Ready.
    CallerHelp,
    /// W + 1 threads: caller drives DirectSource scanner + ordered delivery + ReaderRunt; W workers decode full blocks.
    CallerScan,
}

#[derive(Default, Debug, Clone)]
pub struct ReorgMetrics {
    pub jobs_pushed: u64,
    pub runts_offloaded: u64,
    pub caller_helped_jobs: u64,
    pub worker_wakeups: u64,
    pub scan_work_ns: u64,
    pub scan_wait_ns: u64,
    pub work_decode_ns: u64,
    pub work_wait_ns: u64,
    pub caller_wait_ns: u64,
    pub caller_runt_ns: u64,
    pub caller_help_ns: u64,
    pub max_sym_cap: u64,
    pub scanner_exec_ns: u64,
    pub scanner_delay_ns: u64,
    pub scanner_nvcsw: u64,
    pub workers_exec_ns: u64,
    pub workers_delay_ns: u64,
    pub workers_nvcsw: u64,
    pub caller_exec_ns: u64,
    pub caller_delay_ns: u64,
    pub caller_nvcsw: u64,
}

#[derive(Default)]
struct Counters {
    jobs_pushed: AtomicU64,
    runts_offloaded: AtomicU64,
    caller_helped_jobs: AtomicU64,
    worker_wakeups: AtomicU64,
    scan_work_ns: AtomicU64,
    scan_wait_ns: AtomicU64,
    work_decode_ns: AtomicU64,
    work_wait_ns: AtomicU64,
    caller_wait_ns: AtomicU64,
    caller_runt_ns: AtomicU64,
    caller_help_ns: AtomicU64,
    max_sym_cap: AtomicU64,
    scanner_exec_ns: AtomicU64,
    scanner_delay_ns: AtomicU64,
    scanner_nvcsw: AtomicU64,
    workers_exec_ns: AtomicU64,
    workers_delay_ns: AtomicU64,
    workers_nvcsw: AtomicU64,
    caller_exec_ns: AtomicU64,
    caller_delay_ns: AtomicU64,
    caller_nvcsw: AtomicU64,
}

impl Counters {
    fn snapshot(&self) -> ReorgMetrics {
        ReorgMetrics {
            jobs_pushed: self.jobs_pushed.load(Ordering::Relaxed),
            runts_offloaded: self.runts_offloaded.load(Ordering::Relaxed),
            caller_helped_jobs: self.caller_helped_jobs.load(Ordering::Relaxed),
            worker_wakeups: self.worker_wakeups.load(Ordering::Relaxed),
            scan_work_ns: self.scan_work_ns.load(Ordering::Relaxed),
            scan_wait_ns: self.scan_wait_ns.load(Ordering::Relaxed),
            work_decode_ns: self.work_decode_ns.load(Ordering::Relaxed),
            work_wait_ns: self.work_wait_ns.load(Ordering::Relaxed),
            caller_wait_ns: self.caller_wait_ns.load(Ordering::Relaxed),
            caller_runt_ns: self.caller_runt_ns.load(Ordering::Relaxed),
            caller_help_ns: self.caller_help_ns.load(Ordering::Relaxed),
            max_sym_cap: self.max_sym_cap.load(Ordering::Relaxed),
            scanner_exec_ns: self.scanner_exec_ns.load(Ordering::Relaxed),
            scanner_delay_ns: self.scanner_delay_ns.load(Ordering::Relaxed),
            scanner_nvcsw: self.scanner_nvcsw.load(Ordering::Relaxed),
            workers_exec_ns: self.workers_exec_ns.load(Ordering::Relaxed),
            workers_delay_ns: self.workers_delay_ns.load(Ordering::Relaxed),
            workers_nvcsw: self.workers_nvcsw.load(Ordering::Relaxed),
            caller_exec_ns: self.caller_exec_ns.load(Ordering::Relaxed),
            caller_delay_ns: self.caller_delay_ns.load(Ordering::Relaxed),
            caller_nvcsw: self.caller_nvcsw.load(Ordering::Relaxed),
        }
    }

    #[cfg(reorg_trace)]
    fn note_cap(&self, cap: usize) {
        self.max_sym_cap.fetch_max(cap as u64, Ordering::Relaxed);
    }
}

#[cfg(reorg_trace)]
fn read_sched() -> (u64, u64, u64) {
    let sched = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    let mut it = sched.split_whitespace();
    let exec_ns = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let delay_ns = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap_or_default();
    let mut nvcsw = 0u64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            nvcsw = rest.trim().parse().unwrap_or(0);
            break;
        }
    }
    (exec_ns, delay_ns, nvcsw)
}

/// Exact run-bomb-immune check: true iff `sym` has <= `RUNT_MAX_SYMS` symbols,
/// no symbol 256, no `RunTooLong`/`BlockTooLong`, and exact expanded RLE2 rows <= `RUNT_MAX_ROWS`.
#[inline]
pub fn is_safe_tiny_runt(sym: &SymU8, max_len: usize) -> bool {
    if sym.bytes.len() > RUNT_MAX_SYMS || !sym.patch256.is_empty() {
        return false;
    }
    let mut rows: usize = 0;
    let mut run: u32 = 0;
    let mut weight: u32 = 1;
    for &s in &sym.bytes {
        if s <= 1 {
            if weight >= 2 * 1024 * 1024 {
                return false;
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
        } else {
            if run != 0 {
                rows = rows.saturating_add(run as usize);
                if rows > RUNT_MAX_ROWS || rows > max_len {
                    return false;
                }
                run = 0;
                weight = 1;
            }
            rows += 1;
            if rows > RUNT_MAX_ROWS || rows > max_len {
                return false;
            }
        }
    }
    if run != 0 {
        rows = rows.saturating_add(run as usize);
    }
    rows <= RUNT_MAX_ROWS && rows <= max_len
}

/// Widen `SymU8` into a caller/worker-private L2-hot `Vec<u16>` plus trailing `eob`.
#[inline]
fn widen_into(src: &BlockU8, dst: &mut Vec<u16>) {
    let n = src.syms.bytes.len();
    dst.clear();
    dst.reserve(n + 1);
    dst.extend(src.syms.bytes.iter().map(|&b| u16::from(b)));
    for &p in &src.syms.patch256 {
        dst[p as usize] = 256;
    }
    dst.push(src.eob);
}

/// Streaming `Source` pulling directly from `R: Read` into a single compacting buffer
/// (eliminates the `mibz2-read` feeder thread and `sync_channel` chunk copies).
struct DirectSource<R> {
    r: R,
    buf: Vec<u8>,
    base: u64,
    released: u64,
    eof: bool,
    io_err: Option<io::Error>,
}

impl<R: Read> DirectSource<R> {
    fn new(r: R) -> Self {
        Self {
            r,
            buf: Vec::with_capacity(DIRECT_LOOKAHEAD + DIRECT_CHUNK),
            base: 0,
            released: 0,
            eof: false,
            io_err: None,
        }
    }
}

impl<R: Read> Source for DirectSource<R> {
    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let need_abs = from.saturating_add(want as u64);
        while !self.eof && self.base + (self.buf.len() as u64) < need_abs {
            let drop_n = (self.released - self.base) as usize;
            if drop_n == self.buf.len() {
                self.buf.clear();
                self.base = self.released;
            } else if drop_n >= DIRECT_COMPACT {
                self.buf.drain(..drop_n);
                self.base = self.released;
            }
            let cur = self.buf.len();
            let ask = ((need_abs - (self.base + cur as u64)) as usize).max(DIRECT_CHUNK);
            self.buf.resize(cur + ask, 0);
            match self.r.read(&mut self.buf[cur..]) {
                Ok(0) => {
                    self.buf.truncate(cur);
                    self.eof = true;
                }
                Ok(n) => {
                    self.buf.truncate(cur + n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    self.buf.truncate(cur);
                }
                Err(e) => {
                    self.buf.truncate(cur);
                    self.io_err = Some(e);
                    return Err(ErrorKind::Cancelled);
                }
            }
        }
        let i = (from - self.base) as usize;
        Ok((self.buf.get(i..).unwrap_or(&[]), self.eof))
    }

    fn release(&mut self, upto: u64) {
        self.released = self.released.max(upto);
    }
}

enum ScanState {
    Header { first: bool },
    Stream { level: u32, combined: u32 },
    Done,
}

enum EventU8 {
    Block {
        index: u64,
        bit: u64,
        block: BlockU8,
    },
    Done,
}

struct ScannerU8<S> {
    src: S,
    bit: u64,
    state: ScanState,
    blocks: u64,
    lookahead: usize,
    scratch: ScanScratch,
}

impl<S: Source> ScannerU8<S> {
    fn new(src: S) -> Self {
        Self {
            src,
            bit: 0,
            state: ScanState::Header { first: true },
            blocks: 0,
            lookahead: DIRECT_LOOKAHEAD,
            scratch: ScanScratch::default(),
        }
    }

    fn next(&mut self, mut sym_buf: SymU8) -> Result<EventU8, (Error, SymU8)> {
        loop {
            match self.state {
                ScanState::Done => return Ok(EventU8::Done),
                ScanState::Header { first } => {
                    let at = self.bit;
                    let err = |kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    };
                    let (data, eof) = match self.src.view(at / 8, 4) {
                        Ok(v) => v,
                        Err(k) => return Err((err(k), sym_buf)),
                    };
                    if data.is_empty() && eof {
                        if first {
                            return Err((err(ErrorKind::Empty), sym_buf));
                        }
                        self.state = ScanState::Done;
                        continue;
                    }
                    match data {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                            self.state = ScanState::Stream {
                                level: (l - b'0') as u32,
                                combined: 0,
                            };
                            self.bit += 32;
                        }
                        _ => {
                            return Err((
                                err(if first {
                                    ErrorKind::NotBz2
                                } else {
                                    ErrorKind::TrailingData
                                }),
                                sym_buf,
                            ))
                        }
                    }
                }
                ScanState::Stream { level, combined } => {
                    let at = self.bit;
                    let index = self.blocks;
                    let err = |kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    };
                    let base = at / 8;
                    let (data, eof) = match self.src.view(base, self.lookahead) {
                        Ok(v) => v,
                        Err(k) => return Err((err(k), sym_buf)),
                    };
                    let mut br = Bits::at(data, at % 8);
                    let at_end = {
                        let mut probe = Bits::at(data, at % 8);
                        ((probe.bits(24) as u64) << 24 | probe.bits(24) as u64) == END_MAGIC
                    };
                    let given = if at_end {
                        SymU8::default()
                    } else {
                        std::mem::take(&mut sym_buf)
                    };
                    let item = block::read_item_u8_with_scratch(
                        &mut br,
                        level,
                        given,
                        &mut self.scratch,
                    );
                    let used = br.bit_pos() - at % 8;
                    if br.overran() {
                        if eof {
                            let s = match item {
                                Ok(ItemU8::Block(b)) => b.syms,
                                Ok(ItemU8::End(_)) => sym_buf,
                                Err((_, s)) => s,
                            };
                            return Err((err(ErrorKind::Truncated), s));
                        }
                        if self.lookahead >= MAX_ITEM {
                            let s = match item {
                                Ok(ItemU8::Block(b)) => b.syms,
                                Ok(ItemU8::End(_)) => sym_buf,
                                Err((_, s)) => s,
                            };
                            return Err((err(ErrorKind::BlockTooLarge), s));
                        }
                        self.lookahead = (self.lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                        match item {
                            Ok(ItemU8::Block(b)) => sym_buf = b.syms,
                            Ok(ItemU8::End(_)) => {}
                            Err((_, s)) => sym_buf = s,
                        }
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
                    match item {
                        Ok(ItemU8::End(stored)) => {
                            if stored != combined {
                                return Err((
                                    err(ErrorKind::StreamCrc {
                                        stored,
                                        computed: combined,
                                    }),
                                    sym_buf,
                                ));
                            }
                            self.bit = self.bit.div_ceil(8) * 8;
                            self.state = ScanState::Header { first: false };
                        }
                        Ok(ItemU8::Block(block)) => {
                            self.state = ScanState::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ block.crc,
                            };
                            self.blocks += 1;
                            return Ok(EventU8::Block {
                                index,
                                bit: at,
                                block,
                            });
                        }
                        Err((kind, s)) => return Err((err(kind), s)),
                    }
                }
            }
        }
    }
}

struct Job {
    place: u64,
    bit: u64,
    block: BlockU8,
}

enum ReadyEntry {
    Done(Vec<u8>),
    Runt { bit: u64, block: BlockU8 },
    Err(Error),
    IoErr(io::Error),
}

impl ReadyEntry {
    fn ready_bytes(&self) -> usize {
        match self {
            ReadyEntry::Done(v) => v.len(),
            ReadyEntry::Runt { block, .. } => block.syms.bytes.len(),
            ReadyEntry::Err(_) | ReadyEntry::IoErr(_) => 0,
        }
    }
}

struct ReadyRing {
    ring: Vec<Option<(u64, ReadyEntry)>>,
    over: BTreeMap<u64, ReadyEntry>,
    bytes: usize,
}

impl ReadyRing {
    fn new(slots: u64) -> Self {
        let n = (slots.max(2) as usize).next_power_of_two();
        Self {
            ring: (0..n).map(|_| None).collect(),
            over: BTreeMap::new(),
            bytes: 0,
        }
    }

    fn slot(&self, place: u64) -> usize {
        (place as usize) & (self.ring.len() - 1)
    }

    fn insert(&mut self, place: u64, entry: ReadyEntry) {
        let _ = self.remove(place);
        self.bytes += entry.ready_bytes();
        let i = self.slot(place);
        if self.ring[i].is_none() {
            self.ring[i] = Some((place, entry));
        } else {
            self.over.insert(place, entry);
        }
    }

    fn remove(&mut self, place: u64) -> Option<ReadyEntry> {
        let i = self.slot(place);
        let e = if self.ring[i].as_ref().is_some_and(|(p, _)| *p == place) {
            self.ring[i].take().map(|(_, r)| r)
        } else {
            self.over.remove(&place)
        }?;
        self.bytes -= e.ready_bytes();
        Some(e)
    }
}

/// Job queue + piggybacked `SymU8` recycling pool under one mutex!
struct JobQueue {
    q: VecDeque<Job>,
    free_syms: Vec<SymU8>,
    closed: bool,
    waiting: usize,
}

struct Jobs {
    mu: Mutex<JobQueue>,
    cv: Condvar,
}

impl Jobs {
    fn new(cap: usize) -> Self {
        Self {
            mu: Mutex::new(JobQueue {
                q: VecDeque::with_capacity(cap),
                free_syms: Vec::with_capacity(cap),
                closed: false,
                waiting: 0,
            }),
            cv: Condvar::new(),
        }
    }

    /// Push a job AND piggyback-pop a recycled `SymU8` under the SAME mutex acquisition!
    fn push_and_pop_sym(&self, job: Job, counters: &Counters) -> (SymU8, usize) {
        let mut q = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        q.q.push_back(job);
        let qlen = q.q.len();
        let sym = q.free_syms.pop().unwrap_or_default();
        let wake = q.waiting > 0;
        drop(q);
        #[cfg(reorg_trace)]
        {
            counters.jobs_pushed.fetch_add(1, Ordering::Relaxed);
            if wake {
                counters.worker_wakeups.fetch_add(1, Ordering::Relaxed);
            }
        }
        let _ = counters;
        if wake {
            self.cv.notify_one();
        }
        (sym, qlen)
    }

    /// Worker pops next job AND piggyback-returns its spent `SymU8` under the SAME mutex!
    fn recv_with_sym(&self, mut spent: Option<SymU8>, counters: &Counters) -> Option<Job> {
        let mut q = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = spent.take() {
            if s.bytes.capacity() > 0 && q.free_syms.len() < 64 {
                q.free_syms.push(s);
            }
        }
        loop {
            if let Some(j) = q.q.pop_front() {
                return Some(j);
            }
            if q.closed {
                return None;
            }
            #[cfg(reorg_trace)]
            let t0 = std::time::Instant::now();
            q.waiting += 1;
            q = self.cv.wait(q).unwrap_or_else(|e| e.into_inner());
            q.waiting -= 1;
            #[cfg(reorg_trace)]
            counters
                .work_wait_ns
                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
            let _ = counters;
        }
    }

    /// Caller-Help non-blocking pop: prefers `preferred_place` if present, else pops front.
    fn try_pop_for_caller(&self, preferred_place: u64, spent: Option<SymU8>) -> Option<Job> {
        let mut q = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = spent {
            if s.bytes.capacity() > 0 && q.free_syms.len() < 64 {
                q.free_syms.push(s);
            }
        }
        if let Some(pos) = q.q.iter().position(|j| j.place == preferred_place) {
            q.q.remove(pos)
        } else {
            q.q.pop_front()
        }
    }

    fn return_sym(&self, spent: SymU8) {
        if spent.bytes.capacity() == 0 {
            return;
        }
        let mut q = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        if q.free_syms.len() < 64 {
            q.free_syms.push(spent);
        }
    }

    fn len(&self) -> usize {
        self.mu.lock().unwrap_or_else(|e| e.into_inner()).q.len()
    }

    fn close(&self) {
        let mut q = self.mu.lock().unwrap_or_else(|e| e.into_inner());
        q.closed = true;
        drop(q);
        self.cv.notify_all();
    }
}

struct SharedState {
    ready: ReadyRing,
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
    issued: u64,
    taken: u64,
    end: Option<u64>,
    cancelled: bool,
    reader_waiting: bool,
    scanner_waiting: bool,
    workers_waiting: usize,
}

struct Shared {
    mu: Mutex<SharedState>,
    reader_cv: Condvar,
    scan_cv: Condvar,
    worker_cv: Condvar,
    slots: u64,
    floor: u64,
    counters: Counters,
}

impl Shared {
    fn new(slots: usize, workers: usize) -> Self {
        let slots = (slots.max(workers).max(2)) as u64;
        let floor = ((workers + 2) as u64).min(slots);
        Self {
            mu: Mutex::new(SharedState {
                ready: ReadyRing::new(slots),
                free_out: Vec::new(),
                free_out_bytes: 0,
                issued: 0,
                taken: 0,
                end: None,
                cancelled: false,
                reader_waiting: false,
                scanner_waiting: false,
                workers_waiting: 0,
            }),
            reader_cv: Condvar::new(),
            scan_cv: Condvar::new(),
            worker_cv: Condvar::new(),
            slots,
            floor,
            counters: Counters::default(),
        }
    }

    #[inline]
    fn full(&self, st: &SharedState) -> bool {
        let in_flight = st.issued.saturating_sub(st.taken);
        in_flight >= self.slots || (st.ready.bytes >= READY_BYTES && in_flight >= self.floor)
    }

    fn push_free_out(st: &mut SharedState, v: Vec<u8>) {
        let cap = v.capacity();
        if cap >= POOLED_FROM && st.free_out_bytes + cap <= FREE_OUT_BYTES {
            st.free_out_bytes += cap;
            st.free_out.push(v);
        }
    }

    fn pop_free_out(st: &mut SharedState, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            return Vec::with_capacity(n);
        }
        if let Some(mut v) = st.free_out.pop() {
            st.free_out_bytes = st.free_out_bytes.saturating_sub(v.capacity());
            v.clear();
            v
        } else {
            Vec::with_capacity(n)
        }
    }
}

/// Decode one `BlockU8` using production `decode_owned` on a worker/caller private L2-hot `Vec<u16>`.
fn decode_job_u8(
    job: Job,
    k: Kernels,
    scratch: &mut Scratch<OpenCells>,
    wide: &mut Vec<u16>,
    shared: &Shared,
) -> (u64, ReadyEntry, SymU8) {
    let place = job.place;
    let bit = job.bit;
    widen_into(&job.block, wide);
    let mut syms_struct = Symbols {
        crc: job.block.crc,
        orig_ptr: job.block.orig_ptr,
        seq_to_unseq: job.block.seq_to_unseq,
        syms: std::mem::take(wide),
        eob: job.block.eob,
        max_len: job.block.max_len,
    };
    let res = catch_unwind(AssertUnwindSafe(|| {
        decode_owned(&mut syms_struct, k, scratch, |n, s| {
            *wide = s;
            let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
            while !st.cancelled && st.ready.bytes >= READY_BYTES && place >= st.taken + shared.floor
            {
                st.workers_waiting += 1;
                st = shared.worker_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                st.workers_waiting -= 1;
            }
            let mut out = Shared::pop_free_out(&mut st, n);
            out.reserve(n.saturating_sub(out.len()));
            out
        })
    }));
    if wide.capacity() == 0 {
        *wide = std::mem::take(&mut syms_struct.syms);
    }
    let entry = match res {
        Ok(Ok(bytes)) => ReadyEntry::Done(bytes),
        Ok(Err(kind)) => ReadyEntry::Err(Error {
            kind,
            block: Some(place),
            bit: Some(bit),
        }),
        Err(_) => {
            *scratch = Scratch::default();
            ReadyEntry::Err(Error {
                kind: ErrorKind::Internal("worker panic".into()),
                block: Some(place),
                bit: Some(bit),
            })
        }
    };
    (place, entry, job.block.syms)
}

fn worker_loop(shared: Arc<Shared>, jobs: Arc<Jobs>, k: Kernels) {
    #[cfg(reorg_trace)]
    let sched0 = read_sched();

    let mut scratch = Scratch::<OpenCells>::default();
    let mut wide: Vec<u16> = Vec::new();
    let mut spent_sym: Option<SymU8> = None;

    while let Some(job) = jobs.recv_with_sym(spent_sym.take(), &shared.counters) {
        #[cfg(reorg_trace)]
        let t0 = std::time::Instant::now();
        let (place, entry, sym) = decode_job_u8(job, k, &mut scratch, &mut wide, &shared);
        #[cfg(reorg_trace)]
        shared
            .counters
            .work_decode_ns
            .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        spent_sym = Some(sym);

        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
        let wake_reader = st.reader_waiting && place == st.taken;
        st.ready.insert(place, entry);
        drop(st);
        if wake_reader {
            shared.reader_cv.notify_one();
        }
    }
    if let Some(s) = spent_sym {
        jobs.return_sym(s);
    }

    #[cfg(reorg_trace)]
    {
        let sched1 = read_sched();
        shared
            .counters
            .workers_exec_ns
            .fetch_add(sched1.0.saturating_sub(sched0.0), Ordering::Relaxed);
        shared
            .counters
            .workers_delay_ns
            .fetch_add(sched1.1.saturating_sub(sched0.1), Ordering::Relaxed);
        shared
            .counters
            .workers_nvcsw
            .fetch_add(sched1.2.saturating_sub(sched0.2), Ordering::Relaxed);
    }
}

fn run_scanner_thread<R: Read + Send + 'static>(
    r: R,
    shared: Arc<Shared>,
    jobs: Arc<Jobs>,
) {
    #[cfg(reorg_trace)]
    let sched0 = read_sched();

    let mut sc = ScannerU8::new(DirectSource::new(r));
    let mut sym_buf = SymU8::default();

    loop {
        {
            let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
            while !st.cancelled && shared.full(&st) {
                #[cfg(reorg_trace)]
                let t0 = std::time::Instant::now();
                st.scanner_waiting = true;
                st = shared.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                #[cfg(reorg_trace)]
                shared
                    .counters
                    .scan_wait_ns
                    .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
            }
            st.scanner_waiting = false;
            if st.cancelled {
                break;
            }
        }

        #[cfg(reorg_trace)]
        let t0 = std::time::Instant::now();
        let ev = sc.next(std::mem::take(&mut sym_buf));
        #[cfg(reorg_trace)]
        shared
            .counters
            .scan_work_ns
            .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);

        match ev {
            Ok(EventU8::Block { index, bit, mut block }) => {
                #[cfg(reorg_trace)]
                shared.counters.note_cap(block.syms.bytes.capacity());

                if is_safe_tiny_runt(&block.syms, block.max_len) {
                    // Copy tiny <= 1 KiB payload so scanner immediately reuses its big `SymU8`!
                    let tiny_bytes = block.syms.bytes.clone();
                    sym_buf = block.syms;
                    block.syms = SymU8 {
                        bytes: tiny_bytes,
                        patch256: Vec::new(),
                    };
                    #[cfg(reorg_trace)]
                    shared
                        .counters
                        .runts_offloaded
                        .fetch_add(1, Ordering::Relaxed);

                    let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                    let place = st.issued;
                    debug_assert_eq!(place, index);
                    st.issued += 1;
                    let wake_reader = st.reader_waiting && place == st.taken;
                    st.ready.insert(place, ReadyEntry::Runt { bit, block });
                    drop(st);
                    if wake_reader {
                        shared.reader_cv.notify_one();
                    }
                } else {
                    let place = {
                        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                        let p = st.issued;
                        debug_assert_eq!(p, index);
                        st.issued += 1;
                        p
                    };
                    let (next_sym, _) = jobs.push_and_pop_sym(
                        Job { place, bit, block },
                        &shared.counters,
                    );
                    sym_buf = next_sym;
                }
            }
            Ok(EventU8::Done) => {
                let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                st.end = Some(st.issued);
                let wake_reader = st.reader_waiting;
                drop(st);
                if wake_reader {
                    shared.reader_cv.notify_one();
                }
                break;
            }
            Err((e, s)) => {
                sym_buf = s;
                let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                let at = st.issued;
                if let Some(ioe) = sc.src.io_err.take() {
                    st.ready.insert(at, ReadyEntry::IoErr(ioe));
                    st.issued += 1;
                    st.end = Some(at + 1);
                } else if e.kind != ErrorKind::Cancelled {
                    st.ready.insert(at, ReadyEntry::Err(e));
                    st.issued += 1;
                    st.end = Some(at + 1);
                } else {
                    st.end = Some(at);
                }
                let wake_reader = st.reader_waiting;
                drop(st);
                if wake_reader {
                    shared.reader_cv.notify_one();
                }
                break;
            }
        }
    }
    let _ = sym_buf;
    jobs.close();

    #[cfg(reorg_trace)]
    {
        let sched1 = read_sched();
        shared
            .counters
            .scanner_exec_ns
            .fetch_add(sched1.0.saturating_sub(sched0.0), Ordering::Relaxed);
        shared
            .counters
            .scanner_delay_ns
            .fetch_add(sched1.1.saturating_sub(sched0.1), Ordering::Relaxed);
        shared
            .counters
            .scanner_nvcsw
            .fetch_add(sched1.2.saturating_sub(sched0.2), Ordering::Relaxed);
    }
}

/// Helper to decode a `ReaderRunt` inline on the caller thread with exact `Error { kind, block, bit }`.
fn decode_runt_inline(
    place: u64,
    bit: u64,
    block: BlockU8,
    k: Kernels,
    scratch: &mut Scratch<OpenCells>,
    wide: &mut Vec<u16>,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    widen_into(&block, wide);
    let syms_struct = Symbols {
        crc: block.crc,
        orig_ptr: block.orig_ptr,
        seq_to_unseq: block.seq_to_unseq,
        syms: std::mem::take(wide),
        eob: block.eob,
        max_len: block.max_len,
    };
    out.clear();
    let res = decode_block(&syms_struct, k, scratch, out);
    *wide = syms_struct.syms;
    res.map(|_| ()).map_err(|kind| Error {
        kind,
        block: Some(place),
        bit: Some(bit),
    })
}

/// Public streaming `impl Read` decoder executing any of the three `ReorgMode` organisations,
/// delivering every decoded block slice in strict stream order to `sink`.
/// Returns `Ok(metrics)` on complete valid stream, or `Err(io::Error)` with the exact
/// `mibz2::Error` wrapped as `InvalidData` (matching `BzReader`) after delivering all prior blocks.
pub fn decode_reorg<R: Read + Send + 'static>(
    r: R,
    workers: usize,
    slots: usize,
    mode: ReorgMode,
    k: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<ReorgMetrics, io::Error> {
    #[cfg(reorg_trace)]
    let caller_sched0 = read_sched();

    let workers = workers.max(1);
    let slots = slots.max(workers + 2);
    let shared = Arc::new(Shared::new(slots, workers));
    let jobs = Arc::new(Jobs::new(slots));

    let mut handles = Vec::with_capacity(workers + 1);
    for wi in 0..workers {
        let s = shared.clone();
        let j = jobs.clone();
        let h = std::thread::Builder::new()
            .name(format!("reorg-w{wi}"))
            .spawn(move || worker_loop(s, j, k))
            .expect("spawn worker");
        handles.push(h);
    }

    // For Lean and CallerHelp, spawn the DirectSource scanner thread;
    // for CallerScan, the caller itself holds the ScannerU8!
    let mut caller_scanner: Option<(ScannerU8<DirectSource<R>>, SymU8, bool)> = None;
    if mode == ReorgMode::CallerScan {
        caller_scanner = Some((ScannerU8::new(DirectSource::new(r)), SymU8::default(), false));
    } else {
        let s = shared.clone();
        let j = jobs.clone();
        let h = std::thread::Builder::new()
            .name("reorg-scan".into())
            .spawn(move || run_scanner_thread(r, s, j))
            .expect("spawn scanner");
        handles.push(h);
    }

    // Lazily allocated caller-side scratch for ReaderRunt and CallerHelp.
    let mut caller_scratch: Option<Scratch<OpenCells>> = None;
    let mut caller_wide: Vec<u16> = Vec::new();
    let mut runt_out: Vec<u8> = Vec::new();
    let mut cur_out: Option<Vec<u8>> = None;
    let mut final_err: Option<io::Error> = None;

    // Helper closure for CallerScan to scan one block when window has room and !eof.
    let scan_one_on_caller = |cs: &mut (ScannerU8<DirectSource<R>>, SymU8, bool),
                              shared: &Shared,
                              jobs: &Jobs|
     -> bool {
        if cs.2 {
            return false;
        }
        {
            let st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
            if st.cancelled || shared.full(&st) {
                return false;
            }
        }
        #[cfg(reorg_trace)]
        let t0 = std::time::Instant::now();
        let ev = cs.0.next(std::mem::take(&mut cs.1));
        #[cfg(reorg_trace)]
        shared
            .counters
            .scan_work_ns
            .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        match ev {
            Ok(EventU8::Block { index, bit, mut block }) => {
                #[cfg(reorg_trace)]
                shared.counters.note_cap(block.syms.bytes.capacity());
                if is_safe_tiny_runt(&block.syms, block.max_len) {
                    let tiny_bytes = block.syms.bytes.clone();
                    cs.1 = block.syms;
                    block.syms = SymU8 {
                        bytes: tiny_bytes,
                        patch256: Vec::new(),
                    };
                    #[cfg(reorg_trace)]
                    shared
                        .counters
                        .runts_offloaded
                        .fetch_add(1, Ordering::Relaxed);
                    let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                    let place = st.issued;
                    debug_assert_eq!(place, index);
                    st.issued += 1;
                    st.ready.insert(place, ReadyEntry::Runt { bit, block });
                } else {
                    let place = {
                        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                        let p = st.issued;
                        debug_assert_eq!(p, index);
                        st.issued += 1;
                        p
                    };
                    let (next_sym, _) = jobs.push_and_pop_sym(
                        Job { place, bit, block },
                        &shared.counters,
                    );
                    cs.1 = next_sym;
                }
                true
            }
            Ok(EventU8::Done) => {
                cs.2 = true;
                let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                st.end = Some(st.issued);
                drop(st);
                jobs.close();
                false
            }
            Err((e, s)) => {
                cs.1 = s;
                cs.2 = true;
                let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                let at = st.issued;
                if let Some(ioe) = cs.0.src.io_err.take() {
                    st.ready.insert(at, ReadyEntry::IoErr(ioe));
                    st.issued += 1;
                    st.end = Some(at + 1);
                } else if e.kind != ErrorKind::Cancelled {
                    st.ready.insert(at, ReadyEntry::Err(e));
                    st.issued += 1;
                    st.end = Some(at + 1);
                } else {
                    st.end = Some(at);
                }
                drop(st);
                jobs.close();
                false
            }
        }
    };

    // Main ordered delivery loop
    'outer: loop {
        // Recycle previous delivered output buffer under the same lock as checking Ready[taken]
        let prev_out = cur_out.take();

        // For CallerScan: keep workers fed before delivering if queue is low
        if let Some(cs) = caller_scanner.as_mut() {
            if !cs.2 {
                let mut burst = 0;
                while burst < 2 && jobs.len() < workers {
                    if !scan_one_on_caller(cs, &shared, &jobs) {
                        break;
                    }
                    burst += 1;
                }
            }
        }

        let mut spent_opt = prev_out;
        let (place, entry) = loop {
            let (maybe_entry, taken_now, done_now, can_scan_more) = {
                let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(v) = spent_opt.take() {
                    Shared::push_free_out(&mut st, v);
                }
                let taken = st.taken;
                if let Some(e) = st.ready.remove(taken) {
                    st.taken += 1;
                    let wake_scan = st.scanner_waiting;
                    let wake_work = st.workers_waiting > 0;
                    drop(st);
                    if wake_scan {
                        shared.scan_cv.notify_one();
                    }
                    if wake_work {
                        shared.worker_cv.notify_all();
                    }
                    break (taken, e);
                }
                if st.end == Some(taken) {
                    break 'outer;
                }
                let can_scan = !shared.full(&st);
                (None::<ReadyEntry>, taken, false, can_scan)
            };
            let _ = (maybe_entry, done_now);

            // Mode-specific active work instead of sleeping:
            if let Some(cs) = caller_scanner.as_mut() {
                if !cs.2 && can_scan_more {
                    if scan_one_on_caller(cs, &shared, &jobs) {
                        continue;
                    }
                }
            } else if mode == ReorgMode::CallerHelp {
                if let Some(job) = jobs.try_pop_for_caller(taken_now, None) {
                    #[cfg(reorg_trace)]
                    let t0 = std::time::Instant::now();
                    let sc = caller_scratch.get_or_insert_with(Scratch::<OpenCells>::default);
                    let (jplace, jentry, jsym) =
                        decode_job_u8(job, k, sc, &mut caller_wide, &shared);
                    jobs.return_sym(jsym);
                    #[cfg(reorg_trace)]
                    {
                        shared
                            .counters
                            .caller_helped_jobs
                            .fetch_add(1, Ordering::Relaxed);
                        shared
                            .counters
                            .caller_help_ns
                            .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                    }
                    if jplace == taken_now {
                        // Fast path: we just decoded the exact block we were waiting for!
                        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                        st.taken += 1;
                        let wake_scan = st.scanner_waiting;
                        let wake_work = st.workers_waiting > 0;
                        drop(st);
                        if wake_scan {
                            shared.scan_cv.notify_one();
                        }
                        if wake_work {
                            shared.worker_cv.notify_all();
                        }
                        break (jplace, jentry);
                    } else {
                        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
                        st.ready.insert(jplace, jentry);
                        continue;
                    }
                }
            }

            // Otherwise wait for Ready[taken]
            let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
            let taken = st.taken;
            if let Some(e) = st.ready.remove(taken) {
                st.taken += 1;
                let wake_scan = st.scanner_waiting;
                let wake_work = st.workers_waiting > 0;
                drop(st);
                if wake_scan {
                    shared.scan_cv.notify_one();
                }
                if wake_work {
                    shared.worker_cv.notify_all();
                }
                break (taken, e);
            }
            if st.end == Some(taken) {
                break 'outer;
            }
            // Re-check CallerScan before sleeping so we never miss a freed slot
            if caller_scanner.as_ref().is_some_and(|cs| !cs.2) && !shared.full(&st) {
                continue;
            }
            #[cfg(reorg_trace)]
            let t0 = std::time::Instant::now();
            st.reader_waiting = true;
            st = shared.reader_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.reader_waiting = false;
            #[cfg(reorg_trace)]
            shared
                .counters
                .caller_wait_ns
                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
            drop(st);
        };

        match entry {
            ReadyEntry::Done(bytes) => {
                sink(&bytes);
                cur_out = Some(bytes);
            }
            ReadyEntry::Runt { bit, block } => {
                #[cfg(reorg_trace)]
                let t0 = std::time::Instant::now();
                let sc = caller_scratch.get_or_insert_with(Scratch::<OpenCells>::default);
                let res = decode_runt_inline(
                    place,
                    bit,
                    block,
                    k,
                    sc,
                    &mut caller_wide,
                    &mut runt_out,
                );
                #[cfg(reorg_trace)]
                shared
                    .counters
                    .caller_runt_ns
                    .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                match res {
                    Ok(()) => sink(&runt_out),
                    Err(e) => {
                        final_err = Some(io::Error::new(io::ErrorKind::InvalidData, e));
                        break;
                    }
                }
            }
            ReadyEntry::Err(e) => {
                final_err = Some(io::Error::new(io::ErrorKind::InvalidData, e));
                break;
            }
            ReadyEntry::IoErr(ioe) => {
                final_err = Some(ioe);
                break;
            }
        }
    }

    // Clean shutdown and thread join
    {
        let mut st = shared.mu.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = cur_out.take() {
            Shared::push_free_out(&mut st, v);
        }
        st.cancelled = true;
    }
    shared.scan_cv.notify_all();
    shared.worker_cv.notify_all();
    jobs.close();
    for h in handles {
        let _ = h.join();
    }

    #[cfg(reorg_trace)]
    {
        let caller_sched1 = read_sched();
        shared.counters.caller_exec_ns.fetch_add(
            caller_sched1.0.saturating_sub(caller_sched0.0),
            Ordering::Relaxed,
        );
        shared.counters.caller_delay_ns.fetch_add(
            caller_sched1.1.saturating_sub(caller_sched0.1),
            Ordering::Relaxed,
        );
        shared.counters.caller_nvcsw.fetch_add(
            caller_sched1.2.saturating_sub(caller_sched0.2),
            Ordering::Relaxed,
        );
    }

    if let Some(e) = final_err {
        Err(e)
    } else {
        Ok(shared.counters.snapshot())
    }
}
