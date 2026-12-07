#![deny(unsafe_op_in_unsafe_fn)]
//! L3-bounded zero-handover parallel pool (`M3_hybrid_l3pool`, modeled on `#2436`):
//! - Inline demand-driven SWAR magic discovery on the committer thread (`workers + 1` total threads)
//! - L3-bounded backpressure (`ready_bytes_cap = 8 MiB`, bounded `max_inflight`, LIFO hot-buffer
//!   recycling with `POOLED_FROM = 64 KiB`)
//! - Small-stream inline bypass (`<= 64 KiB` compressed or `<= 1` block avoids spawning threads)
//! - `SegGate` concurrent large-`Segmented` cap (`6`) for high-concurrency L3/RSS hygiene
//! - Dispatches `C0_ship`, `C1_2391_base`, `C2_defoutq_base` to their verbatim upstream parallel
//!   decoders so parallel `t = 2` and `VmHWM(1..12T)` comparisons are exact.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::io::{Cursor, Read};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da2391;
use mibz2::{BzReader, ErrorKind};
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};
use zero_outq_forward_dense_anchor::open_core::{BuildMode, CycleWalkMode, OpenConfig};
use zero_outq_forward_dense_anchor::stream_open::RouteStats;

use crate::pipeline::{
    check_end_magic, decode_seq_sink, parse_stream_header, ArmKind, DecodedMeta, PipelineStats,
    ProbeWorker, SegGate,
};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const POOLED_FROM: usize = 64 * 1024;
const DEFAULT_READY_BYTES_CAP: usize = 8 * 1024 * 1024;
const INLINE_SMALL_BYTES: usize = 64 * 1024;
const SEG_CONCURRENCY_CAP: usize = 6;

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
        }
    }

    fn scan_next_window(&mut self) {
        if self.done {
            return;
        }
        if self.byte_pos >= self.aligned_len {
            self.scanned_up_to_bit = (self.data.len() as u64).saturating_mul(8) + 1;
            self.done = true;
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
    }
}

/// Parallel decoder for any registered arm.
pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    arm: ArmKind,
    force_scalar: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t0 = Instant::now();
    match arm {
        ArmKind::Ship => {
            let arc: Arc<[u8]> = Arc::from(data);
            let mut rdr = BzReader::parallel(Cursor::new(arc), threads);
            let mut buf = Vec::new();
            if let Err(e) = rdr.read_to_end(&mut buf) {
                if let Some(inner) = e.get_ref().and_then(|e| e.downcast_ref::<mibz2::Error>()) {
                    return Err(inner.kind.clone());
                }
                return Err(ErrorKind::Truncated);
            }
            sink(&buf);
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                ..Default::default()
            });
        }
        ArmKind::C1Orig2391 => {
            let cfg = da2391::find_arm("V2_a32_k12_dual2inl").unwrap();
            let eng = da2391::pipeline::BlockEngine::FusedStream(cfg);
            let st = da2391::pool::decode_overlapping_sink(data, threads, eng, sink)?;
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                real_blocks: st.real_blocks,
                streams: st.streams,
                ..Default::default()
            });
        }
        ArmKind::C2DefOutq => {
            let cfg = OpenConfig::with_cycle_walk(
                CycleWalkMode::COMP_A32_K12_DUAL2INL,
                BuildMode::Slot4OutqDeferred,
            );
            let st = zero_outq_forward_dense_anchor::pipeline::decode_overlapping_sink(
                data, threads, cfg, sink,
            )?;
            return Ok(PipelineStats {
                total_ns: t0.elapsed().as_nanos() as u64,
                real_blocks: st.real_blocks,
                streams: st.streams,
                routes: st.routes,
                open_heap: st.peak_heap,
                ..Default::default()
            });
        }
        _ => {}
    }

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    if threads <= 1 || data.len() <= INLINE_SMALL_BYTES {
        return decode_seq_sink(data, arm, force_scalar, sink);
    }

    let init_level = parse_stream_header(data, 0)?;
    let mut scanner = InlineScanner::new(data, init_level);
    scanner.scan_next_window();
    if scanner.done && scanner.pending.len() <= 1 {
        return decode_seq_sink(data, arm, force_scalar, sink);
    }

    let workers = threads.min(10).min(scanner.pending.len().max(2));
    let max_inflight = (workers + 6).clamp(6, 18);
    let max_free = workers + 2;
    let seg_gate = SegGate::new(SEG_CONCURRENCY_CAP.min(workers.max(1)));

    let shared = Mutex::new(SharedState {
        jobs: VecDeque::with_capacity(max_inflight),
        inflight: HashSet::with_capacity(max_inflight * 2),
        done: BTreeMap::new(),
        free_bufs: Vec::with_capacity(max_free),
        live_slots: 0,
        ready_bytes: 0,
        scan_done: false,
        workers_done: 0,
        aborted: false,
    });
    let cv_job = Condvar::new();
    let cv_done = Condvar::new();
    let merged_routes = Mutex::new(RouteStats::default());

    let res: Result<PipelineStats, ErrorKind> = std::thread::scope(|s| {
        for _ in 0..workers {
            let shared_ref = &shared;
            let cv_job_ref = &cv_job;
            let cv_done_ref = &cv_done;
            let seg_gate_ref = &seg_gate;
            let routes_ref = &merged_routes;
            s.spawn(move || {
                let mut worker = ProbeWorker::default();
                worker.set_force_scalar(force_scalar);
                let mut local_routes = RouteStats::default();
                loop {
                    let (job, mut buf) = {
                        let mut st = shared_ref.lock().unwrap();
                        loop {
                            if st.aborted {
                                st.workers_done += 1;
                                cv_done_ref.notify_all();
                                return;
                            }
                            if let Some(j) = st.jobs.pop_front() {
                                let b = st.free_bufs.pop().unwrap_or_default();
                                break (j, b);
                            }
                            if st.scan_done {
                                st.workers_done += 1;
                                cv_done_ref.notify_all();
                                return;
                            }
                            st = cv_job_ref.wait(st).unwrap();
                        }
                    };

                    let (sb, lvl) = job;
                    let dec = worker.decode_block(
                        data,
                        sb,
                        lvl,
                        arm,
                        &mut buf,
                        &mut local_routes,
                        Some(seg_gate_ref),
                    );
                    let added_bytes = if dec.is_ok() { buf.len() } else { 0 };
                    {
                        let mut st = shared_ref.lock().unwrap();
                        st.inflight.remove(&sb);
                        if st.aborted {
                            st.live_slots = st.live_slots.saturating_sub(1);
                            recycle_buf(&mut st, buf, max_free);
                            continue;
                        }
                        st.ready_bytes += added_bytes;
                        st.done.insert(
                            sb,
                            CompletedBlock {
                                level: lvl,
                                res: dec,
                                buf,
                            },
                        );
                        cv_done_ref.notify_one();
                    }
                }
            });
            let _ = routes_ref;
        }

        let mut fallback_worker = ProbeWorker::default();
        fallback_worker.set_force_scalar(force_scalar);
        let mut fallback_buf = Vec::new();
        let mut stats = PipelineStats::default();
        let mut byte_pos = 0usize;

        while byte_pos < data.len() {
            let level = parse_stream_header(data, byte_pos)?;
            stats.streams += 1;
            let mut cur_bit = ((byte_pos as u64) + 4) * 8;
            let mut combined_crc = 0u32;

            loop {
                if let Some(next_byte) = check_end_magic(data, cur_bit, combined_crc)? {
                    byte_pos = next_byte;
                    break;
                }

                let completed = {
                    let mut st = shared.lock().unwrap();
                    loop {
                        // Purge any stale false-magic results strictly before `cur_bit`.
                        while let Some(&first_bit) = st.done.keys().next() {
                            if first_bit < cur_bit {
                                if let Some(stale) = st.done.remove(&first_bit) {
                                    if stale.res.is_ok() {
                                        st.ready_bytes =
                                            st.ready_bytes.saturating_sub(stale.buf.len());
                                    }
                                    st.live_slots = st.live_slots.saturating_sub(1);
                                    stats.false_magics_rejected += 1;
                                    recycle_buf(&mut st, stale.buf, max_free);
                                }
                            } else {
                                break;
                            }
                        }

                        scanner.refill(
                            &mut st,
                            cur_bit,
                            max_inflight,
                            DEFAULT_READY_BYTES_CAP,
                            &cv_job,
                        );

                        if let Some(cb) = st.done.remove(&cur_bit) {
                            if cb.res.is_ok() {
                                st.ready_bytes = st.ready_bytes.saturating_sub(cb.buf.len());
                            }
                            st.live_slots = st.live_slots.saturating_sub(1);
                            break Some(cb);
                        }

                        if !st.inflight.contains(&cur_bit) && scanner.scanned_up_to_bit > cur_bit {
                            break None;
                        }
                        if st.workers_done >= workers && st.jobs.is_empty() {
                            break None;
                        }
                        st = cv_done.wait(st).unwrap();
                    }
                };

                match completed {
                    Some(cb) if cb.level == level => {
                        let dm = match cb.res {
                            Ok(dm) => dm,
                            Err(err) => {
                                let mut st = shared.lock().unwrap();
                                st.aborted = true;
                                cv_job.notify_all();
                                return Err(err);
                            }
                        };
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        stats.real_blocks += 1;
                        sink(&cb.buf);
                        {
                            let mut st = shared.lock().unwrap();
                            recycle_buf(&mut st, cb.buf, max_free);
                        }
                        cur_bit = dm.end_bit;
                    }
                    other => {
                        if let Some(cb) = other {
                            let mut st = shared.lock().unwrap();
                            recycle_buf(&mut st, cb.buf, max_free);
                        }
                        let dm = match fallback_worker.decode_block(
                            data,
                            cur_bit,
                            level,
                            arm,
                            &mut fallback_buf,
                            &mut stats.routes,
                            Some(&seg_gate),
                        ) {
                            Ok(dm) => dm,
                            Err(err) => {
                                let mut st = shared.lock().unwrap();
                                st.aborted = true;
                                cv_job.notify_all();
                                return Err(err);
                            }
                        };
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        stats.real_blocks += 1;
                        sink(&fallback_buf);
                        cur_bit = dm.end_bit;
                    }
                }
            }
        }

        {
            let mut st = shared.lock().unwrap();
            st.aborted = true;
            cv_job.notify_all();
        }
        stats.total_ns = t0.elapsed().as_nanos() as u64;
        Ok(stats)
    });

    res
}
