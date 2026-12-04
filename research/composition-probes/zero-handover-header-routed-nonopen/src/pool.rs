#![forbid(unsafe_code)]
//! Mechanism M2 (`zero-handover-seggate-dual-route-pool`):
//! L3-bounded `cap8` + `SegGate` LIFO zero-handover parallel worker pool unifying:
//! - Pre-Huffman header-routed direct Non-Open blocks (`read_item_with_scratch -> runs::front ->
//!   Segmented::invert_runs` or `mtf -> Segmented::invert_in_place`) running in parallel across
//!   workers with `SegGate` concurrency cap;
//! - Fused `CO-L1RC` Open blocks (`#2391` `V2_a32_k12_{inllong,dual2inl}`) with optional
//!   zero-memset recycled `OutQ16` slot retention (`retain_out_len`, `0 B` extra heap).
//! - Guard-clean small-stream inline fast path (`<= 64 KiB` / single-block streams spawn 0 workers).

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::pipeline::DecodedMeta;
use denser_anchor_quadspell_cycle_pool::stream_open::RouteStats;
use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};
use zero_handover_high_concurrency_pipeline::stream_pool::{
    check_end_magic, parse_stream_header, PoolConfig,
};
use zero_handover_high_concurrency_pipeline::worker::SegGate;

use crate::worker::{DualHeapStats, DualRouteAnatomy, DualRouteWorker, DualWorkerConfig};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const POOLED_FROM: usize = 64 * 1024;

#[derive(Clone, Debug, Default)]
pub struct DualPoolStats {
    pub total_ns: u64,
    pub scanner_ns: u64,
    pub real_blocks: usize,
    pub false_magics_rejected: usize,
    pub streams: usize,
    pub workers_spawned: usize,
    pub peak_live_slots: usize,
    pub peak_ready_bytes: usize,
    pub peak_free_bufs: usize,
    pub routes: RouteStats,
    pub peak_worker_heap: DualHeapStats,
    pub anatomy: Option<DualRouteAnatomy>,
}

/// Sequential zero-handover decoder using `DualRouteWorker`.
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    wcfg: DualWorkerConfig,
    collect_anatomy: bool,
    mut sink: F,
) -> Result<DualPoolStats, ErrorKind> {
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = DualRouteWorker::default();
    let mut out = Vec::new();
    let mut stats = DualPoolStats::default();
    let mut anatomy = collect_anatomy.then(DualRouteAnatomy::default);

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
            let meta = worker.decode_block(
                data,
                bit_pos,
                level,
                wcfg,
                &mut out,
                &mut stats.routes,
                None,
                anatomy.as_mut(),
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
            stats.real_blocks += 1;
            sink(&out);
            if !wcfg.retain_out_len {
                out.clear();
            }
            bit_pos = meta.end_bit;
        }
    }

    stats.peak_worker_heap = worker.heap_stats();
    stats.anatomy = anatomy;
    stats.total_ns = t0.elapsed().as_nanos() as u64;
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
fn recycle_buf(st: &mut SharedState, mut buf: Vec<u8>, max_free: usize, retain_out_len: bool) {
    if buf.capacity() >= POOLED_FROM && st.free_bufs.len() < max_free {
        if !retain_out_len {
            buf.clear();
        }
        st.free_bufs.push(buf);
        if st.free_bufs.len() > st.peak_free_bufs {
            st.peak_free_bufs = st.free_bufs.len();
        }
    }
}

/// L3-bounded dual-route zero-handover pool on `&[u8]`.
pub fn decode_dual_pool_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    wcfg: DualWorkerConfig,
    pcfg: PoolConfig,
    mut sink: F,
) -> Result<DualPoolStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;
    let max_workers = pcfg.effective_workers(threads);
    if max_workers <= 1 {
        return decode_seq_sink(data, wcfg, false, sink);
    }

    let mut scanner = InlineScanner::new(data, init_level);
    scanner.scan_next_window();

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
    let retain_out_len = wcfg.retain_out_len;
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

    let mut stats = DualPoolStats {
        streams: 1,
        workers_spawned: n_workers,
        ..DualPoolStats::default()
    };
    let mut thread_routes = vec![RouteStats::default(); n_workers];
    let mut worker_heaps = vec![DualHeapStats::default(); n_workers];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    std::thread::scope(|scope| {
        let shared_ref = &shared;
        let cv_job_ref = &cv_job;
        let cv_done_ref = &cv_done;

        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            let gate_clone = seg_gate.clone();
            scope.spawn(move || {
                let mut worker = DualRouteWorker::default();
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

        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_worker = DualRouteWorker::default();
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
                                recycle_buf(&mut st, old.buf, max_inflight, retain_out_len);
                                stats.false_magics_rejected += 1;
                            } else {
                                break;
                            }
                        }

                        let need_scan = scanner.pending.is_empty()
                            && !scanner.done
                            && ((st.live_slots < max_inflight
                                && st.ready_bytes < ready_bytes_cap)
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

                        scanner.refill(
                            &mut st,
                            cur_bit,
                            max_inflight,
                            ready_bytes_cap,
                            cv_job_ref,
                        );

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
                            Ok(meta) => {
                                combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
                                stats.real_blocks += 1;
                                sink(&slot.buf);
                                cur_bit = meta.end_bit;
                                let mut st = shared_ref.lock().unwrap();
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, slot.buf, max_inflight, retain_out_len);
                                scanner.refill(
                                    &mut st,
                                    cur_bit,
                                    max_inflight,
                                    ready_bytes_cap,
                                    cv_job_ref,
                                );
                                continue;
                            }
                            Err(err) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.live_slots = st.live_slots.saturating_sub(1);
                                recycle_buf(&mut st, slot.buf, max_inflight, retain_out_len);
                                return Err(err);
                            }
                        }
                    } else {
                        let mut st = shared_ref.lock().unwrap();
                        st.live_slots = st.live_slots.saturating_sub(1);
                        recycle_buf(&mut st, slot.buf, max_inflight, retain_out_len);
                    }
                }

                if let Some(next_byte) = check_end_magic(data, cur_bit, combined_crc)? {
                    if next_byte >= data.len() {
                        return Ok(());
                    }
                    stream_level = parse_stream_header(data, next_byte)?;
                    stats.streams += 1;
                    cur_bit = ((next_byte as u64) + 4) * 8;
                    combined_crc = 0;
                    continue;
                }

                let meta = fallback_worker.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    wcfg,
                    &mut fallback_buf,
                    &mut stats.routes,
                    seg_gate.as_ref(),
                    None,
                )?;
                combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
                stats.real_blocks += 1;
                sink(&fallback_buf);
                if !retain_out_len {
                    fallback_buf.clear();
                }
                cur_bit = meta.end_bit;
            }
        })();

        let mut st = shared_ref.lock().unwrap();
        st.aborted = true;
        cv_job_ref.notify_all();
    });

    commit_result?;

    let st = shared.lock().unwrap();
    stats.scanner_ns = scanner.scanner_ns;
    stats.peak_live_slots = st.peak_live_slots;
    stats.peak_ready_bytes = st.peak_ready_bytes;
    stats.peak_free_bufs = st.peak_free_bufs;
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
