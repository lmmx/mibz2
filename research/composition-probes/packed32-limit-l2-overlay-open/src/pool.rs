#![forbid(unsafe_code)]
//! Sequential (`1T`, `1t_cold16`) and L3-bounded zero-handover streaming parallel pool (`cap8`,
//! LIFO hot-buffer reuse, inline demand-driven SWAR magic discovery, `<= 64 KiB` small-stream
//! inline fast path, `SegGate`, exact stream CRC32 & malformed `ErrorKind` parity).

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};

use crate::open_core::{OpenConfig, OutqMode};
use crate::stream_open::RouteStats;
use crate::worker::{DecodedMeta, FullAnatomy, OpenWorker, SegGate, WorkerHeapStats};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const POOLED_FROM: usize = 64 * 1024;
pub const DEFAULT_READY_BYTES_CAP: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct PoolConfig {
    pub max_workers: usize,
    pub max_inflight: usize,
    pub ready_bytes_cap: usize,
    pub seg_concurrency_cap: usize,
    pub inline_small_bytes: usize,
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
    pub anatomy: FullAnatomy,
}

pub fn parse_stream_header(data: &[u8], byte_pos: usize) -> Result<u32, ErrorKind> {
    let err = if byte_pos == 0 {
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

/// 1T sequential decode (single reusable `out` buffer).
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PoolStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = OpenWorker::new();
    let mut out = Vec::new();
    let mut stats = PoolStats::default();
    let mut anatomy = FullAnatomy::default();
    let keep_len = cfg.outq_mode == OutqMode::Slot4OutqNoClear;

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
            if !keep_len {
                out.clear();
            }
            let dm = worker.decode_block(
                data,
                bit_pos,
                level,
                cfg,
                &mut out,
                &mut stats.routes,
                cfg.collect_anatomy.then_some(&mut anatomy),
                None,
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&out);
            stats.real_blocks += 1;
            bit_pos = dm.end_bit;
        }
    }

    anatomy.routes = stats.routes;
    stats.peak_worker_heap = worker.heap_stats();
    stats.peak_pool_buf_bytes = out.capacity();
    stats.total_ns = t0.elapsed().as_nanos() as u64;
    stats.anatomy = anatomy;
    Ok(stats)
}

/// 1T sequential decode over a 16-slot rotating output buffer ring (`1t_cold16`), simulating
/// a 16-buffer parallel pool's `out` coldness deterministically on 1 core (for `1t_cold16`
/// benchmarks and deterministic Callgrind `L2_256K` / `L3_2M` runs on `w00.bz2`).
pub fn decode_seq_cold16_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PoolStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = OpenWorker::new();
    let mut ring: Vec<Vec<u8>> = (0..16).map(|_| Vec::new()).collect();
    let mut slot_idx = 0usize;
    let mut stats = PoolStats::default();
    let mut anatomy = FullAnatomy::default();
    let keep_len = cfg.outq_mode == OutqMode::Slot4OutqNoClear;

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
            let out = &mut ring[slot_idx & 15];
            slot_idx += 1;
            if !keep_len {
                out.clear();
            }
            let dm = worker.decode_block(
                data,
                bit_pos,
                level,
                cfg,
                out,
                &mut stats.routes,
                cfg.collect_anatomy.then_some(&mut anatomy),
                None,
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(out);
            stats.real_blocks += 1;
            bit_pos = dm.end_bit;
        }
    }

    anatomy.routes = stats.routes;
    stats.peak_worker_heap = worker.heap_stats();
    stats.peak_pool_buf_bytes = ring.iter().map(|b| b.capacity()).sum();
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
    done: BTreeMap<u64, CompletedBlock>,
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
fn recycle_buf(st: &mut SharedState, mut buf: Vec<u8>, max_free: usize, keep_len: bool) {
    if buf.capacity() >= POOLED_FROM && st.free_bufs.len() < max_free {
        if !keep_len {
            buf.clear();
        }
        st.free_bufs.push(buf);
        if st.free_bufs.len() > st.peak_free_bufs {
            st.peak_free_bufs = st.free_bufs.len();
        }
    }
}

/// L3-bounded zero-handover streaming parallel decoder (`cap8`, LIFO hot reuse, `SegGate`,
/// `<= 64 KiB` inline small-stream bypass).
pub fn decode_l3_pool_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    cfg: OpenConfig,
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
        return decode_seq_sink(data, cfg, sink);
    }

    let mut scanner = InlineScanner::new(data, init_level);
    scanner.scan_next_window();

    if scanner.done
        && (scanner.pending.len() <= 1
            || (pcfg.inline_small_bytes > 0
                && data.len() <= pcfg.inline_small_bytes
                && scanner.pending.len() <= 4))
    {
        return decode_seq_sink(data, cfg, sink);
    }

    let n_workers = if scanner.done {
        max_workers.min(scanner.pending.len().max(1))
    } else {
        max_workers
    };
    if n_workers <= 1 {
        return decode_seq_sink(data, cfg, sink);
    }

    let max_inflight = pcfg.effective_max_inflight(n_workers);
    let ready_bytes_cap = pcfg.ready_bytes_cap;
    let keep_len = cfg.outq_mode == OutqMode::Slot4OutqNoClear;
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
                let mut worker = OpenWorker::new();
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
                        cfg,
                        &mut buf,
                        rt,
                        None,
                        gate_clone.as_ref(),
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

        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_worker = OpenWorker::new();
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                let maybe_slot: Option<CompletedBlock> = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        while let Some(first) = st.done.first_entry() {
                            if *first.key() < cur_bit {
                                let old = first.remove();
                                st.ready_bytes = st.ready_bytes.saturating_sub(old.buf.len());
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, old.buf, max_inflight, keep_len);
                                stats.false_magics_rejected += 1;
                            } else {
                                break;
                            }
                        }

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
                    if slot.level == stream_level {
                        match slot.res {
                            Ok(dm) => {
                                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                                sink(&slot.buf);
                                stats.real_blocks += 1;
                                cur_bit = dm.end_bit;
                                let mut st = shared_ref.lock().unwrap();
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, slot.buf, max_inflight, keep_len);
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
                        recycle_buf(&mut st, slot.buf, max_inflight, keep_len);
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

                if !keep_len {
                    fallback_buf.clear();
                }
                let dm = match fallback_worker.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    cfg,
                    &mut fallback_buf,
                    &mut stats.routes,
                    None,
                    seg_gate.as_ref(),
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
    stats.peak_pool_buf_bytes = st.free_bufs.iter().map(|b| b.capacity()).sum();
    for rt in &thread_routes {
        stats.routes.merge(rt);
    }
    for wh in &worker_heaps {
        if wh.total_tracked_bytes > stats.peak_worker_heap.total_tracked_bytes {
            stats.peak_worker_heap = *wh;
        }
    }
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}
