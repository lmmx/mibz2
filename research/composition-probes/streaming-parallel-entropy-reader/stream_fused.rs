#![forbid(unsafe_code)]
//! `SF` (`StreamFused`) and `SFG` (`StreamFusedGated`): streaming sliding-window fused-core
//! hybrid `impl Read` decoder with zero cross-core `Vec<u16>` handover, bounded `slots` and
//! `READY_BYTES` admission, optional BWT-inversion concurrency gating (`InvertGate`), exact
//! bit-chain reconciliation, and exact serial malformed-input fallback.

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::stream_discovery::{
    finish_serial_fallback, prefilter_block_header, read48, recycle_chunk_buf, spawn_feeder,
    Candidate, ChainState, ChunkWindow, FallbackSource, FeederMsg, FinderStats, Prefilter,
    DEFAULT_CHUNK_BYTES,
};
use crate::thread_stats::{RunTelemetry, SchedSnap, TelemetrySnapshot};
use crate::{bwt, decode_owned_gated, Error, ErrorKind, Kernels, Scratch};
use std::collections::{BTreeMap, VecDeque};
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// Minimum decoded block size eligible for recycled output-buffer pooling (matches `parallel.rs`).
const POOLED_FROM: usize = 64 << 10;
/// Maximum total capacity kept in the recycled output buffer pool (matches `parallel.rs`).
const MAX_FREE_OUT_BYTES: usize = 24 << 20;

/// Configuration for `StreamFused` (`SF`) and `StreamFusedGated` (`SFG`).
#[derive(Clone, Copy, Debug)]
pub struct FusedConfig {
    /// Number of unified scan+decode worker threads (`>= 1`).
    pub workers: usize,
    /// Maximum speculative candidates in flight ahead of the reconciler (`>= workers`).
    pub slots: usize,
    /// Decoded unread byte cap (`READY_BYTES` equivalent, default `12 MiB`).
    pub ready_bytes_cap: usize,
    /// Compressed sliding-window chunk size (default `2 MiB`).
    pub chunk_bytes: usize,
    /// Optional concurrency permit cap on L3-heavy BWT inversion (`None` = `SF`, `Some(k)` = `SFG`).
    pub invert_permits: Option<usize>,
}

impl FusedConfig {
    pub fn for_workers(workers: usize) -> Self {
        let w = workers.max(1);
        Self {
            workers: w,
            slots: (2 * w).max(4),
            ready_bytes_cap: 12 << 20,
            chunk_bytes: DEFAULT_CHUNK_BYTES,
            invert_permits: None,
        }
    }
}

/// Phase-separated concurrency permit gate acquired ONLY around L3-heavy BWT inversion.
pub struct InvertGate {
    avail: Mutex<usize>,
    cv: Condvar,
    wait_ns: Arc<AtomicU64>,
}

pub struct InvertPermit<'a> {
    gate: &'a InvertGate,
}

impl Drop for InvertPermit<'_> {
    fn drop(&mut self) {
        let mut g = self.gate.avail.lock().unwrap_or_else(|e| e.into_inner());
        *g += 1;
        drop(g);
        self.gate.cv.notify_one();
    }
}

impl InvertGate {
    pub fn new(permits: usize, wait_ns: Arc<AtomicU64>) -> Self {
        Self {
            avail: Mutex::new(permits.max(1)),
            cv: Condvar::new(),
            wait_ns,
        }
    }

    pub fn acquire(&self) -> InvertPermit<'_> {
        let mut g = self.avail.lock().unwrap_or_else(|e| e.into_inner());
        if *g == 0 {
            let t0 = Instant::now();
            while *g == 0 {
                g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
            }
            self.wait_ns
                .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        *g -= 1;
        InvertPermit { gate: self }
    }
}

struct DoneBlock {
    end_abs_bit: u64,
    level: u32,
    crc: u32,
    bytes: Vec<u8>,
}

enum CandOutcome {
    Block(DoneBlock),
    Rejected,
    Invalid,
    Overran,
}

struct PoolState {
    /// Pending speculative candidates pushed incrementally by the streaming feeder.
    queue: VecDeque<(Arc<ChunkWindow>, Candidate)>,
    feeder_done: bool,
    stop: bool,
    /// Next candidate id the reconciler needs (bounds worker speculation via `base + slots`).
    base_cand_id: u64,
    /// Completed candidate outcomes awaiting ordered reconciliation.
    results: BTreeMap<u64, CandOutcome>,
    /// Total decoded bytes sitting unread inside `results`.
    ready_bytes: usize,
    /// LIFO recycled decoded output buffers.
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
}

struct SharedFused {
    slots: u64,
    ready_cap: usize,
    cap_floor: u64,
    st: Mutex<PoolState>,
    /// Notifies workers when new candidates arrive, `base_cand_id` advances, or `ready_bytes` drops.
    work_cv: Condvar,
    /// Notifies the reconciler (`main`) when a candidate outcome is inserted.
    ready_cv: Condvar,
    telemetry: Arc<RunTelemetry>,
    invert_gate: Option<InvertGate>,
}

impl SharedFused {
    fn recycle_out(st: &mut PoolState, slots: usize, mut v: Vec<u8>) {
        let cap = v.capacity();
        if cap >= POOLED_FROM
            && st.free_out.len() < slots
            && st.free_out_bytes.saturating_add(cap) <= MAX_FREE_OUT_BYTES
        {
            v.clear();
            st.free_out_bytes += cap;
            st.free_out.push(v);
        }
    }

    fn pop_out(&self, n: usize) -> Vec<u8> {
        if n < POOLED_FROM {
            return Vec::new();
        }
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut v) = st.free_out.pop() {
            st.free_out_bytes = st.free_out_bytes.saturating_sub(v.capacity());
            v.reserve(n.saturating_sub(v.capacity()));
            v
        } else {
            Vec::with_capacity(n + n / 16 + 64)
        }
    }

    fn push_window(&self, win: &Arc<ChunkWindow>) {
        if win.cands.is_empty() {
            return;
        }
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        if st.stop {
            return;
        }
        for &c in &win.cands {
            st.queue.push_back((Arc::clone(win), c));
        }
        drop(st);
        self.work_cv.notify_all();
    }

    fn mark_feeder_done(&self) {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.feeder_done = true;
        drop(st);
        self.work_cv.notify_all();
        self.ready_cv.notify_all();
    }

    fn halt(&self) {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.stop = true;
        st.queue.clear();
        for (_, outcome) in std::mem::take(&mut st.results) {
            if let CandOutcome::Block(d) = outcome {
                st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
            }
        }
        drop(st);
        self.work_cv.notify_all();
        self.ready_cv.notify_all();
    }

    fn worker_loop(&self, kernels: Kernels) {
        let s0 = SchedSnap::now();
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        let mut empty_wait_ns: u64 = 0;
        let mut cap_wait_ns: u64 = 0;
        let mut fp_pre: u64 = 0;
        let slots_usize = self.slots as usize;

        loop {
            let (win, cand) = {
                let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if st.stop {
                        drop(st);
                        self.flush_worker_stats(s0, empty_wait_ns, cap_wait_ns, fp_pre);
                        return;
                    }
                    // Discard any queued candidates already passed by the reconciler.
                    while st.queue.front().is_some_and(|(_, c)| c.id < st.base_cand_id) {
                        st.queue.pop_front();
                    }
                    if let Some((_, front)) = st.queue.front() {
                        let ahead = front.id.saturating_sub(st.base_cand_id);
                        let slot_blocked = ahead >= self.slots;
                        let ready_blocked =
                            st.ready_bytes >= self.ready_cap && ahead >= self.cap_floor;
                        if !slot_blocked && !ready_blocked {
                            break st.queue.pop_front().unwrap();
                        }
                        let t0 = Instant::now();
                        st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                        cap_wait_ns += t0.elapsed().as_nanos() as u64;
                    } else if st.feeder_done {
                        drop(st);
                        self.flush_worker_stats(s0, empty_wait_ns, cap_wait_ns, fp_pre);
                        return;
                    } else {
                        let t0 = Instant::now();
                        st = self.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                        empty_wait_ns += t0.elapsed().as_nanos() as u64;
                    }
                }
            };

            let local_bit = cand.abs_bit - win.base_byte * 8;
            let outcome = match prefilter_block_header(&win.data, local_bit, cand.level) {
                Prefilter::Reject => {
                    fp_pre += 1;
                    CandOutcome::Rejected
                }
                Prefilter::Overran => CandOutcome::Overran,
                Prefilter::Pass => {
                    let res = catch_unwind(AssertUnwindSafe(|| {
                        let mut br = Bits::at(&win.data, local_bit);
                        let item = block::read_item_with_scratch(
                            &mut br,
                            cand.level,
                            std::mem::take(&mut syms),
                            &mut scan,
                        );
                        if br.overran() {
                            match item {
                                Ok(Item::Block(b)) => syms = b.syms,
                                Ok(Item::End(_)) => {}
                                Err((_, s)) => syms = s,
                            }
                            return CandOutcome::Overran;
                        }
                        let end_abs_bit = win.base_byte * 8 + br.bit_pos();
                        let mut b = match item {
                            Ok(Item::Block(b)) => b,
                            Ok(Item::End(_)) => return CandOutcome::Invalid,
                            Err((_, s)) => {
                                syms = s;
                                return CandOutcome::Invalid;
                            }
                        };
                        let crc = b.crc;
                        let decoded = decode_owned_gated(
                            &mut b,
                            kernels,
                            &mut scratch,
                            self.invert_gate.as_ref(),
                            |n, s| {
                                syms = s;
                                self.pop_out(n)
                            },
                        );
                        if syms.capacity() == 0 {
                            syms = std::mem::take(&mut b.syms);
                        }
                        match decoded {
                            Ok(bytes) => CandOutcome::Block(DoneBlock {
                                end_abs_bit,
                                level: cand.level,
                                crc,
                                bytes,
                            }),
                            Err(_) => CandOutcome::Invalid,
                        }
                    }));
                    match res {
                        Ok(o) => o,
                        Err(_) => {
                            scratch = Scratch::default();
                            scan = ScanScratch::default();
                            CandOutcome::Invalid
                        }
                    }
                }
            };

            let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
            if !st.stop && cand.id >= st.base_cand_id {
                if let CandOutcome::Block(ref d) = outcome {
                    st.ready_bytes += d.bytes.len();
                }
                let wake_main = cand.id == st.base_cand_id;
                st.results.insert(cand.id, outcome);
                drop(st);
                if wake_main {
                    self.ready_cv.notify_one();
                } else {
                    // Main might be waiting on a cand after skipping false positives.
                    self.ready_cv.notify_one();
                }
            } else if let CandOutcome::Block(d) = outcome {
                Self::recycle_out(&mut st, slots_usize, d.bytes);
                drop(st);
                self.work_cv.notify_one();
            }
        }
    }

    fn flush_worker_stats(&self, s0: SchedSnap, empty_ns: u64, cap_ns: u64, fp_pre: u64) {
        let sd = SchedSnap::now().delta(s0);
        self.telemetry.add_worker(sd);
        self.telemetry
            .worker_empty_wait_ns
            .fetch_add(empty_ns, Ordering::Relaxed);
        self.telemetry
            .worker_cap_wait_ns
            .fetch_add(cap_ns, Ordering::Relaxed);
        self.telemetry
            .fp_prefiltered
            .fetch_add(fp_pre, Ordering::Relaxed);
    }

    /// Advance `base_cand_id` to `target_id` (discarding skipped false positives) and block
    /// until candidate `target_id`'s outcome arrives.
    fn take_candidate(&self, target_id: u64) -> Option<CandOutcome> {
        let slots_usize = self.slots as usize;
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let mut freed_any = false;
        let mut discarded: u64 = 0;
        if target_id > st.base_cand_id {
            let old = st.base_cand_id;
            st.base_cand_id = target_id;
            freed_any = true;
            let stale_keys: Vec<u64> = st.results.range(old..target_id).map(|(&k, _)| k).collect();
            for k in stale_keys {
                if let Some(outcome) = st.results.remove(&k) {
                    if let CandOutcome::Block(d) = outcome {
                        discarded += 1;
                        st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                        Self::recycle_out(&mut st, slots_usize, d.bytes);
                    }
                }
            }
        }
        if discarded > 0 {
            self.telemetry
                .fp_discarded
                .fetch_add(discarded, Ordering::Relaxed);
        }
        if freed_any {
            self.work_cv.notify_all();
        }
        loop {
            if let Some(outcome) = st.results.remove(&target_id) {
                if let CandOutcome::Block(ref d) = outcome {
                    st.ready_bytes = st.ready_bytes.saturating_sub(d.bytes.len());
                }
                st.base_cand_id = target_id + 1;
                drop(st);
                self.work_cv.notify_all();
                return Some(outcome);
            }
            if st.stop {
                return None;
            }
            st = self.ready_cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn return_buffer(&self, bytes: Vec<u8>) {
        let slots_usize = self.slots as usize;
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        Self::recycle_out(&mut st, slots_usize, bytes);
        drop(st);
        self.work_cv.notify_one();
    }
}

/// Decode any `R: Read + Send + 'static` using `StreamFused` (`SF`) or `StreamFusedGated` (`SFG`),
/// lending each verified decoded block slice in exact stream order to `sink`.
///
/// Preserves exact bytes and exact `Error { kind, block, bit }` parity with shipped `BzReader`.
pub fn decode_stream_fused<R: Read + Send + 'static>(
    reader: R,
    cfg: FusedConfig,
    kernels: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<TelemetrySnapshot, (Option<std::io::Error>, Error, TelemetrySnapshot)> {
    let main_s0 = SchedSnap::now();
    let telemetry = Arc::new(RunTelemetry::default());
    let fallback_flag = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let free_chunks: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
    let finder_stats = Arc::new(Mutex::new(FinderStats::default()));

    let workers = cfg.workers.max(1);
    let slots = cfg.slots.max(workers) as u64;
    let cap_floor = (workers + 2) as u64;
    let invert_gate = cfg
        .invert_permits
        .map(|k| InvertGate::new(k, Arc::new(AtomicU64::new(0))));
    let gate_wait_ref = invert_gate.as_ref().map(|g| Arc::clone(&g.wait_ns));

    let shared = Arc::new(SharedFused {
        slots,
        ready_cap: cfg.ready_bytes_cap,
        cap_floor,
        st: Mutex::new(PoolState {
            queue: VecDeque::new(),
            feeder_done: false,
            stop: false,
            base_cand_id: 0,
            results: BTreeMap::new(),
            ready_bytes: 0,
            free_out: Vec::new(),
            free_out_bytes: 0,
        }),
        work_cv: Condvar::new(),
        ready_cv: Condvar::new(),
        telemetry: Arc::clone(&telemetry),
        invert_gate,
    });

    let sh_win = Arc::clone(&shared);
    let sh_done = Arc::clone(&shared);
    let (rx, feeder_handle) = spawn_feeder(
        reader,
        cfg.chunk_bytes,
        4,
        Arc::clone(&fallback_flag),
        Arc::clone(&cancel_flag),
        Arc::clone(&free_chunks),
        Arc::clone(&finder_stats),
        Arc::clone(&telemetry),
        move |win| sh_win.push_window(win),
        move || sh_done.mark_feeder_done(),
    );

    // Pull first window before spawning workers so tiny/empty/1-block streams skip worker spawn.
    let mut pending_wins: VecDeque<Arc<ChunkWindow>> = VecDeque::new();
    let first_msg = rx.recv();
    let first_win = match first_msg {
        Ok(FeederMsg::Window(w)) => w,
        Ok(FeederMsg::ReadErr(e)) => {
            cancel_flag.store(true, Ordering::Release);
            shared.halt();
            drop(rx);
            let _ = feeder_handle.join();
            telemetry.set_main(SchedSnap::now().delta(main_s0));
            return Err((
                Some(e),
                Error {
                    kind: ErrorKind::Cancelled,
                    block: None,
                    bit: Some(0),
                },
                telemetry.snapshot(),
            ));
        }
        Ok(FeederMsg::Done) | Ok(FeederMsg::RawFallback(_)) | Err(_) => {
            cancel_flag.store(true, Ordering::Release);
            shared.halt();
            drop(rx);
            let _ = feeder_handle.join();
            telemetry.set_main(SchedSnap::now().delta(main_s0));
            return Err((
                None,
                Error {
                    kind: ErrorKind::Empty,
                    block: None,
                    bit: Some(0),
                },
                telemetry.snapshot(),
            ));
        }
    };

    // Fast inline path for tiny single-window streams with <= 1 block or forced fallback.
    if first_win.force_fallback || (first_win.eof && first_win.cands.len() <= 1) {
        fallback_flag.store(true, Ordering::Release);
        shared.halt();
        let src = FallbackSource::new(0, vec![first_win], rx);
        let mut fb_blocks = 0u64;
        let res = finish_serial_fallback::<bwt::OpenCells>(
            ChainState::Header { first: true },
            0,
            0,
            src,
            kernels,
            &mut sink,
            &mut fb_blocks,
        );
        cancel_flag.store(true, Ordering::Release);
        let _ = feeder_handle.join();
        telemetry
            .fallback_blocks
            .fetch_add(fb_blocks, Ordering::Relaxed);
        telemetry
            .blocks_decoded
            .fetch_add(fb_blocks, Ordering::Relaxed);
        telemetry.set_main(SchedSnap::now().delta(main_s0));
        return match res {
            Ok(()) => Ok(telemetry.snapshot()),
            Err((ioe, e)) => Err((ioe, e, telemetry.snapshot())),
        };
    }

    // Spawn `workers` unified scan+decode worker threads.
    telemetry
        .workers_spawned
        .store(workers as u64, Ordering::Relaxed);
    let mut worker_handles = Vec::with_capacity(workers);
    for wid in 0..workers {
        let sh = Arc::clone(&shared);
        worker_handles.push(
            std::thread::Builder::new()
                .name(format!("mibz2-sf-w{wid}"))
                .spawn(move || sh.worker_loop(kernels))
                .expect("spawn mibz2-sf worker"),
        );
    }

    let mut cur_win = first_win;
    let mut state = ChainState::Header { first: true };
    let mut bit: u64 = 0;
    let mut block_index: u64 = 0;
    let mut reconcile_ns: u64 = 0;
    let mut need_fallback = false;
    let mut read_err: Option<std::io::Error> = None;

    // Helper closure to advance to the next ChunkWindow cleanly.
    let advance_window = |cur: &mut Arc<ChunkWindow>,
                          pending: &mut VecDeque<Arc<ChunkWindow>>,
                          rx: &std::sync::mpsc::Receiver<FeederMsg>,
                          free_chunks: &Mutex<Vec<Vec<u8>>>,
                          read_err: &mut Option<std::io::Error>|
     -> bool {
        let next = if let Some(w) = pending.pop_front() {
            Some(w)
        } else {
            loop {
                match rx.recv() {
                    Ok(FeederMsg::Window(w)) => break Some(w),
                    Ok(FeederMsg::ReadErr(e)) => {
                        *read_err = Some(e);
                        break None;
                    }
                    Ok(FeederMsg::Done) | Ok(FeederMsg::RawFallback(_)) | Err(_) => break None,
                }
            }
        };
        if let Some(nw) = next {
            let old = std::mem::replace(cur, nw);
            if let Ok(inner) = Arc::try_unwrap(old) {
                recycle_chunk_buf(free_chunks, inner.data);
            }
            true
        } else {
            false
        }
    };

    loop {
        if cur_win.force_fallback {
            need_fallback = true;
            break;
        }
        let win_end_bits = (cur_win.base_byte + cur_win.data.len() as u64) * 8;
        match state {
            ChainState::Done => break,
            ChainState::Header { first } => {
                let t0 = Instant::now();
                let byte_pos = bit / 8;
                // Ensure 4 header bytes are visible in `cur_win` (or advance to next window).
                if byte_pos + 4 > cur_win.base_byte + cur_win.data.len() as u64 && !cur_win.eof {
                    if !advance_window(&mut cur_win, &mut pending_wins, &rx, &free_chunks, &mut read_err) {
                        need_fallback = true;
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                        break;
                    }
                    reconcile_ns += t0.elapsed().as_nanos() as u64;
                    continue;
                }
                let local_byte = (byte_pos - cur_win.base_byte) as usize;
                let rem = cur_win.data.get(local_byte..).unwrap_or(&[]);
                if rem.is_empty() && cur_win.eof {
                    reconcile_ns += t0.elapsed().as_nanos() as u64;
                    if first {
                        need_fallback = true;
                        break;
                    }
                    state = ChainState::Done;
                    break;
                }
                match rem {
                    [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                        state = ChainState::Stream {
                            level: (l - b'0') as u32,
                            combined: 0,
                        };
                        bit += 32;
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                    }
                    _ => {
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                        need_fallback = true;
                        break;
                    }
                }
            }
            ChainState::Stream { level, combined } => {
                let t0 = Instant::now();
                if let Some(def_bit) = cur_win.next_deferred_bit {
                    if bit >= def_bit {
                        if !advance_window(
                            &mut cur_win,
                            &mut pending_wins,
                            &rx,
                            &free_chunks,
                            &mut read_err,
                        ) {
                            need_fallback = true;
                            reconcile_ns += t0.elapsed().as_nanos() as u64;
                            break;
                        }
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                        continue;
                    }
                }
                if bit + 48 > win_end_bits {
                    if !cur_win.eof
                        && advance_window(
                            &mut cur_win,
                            &mut pending_wins,
                            &rx,
                            &free_chunks,
                            &mut read_err,
                        )
                    {
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                        continue;
                    }
                    need_fallback = true;
                    reconcile_ns += t0.elapsed().as_nanos() as u64;
                    break;
                }
                let local_bit = bit - cur_win.base_byte * 8;
                match read48(&cur_win.data, local_bit) {
                    Some(END_MAGIC) => {
                        if bit + 80 > win_end_bits {
                            if !cur_win.eof
                                && advance_window(
                                    &mut cur_win,
                                    &mut pending_wins,
                                    &rx,
                                    &free_chunks,
                                    &mut read_err,
                                )
                            {
                                reconcile_ns += t0.elapsed().as_nanos() as u64;
                                continue;
                            }
                            need_fallback = true;
                            reconcile_ns += t0.elapsed().as_nanos() as u64;
                            break;
                        }
                        let mut br = Bits::at(&cur_win.data, local_bit);
                        let item = block::read_item(&mut br, level, Vec::new());
                        if br.overran() {
                            need_fallback = true;
                            reconcile_ns += t0.elapsed().as_nanos() as u64;
                            break;
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == combined => {
                                bit = (cur_win.base_byte * 8 + br.bit_pos()).div_ceil(8) * 8;
                                state = ChainState::Header { first: false };
                                reconcile_ns += t0.elapsed().as_nanos() as u64;
                            }
                            _ => {
                                need_fallback = true;
                                reconcile_ns += t0.elapsed().as_nanos() as u64;
                                break;
                            }
                        }
                    }
                    Some(BLOCK_MAGIC) => {
                        let Ok(idx) = cur_win.cands.binary_search_by_key(&bit, |c| c.abs_bit) else {
                            need_fallback = true;
                            reconcile_ns += t0.elapsed().as_nanos() as u64;
                            break;
                        };
                        let cand_id = cur_win.cands[idx].id;
                        reconcile_ns += t0.elapsed().as_nanos() as u64;

                        let Some(outcome) = shared.take_candidate(cand_id) else {
                            need_fallback = true;
                            break;
                        };
                        match outcome {
                            CandOutcome::Block(done) if done.level == level => {
                                state = ChainState::Stream {
                                    level,
                                    combined: combined.rotate_left(1) ^ done.crc,
                                };
                                block_index += 1;
                                bit = done.end_abs_bit;
                                sink(&done.bytes);
                                shared.return_buffer(done.bytes);
                            }
                            CandOutcome::Block(done) => {
                                shared.return_buffer(done.bytes);
                                need_fallback = true;
                                break;
                            }
                            CandOutcome::Rejected | CandOutcome::Invalid | CandOutcome::Overran => {
                                need_fallback = true;
                                break;
                            }
                        }
                    }
                    _ => {
                        reconcile_ns += t0.elapsed().as_nanos() as u64;
                        need_fallback = true;
                        break;
                    }
                }
            }
        }
    }

    telemetry
        .reconcile_ns
        .fetch_add(reconcile_ns, Ordering::Relaxed);
    telemetry
        .blocks_decoded
        .fetch_add(block_index, Ordering::Relaxed);

    if let Some(e) = read_err {
        cancel_flag.store(true, Ordering::Release);
        shared.halt();
        drop(rx);
        for h in worker_handles {
            let _ = h.join();
        }
        let _ = feeder_handle.join();
        if let Some(gw) = gate_wait_ref {
            telemetry
                .invert_gate_wait_ns
                .store(gw.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        telemetry.set_main(SchedSnap::now().delta(main_s0));
        return Err((
            Some(e),
            Error {
                kind: ErrorKind::Cancelled,
                block: Some(block_index),
                bit: Some(bit),
            },
            telemetry.snapshot(),
        ));
    }

    if need_fallback {
        fallback_flag.store(true, Ordering::Release);
        shared.halt();
        for h in worker_handles {
            let _ = h.join();
        }
        let mut seeds = Vec::with_capacity(1 + pending_wins.len());
        seeds.push(cur_win);
        seeds.extend(pending_wins);
        let src = FallbackSource::new(bit / 8, seeds, rx);
        let mut fb_blocks = 0u64;
        let res = finish_serial_fallback::<bwt::OpenCells>(
            state,
            bit,
            block_index,
            src,
            kernels,
            &mut sink,
            &mut fb_blocks,
        );
        cancel_flag.store(true, Ordering::Release);
        let _ = feeder_handle.join();
        telemetry
            .fallback_blocks
            .fetch_add(fb_blocks, Ordering::Relaxed);
        telemetry
            .blocks_decoded
            .fetch_add(fb_blocks, Ordering::Relaxed);
        if let Some(gw) = gate_wait_ref {
            telemetry
                .invert_gate_wait_ns
                .store(gw.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        telemetry.set_main(SchedSnap::now().delta(main_s0));
        return match res {
            Ok(()) => Ok(telemetry.snapshot()),
            Err((ioe, e)) => Err((ioe, e, telemetry.snapshot())),
        };
    }

    // Normal completion: stop workers cleanly and join all threads.
    cancel_flag.store(true, Ordering::Release);
    shared.halt();
    drop(rx);
    for h in worker_handles {
        let _ = h.join();
    }
    let _ = feeder_handle.join();
    if let Some(gw) = gate_wait_ref {
        telemetry
            .invert_gate_wait_ns
            .store(gw.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    telemetry.set_main(SchedSnap::now().delta(main_s0));
    Ok(telemetry.snapshot())
}
