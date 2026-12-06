#![forbid(unsafe_code)]
//! Mechanism M2 (`zero-handover-l3-bounded-pool`):
//! Production-compatible L3-bounded zero-handover streaming parallel decoder:
//! 1. Inline demand-driven SWAR magic discovery on the committer thread (eliminates `#2391`'s
//!    extra dedicated scanner thread, so total threads = `workers + 1` instead of `workers + 2`).
//! 2. L3-bounded backpressure (`ready_bytes <= READY_BYTES_CAP` [8 MiB], bounded `max_inflight`,
//!    LIFO hot-buffer recycling with `POOLED_FROM = 64 KiB` preservation, and zero-allocation
//!    `BTreeMap` ordered commit).
//! 3. Guard-clean small-stream fast path: scans the first `256 KiB` window BEFORE spawning threads
//!    and decodes tiny/single-block streams (`onebyte`, `pattern`, `runs`) inline or with
//!    `min(n_blocks, workers)` threads.
//! 4. Physical-core worker bound + `SegGate` concurrent large-`Segmented` cap (`C_seg`).
//! 5. Streaming `impl Read` sliding-window adapter (`decode_reader_l3_pool_sink`) proving full
//!    compatibility with `BzReader::parallel(r: impl Read)` without requiring the full file in RAM.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::io::Read;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::pipeline::DecodedMeta;
use denser_anchor_quadspell_cycle_pool::stream_open::RouteStats;
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};

use crate::worker::{LeanFusedWorker, SegGate, StageAnatomy, WorkerConfig, WorkerHeapStats};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const POOLED_FROM: usize = 64 * 1024;
pub const DEFAULT_READY_BYTES_CAP: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct PoolConfig {
    /// Maximum worker threads (prevents SMT oversubscription past physical cores, e.g. 8–10 on i9).
    pub max_workers: usize,
    /// Maximum in-flight + buffered block slots (`0` = adaptive `(workers + 6).clamp(6, 18)`).
    pub max_inflight: usize,
    /// Decoded ready-bytes cap in `done` (`8 MiB` keeps active+ready buffers inside 20 MiB L3).
    pub ready_bytes_cap: usize,
    /// Max simultaneous large (`n >= 65_536`) `Segmented` walks (`0` = uncapped).
    pub seg_concurrency_cap: usize,
    /// Compressed-size threshold below which a fully-scanned small stream runs inline (`0` = disable).
    pub inline_small_bytes: usize,
    /// Optional artificial `SegGate` / worker-count limit: if true, never exceed `threads`.
    pub respect_threads: bool,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_workers: 10,
            max_inflight: 0,
            ready_bytes_cap: DEFAULT_READY_BYTES_CAP,
            seg_concurrency_cap: 6,
            inline_small_bytes: 64 * 1024,
            respect_threads: true,
        }
    }
}

impl PoolConfig {
    pub fn effective_workers(&self, threads: usize) -> usize {
        let t = threads.max(1);
        if self.respect_threads {
            t.min(self.max_workers.max(1))
        } else {
            self.max_workers.max(1)
        }
    }

    pub fn effective_max_inflight(&self, workers: usize) -> usize {
        if self.max_inflight > 0 {
            self.max_inflight.max(workers + 2)
        } else {
            (workers + 6).clamp(6, 18)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PoolStats {
    pub total_ns: u64,
    pub scanner_ns: u64,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub workers_spawned: usize,
    pub peak_live_slots: usize,
    pub peak_ready_bytes: usize,
    pub peak_free_bufs: usize,
    pub peak_pool_buf_bytes: usize,
    pub routes: RouteStats,
    pub peak_worker_heap: WorkerHeapStats,
    pub anatomy: Option<StageAnatomy>,
}

pub fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    parse_stream_header_kind(data, byte_pos, byte_pos == 0)
}

fn parse_stream_header_kind(
    data: &[u8],
    byte_pos: usize,
    is_first: bool,
) -> Result<u32, ErrorKind> {
    let err = if is_first {
        ErrorKind::NotBz2
    } else {
        ErrorKind::TrailingData
    };
    if byte_pos + 4 > data.len() {
        return Err(err);
    }
    if &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(err);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(err);
    }
    Ok((b - b'0') as u32)
}

pub fn check_end_magic(
    data: &[u8],
    bit_pos: u64,
    expected_combined_crc: u32,
) -> Result<Option<usize>, ErrorKind> {
    let mut br = Bits::at(data, bit_pos);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let magic = (hi << 24) | lo;
    if magic != END_MAGIC {
        return Ok(None);
    }
    let stored_crc = br.bits(32);
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if stored_crc != expected_combined_crc {
        return Err(ErrorKind::StreamCrc {
            stored: stored_crc,
            computed: expected_combined_crc,
        });
    }
    let next_byte = br.bit_pos().div_ceil(8) as usize;
    Ok(Some(next_byte))
}

/// Sequential decoder using `LeanFusedWorker` (exact parity & optional stage anatomy).
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    wcfg: WorkerConfig,
    collect_anatomy: bool,
    mut sink: F,
) -> Result<PoolStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = LeanFusedWorker::default();
    let mut out = Vec::new();
    let mut stats = PoolStats::default();
    let mut anatomy = collect_anatomy.then(StageAnatomy::default);

    let mut byte_pos = 0usize;
    while byte_pos < data.len() {
        let level = parse_stream_header(data, byte_pos)?;
        stats.streams += 1;
        let mut bit_pos = ((byte_pos as u64) + 4) * 8;
        let mut combined_crc = 0u32;

        loop {
            if let Some(next_byte) = check_end_magic(data, bit_pos, combined_crc)? {
                byte_pos = next_byte;
                break;
            }
            let dm = worker.decode_block(
                data,
                bit_pos,
                level,
                wcfg,
                &mut out,
                &mut stats.routes,
                None,
                anatomy.as_mut(),
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&out);
            stats.real_blocks += 1;
            bit_pos = dm.end_bit;
        }
    }

    stats.peak_worker_heap = worker.heap_stats();
    stats.peak_pool_buf_bytes = out.capacity();
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.anatomy = anatomy;
    Ok(stats)
}

struct CompletedBlock {
    level: u32,
    res: Result<DecodedMeta, ErrorKind>,
    buf: Vec<u8>,
}

struct SharedState {
    jobs: VecDeque<(u64, u32)>,
    inflight: HashSet<u64>,
    /// Ordered by `start_bit` so stale false-magic purges are O(1) amortized with ZERO allocation!
    done: BTreeMap<u64, CompletedBlock>,
    /// LIFO stack of hot recycled output buffers (`>= POOLED_FROM` preserved).
    free_bufs: Vec<Vec<u8>>,
    live_slots: usize,
    ready_bytes: usize,
    scan_done: bool,
    workers_done: usize,
    aborted: bool,
    peak_live_slots: usize,
    peak_ready_bytes: usize,
    peak_free_bufs: usize,
}

struct InlineScanner<'a> {
    data: &'a [u8],
    aligned_len: usize,
    byte_pos: usize,
    cur_level: u32,
    next_stream_starts: Vec<(u64, u32)>,
    si: usize,
    last_enqueued_bit: u64,
    scanned_up_to_bit: u64,
    pending: VecDeque<(u64, u32)>,
    chunk_hits: Vec<SafeHit>,
    done: bool,
    scanner_ns: u64,
}

impl<'a> InlineScanner<'a> {
    fn new(data: &'a [u8], init_level: u32) -> Self {
        Self {
            data,
            aligned_len: (data.len() + 3) & !3,
            byte_pos: 0,
            cur_level: init_level,
            next_stream_starts: Vec::new(),
            si: 0,
            last_enqueued_bit: 0,
            scanned_up_to_bit: 0,
            pending: VecDeque::with_capacity(64),
            chunk_hits: Vec::with_capacity(64),
            done: false,
            scanner_ns: 0,
        }
    }

    /// Scan one `SCAN_WINDOW_BYTES` window inline and append discovered block candidates to `pending`.
    fn scan_next_window(&mut self) {
        if self.done {
            return;
        }
        let t0 = Instant::now();
        if self.byte_pos >= self.aligned_len {
            self.scanned_up_to_bit = (self.data.len() as u64).saturating_mul(8) + 1;
            self.done = true;
            self.scanner_ns += t0.elapsed().as_nanos() as u64;
            return;
        }
        let byte_end = (self.byte_pos + SCAN_WINDOW_BYTES).min(self.aligned_len);
        self.chunk_hits.clear();
        find_range(
            FinderVariant::Chunks32Nospill8K,
            self.data,
            self.byte_pos,
            byte_end,
            &mut self.chunk_hits,
        );
        self.chunk_hits.sort_unstable_by_key(|h| h.bit);

        for h in &self.chunk_hits {
            if h.kind == SafeKind::End {
                let after_crc_bit = h.bit + 48 + 32;
                let next_byte = after_crc_bit.div_ceil(8) as usize;
                if next_byte + 4 <= self.data.len()
                    && &self.data[next_byte..next_byte + 3] == b"BZh"
                    && (b'1'..=b'9').contains(&self.data[next_byte + 3])
                {
                    let lvl = (self.data[next_byte + 3] - b'0') as u32;
                    let sb = (next_byte as u64) * 8;
                    if self.next_stream_starts.last().map(|x| x.0) != Some(sb) {
                        self.next_stream_starts.push((sb, lvl));
                    }
                }
            }
        }

        for h in &self.chunk_hits {
            if h.kind != SafeKind::Block || h.bit < 32 {
                continue;
            }
            if h.bit <= self.last_enqueued_bit && self.last_enqueued_bit != 0 {
                continue;
            }
            while self.si < self.next_stream_starts.len()
                && self.next_stream_starts[self.si].0 + 32 <= h.bit
            {
                self.cur_level = self.next_stream_starts[self.si].1;
                self.si += 1;
            }
            self.pending.push_back((h.bit, self.cur_level));
            self.last_enqueued_bit = h.bit;
        }

        self.byte_pos = byte_end;
        if self.byte_pos >= self.aligned_len {
            self.scanned_up_to_bit = (self.data.len() as u64).saturating_mul(8) + 1;
            self.done = true;
        } else {
            let safe_bit = (byte_end.saturating_sub(8) as u64) * 8;
            if safe_bit > self.scanned_up_to_bit {
                self.scanned_up_to_bit = safe_bit;
            }
        }
        self.scanner_ns += t0.elapsed().as_nanos() as u64;
    }

    /// Push pending candidates into `st` under L3-bounded backpressure, scanning new windows as needed.
    /// Always ensures `cur_bit` itself is scanned and pushed (preventing any out-of-order deadlock).
    fn refill(
        &mut self,
        st: &mut SharedState,
        cur_bit: u64,
        max_inflight: usize,
        ready_bytes_cap: usize,
        cv_job: &Condvar,
    ) {
        let mut pushed = 0usize;
        loop {
            // Drop any pending candidates strictly before `cur_bit` (false magics or skipped).
            while let Some(&(b, _)) = self.pending.front() {
                if b < cur_bit {
                    self.pending.pop_front();
                } else {
                    break;
                }
            }

            let need_cur = !st.done.contains_key(&cur_bit)
                && !st.inflight.contains(&cur_bit)
                && self.scanned_up_to_bit <= cur_bit;
            let have_budget = st.live_slots < max_inflight && st.ready_bytes < ready_bytes_cap;

            if !need_cur && !have_budget {
                break;
            }

            if self.pending.is_empty() {
                if self.done {
                    if !st.scan_done {
                        st.scan_done = true;
                        cv_job.notify_all();
                    }
                    break;
                }
                self.scan_next_window();
                continue;
            }

            // If we are over budget and only need `cur_bit`, only push if the front is `<= cur_bit`.
            if !have_budget {
                if let Some(&(b, _)) = self.pending.front() {
                    if b > cur_bit {
                        break;
                    }
                }
            }

            if let Some((sb, lvl)) = self.pending.pop_front() {
                st.jobs.push_back((sb, lvl));
                st.inflight.insert(sb);
                st.live_slots += 1;
                if st.live_slots > st.peak_live_slots {
                    st.peak_live_slots = st.live_slots;
                }
                pushed += 1;
            }
        }
        if self.done && self.pending.is_empty() && !st.scan_done {
            st.scan_done = true;
            cv_job.notify_all();
        } else if pushed == 1 {
            cv_job.notify_one();
        } else if pushed > 1 {
            cv_job.notify_all();
        }
    }
}

#[inline]
fn recycle_buf(st: &mut SharedState, mut buf: Vec<u8>, max_free: usize) {
    if buf.capacity() >= POOLED_FROM && st.free_bufs.len() < max_free {
        buf.clear();
        st.free_bufs.push(buf);
        if st.free_bufs.len() > st.peak_free_bufs {
            st.peak_free_bufs = st.free_bufs.len();
        }
    }
}

/// L3-bounded zero-handover overlapping pool on `&[u8]` (`SliceSource`).
pub fn decode_l3_pool_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    wcfg: WorkerConfig,
    pcfg: PoolConfig,
    mut sink: F,
) -> Result<PoolStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;
    let max_workers = pcfg.effective_workers(threads);
    if max_workers <= 1 {
        return decode_seq_sink(data, wcfg, false, sink);
    }

    // 1. Scan the first 256 KiB window inline BEFORE spawning any OS threads.
    let mut scanner = InlineScanner::new(data, init_level);
    scanner.scan_next_window();

    // Guard-clean small-stream fast path: eliminates 8T thread-spawn HARM on `onebyte`, `pattern`, `runs`!
    if scanner.done
        && (scanner.pending.len() <= 1
            || (pcfg.inline_small_bytes > 0
                && data.len() <= pcfg.inline_small_bytes
                && scanner.pending.len() <= 4))
    {
        return decode_seq_sink(data, wcfg, false, sink);
    }

    let n_workers = if scanner.done {
        max_workers.min(scanner.pending.len().max(1))
    } else {
        max_workers
    };
    if n_workers <= 1 {
        return decode_seq_sink(data, wcfg, false, sink);
    }

    let max_inflight = pcfg.effective_max_inflight(n_workers);
    let ready_bytes_cap = pcfg.ready_bytes_cap;
    let seg_gate = (pcfg.seg_concurrency_cap > 0 && pcfg.seg_concurrency_cap < n_workers)
        .then(|| Arc::new(SegGate::new(pcfg.seg_concurrency_cap)));

    let shared = Mutex::new(SharedState {
        jobs: VecDeque::with_capacity(max_inflight),
        inflight: HashSet::with_capacity(max_inflight * 2),
        done: BTreeMap::new(),
        free_bufs: Vec::with_capacity(max_inflight),
        live_slots: 0,
        ready_bytes: 0,
        scan_done: false,
        workers_done: 0,
        aborted: false,
        peak_live_slots: 0,
        peak_ready_bytes: 0,
        peak_free_bufs: 0,
    });
    let cv_job = Condvar::new();
    let cv_done = Condvar::new();

    // Pre-seed initial batch of jobs so workers begin decoding immediately upon spawn.
    {
        let mut st = shared.lock().unwrap();
        scanner.refill(&mut st, 32, max_inflight, ready_bytes_cap, &cv_job);
    }

    let mut stats = PoolStats {
        streams: 1,
        workers_spawned: n_workers,
        ..PoolStats::default()
    };
    let mut thread_routes = vec![RouteStats::default(); n_workers];
    let mut worker_heaps = vec![WorkerHeapStats::default(); n_workers];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    std::thread::scope(|scope| {
        let shared_ref = &shared;
        let cv_job_ref = &cv_job;
        let cv_done_ref = &cv_done;

        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            let gate_clone = seg_gate.clone();
            scope.spawn(move || {
                let mut worker = LeanFusedWorker::default();
                loop {
                    let (sb, lvl, mut buf) = {
                        let mut st = shared_ref.lock().unwrap();
                        loop {
                            if st.aborted {
                                st.workers_done += 1;
                                *heap_slot = worker.heap_stats();
                                cv_done_ref.notify_all();
                                return;
                            }
                            if let Some((sb, lvl)) = st.jobs.pop_front() {
                                // LIFO pop: hot in L2/L3 cache!
                                let buf = st.free_bufs.pop().unwrap_or_default();
                                break (sb, lvl, buf);
                            }
                            if st.scan_done {
                                st.workers_done += 1;
                                *heap_slot = worker.heap_stats();
                                cv_done_ref.notify_all();
                                return;
                            }
                            st = cv_job_ref.wait(st).unwrap();
                        }
                    };

                    let res = worker.decode_block(
                        data,
                        sb,
                        lvl,
                        wcfg,
                        &mut buf,
                        rt,
                        gate_clone.as_ref(),
                        None,
                    );

                    let mut st = shared_ref.lock().unwrap();
                    st.inflight.remove(&sb);
                    if st.aborted {
                        st.workers_done += 1;
                        *heap_slot = worker.heap_stats();
                        cv_done_ref.notify_all();
                        return;
                    }
                    st.ready_bytes += buf.len();
                    if st.ready_bytes > st.peak_ready_bytes {
                        st.peak_ready_bytes = st.ready_bytes;
                    }
                    st.done.insert(
                        sb,
                        CompletedBlock {
                            level: lvl,
                            res,
                            buf,
                        },
                    );
                    cv_done_ref.notify_one();
                }
            });
        }

        // Coordinator + inline demand-driven scanner + zero-allocation BTreeMap committer.
        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_worker = LeanFusedWorker::default();
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                let maybe_slot: Option<CompletedBlock> = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        // O(1)-amortized, ZERO-allocation purge of false-magic completions < cur_bit!
                        while let Some(first) = st.done.first_entry() {
                            if *first.key() < cur_bit {
                                let old = first.remove();
                                st.ready_bytes = st.ready_bytes.saturating_sub(old.buf.len());
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, old.buf, max_inflight);
                                stats.false_magics_rejected += 1;
                            } else {
                                break;
                            }
                        }

                        // Demand-driven inline refill while holding mutex only after quick scan;
                        // if scan_next_window is needed, drop mutex during SWAR scan? No, scanning
                        // 256 KiB takes ~15 us, wait — release mutex during SWAR scan so workers
                        // NEVER block while coordinator scans!
                        let need_scan = scanner.pending.is_empty()
                            && !scanner.done
                            && ((st.live_slots < max_inflight && st.ready_bytes < ready_bytes_cap)
                                || (!st.done.contains_key(&cur_bit)
                                    && !st.inflight.contains(&cur_bit)
                                    && scanner.scanned_up_to_bit <= cur_bit));
                        if need_scan {
                            drop(st);
                            scanner.scan_next_window();
                            st = shared_ref.lock().unwrap();
                            scanner.refill(
                                &mut st,
                                cur_bit,
                                max_inflight,
                                ready_bytes_cap,
                                cv_job_ref,
                            );
                            continue;
                        }

                        scanner.refill(&mut st, cur_bit, max_inflight, ready_bytes_cap, cv_job_ref);

                        if let Some(slot) = st.done.remove(&cur_bit) {
                            st.ready_bytes = st.ready_bytes.saturating_sub(slot.buf.len());
                            break Some(slot);
                        }
                        if (scanner.scanned_up_to_bit > cur_bit || st.scan_done)
                            && !st.inflight.contains(&cur_bit)
                        {
                            break None;
                        }
                        if st.workers_done == n_workers && st.jobs.is_empty() && st.scan_done {
                            break None;
                        }
                        st = cv_done_ref.wait(st).unwrap();
                    }
                };

                if let Some(slot) = maybe_slot {
                    let level_ok = slot.level == stream_level;
                    if level_ok {
                        match slot.res {
                            Ok(dm) => {
                                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                                sink(&slot.buf);
                                stats.real_blocks += 1;
                                cur_bit = dm.end_bit;
                                let mut st = shared_ref.lock().unwrap();
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, slot.buf, max_inflight);
                                scanner.refill(
                                    &mut st,
                                    cur_bit,
                                    max_inflight,
                                    ready_bytes_cap,
                                    cv_job_ref,
                                );
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                return Err(e);
                            }
                        }
                    } else {
                        let mut st = shared_ref.lock().unwrap();
                        st.live_slots = st.live_slots.saturating_sub(1);
                        recycle_buf(&mut st, slot.buf, max_inflight);
                    }
                }

                match check_end_magic(data, cur_bit, combined_crc) {
                    Ok(Some(byte_pos)) => {
                        if byte_pos >= data.len() {
                            break;
                        }
                        match parse_stream_header(data, byte_pos) {
                            Ok(lvl) => {
                                stream_level = lvl;
                                stats.streams += 1;
                                cur_bit = ((byte_pos as u64) + 4) * 8;
                                combined_crc = 0;
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                return Err(e);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        return Err(e);
                    }
                }

                let dm = match fallback_worker.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    wcfg,
                    &mut fallback_buf,
                    &mut stats.routes,
                    seg_gate.as_ref(),
                    None,
                ) {
                    Ok(dm) => dm,
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        return Err(e);
                    }
                };
                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                sink(&fallback_buf);
                stats.real_blocks += 1;
                cur_bit = dm.end_bit;
            }

            let mut st = shared_ref.lock().unwrap();
            st.aborted = true;
            cv_job_ref.notify_all();
            Ok(())
        })();
    });

    commit_result?;

    let st = shared.into_inner().unwrap();
    stats.scanner_ns = scanner.scanner_ns;
    stats.peak_live_slots = st.peak_live_slots;
    stats.peak_ready_bytes = st.peak_ready_bytes;
    stats.peak_free_bufs = st.peak_free_bufs;
    let free_cap: usize = st.free_bufs.iter().map(|b| b.capacity()).sum();
    stats.peak_pool_buf_bytes = free_cap.max(st.peak_ready_bytes);
    for rt in &thread_routes {
        stats.routes.blocks_open_streamed += rt.blocks_open_streamed;
        stats.routes.blocks_open_maxruns += rt.blocks_open_maxruns;
        stats.routes.blocks_col_initial += rt.blocks_col_initial;
        stats.routes.blocks_col_early_bailout += rt.blocks_col_early_bailout;
        stats.routes.blocks_sparse_segmented += rt.blocks_sparse_segmented;
        stats.routes.blocks_chimeric_fallback += rt.blocks_chimeric_fallback;
    }
    for h in &worker_heaps {
        stats.peak_worker_heap.max_with(*h);
    }
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}

/// Streaming `impl Read` adapter: reads compressed input in bounded `chunk_bytes` windows (default
/// `4 MiB`, with `1.25 MiB` carry-over tail for cross-window blocks) so zero-handover decoding
/// works on arbitrary streaming readers without requiring the entire compressed file in RAM.
pub fn decode_reader_l3_pool_sink<R: Read, F: FnMut(&[u8])>(
    mut reader: R,
    threads: usize,
    wcfg: WorkerConfig,
    pcfg: PoolConfig,
    chunk_bytes: usize,
    mut sink: F,
) -> Result<PoolStats, ErrorKind> {
    let t_total = Instant::now();
    let chunk_cap = chunk_bytes.max(2 * 1024 * 1024);
    let mut win: Vec<u8> = Vec::with_capacity(chunk_cap);
    let mut eof = false;

    let read_more =
        |r: &mut R, buf: &mut Vec<u8>, target: usize, eof: &mut bool| -> Result<(), ErrorKind> {
            let mut tmp = [0u8; 64 * 1024];
            while !*eof && buf.len() < target {
                let want = (target - buf.len()).min(tmp.len());
                match r.read(&mut tmp[..want]) {
                    Ok(0) => *eof = true,
                    Ok(n) => buf.extend_from_slice(&tmp[..n]),
                    Err(_) => return Err(ErrorKind::Truncated),
                }
            }
            Ok(())
        };

    read_more(&mut reader, &mut win, chunk_cap, &mut eof)?;
    if win.is_empty() {
        return Err(ErrorKind::Empty);
    }

    // If the entire stream fit in the first chunk, delegate straight to `decode_l3_pool_sink`.
    if eof {
        return decode_l3_pool_sink(&win, threads, wcfg, pcfg, sink);
    }

    // Multi-window streaming loop: decode every complete block starting in `[0 .. safe_limit]`
    // in parallel, then shift the remaining tail forward and refill.
    let mut stats = PoolStats::default();
    let mut stream_level = parse_stream_header(&win, 0)?;
    stats.streams = 1;
    let mut cur_bit_in_win = 32u64;
    let mut combined_crc = 0u32;
    let mut expecting_header = false;
    let mut fallback_worker = LeanFusedWorker::default();
    let mut fallback_buf = Vec::new();
    let n_workers = pcfg.effective_workers(threads);
    let max_inflight = pcfg.effective_max_inflight(n_workers);
    let seg_gate = (pcfg.seg_concurrency_cap > 0 && pcfg.seg_concurrency_cap < n_workers)
        .then(|| Arc::new(SegGate::new(pcfg.seg_concurrency_cap)));

    // Keep at least `1.25 MiB` lookahead tail before shifting (any valid level-9 bzip2 block is <= ~1.05 MiB).
    let tail_keep = 1_310_720usize.min(chunk_cap / 2);

    loop {
        if !eof && win.len() < chunk_cap {
            read_more(&mut reader, &mut win, chunk_cap, &mut eof)?;
        }

        if expecting_header {
            debug_assert_eq!(cur_bit_in_win, 0);
            if win.is_empty() {
                break;
            }
            stream_level = parse_stream_header_kind(&win, 0, false)?;
            stats.streams += 1;
            cur_bit_in_win = 32;
            combined_crc = 0;
            expecting_header = false;
        }

        let dispatch_end_byte = if eof {
            win.len()
        } else {
            win.len().saturating_sub(tail_keep)
        };
        let dispatch_end_bit = (dispatch_end_byte as u64) * 8;

        let scan_start_byte = (cur_bit_in_win / 8) as usize;
        let mut hits = Vec::with_capacity(64);
        if dispatch_end_byte > scan_start_byte {
            let t_s = Instant::now();
            let scan_end = (dispatch_end_byte + 3) & !3;
            find_range(
                FinderVariant::Chunks32Nospill8K,
                &win,
                scan_start_byte,
                scan_end.min((win.len() + 3) & !3),
                &mut hits,
            );
            hits.sort_unstable_by_key(|h| h.bit);
            stats.scanner_ns += t_s.elapsed().as_nanos() as u64;
        }

        let mut cands: Vec<(u64, u32)> = Vec::new();
        let mut lvl = stream_level;
        let mut stream_starts: Vec<(u64, u32)> = Vec::new();
        for h in &hits {
            if h.kind == SafeKind::End && h.bit >= cur_bit_in_win {
                let after = (h.bit + 80).div_ceil(8) as usize;
                if after + 4 <= win.len()
                    && &win[after..after + 3] == b"BZh"
                    && (b'1'..=b'9').contains(&win[after + 3])
                {
                    stream_starts.push(((after as u64) * 8, (win[after + 3] - b'0') as u32));
                }
            }
        }
        let mut si = 0usize;
        for h in &hits {
            if h.kind != SafeKind::Block || h.bit < cur_bit_in_win || h.bit >= dispatch_end_bit {
                continue;
            }
            if cands.last().map(|x| x.0) == Some(h.bit) {
                continue;
            }
            while si < stream_starts.len() && stream_starts[si].0 + 32 <= h.bit {
                lvl = stream_starts[si].1;
                si += 1;
            }
            cands.push((h.bit, lvl));
        }

        let mut completed: BTreeMap<u64, CompletedBlock> = BTreeMap::new();
        if n_workers > 1 && cands.len() >= 2 {
            let batch_workers = n_workers.min(cands.len());
            stats.workers_spawned = stats.workers_spawned.max(batch_workers);
            let queue = Mutex::new(VecDeque::from(cands));
            let done_map = Mutex::new(BTreeMap::<u64, CompletedBlock>::new());
            let mut rts = vec![RouteStats::default(); batch_workers];
            let mut heaps = vec![WorkerHeapStats::default(); batch_workers];
            let win_ref: &[u8] = &win;

            std::thread::scope(|scope| {
                let q_ref = &queue;
                let d_ref = &done_map;
                for (rt, hslot) in rts.iter_mut().zip(heaps.iter_mut()) {
                    let gate_c = seg_gate.clone();
                    scope.spawn(move || {
                        let mut w = LeanFusedWorker::default();
                        loop {
                            let job = q_ref.lock().unwrap().pop_front();
                            let Some((sb, blvl)) = job else {
                                *hslot = w.heap_stats();
                                return;
                            };
                            let mut buf = Vec::new();
                            let res = w.decode_block(
                                win_ref,
                                sb,
                                blvl,
                                wcfg,
                                &mut buf,
                                rt,
                                gate_c.as_ref(),
                                None,
                            );
                            d_ref.lock().unwrap().insert(
                                sb,
                                CompletedBlock {
                                    level: blvl,
                                    res,
                                    buf,
                                },
                            );
                        }
                    });
                }
            });
            for rt in &rts {
                stats.routes.blocks_open_streamed += rt.blocks_open_streamed;
                stats.routes.blocks_open_maxruns += rt.blocks_open_maxruns;
                stats.routes.blocks_col_initial += rt.blocks_col_initial;
                stats.routes.blocks_col_early_bailout += rt.blocks_col_early_bailout;
                stats.routes.blocks_sparse_segmented += rt.blocks_sparse_segmented;
                stats.routes.blocks_chimeric_fallback += rt.blocks_chimeric_fallback;
            }
            for h in &heaps {
                stats.peak_worker_heap.max_with(*h);
            }
            completed = done_map.into_inner().unwrap();
            let _ = max_inflight;
        }

        let mut reached_eof = false;
        loop {
            if !eof && cur_bit_in_win >= dispatch_end_bit {
                break;
            }
            while let Some(first) = completed.first_entry() {
                if *first.key() < cur_bit_in_win {
                    first.remove();
                    stats.false_magics_rejected += 1;
                } else {
                    break;
                }
            }

            if let Some(slot) = completed.remove(&cur_bit_in_win) {
                if slot.level == stream_level {
                    match slot.res {
                        Ok(dm) => {
                            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                            sink(&slot.buf);
                            stats.real_blocks += 1;
                            cur_bit_in_win = dm.end_bit;
                            continue;
                        }
                        Err(ErrorKind::Truncated) if !eof => break,
                        Err(e) => return Err(e),
                    }
                }
            }

            match check_end_magic(&win, cur_bit_in_win, combined_crc) {
                Ok(Some(next_byte)) => {
                    if next_byte >= win.len() {
                        if eof {
                            reached_eof = true;
                            break;
                        }
                        cur_bit_in_win = (next_byte as u64) * 8;
                        expecting_header = true;
                        break;
                    }
                    if !eof && win.len() - next_byte < 4 {
                        cur_bit_in_win = (next_byte as u64) * 8;
                        expecting_header = true;
                        break;
                    }
                    stream_level = parse_stream_header(&win, next_byte)?;
                    stats.streams += 1;
                    cur_bit_in_win = ((next_byte as u64) + 4) * 8;
                    combined_crc = 0;
                    continue;
                }
                Ok(None) => {}
                Err(ErrorKind::Truncated) if !eof => break,
                Err(e) => return Err(e),
            }

            match fallback_worker.decode_block(
                &win,
                cur_bit_in_win,
                stream_level,
                wcfg,
                &mut fallback_buf,
                &mut stats.routes,
                seg_gate.as_ref(),
                None,
            ) {
                Ok(dm) => {
                    combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                    sink(&fallback_buf);
                    stats.real_blocks += 1;
                    cur_bit_in_win = dm.end_bit;
                }
                Err(ErrorKind::Truncated) if !eof => break,
                Err(e) => return Err(e),
            }
        }

        if reached_eof {
            break;
        }

        let drop_bytes = (cur_bit_in_win / 8) as usize;
        if drop_bytes > 0 {
            win.drain(..drop_bytes);
            cur_bit_in_win -= (drop_bytes as u64) * 8;
        } else if !eof {
            let prev = win.len();
            read_more(&mut reader, &mut win, prev + 2 * 1024 * 1024, &mut eof)?;
            if win.len() == prev && eof {
                // Reached EOF; next iteration handles exact completion/error.
            }
        } else {
            break;
        }
    }

    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}
