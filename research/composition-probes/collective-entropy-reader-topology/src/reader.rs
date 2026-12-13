#![forbid(unsafe_code)]
//! Alternative streaming `impl Read + BufRead` reader-scanner-worker topologies:
//! - `R1_zero_feeder` / `R3_zf_collective`: `W + 2` threads (`1` direct-read scanner + `W` workers + caller), `2 * W` slots.
//! - `R2_caller_scanner` / `R4_cs_collective`: `W + 1` threads (`W` workers + caller-is-scanner), `2 * W` slots.
//!
//! All topologies preserve exact streaming `impl Read` + `BufRead`, bounded memory (`READY_BYTES`
//! + bounded `free_out` / `free_syms`), exact in-order byte delivery, and exact `(ErrorKind,
//! block, bit)` malformed-input parity without whole-file buffering or whole-file fallback.

use crate::entropy::{read_item_u16, EntropyArm, LocalScanScratch};
use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch, Symbols, END_MAGIC};
use mibz2::bwt::OpenCells;
use mibz2::parallel::READY_BYTES;
use mibz2::{decode_block, Error, ErrorKind, Kernels, Scratch};
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, BufRead, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

const LOOKAHEAD: usize = 2 << 20;
const MAX_ITEM: usize = 64 << 20;
const READ_CHUNK: usize = 1 << 20;
const COMPACT: usize = 4 << 20;
const POOLED_FROM: usize = 64 << 10;

/// Per-thread `/proc/thread-self/schedstat` reading (`run_ns`, `wait_ns`, `slices`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SchedStat {
    pub run_ns: u64,
    pub wait_ns: u64,
    pub slices: u64,
}

pub fn read_thread_schedstat() -> SchedStat {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return SchedStat::default();
    };
    let mut it = s.split_whitespace();
    let run_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let wait_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let slices = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    SchedStat {
        run_ns,
        wait_ns,
        slices,
    }
}

impl SchedStat {
    pub fn delta(self, start: SchedStat) -> SchedStat {
        SchedStat {
            run_ns: self.run_ns.saturating_sub(start.run_ns),
            wait_ns: self.wait_ns.saturating_sub(start.wait_ns),
            slices: self.slices.saturating_sub(start.slices),
        }
    }
}

/// Aggregated topology telemetry collected with zero hot-loop syscalls (read once per thread at exit).
#[derive(Clone, Debug, Default)]
pub struct TopologyStats {
    pub scanner_run_ns: u64,
    pub scanner_wait_ns: u64,
    pub scanner_slices: u64,
    pub scanner_slot_wait_ns: u64,
    pub workers_run_ns: u64,
    pub workers_wait_ns: u64,
    pub workers_slices: u64,
    pub workers_job_wait_ns: u64,
    pub workers_empty_waits: u64,
    pub caller_ready_wait_ns: u64,
    pub caller_scan_ns: u64,
    pub blocks_scanned: u64,
    pub blocks_decoded: u64,
}

#[derive(Default)]
struct SharedStats {
    scanner_run_ns: AtomicU64,
    scanner_wait_ns: AtomicU64,
    scanner_slices: AtomicU64,
    scanner_slot_wait_ns: AtomicU64,
    workers_run_ns: AtomicU64,
    workers_wait_ns: AtomicU64,
    workers_slices: AtomicU64,
    workers_job_wait_ns: AtomicU64,
    workers_empty_waits: AtomicU64,
    caller_ready_wait_ns: AtomicU64,
    caller_scan_ns: AtomicU64,
    blocks_scanned: AtomicU64,
    blocks_decoded: AtomicU64,
}

impl SharedStats {
    fn snapshot(&self) -> TopologyStats {
        TopologyStats {
            scanner_run_ns: self.scanner_run_ns.load(Ordering::Relaxed),
            scanner_wait_ns: self.scanner_wait_ns.load(Ordering::Relaxed),
            scanner_slices: self.scanner_slices.load(Ordering::Relaxed),
            scanner_slot_wait_ns: self.scanner_slot_wait_ns.load(Ordering::Relaxed),
            workers_run_ns: self.workers_run_ns.load(Ordering::Relaxed),
            workers_wait_ns: self.workers_wait_ns.load(Ordering::Relaxed),
            workers_slices: self.workers_slices.load(Ordering::Relaxed),
            workers_job_wait_ns: self.workers_job_wait_ns.load(Ordering::Relaxed),
            workers_empty_waits: self.workers_empty_waits.load(Ordering::Relaxed),
            caller_ready_wait_ns: self.caller_ready_wait_ns.load(Ordering::Relaxed),
            caller_scan_ns: self.caller_scan_ns.load(Ordering::Relaxed),
            blocks_scanned: self.blocks_scanned.load(Ordering::Relaxed),
            blocks_decoded: self.blocks_decoded.load(Ordering::Relaxed),
        }
    }
}

/// Which entropy scanner implementation a reader topology uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScannerBackend {
    /// Shipped `mibz2::block::read_item_with_scratch` (BMI2-dispatched root crate).
    Mibz2Shipped,
    /// Local safe `EntropyArm::E0Shipped` (exact apples-to-apples control).
    LocalE0,
    /// Local safe `EntropyArm::E5FullU16` (collective `ZERO_STREAK` + single-write gated build + fast tail + ov4 K=1 + inline SubLut).
    LocalE5Collective,
}

/// Compacting direct-read streaming source: reads `R` straight into one reusable buffer (no feeder thread).
struct DirectReadSource<R> {
    r: R,
    buf: Vec<u8>,
    base: u64,
    released: u64,
    eof: bool,
    io_err: Option<io::Error>,
}

impl<R: Read> DirectReadSource<R> {
    fn new(r: R) -> Self {
        Self {
            r,
            buf: Vec::with_capacity(LOOKAHEAD + READ_CHUNK),
            base: 0,
            released: 0,
            eof: false,
            io_err: None,
        }
    }

    fn view(&mut self, from: u64, want: usize) -> Result<(&[u8], bool), ErrorKind> {
        let mut off = from.saturating_sub(self.base) as usize;
        if self.buf.len().saturating_sub(off) < want && !self.eof {
            // Compact released prefix before growing
            let drop_n = self.released.saturating_sub(self.base) as usize;
            if drop_n >= COMPACT || (drop_n > 0 && drop_n >= self.buf.len() / 2) {
                let drop_n = drop_n.min(self.buf.len());
                self.buf.copy_within(drop_n.., 0);
                self.buf.truncate(self.buf.len() - drop_n);
                self.base += drop_n as u64;
                off = from.saturating_sub(self.base) as usize;
            }
            let target_len = off + want.max(READ_CHUNK);
            while self.buf.len() < target_len && !self.eof {
                let old_len = self.buf.len();
                let grow = (target_len - old_len).max(READ_CHUNK);
                self.buf.resize(old_len + grow, 0);
                let mut got = 0usize;
                while got < grow {
                    match self.r.read(&mut self.buf[old_len + got..old_len + grow]) {
                        Ok(0) => {
                            self.eof = true;
                            break;
                        }
                        Ok(k) => got += k,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => {
                            self.buf.truncate(old_len + got);
                            self.io_err = Some(e);
                            return Err(ErrorKind::Cancelled);
                        }
                    }
                }
                self.buf.truncate(old_len + got);
            }
        }
        let slice = self.buf.get(off..).unwrap_or(&[]);
        Ok((slice, self.eof))
    }

    fn release(&mut self, upto: u64) {
        if upto > self.released {
            self.released = upto;
        }
    }

    fn take_io_err(&mut self) -> Option<io::Error> {
        self.io_err.take()
    }
}

enum ScanState {
    Header { first: bool },
    Stream { level: u32, combined: u32 },
    Done,
}

enum ScanEvent {
    Block {
        index: u64,
        bit: u64,
        symbols: Symbols,
    },
    Done,
}

struct DirectScanner<R> {
    src: DirectReadSource<R>,
    bit: u64,
    state: ScanState,
    blocks: u64,
    lookahead: usize,
    backend: ScannerBackend,
    mibz2_scratch: ScanScratch,
    local_scratch: LocalScanScratch,
}

fn at_end_magic(data: &[u8], bit: u64) -> bool {
    let mut br = Bits::at(data, bit);
    ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == END_MAGIC
}

impl<R: Read> DirectScanner<R> {
    fn new(r: R, backend: ScannerBackend) -> Self {
        Self {
            src: DirectReadSource::new(r),
            bit: 0,
            state: ScanState::Header { first: true },
            blocks: 0,
            lookahead: LOOKAHEAD,
            backend,
            mibz2_scratch: ScanScratch::default(),
            local_scratch: LocalScanScratch::default(),
        }
    }

    fn take_io_err(&mut self) -> Option<io::Error> {
        self.src.take_io_err()
    }

    fn next_block(&mut self, mut syms: Vec<u16>) -> Result<ScanEvent, Error> {
        loop {
            match self.state {
                ScanState::Done => return Ok(ScanEvent::Done),
                ScanState::Header { first } => {
                    let at = self.bit;
                    let err = |kind| Error {
                        kind,
                        block: None,
                        bit: Some(at),
                    };
                    let (data, eof) = self.src.view(at / 8, 4).map_err(err)?;
                    if data.is_empty() && eof {
                        if first {
                            return Err(err(ErrorKind::Empty));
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
                            return Err(err(if first {
                                ErrorKind::NotBz2
                            } else {
                                ErrorKind::TrailingData
                            }))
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
                    let (data, eof) = self.src.view(base, self.lookahead).map_err(err)?;
                    let bit_off = at % 8;
                    let given = if at_end_magic(data, bit_off) {
                        Vec::new()
                    } else {
                        std::mem::take(&mut syms)
                    };
                    let (item, used, overran) = match self.backend {
                        ScannerBackend::Mibz2Shipped => {
                            let mut br = Bits::at(data, bit_off);
                            let it = block::read_item_with_scratch(
                                &mut br,
                                level,
                                given,
                                &mut self.mibz2_scratch,
                            );
                            (it, br.bit_pos() - bit_off, br.overran())
                        }
                        ScannerBackend::LocalE0 => {
                            let (it, r) = read_item_u16(
                                data,
                                bit_off,
                                level,
                                given,
                                &mut self.local_scratch,
                                EntropyArm::E0Shipped,
                            );
                            (it, r.bit_pos() - bit_off, r.overran(data))
                        }
                        ScannerBackend::LocalE5Collective => {
                            let (it, r) = read_item_u16(
                                data,
                                bit_off,
                                level,
                                given,
                                &mut self.local_scratch,
                                EntropyArm::E5FullU16,
                            );
                            (it, r.bit_pos() - bit_off, r.overran(data))
                        }
                    };
                    if overran {
                        if eof {
                            return Err(err(ErrorKind::Truncated));
                        }
                        if self.lookahead >= MAX_ITEM {
                            return Err(err(ErrorKind::BlockTooLarge));
                        }
                        self.lookahead = (self.lookahead * 2).max(data.len() + 1).min(MAX_ITEM);
                        match item {
                            Ok(Item::Block(b)) => syms = b.syms,
                            Ok(Item::End(_)) => {}
                            Err((_, s)) => syms = s,
                        }
                        continue;
                    }
                    self.bit += used;
                    self.src.release(self.bit / 8);
                    match item.map_err(|(kind, _)| err(kind))? {
                        Item::End(stored) => {
                            if stored != combined {
                                return Err(err(ErrorKind::StreamCrc {
                                    stored,
                                    computed: combined,
                                }));
                            }
                            self.bit = self.bit.div_ceil(8) * 8;
                            self.state = ScanState::Header { first: false };
                        }
                        Item::Block(symbols) => {
                            self.state = ScanState::Stream {
                                level,
                                combined: combined.rotate_left(1) ^ symbols.crc,
                            };
                            self.blocks += 1;
                            return Ok(ScanEvent::Block {
                                index,
                                bit: at,
                                symbols,
                            });
                        }
                    }
                }
            }
        }
    }
}

type Job = (u64, u64, Symbols);
type Res = Result<Vec<u8>, Error>;

struct ReadyRing {
    ring: Vec<Option<(u64, Res)>>,
    over: BTreeMap<u64, Res>,
    len: usize,
    bytes: usize,
}

impl ReadyRing {
    fn new(slots: usize) -> Self {
        let n = slots.max(1).next_power_of_two();
        Self {
            ring: (0..n).map(|_| None).collect(),
            over: BTreeMap::new(),
            len: 0,
            bytes: 0,
        }
    }

    fn slot(&self, place: u64) -> usize {
        (place as usize) & (self.ring.len() - 1)
    }

    fn size(r: &Res) -> usize {
        r.as_ref().map_or(0, Vec::len)
    }

    fn insert(&mut self, place: u64, res: Res) {
        let _ = self.remove(place);
        self.bytes += Self::size(&res);
        self.len += 1;
        let i = self.slot(place);
        if self.ring[i].is_none() {
            self.ring[i] = Some((place, res));
        } else {
            self.over.insert(place, res);
        }
    }

    fn remove(&mut self, place: u64) -> Option<Res> {
        let i = self.slot(place);
        let res = if self.ring[i].as_ref().is_some_and(|(p, _)| *p == place) {
            self.ring[i].take().map(|(_, r)| r)
        } else {
            self.over.remove(&place)
        }?;
        self.len -= 1;
        self.bytes -= Self::size(&res);
        Some(res)
    }

    fn contains(&self, place: u64) -> bool {
        let i = self.slot(place);
        if self.ring[i].as_ref().is_some_and(|(p, _)| *p == place) {
            true
        } else {
            self.over.contains_key(&place)
        }
    }
}

#[derive(Default)]
struct JobQueue {
    q: VecDeque<Job>,
    closed: bool,
    waiting: usize,
}

struct Jobs {
    q: Mutex<JobQueue>,
    cv: Condvar,
}

impl Jobs {
    fn new() -> Self {
        Self {
            q: Mutex::new(JobQueue::default()),
            cv: Condvar::new(),
        }
    }

    fn push(&self, job: Job) {
        let mut q = self.q.lock().unwrap_or_else(|e| e.into_inner());
        q.q.push_back(job);
        let wake = q.waiting > 0;
        drop(q);
        if wake {
            self.cv.notify_one();
        }
    }

    fn len(&self) -> usize {
        self.q.lock().unwrap_or_else(|e| e.into_inner()).q.len()
    }

    fn recv(&self, stats: &SharedStats) -> Option<Job> {
        let mut q = self.q.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(j) = q.q.pop_front() {
                return Some(j);
            }
            if q.closed {
                return None;
            }
            q.waiting += 1;
            let t0 = Instant::now();
            q = self.cv.wait(q).unwrap_or_else(|e| e.into_inner());
            let dt = t0.elapsed().as_nanos() as u64;
            stats.workers_job_wait_ns.fetch_add(dt, Ordering::Relaxed);
            stats.workers_empty_waits.fetch_add(1, Ordering::Relaxed);
            q.waiting -= 1;
        }
    }

    fn close(&self) {
        self.q.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        self.cv.notify_all();
    }
}

struct SharedState {
    ready: ReadyRing,
    taken: u64,
    issued: u64,
    scan_done: bool,
    scan_err: Option<Error>,
    io_err: Option<io::Error>,
    free_syms: Vec<Vec<u16>>,
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
}

struct Core {
    slots: u64,
    cap_floor: u64,
    jobs: Jobs,
    state: Mutex<SharedState>,
    slot_cv: Condvar,
    ready_cv: Condvar,
    cancelled: AtomicBool,
    stats: SharedStats,
}

impl Core {
    fn new(workers: usize, slots: usize) -> Arc<Self> {
        let slots = slots.max(workers.max(1) + 2);
        Arc::new(Self {
            slots: slots as u64,
            cap_floor: (workers.max(1) + 2) as u64,
            jobs: Jobs::new(),
            state: Mutex::new(SharedState {
                ready: ReadyRing::new(slots),
                taken: 0,
                issued: 0,
                scan_done: false,
                scan_err: None,
                io_err: None,
                free_syms: Vec::new(),
                free_out: Vec::new(),
                free_out_bytes: 0,
            }),
            slot_cv: Condvar::new(),
            ready_cv: Condvar::new(),
            cancelled: AtomicBool::new(false),
            stats: SharedStats::default(),
        })
    }

    fn can_issue(st: &SharedState, slots: u64, cap_floor: u64) -> bool {
        let in_flight = st.issued - st.taken;
        let lim = if st.ready.bytes >= READY_BYTES {
            cap_floor.min(slots)
        } else {
            slots
        };
        in_flight < lim
    }

    fn recycle_syms(&self, mut s: Vec<u16>) {
        if s.capacity() == 0 {
            return;
        }
        s.clear();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.free_syms.len() < self.slots as usize {
            st.free_syms.push(s);
        }
    }

    fn recycle_out(&self, mut v: Vec<u8>) {
        if v.capacity() < POOLED_FROM {
            return;
        }
        let cap = v.capacity();
        v.clear();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.free_out.len() < self.slots as usize && st.free_out_bytes + cap <= READY_BYTES * 2 {
            st.free_out_bytes += cap;
            st.free_out.push(v);
        }
    }

    fn take_out(&self, n: usize) -> Vec<u8> {
        if n >= POOLED_FROM {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(mut v) = st.free_out.pop() {
                st.free_out_bytes = st.free_out_bytes.saturating_sub(v.capacity());
                drop(st);
                v.reserve(n.saturating_sub(v.len()));
                return v;
            }
        }
        Vec::with_capacity(n)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.jobs.close();
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.slot_cv.notify_all();
        self.ready_cv.notify_all();
    }

    fn worker_loop(self: Arc<Self>, kernels: Kernels) {
        let ss0 = read_thread_schedstat();
        let mut scratch = Scratch::<OpenCells>::default();
        let mut decoded = 0u64;
        while let Some((place, bit, mut syms)) = self.jobs.recv(&self.stats) {
            if self.cancelled.load(Ordering::Acquire) {
                self.recycle_syms(syms.syms);
                break;
            }
            let mut out = self.take_out(syms.max_len.min(1 << 20));
            out.clear();
            let res = catch_unwind(AssertUnwindSafe(|| {
                decode_block(&syms, kernels, &mut scratch, &mut out)
            }));
            self.recycle_syms(std::mem::take(&mut syms.syms));
            let res: Res = match res {
                Ok(Ok(_crc)) => Ok(out),
                Ok(Err(kind)) => {
                    self.recycle_out(out);
                    Err(Error {
                        kind,
                        block: Some(place),
                        bit: Some(bit),
                    })
                }
                Err(_) => {
                    scratch = Scratch::default();
                    Err(Error {
                        kind: ErrorKind::Internal("worker panicked".into()),
                        block: Some(place),
                        bit: Some(bit),
                    })
                }
            };
            decoded += 1;
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.ready.insert(place, res);
            let wake_reader = place == st.taken;
            drop(st);
            if wake_reader {
                self.ready_cv.notify_one();
            }
        }
        let ss1 = read_thread_schedstat().delta(ss0);
        self.stats
            .workers_run_ns
            .fetch_add(ss1.run_ns, Ordering::Relaxed);
        self.stats
            .workers_wait_ns
            .fetch_add(ss1.wait_ns, Ordering::Relaxed);
        self.stats
            .workers_slices
            .fetch_add(ss1.slices, Ordering::Relaxed);
        self.stats
            .blocks_decoded
            .fetch_add(decoded, Ordering::Relaxed);
    }
}

/// `R1_zero_feeder` / `R3_zf_collective`: `W + 2` threads (`1` direct-read scanner + `W` workers + caller).
pub struct ZeroFeederReader {
    core: Arc<Core>,
    scanner: Option<JoinHandle<()>>,
    workers: Vec<JoinHandle<()>>,
    cur: Vec<u8>,
    at: usize,
    done: bool,
    failed: Option<Error>,
}

impl ZeroFeederReader {
    pub fn new<R: Read + Send + 'static>(
        r: R,
        workers: usize,
        slots: usize,
        backend: ScannerBackend,
    ) -> Self {
        let workers = workers.max(1);
        let core = Core::new(workers, slots);
        let kernels = Kernels::detect();
        let mut whs = Vec::with_capacity(workers);
        for i in 0..workers {
            let c = core.clone();
            whs.push(
                thread::Builder::new()
                    .name(format!("zf-w{i}"))
                    .spawn(move || c.worker_loop(kernels))
                    .expect("spawn zf worker"),
            );
        }
        let sc_core = core.clone();
        let scanner = thread::Builder::new()
            .name("zf-scan".into())
            .spawn(move || {
                let ss0 = read_thread_schedstat();
                let mut sc = DirectScanner::new(r, backend);
                let mut scanned = 0u64;
                loop {
                    let syms = {
                        let mut st = sc_core.state.lock().unwrap_or_else(|e| e.into_inner());
                        while !Core::can_issue(&st, sc_core.slots, sc_core.cap_floor)
                            && !sc_core.cancelled.load(Ordering::Acquire)
                        {
                            let t0 = Instant::now();
                            st = sc_core.slot_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                            sc_core
                                .stats
                                .scanner_slot_wait_ns
                                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                        }
                        if sc_core.cancelled.load(Ordering::Acquire) {
                            break;
                        }
                        st.free_syms.pop().unwrap_or_default()
                    };
                    match sc.next_block(syms) {
                        Ok(ScanEvent::Block {
                            index,
                            bit,
                            symbols,
                        }) => {
                            scanned += 1;
                            {
                                let mut st =
                                    sc_core.state.lock().unwrap_or_else(|e| e.into_inner());
                                st.issued += 1;
                            }
                            sc_core.jobs.push((index, bit, symbols));
                        }
                        Ok(ScanEvent::Done) => {
                            let mut st = sc_core.state.lock().unwrap_or_else(|e| e.into_inner());
                            st.scan_done = true;
                            drop(st);
                            sc_core.jobs.close();
                            sc_core.ready_cv.notify_all();
                            break;
                        }
                        Err(e) => {
                            let mut st = sc_core.state.lock().unwrap_or_else(|e| e.into_inner());
                            st.io_err = sc.take_io_err();
                            st.scan_err = Some(e);
                            st.scan_done = true;
                            drop(st);
                            sc_core.jobs.close();
                            sc_core.ready_cv.notify_all();
                            break;
                        }
                    }
                }
                let ss1 = read_thread_schedstat().delta(ss0);
                sc_core
                    .stats
                    .scanner_run_ns
                    .fetch_add(ss1.run_ns, Ordering::Relaxed);
                sc_core
                    .stats
                    .scanner_wait_ns
                    .fetch_add(ss1.wait_ns, Ordering::Relaxed);
                sc_core
                    .stats
                    .scanner_slices
                    .fetch_add(ss1.slices, Ordering::Relaxed);
                sc_core
                    .stats
                    .blocks_scanned
                    .fetch_add(scanned, Ordering::Relaxed);
            })
            .expect("spawn zf scanner");
        Self {
            core,
            scanner: Some(scanner),
            workers: whs,
            cur: Vec::new(),
            at: 0,
            done: false,
            failed: None,
        }
    }

    pub fn finish_and_stats(mut self) -> TopologyStats {
        self.shutdown();
        self.core.stats.snapshot()
    }

    fn shutdown(&mut self) {
        self.core.cancel();
        if let Some(h) = self.scanner.take() {
            let _ = h.join();
        }
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
    }

    fn next_ready_block(&mut self) -> io::Result<Option<Vec<u8>>> {
        if let Some(ref e) = self.failed {
            return Err(e.clone().into());
        }
        if self.done {
            return Ok(None);
        }
        let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let place = st.taken;
            if let Some(res) = st.ready.remove(place) {
                st.taken += 1;
                drop(st);
                self.core.slot_cv.notify_one();
                return match res {
                    Ok(v) => Ok(Some(v)),
                    Err(e) => {
                        self.failed = Some(e.clone());
                        self.core.cancel();
                        Err(e.into())
                    }
                };
            }
            if st.scan_done && place >= st.issued {
                let io_err = st.io_err.take();
                let scan_err = st.scan_err.take();
                drop(st);
                if let Some(ie) = io_err {
                    self.done = true;
                    return Err(ie);
                }
                if let Some(se) = scan_err {
                    self.failed = Some(se.clone());
                    return Err(se.into());
                }
                self.done = true;
                return Ok(None);
            }
            let t0 = Instant::now();
            st = self
                .core
                .ready_cv
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            self.core
                .stats
                .caller_ready_wait_ns
                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
    }
}

impl Drop for ZeroFeederReader {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Read for ZeroFeederReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let src = self.fill_buf()?;
        let n = src.len().min(buf.len());
        buf[..n].copy_from_slice(&src[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for ZeroFeederReader {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.at >= self.cur.len() {
            let spent = std::mem::take(&mut self.cur);
            self.core.recycle_out(spent);
            self.at = 0;
            match self.next_ready_block()? {
                Some(v) => self.cur = v,
                None => break,
            }
        }
        Ok(&self.cur[self.at..])
    }

    fn consume(&mut self, amt: usize) {
        self.at = (self.at + amt).min(self.cur.len());
    }
}

/// `R2_caller_scanner` / `R4_cs_collective`: `W + 1` threads (`W` workers + caller-is-scanner).
/// Eliminates both the feeder thread and the dedicated scanner thread.
pub struct CallerScannerReader<R: Read> {
    core: Arc<Core>,
    scanner: DirectScanner<R>,
    workers: Vec<JoinHandle<()>>,
    low_water: usize,
    cur: Vec<u8>,
    at: usize,
    done: bool,
    failed: Option<Error>,
}

impl<R: Read> CallerScannerReader<R> {
    pub fn new(r: R, workers: usize, slots: usize, backend: ScannerBackend) -> Self {
        let workers = workers.max(1);
        let core = Core::new(workers, slots);
        let kernels = Kernels::detect();
        let mut whs = Vec::with_capacity(workers);
        for i in 0..workers {
            let c = core.clone();
            whs.push(
                thread::Builder::new()
                    .name(format!("cs-w{i}"))
                    .spawn(move || c.worker_loop(kernels))
                    .expect("spawn cs worker"),
            );
        }
        Self {
            core,
            scanner: DirectScanner::new(r, backend),
            workers: whs,
            low_water: workers,
            cur: Vec::new(),
            at: 0,
            done: false,
            failed: None,
        }
    }

    /// Scan one block on the calling thread if capacity permits; returns `true` if a block or EOF/error was processed.
    fn scan_one(&mut self) -> bool {
        let syms = {
            let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.scan_done || !Core::can_issue(&st, self.core.slots, self.core.cap_floor) {
                return false;
            }
            st.free_syms.pop().unwrap_or_default()
        };
        let t0 = Instant::now();
        let ev = self.scanner.next_block(syms);
        let dt = t0.elapsed().as_nanos() as u64;
        self.core
            .stats
            .caller_scan_ns
            .fetch_add(dt, Ordering::Relaxed);
        match ev {
            Ok(ScanEvent::Block {
                index,
                bit,
                symbols,
            }) => {
                self.core
                    .stats
                    .blocks_scanned
                    .fetch_add(1, Ordering::Relaxed);
                {
                    let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.issued += 1;
                }
                self.core.jobs.push((index, bit, symbols));
                true
            }
            Ok(ScanEvent::Done) => {
                let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
                st.scan_done = true;
                drop(st);
                self.core.jobs.close();
                true
            }
            Err(e) => {
                let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
                st.io_err = self.scanner.take_io_err();
                st.scan_err = Some(e);
                st.scan_done = true;
                drop(st);
                self.core.jobs.close();
                true
            }
        }
    }

    fn next_ready_block(&mut self) -> io::Result<Option<Vec<u8>>> {
        if let Some(ref e) = self.failed {
            return Err(e.clone().into());
        }
        if self.done {
            return Ok(None);
        }
        // Keep workers fed while waiting for `taken` to finish, AND top up queue to `low_water`
        // before handing the caller its block so workers never starve during caller consumption.
        loop {
            let (ready_now, scan_done, can_issue) = {
                let st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
                (
                    st.ready.contains(st.taken),
                    st.scan_done,
                    Core::can_issue(&st, self.core.slots, self.core.cap_floor),
                )
            };
            if ready_now {
                // Top up at most one block if workers' queue dipped below low_water so workers stay busy
                if !scan_done && can_issue && self.core.jobs.len() < self.low_water {
                    let _ = self.scan_one();
                }
                let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
                let place = st.taken;
                if let Some(res) = st.ready.remove(place) {
                    st.taken += 1;
                    drop(st);
                    return match res {
                        Ok(v) => Ok(Some(v)),
                        Err(e) => {
                            self.failed = Some(e.clone());
                            self.core.cancel();
                            Err(e.into())
                        }
                    };
                }
            }
            if !scan_done && can_issue && self.scan_one() {
                continue;
            }
            // Either `scan_done` or window is full: wait for worker to produce `taken`
            let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
            let place = st.taken;
            if let Some(res) = st.ready.remove(place) {
                st.taken += 1;
                drop(st);
                return match res {
                    Ok(v) => Ok(Some(v)),
                    Err(e) => {
                        self.failed = Some(e.clone());
                        self.core.cancel();
                        Err(e.into())
                    }
                };
            }
            if st.scan_done && place >= st.issued {
                let io_err = st.io_err.take();
                let scan_err = st.scan_err.take();
                drop(st);
                if let Some(ie) = io_err {
                    self.done = true;
                    return Err(ie);
                }
                if let Some(se) = scan_err {
                    self.failed = Some(se.clone());
                    return Err(se.into());
                }
                self.done = true;
                return Ok(None);
            }
            let t0 = Instant::now();
            st = self
                .core
                .ready_cv
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            self.core
                .stats
                .caller_ready_wait_ns
                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
    }

    pub fn finish_and_stats(mut self) -> TopologyStats {
        self.shutdown();
        self.core.stats.snapshot()
    }

    fn shutdown(&mut self) {
        self.core.cancel();
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
    }
}

impl<R: Read> Drop for CallerScannerReader<R> {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl<R: Read> Read for CallerScannerReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let src = self.fill_buf()?;
        let n = src.len().min(buf.len());
        buf[..n].copy_from_slice(&src[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl<R: Read> BufRead for CallerScannerReader<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.at >= self.cur.len() {
            let spent = std::mem::take(&mut self.cur);
            self.core.recycle_out(spent);
            self.at = 0;
            match self.next_ready_block()? {
                Some(v) => self.cur = v,
                None => break,
            }
        }
        Ok(&self.cur[self.at..])
    }

    fn consume(&mut self, amt: usize) {
        self.at = (self.at + amt).min(self.cur.len());
    }
}

/// Matched `W + 3` feeder-thread `Read` adaptor mirroring `BzReader::on` (`4 MiB` chunks over
/// `sync_channel(2)`): wrapping `r` in `FeederPipe` inside `ZeroFeederReader` with `4 * W` slots
/// creates an exact apples-to-apples `W + 3` control (`R0_local_w3`) on the identical worker loop.
pub struct FeederPipe {
    rx: std::sync::mpsc::Receiver<io::Result<Vec<u8>>>,
    ret: std::sync::mpsc::Sender<Vec<u8>>,
    feeder: Option<JoinHandle<()>>,
    cur: Vec<u8>,
    at: usize,
    done: bool,
}

impl FeederPipe {
    pub fn new<R: Read + Send + 'static>(mut r: R) -> Self {
        const FEEDER_CHUNK: usize = 4 << 20;
        let (tx, rx) = std::sync::mpsc::sync_channel::<io::Result<Vec<u8>>>(2);
        let (ret_tx, ret_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let feeder = thread::Builder::new()
            .name("r0-feeder".into())
            .spawn(move || loop {
                let mut buf = ret_rx.try_recv().unwrap_or_default();
                if buf.capacity() < FEEDER_CHUNK {
                    buf = vec![0u8; FEEDER_CHUNK];
                }
                buf.resize(FEEDER_CHUNK, 0);
                let mut n = 0usize;
                let mut err = None;
                while n < buf.len() {
                    match r.read(&mut buf[n..]) {
                        Ok(0) => break,
                        Ok(k) => n += k,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => {
                            err = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = err {
                    let _ = tx.send(Err(e));
                    break;
                }
                if n == 0 {
                    break;
                }
                buf.truncate(n);
                if tx.send(Ok(buf)).is_err() {
                    break;
                }
            })
            .expect("spawn r0 feeder");
        Self {
            rx,
            ret: ret_tx,
            feeder: Some(feeder),
            cur: Vec::new(),
            at: 0,
            done: false,
        }
    }
}

impl Drop for FeederPipe {
    fn drop(&mut self) {
        if let Some(h) = self.feeder.take() {
            let _ = h.join();
        }
    }
}

impl Read for FeederPipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.cur.len() {
            if self.done {
                return Ok(0);
            }
            let spent = std::mem::take(&mut self.cur);
            if spent.capacity() > 0 {
                let _ = self.ret.send(spent);
            }
            self.at = 0;
            match self.rx.recv() {
                Ok(Ok(v)) => self.cur = v,
                Ok(Err(e)) => {
                    self.done = true;
                    return Err(e);
                }
                Err(_) => {
                    self.done = true;
                    return Ok(0);
                }
            }
        }
        let n = buf.len().min(self.cur.len() - self.at);
        buf[..n].copy_from_slice(&self.cur[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

