#![forbid(unsafe_code)]
//! `MS` (`MultiScanBz`): decoupled streaming parallel-discovery multi-scanner `BzReader`
//! (`1` feeder+finder + `S` parallel speculative scanner threads + `W` BWT workers + `main`
//! ordered consumer). Decouples entropy acquisition parallelism (`S`) from BWT-walk concurrency
//! (`W`) while keeping `BzReader`'s bounded `slots` and `READY_BYTES` envelope and exact
//! malformed-input parity.

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, Symbols, BLOCK_MAGIC, END_MAGIC};
use crate::stream_discovery::{
    finish_serial_fallback, prefilter_block_header, read48, recycle_chunk_buf, spawn_feeder,
    Candidate, ChainState, ChunkWindow, FallbackSource, FeederMsg, FinderStats, Prefilter,
    DEFAULT_CHUNK_BYTES,
};
use crate::thread_stats::{RunTelemetry, SchedSnap, TelemetrySnapshot};
use crate::{bwt, decode_owned, Error, ErrorKind, Kernels, Scratch};
use std::collections::{BTreeMap, VecDeque};
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

const POOLED_FROM: usize = 64 << 10;
const MAX_FREE_OUT_BYTES: usize = 24 << 20;

/// Configuration for `MultiScanBz` (`MS`).
#[derive(Clone, Copy, Debug)]
pub struct MultiScanConfig {
    /// Number of parallel speculative Huffman scanner threads (`>= 1`, default `2`).
    pub scanners: usize,
    /// Number of BWT-inversion worker threads (`>= 1`).
    pub workers: usize,
    /// Maximum blocks in flight between scanners and ordered reader (`>= workers`).
    pub slots: usize,
    /// Decoded unread byte cap (`READY_BYTES` equivalent, default `12 MiB`).
    pub ready_bytes_cap: usize,
    /// Compressed sliding-window chunk size (default `2 MiB`).
    pub chunk_bytes: usize,
}

impl MultiScanConfig {
    pub fn new(scanners: usize, workers: usize) -> Self {
        let w = workers.max(1);
        Self {
            scanners: scanners.max(1),
            workers: w,
            slots: (2 * w).max(4),
            ready_bytes_cap: 12 << 20,
            chunk_bytes: DEFAULT_CHUNK_BYTES,
        }
    }
}

struct ScannedBlock {
    end_abs_bit: u64,
    level: u32,
    symbols: Symbols,
}

enum ScanOutcome {
    Block(ScannedBlock),
    Rejected,
    Invalid,
    Overran,
}

type Job = (u64, u64, Symbols);

struct FallbackHandoff {
    state: ChainState,
    bit: u64,
    block_index: u64,
    seeds: Vec<Arc<ChunkWindow>>,
    rx: Receiver<FeederMsg>,
    read_err: Option<std::io::Error>,
}

struct ScanState {
    queue: VecDeque<(Arc<ChunkWindow>, Candidate)>,
    feeder_done: bool,
    stop: bool,
    /// Next candidate id the reconciler expects (bounds scanner speculation).
    base_cand_id: u64,
    /// Scanned blocks awaiting exact bit-chain reconciliation.
    scanned: BTreeMap<u64, ScanOutcome>,
    /// Recycled `Vec<u16>` symbol buffers shared between scanners and BWT workers.
    free_syms: Vec<Vec<u16>>,
    /// Number of blocks issued by reconciler into `jobs` minus blocks taken by `main`.
    inflight_blocks: u64,
}

struct JobsState {
    q: VecDeque<Job>,
    closed: bool,
}

struct ReadyState {
    map: BTreeMap<u64, Result<Vec<u8>, Error>>,
    ready_bytes: usize,
    issued: u64,
    taken: u64,
    end: Option<u64>,
    stopped: bool,
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
    fallback: Option<FallbackHandoff>,
}

struct ReconcilerState {
    rx: Option<Receiver<FeederMsg>>,
    cur_win: Option<Arc<ChunkWindow>>,
    pending_wins: VecDeque<Arc<ChunkWindow>>,
    chain: ChainState,
    bit: u64,
    block_index: u64,
    done: bool,
}

struct SharedMulti {
    slots: u64,
    ready_cap: usize,
    cap_floor: u64,
    scan: Mutex<ScanState>,
    scan_cv: Condvar,
    jobs: Mutex<JobsState>,
    jobs_cv: Condvar,
    ready: Mutex<ReadyState>,
    ready_cv: Condvar,
    cap_cv: Condvar,
    ready_bytes_atomic: AtomicUsize,
    stopped_atomic: AtomicBool,
    reconciler: Mutex<ReconcilerState>,
    fallback_flag: Arc<AtomicBool>,
    free_chunks: Arc<Mutex<Vec<Vec<u8>>>>,
    telemetry: Arc<RunTelemetry>,
}

impl SharedMulti {
    fn recycle_syms(st: &mut ScanState, slots: usize, mut s: Vec<u16>) {
        if s.capacity() > 0 && st.free_syms.len() < slots {
            s.clear();
            st.free_syms.push(s);
        }
    }

    fn recycle_out(st: &mut ReadyState, slots: usize, mut v: Vec<u8>) {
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

    fn push_window(&self, win: &Arc<ChunkWindow>) {
        if win.cands.is_empty() {
            return;
        }
        let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
        if st.stop {
            return;
        }
        for &c in &win.cands {
            st.queue.push_back((Arc::clone(win), c));
        }
        drop(st);
        self.scan_cv.notify_all();
    }

    fn mark_feeder_done(&self) {
        let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
        st.feeder_done = true;
        drop(st);
        self.scan_cv.notify_all();
    }

    fn close_jobs(&self, end_place: u64, fallback: Option<FallbackHandoff>) {
        {
            let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
            st.stop = true;
            st.queue.clear();
            st.scanned.clear();
        }
        self.scan_cv.notify_all();
        {
            let mut j = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            j.closed = true;
        }
        self.jobs_cv.notify_all();
        {
            let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
            if r.end.is_none() {
                r.end = Some(end_place);
            }
            if fallback.is_some() {
                r.fallback = fallback;
            }
        }
        self.ready_cv.notify_all();
        self.cap_cv.notify_all();
    }

    fn halt_all(&self) {
        self.stopped_atomic.store(true, Ordering::Release);
        {
            let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
            st.stop = true;
            st.queue.clear();
            st.scanned.clear();
        }
        self.scan_cv.notify_all();
        {
            let mut j = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            j.closed = true;
            j.q.clear();
        }
        self.jobs_cv.notify_all();
        {
            let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
            r.stopped = true;
            r.map.clear();
            r.ready_bytes = 0;
        }
        self.ready_bytes_atomic.store(0, Ordering::Release);
        self.ready_cv.notify_all();
        self.cap_cv.notify_all();
    }

    /// Advance the exact bit-chain as far as currently scanned candidates allow, pushing every
    /// verified block into the `W` BWT workers' `Jobs` queue.
    fn try_reconcile(&self) {
        let mut rec = self.reconciler.lock().unwrap_or_else(|e| e.into_inner());
        if rec.done {
            return;
        }
        let t0 = Instant::now();
        let slots_usize = self.slots as usize;

        let trigger_fallback = |rec: &mut ReconcilerState, read_err: Option<std::io::Error>| {
            rec.done = true;
            self.fallback_flag.store(true, Ordering::Release);
            let mut seeds = Vec::new();
            if let Some(w) = rec.cur_win.take() {
                seeds.push(w);
            }
            seeds.extend(rec.pending_wins.drain(..));
            let rx = rec.rx.take().expect("reconciler rx");
            let end_place = rec.block_index;
            let handoff = FallbackHandoff {
                state: rec.chain,
                bit: rec.bit,
                block_index: rec.block_index,
                seeds,
                rx,
                read_err,
            };
            self.close_jobs(end_place, Some(handoff));
        };

        let advance_window = |rec: &mut ReconcilerState| -> Result<bool, std::io::Error> {
            let next = if let Some(w) = rec.pending_wins.pop_front() {
                Some(w)
            } else if let Some(ref rx) = rec.rx {
                loop {
                    match rx.recv() {
                        Ok(FeederMsg::Window(w)) => break Some(w),
                        Ok(FeederMsg::ReadErr(e)) => return Err(e),
                        Ok(FeederMsg::Done) | Ok(FeederMsg::RawFallback(_)) | Err(_) => break None,
                    }
                }
            } else {
                None
            };
            if let Some(nw) = next {
                if let Some(old) = rec.cur_win.replace(nw) {
                    if let Ok(inner) = Arc::try_unwrap(old) {
                        recycle_chunk_buf(&self.free_chunks, inner.data);
                    }
                }
                Ok(true)
            } else {
                Ok(false)
            }
        };

        loop {
            if self.stopped_atomic.load(Ordering::Acquire) {
                rec.done = true;
                break;
            }
            if rec.cur_win.is_none() {
                match advance_window(&mut rec) {
                    Ok(true) => {}
                    Ok(false) => {
                        trigger_fallback(&mut rec, None);
                        break;
                    }
                    Err(e) => {
                        trigger_fallback(&mut rec, Some(e));
                        break;
                    }
                }
            }
            let cur_win = Arc::clone(rec.cur_win.as_ref().unwrap());
            if cur_win.force_fallback {
                trigger_fallback(&mut rec, None);
                break;
            }
            let win_end_bits = (cur_win.base_byte + cur_win.data.len() as u64) * 8;
            match rec.chain {
                ChainState::Done => {
                    rec.done = true;
                    let end_place = rec.block_index;
                    self.close_jobs(end_place, None);
                    break;
                }
                ChainState::Header { first } => {
                    let byte_pos = rec.bit / 8;
                    if byte_pos + 4 > cur_win.base_byte + cur_win.data.len() as u64 && !cur_win.eof
                    {
                        match advance_window(&mut rec) {
                            Ok(true) => continue,
                            Ok(false) => {
                                trigger_fallback(&mut rec, None);
                                break;
                            }
                            Err(e) => {
                                trigger_fallback(&mut rec, Some(e));
                                break;
                            }
                        }
                    }
                    let local_byte = (byte_pos - cur_win.base_byte) as usize;
                    let rem = cur_win.data.get(local_byte..).unwrap_or(&[]);
                    if rem.is_empty() && cur_win.eof {
                        if first {
                            trigger_fallback(&mut rec, None);
                            break;
                        }
                        rec.chain = ChainState::Done;
                        continue;
                    }
                    match rem {
                        [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => {
                            rec.chain = ChainState::Stream {
                                level: (l - b'0') as u32,
                                combined: 0,
                            };
                            rec.bit += 32;
                        }
                        _ => {
                            trigger_fallback(&mut rec, None);
                            break;
                        }
                    }
                }
                ChainState::Stream { level, combined } => {
                    if let Some(def_bit) = cur_win.next_deferred_bit {
                        if rec.bit >= def_bit {
                            match advance_window(&mut rec) {
                                Ok(true) => continue,
                                Ok(false) => {
                                    trigger_fallback(&mut rec, None);
                                    break;
                                }
                                Err(e) => {
                                    trigger_fallback(&mut rec, Some(e));
                                    break;
                                }
                            }
                        }
                    }
                    if rec.bit + 48 > win_end_bits {
                        if !cur_win.eof {
                            match advance_window(&mut rec) {
                                Ok(true) => continue,
                                Ok(false) => {
                                    trigger_fallback(&mut rec, None);
                                    break;
                                }
                                Err(e) => {
                                    trigger_fallback(&mut rec, Some(e));
                                    break;
                                }
                            }
                        }
                        trigger_fallback(&mut rec, None);
                        break;
                    }
                    let local_bit = rec.bit - cur_win.base_byte * 8;
                    match read48(&cur_win.data, local_bit) {
                        Some(END_MAGIC) => {
                            if rec.bit + 80 > win_end_bits {
                                if !cur_win.eof {
                                    match advance_window(&mut rec) {
                                        Ok(true) => continue,
                                        Ok(false) => {
                                            trigger_fallback(&mut rec, None);
                                            break;
                                        }
                                        Err(e) => {
                                            trigger_fallback(&mut rec, Some(e));
                                            break;
                                        }
                                    }
                                }
                                trigger_fallback(&mut rec, None);
                                break;
                            }
                            let mut br = Bits::at(&cur_win.data, local_bit);
                            let item = block::read_item(&mut br, level, Vec::new());
                            if br.overran() {
                                trigger_fallback(&mut rec, None);
                                break;
                            }
                            match item {
                                Ok(Item::End(stored)) if stored == combined => {
                                    rec.bit =
                                        (cur_win.base_byte * 8 + br.bit_pos()).div_ceil(8) * 8;
                                    rec.chain = ChainState::Header { first: false };
                                }
                                _ => {
                                    trigger_fallback(&mut rec, None);
                                    break;
                                }
                            }
                        }
                        Some(BLOCK_MAGIC) => {
                            let Ok(idx) = cur_win.cands.binary_search_by_key(&rec.bit, |c| c.abs_bit)
                            else {
                                trigger_fallback(&mut rec, None);
                                break;
                            };
                            let cand_id = cur_win.cands[idx].id;

                            // Check if `cand_id` has been scanned yet; discard skipped false positives.
                            let outcome = {
                                let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
                                let mut discarded: u64 = 0;
                                if cand_id > st.base_cand_id {
                                    let old = st.base_cand_id;
                                    st.base_cand_id = cand_id;
                                    let stale: Vec<u64> =
                                        st.scanned.range(old..cand_id).map(|(&k, _)| k).collect();
                                    for k in stale {
                                        if let Some(o) = st.scanned.remove(&k) {
                                            if let ScanOutcome::Block(sb) = o {
                                                discarded += 1;
                                                Self::recycle_syms(
                                                    &mut st,
                                                    slots_usize,
                                                    sb.symbols.syms,
                                                );
                                            }
                                        }
                                    }
                                    self.scan_cv.notify_all();
                                }
                                if discarded > 0 {
                                    self.telemetry
                                        .fp_discarded
                                        .fetch_add(discarded, Ordering::Relaxed);
                                }
                                let Some(o) = st.scanned.remove(&cand_id) else {
                                    // Not scanned yet: wait for whichever scanner finishes `cand_id`.
                                    break;
                                };
                                st.base_cand_id = cand_id + 1;
                                if matches!(o, ScanOutcome::Block(_)) {
                                    st.inflight_blocks += 1;
                                }
                                self.scan_cv.notify_all();
                                o
                            };

                            match outcome {
                                ScanOutcome::Block(sb) if sb.level == level => {
                                    let place = rec.block_index;
                                    let b_bit = rec.bit;
                                    let crc = sb.symbols.crc;
                                    rec.chain = ChainState::Stream {
                                        level,
                                        combined: combined.rotate_left(1) ^ crc,
                                    };
                                    rec.block_index += 1;
                                    rec.bit = sb.end_abs_bit;
                                    {
                                        let mut r =
                                            self.ready.lock().unwrap_or_else(|e| e.into_inner());
                                        r.issued = rec.block_index;
                                    }
                                    {
                                        let mut j =
                                            self.jobs.lock().unwrap_or_else(|e| e.into_inner());
                                        j.q.push_back((place, b_bit, sb.symbols));
                                    }
                                    self.jobs_cv.notify_one();
                                }
                                ScanOutcome::Block(sb) => {
                                    let mut st =
                                        self.scan.lock().unwrap_or_else(|e| e.into_inner());
                                    st.inflight_blocks = st.inflight_blocks.saturating_sub(1);
                                    Self::recycle_syms(&mut st, slots_usize, sb.symbols.syms);
                                    drop(st);
                                    trigger_fallback(&mut rec, None);
                                    break;
                                }
                                ScanOutcome::Rejected
                                | ScanOutcome::Invalid
                                | ScanOutcome::Overran => {
                                    trigger_fallback(&mut rec, None);
                                    break;
                                }
                            }
                        }
                        _ => {
                            trigger_fallback(&mut rec, None);
                            break;
                        }
                    }
                }
            }
        }
        self.telemetry
            .reconcile_ns
            .fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }

    fn scanner_loop(&self) {
        let s0 = SchedSnap::now();
        let mut scan_scratch = ScanScratch::default();
        let mut slot_wait_ns: u64 = 0;
        let mut fp_pre: u64 = 0;
        let slots_usize = self.slots as usize;

        loop {
            let (win, cand, syms) = {
                let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if st.stop {
                        drop(st);
                        self.flush_scanner_stats(s0, slot_wait_ns, fp_pre);
                        return;
                    }
                    while st.queue.front().is_some_and(|(_, c)| c.id < st.base_cand_id) {
                        st.queue.pop_front();
                    }
                    if let Some((_, front)) = st.queue.front() {
                        let ahead = front.id.saturating_sub(st.base_cand_id);
                        let rb = self.ready_bytes_atomic.load(Ordering::Acquire);
                        let cap_block = rb >= self.ready_cap
                            && st.inflight_blocks.saturating_add(ahead) >= self.cap_floor;
                        let slot_block =
                            st.inflight_blocks.saturating_add(ahead) >= self.slots;
                        if !slot_block && !cap_block {
                            let (w, c) = st.queue.pop_front().unwrap();
                            let syms = st.free_syms.pop().unwrap_or_default();
                            break (w, c, syms);
                        }
                        let t0 = Instant::now();
                        st = self.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                        slot_wait_ns += t0.elapsed().as_nanos() as u64;
                    } else if st.feeder_done {
                        drop(st);
                        self.try_reconcile();
                        self.flush_scanner_stats(s0, slot_wait_ns, fp_pre);
                        return;
                    } else {
                        let t0 = Instant::now();
                        st = self.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                        slot_wait_ns += t0.elapsed().as_nanos() as u64;
                    }
                }
            };

            let local_bit = cand.abs_bit - win.base_byte * 8;
            let mut returned_syms: Option<Vec<u16>> = None;
            let outcome = match prefilter_block_header(&win.data, local_bit, cand.level) {
                Prefilter::Reject => {
                    fp_pre += 1;
                    returned_syms = Some(syms);
                    ScanOutcome::Rejected
                }
                Prefilter::Overran => {
                    returned_syms = Some(syms);
                    ScanOutcome::Overran
                }
                Prefilter::Pass => {
                    let res = catch_unwind(AssertUnwindSafe(|| {
                        let mut br = Bits::at(&win.data, local_bit);
                        let item = block::read_item_with_scratch(
                            &mut br,
                            cand.level,
                            syms,
                            &mut scan_scratch,
                        );
                        if br.overran() {
                            let back = match item {
                                Ok(Item::Block(b)) => Some(b.syms),
                                Ok(Item::End(_)) => None,
                                Err((_, s)) => Some(s),
                            };
                            return (ScanOutcome::Overran, back);
                        }
                        let end_abs_bit = win.base_byte * 8 + br.bit_pos();
                        match item {
                            Ok(Item::Block(symbols)) => (
                                ScanOutcome::Block(ScannedBlock {
                                    end_abs_bit,
                                    level: cand.level,
                                    symbols,
                                }),
                                None,
                            ),
                            Ok(Item::End(_)) => (ScanOutcome::Invalid, None),
                            Err((_, s)) => (ScanOutcome::Invalid, Some(s)),
                        }
                    }));
                    match res {
                        Ok((o, back)) => {
                            returned_syms = back;
                            o
                        }
                        Err(_) => {
                            scan_scratch = ScanScratch::default();
                            ScanOutcome::Invalid
                        }
                    }
                }
            };

            {
                let mut st = self.scan.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(s) = returned_syms {
                    Self::recycle_syms(&mut st, slots_usize, s);
                }
                if !st.stop && cand.id >= st.base_cand_id {
                    st.scanned.insert(cand.id, outcome);
                } else if let ScanOutcome::Block(sb) = outcome {
                    Self::recycle_syms(&mut st, slots_usize, sb.symbols.syms);
                }
            }
            self.try_reconcile();
        }
    }

    fn flush_scanner_stats(&self, s0: SchedSnap, slot_wait_ns: u64, fp_pre: u64) {
        let sd = SchedSnap::now().delta(s0);
        self.telemetry.add_scanner(sd);
        self.telemetry
            .scan_slot_wait_ns
            .fetch_add(slot_wait_ns, Ordering::Relaxed);
        self.telemetry
            .fp_prefiltered
            .fetch_add(fp_pre, Ordering::Relaxed);
    }

    fn worker_loop(&self, kernels: Kernels) {
        let s0 = SchedSnap::now();
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut empty_wait_ns: u64 = 0;
        let mut cap_wait_ns: u64 = 0;
        let slots_usize = self.slots as usize;

        loop {
            let job = {
                let mut j = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if let Some(job) = j.q.pop_front() {
                        break Some(job);
                    }
                    if j.closed {
                        break None;
                    }
                    let t0 = Instant::now();
                    j = self.jobs_cv.wait(j).unwrap_or_else(|e| e.into_inner());
                    empty_wait_ns += t0.elapsed().as_nanos() as u64;
                }
            };
            let Some((place, bit, mut symbols)) = job else {
                let sd = SchedSnap::now().delta(s0);
                self.telemetry.add_worker(sd);
                self.telemetry
                    .worker_empty_wait_ns
                    .fetch_add(empty_wait_ns, Ordering::Relaxed);
                self.telemetry
                    .worker_cap_wait_ns
                    .fetch_add(cap_wait_ns, Ordering::Relaxed);
                return;
            };

            if self.stopped_atomic.load(Ordering::Acquire) {
                continue;
            }
            // Enforce READY_BYTES worker cap (same contract as `parallel.rs`).
            if self.ready_bytes_atomic.load(Ordering::Acquire) >= self.ready_cap {
                let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
                let t0 = Instant::now();
                while !r.stopped
                    && r.ready_bytes >= self.ready_cap
                    && place >= r.taken.saturating_add(self.cap_floor)
                {
                    r = self.cap_cv.wait(r).unwrap_or_else(|e| e.into_inner());
                }
                cap_wait_ns += t0.elapsed().as_nanos() as u64;
                if r.stopped {
                    continue;
                }
            }

            let res = catch_unwind(AssertUnwindSafe(|| {
                decode_owned(&mut symbols, kernels, &mut scratch, |n, syms| {
                    {
                        let mut sc = self.scan.lock().unwrap_or_else(|e| e.into_inner());
                        Self::recycle_syms(&mut sc, slots_usize, syms);
                    }
                    if n >= POOLED_FROM {
                        let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(mut v) = r.free_out.pop() {
                            r.free_out_bytes = r.free_out_bytes.saturating_sub(v.capacity());
                            v.reserve(n.saturating_sub(v.capacity()));
                            v
                        } else {
                            Vec::with_capacity(n + n / 16 + 64)
                        }
                    } else {
                        Vec::new()
                    }
                })
            }));

            let res = match res {
                Ok(r) => r,
                Err(_) => {
                    scratch = Scratch::default();
                    Err(ErrorKind::Internal("worker panic".into()))
                }
            }
            .map_err(|kind| Error {
                kind,
                block: Some(place),
                bit: Some(bit),
            });

            if symbols.syms.capacity() > 0 {
                let mut sc = self.scan.lock().unwrap_or_else(|e| e.into_inner());
                Self::recycle_syms(&mut sc, slots_usize, std::mem::take(&mut symbols.syms));
            }

            let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
            if !r.stopped {
                if let Ok(ref v) = res {
                    r.ready_bytes += v.len();
                    self.ready_bytes_atomic
                        .store(r.ready_bytes, Ordering::Release);
                }
                let wake = place == r.taken;
                r.map.insert(place, res);
                drop(r);
                if wake {
                    self.ready_cv.notify_one();
                }
            }
        }
    }
}

/// Decode any `R: Read + Send + 'static` using `MultiScanBz` (`MS`: `S` parallel speculative
/// scanners + `W` BWT workers), lending each verified decoded block slice in exact order to `sink`.
pub fn decode_multi_scan<R: Read + Send + 'static>(
    reader: R,
    cfg: MultiScanConfig,
    kernels: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<TelemetrySnapshot, (Option<std::io::Error>, Error, TelemetrySnapshot)> {
    let main_s0 = SchedSnap::now();
    let telemetry = Arc::new(RunTelemetry::default());
    let fallback_flag = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let free_chunks: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
    let finder_stats = Arc::new(Mutex::new(FinderStats::default()));

    let scanners = cfg.scanners.max(1);
    let workers = cfg.workers.max(1);
    let slots = cfg.slots.max(workers) as u64;
    let cap_floor = (workers + 2) as u64;

    let shared = Arc::new(SharedMulti {
        slots,
        ready_cap: cfg.ready_bytes_cap,
        cap_floor,
        scan: Mutex::new(ScanState {
            queue: VecDeque::new(),
            feeder_done: false,
            stop: false,
            base_cand_id: 0,
            scanned: BTreeMap::new(),
            free_syms: Vec::new(),
            inflight_blocks: 0,
        }),
        scan_cv: Condvar::new(),
        jobs: Mutex::new(JobsState {
            q: VecDeque::new(),
            closed: false,
        }),
        jobs_cv: Condvar::new(),
        ready: Mutex::new(ReadyState {
            map: BTreeMap::new(),
            ready_bytes: 0,
            issued: 0,
            taken: 0,
            end: None,
            stopped: false,
            free_out: Vec::new(),
            free_out_bytes: 0,
            fallback: None,
        }),
        ready_cv: Condvar::new(),
        cap_cv: Condvar::new(),
        ready_bytes_atomic: AtomicUsize::new(0),
        stopped_atomic: AtomicBool::new(false),
        reconciler: Mutex::new(ReconcilerState {
            rx: None,
            cur_win: None,
            pending_wins: VecDeque::new(),
            chain: ChainState::Header { first: true },
            bit: 0,
            block_index: 0,
            done: false,
        }),
        fallback_flag: Arc::clone(&fallback_flag),
        free_chunks: Arc::clone(&free_chunks),
        telemetry: Arc::clone(&telemetry),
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

    // Peek first window so tiny 1-block or invalid streams avoid spawning S + W threads.
    let first_win = match rx.recv() {
        Ok(FeederMsg::Window(w)) => w,
        Ok(FeederMsg::ReadErr(e)) => {
            cancel_flag.store(true, Ordering::Release);
            shared.halt_all();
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
            shared.halt_all();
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

    if first_win.force_fallback || (first_win.eof && first_win.cands.len() <= 1) {
        fallback_flag.store(true, Ordering::Release);
        shared.halt_all();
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

    // Hand `first_win` and `rx` to the reconciler before spawning scanners + workers.
    {
        let mut rec = shared.reconciler.lock().unwrap();
        rec.cur_win = Some(first_win);
        rec.rx = Some(rx);
    }

    telemetry
        .scanners_spawned
        .store(scanners as u64, Ordering::Relaxed);
    telemetry
        .workers_spawned
        .store(workers as u64, Ordering::Relaxed);

    let mut scanner_handles = Vec::with_capacity(scanners);
    for sid in 0..scanners {
        let sh = Arc::clone(&shared);
        scanner_handles.push(
            std::thread::Builder::new()
                .name(format!("mibz2-ms-s{sid}"))
                .spawn(move || sh.scanner_loop())
                .expect("spawn mibz2-ms scanner"),
        );
    }

    let mut worker_handles = Vec::with_capacity(workers);
    for wid in 0..workers {
        let sh = Arc::clone(&shared);
        worker_handles.push(
            std::thread::Builder::new()
                .name(format!("mibz2-ms-w{wid}"))
                .spawn(move || sh.worker_loop(kernels))
                .expect("spawn mibz2-ms worker"),
        );
    }

    // Main thread consumes verified blocks `0, 1, 2, ...` in exact order.
    let slots_usize = slots as usize;
    let mut delivered_blocks = 0u64;
    let mut worker_err: Option<Error> = None;
    let mut fallback_handoff: Option<FallbackHandoff> = None;

    loop {
        let item = {
            let mut r = shared.ready.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let want = r.taken;
                if let Some(res) = r.map.remove(&want) {
                    if let Ok(ref v) = res {
                        r.ready_bytes = r.ready_bytes.saturating_sub(v.len());
                        shared
                            .ready_bytes_atomic
                            .store(r.ready_bytes, Ordering::Release);
                    }
                    r.taken += 1;
                    drop(r);
                    {
                        let mut sc = shared.scan.lock().unwrap_or_else(|e| e.into_inner());
                        sc.inflight_blocks = sc.inflight_blocks.saturating_sub(1);
                    }
                    shared.scan_cv.notify_all();
                    shared.cap_cv.notify_all();
                    break Some(res);
                }
                if r.end.is_some_and(|e| want >= e) {
                    fallback_handoff = r.fallback.take();
                    break None;
                }
                r = shared.ready_cv.wait(r).unwrap_or_else(|e| e.into_inner());
            }
        };

        match item {
            Some(Ok(bytes)) => {
                delivered_blocks += 1;
                sink(&bytes);
                let mut r = shared.ready.lock().unwrap_or_else(|e| e.into_inner());
                SharedMulti::recycle_out(&mut r, slots_usize, bytes);
            }
            Some(Err(e)) => {
                worker_err = Some(e);
                break;
            }
            None => break,
        }
    }

    telemetry
        .blocks_decoded
        .fetch_add(delivered_blocks, Ordering::Relaxed);

    if let Some(e) = worker_err {
        cancel_flag.store(true, Ordering::Release);
        shared.halt_all();
        // Drop reconciler rx so feeder unblocks immediately.
        if let Ok(mut rec) = shared.reconciler.lock() {
            rec.rx = None;
            rec.cur_win = None;
            rec.pending_wins.clear();
        }
        for h in scanner_handles {
            let _ = h.join();
        }
        for h in worker_handles {
            let _ = h.join();
        }
        let _ = feeder_handle.join();
        telemetry.set_main(SchedSnap::now().delta(main_s0));
        return Err((None, e, telemetry.snapshot()));
    }

    // Join scanners & workers cleanly before running any serial fallback.
    for h in scanner_handles {
        let _ = h.join();
    }
    for h in worker_handles {
        let _ = h.join();
    }

    if let Some(fb) = fallback_handoff {
        if let Some(ioe) = fb.read_err {
            cancel_flag.store(true, Ordering::Release);
            drop(fb.rx);
            let _ = feeder_handle.join();
            telemetry.set_main(SchedSnap::now().delta(main_s0));
            return Err((
                Some(ioe),
                Error {
                    kind: ErrorKind::Cancelled,
                    block: Some(fb.block_index),
                    bit: Some(fb.bit),
                },
                telemetry.snapshot(),
            ));
        }
        let src = FallbackSource::new(fb.bit / 8, fb.seeds, fb.rx);
        let mut fb_blocks = 0u64;
        let res = finish_serial_fallback::<bwt::OpenCells>(
            fb.state,
            fb.bit,
            fb.block_index,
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

    cancel_flag.store(true, Ordering::Release);
    if let Ok(mut rec) = shared.reconciler.lock() {
        rec.rx = None;
        rec.cur_win = None;
        rec.pending_wins.clear();
    }
    let _ = feeder_handle.join();
    telemetry.set_main(SchedSnap::now().delta(main_s0));
    Ok(telemetry.snapshot())
}
