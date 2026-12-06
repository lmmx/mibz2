#![forbid(unsafe_code)]
//! M3 (`zero-handover-overlapping-scanner-pool`): persistent streaming worker pool fed by
//! chunked safe SWAR magic-boundary discovery (`256 KiB` windows), continuous ordered commit,
//! and strictly bounded output-buffer recycling — eliminating both the full-file pre-scan barrier
//! and per-window `std::thread::scope` thread spawn/join barriers of `pipeline::decode_parallel_sink`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};

use crate::open_core::OpenConfig;
use crate::pipeline::{
    check_end_magic, parse_stream_header, BlockEngine, DecodedMeta, FusedWorker, PipelineStats,
    UnfusedWorker,
};
use crate::stream_open::RouteStats;

/// Compressed-input scan window in bytes (`256 KiB`, ~20–50 us per window on Xeon).
const SCAN_WINDOW_BYTES: usize = 256 * 1024;

struct CompletedBlock {
    level: u32,
    res: Result<DecodedMeta, ErrorKind>,
    buf: Vec<u8>,
}

struct SharedState {
    /// Bounded FIFO queue of `(start_bit, level)` candidate jobs for workers.
    jobs: VecDeque<(u64, u32)>,
    /// Set of `start_bit`s currently queued or actively being decoded by a worker.
    inflight: HashSet<u64>,
    /// Completed blocks awaiting ordered commit, keyed by `start_bit`.
    done: HashMap<u64, CompletedBlock>,
    /// Recycled output buffers (`Vec<u8>`), strictly bounded by `max_inflight`.
    free_bufs: Vec<Vec<u8>>,
    /// Number of in-flight jobs + buffered completions (backpressure counter).
    live_slots: usize,
    /// Bit offset up to which the scanner has already pushed every candidate into `jobs`.
    scanned_up_to_bit: u64,
    /// True once the scanner has scanned the entire input buffer.
    scan_done: bool,
    /// Number of worker threads that have exited.
    workers_done: usize,
    /// Set by the committer on any fatal decode error so scanner & workers exit immediately.
    aborted: bool,
    /// Diagnostic counters.
    block_candidates: usize,
    end_candidates: usize,
    scanner_ns: u64,
}

/// Overlapping zero-handover streaming parallel decoder delivering identical uncompressed output
/// bytes and exact stream CRC32 / malformed-input parity vs `mibz2::BzReader`.
pub fn decode_overlapping_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    engine: BlockEngine,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;

    let n_threads = threads.max(1);
    if n_threads == 1 {
        return crate::pipeline::decode_seq_sink(data, engine, sink);
    }

    // Strictly bounded in-flight buffer budget: `<= 4 * n_threads` slots (max 8 slots at t=2).
    let max_inflight = (n_threads * 4).max(8);
    let total_bits = (data.len() as u64).saturating_mul(8);

    let shared = Mutex::new(SharedState {
        jobs: VecDeque::with_capacity(max_inflight),
        inflight: HashSet::with_capacity(max_inflight * 2),
        done: HashMap::with_capacity(max_inflight * 2),
        free_bufs: Vec::with_capacity(max_inflight),
        live_slots: 0,
        scanned_up_to_bit: 0,
        scan_done: false,
        workers_done: 0,
        aborted: false,
        block_candidates: 0,
        end_candidates: 0,
        scanner_ns: 0,
    });
    let cv_job = Condvar::new();
    let cv_space = Condvar::new();
    let cv_done = Condvar::new();

    let mut stats = PipelineStats {
        streams: 1,
        ..PipelineStats::default()
    };

    let mut thread_routes = vec![RouteStats::default(); n_threads];
    let mut worker_heaps = vec![crate::open_core::HeapBreakdown::default(); n_threads];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    let t_dec = Instant::now();
    std::thread::scope(|scope| {
        // 1. Chunked streaming magic-boundary producer (zero full-file pre-scan barrier).
        let shared_ref = &shared;
        let cv_job_ref = &cv_job;
        let cv_space_ref = &cv_space;
        let cv_done_ref = &cv_done;
        scope.spawn(move || {
            let t_scan = Instant::now();
            let mut cur_level = init_level;
            let mut next_stream_starts: Vec<(u64, u32)> = Vec::new();
            let mut si = 0usize;
            let mut chunk_hits: Vec<SafeHit> = Vec::with_capacity(64);

            let aligned_len = (data.len() + 3) & !3;
            let mut byte_pos = 0usize;
            let mut last_enqueued_bit = 0u64;

            while byte_pos < aligned_len {
                let byte_end = (byte_pos + SCAN_WINDOW_BYTES).min(aligned_len);
                chunk_hits.clear();
                find_range(
                    FinderVariant::Chunks32Nospill8K,
                    data,
                    byte_pos,
                    byte_end,
                    &mut chunk_hits,
                );
                chunk_hits.sort_unstable_by_key(|h| h.bit);

                // First record any stream boundaries discovered in this window.
                let mut end_count = 0usize;
                for h in &chunk_hits {
                    if h.kind == SafeKind::End {
                        end_count += 1;
                        let after_crc_bit = h.bit + 48 + 32;
                        let next_byte = after_crc_bit.div_ceil(8) as usize;
                        if next_byte + 4 <= data.len()
                            && &data[next_byte..next_byte + 3] == b"BZh"
                            && (b'1'..=b'9').contains(&data[next_byte + 3])
                        {
                            let lvl = (data[next_byte + 3] - b'0') as u32;
                            let sb = (next_byte as u64) * 8;
                            if next_stream_starts.last().map(|x| x.0) != Some(sb) {
                                next_stream_starts.push((sb, lvl));
                            }
                        }
                    }
                }

                // Enqueue block candidates from this window under backpressure.
                let mut pushed_any = false;
                for h in &chunk_hits {
                    if h.kind != SafeKind::Block || h.bit < 32 {
                        continue;
                    }
                    if h.bit <= last_enqueued_bit && last_enqueued_bit != 0 {
                        continue;
                    }
                    while si < next_stream_starts.len() && next_stream_starts[si].0 + 32 <= h.bit {
                        cur_level = next_stream_starts[si].1;
                        si += 1;
                    }
                    let mut st = shared_ref.lock().unwrap();
                    while st.live_slots >= max_inflight && !st.aborted {
                        st = cv_space_ref.wait(st).unwrap();
                    }
                    if st.aborted {
                        return;
                    }
                    st.jobs.push_back((h.bit, cur_level));
                    st.inflight.insert(h.bit);
                    st.live_slots += 1;
                    st.block_candidates += 1;
                    st.scanned_up_to_bit = h.bit + 1;
                    last_enqueued_bit = h.bit;
                    pushed_any = true;
                    cv_job_ref.notify_one();
                }

                {
                    let mut st = shared_ref.lock().unwrap();
                    if st.aborted {
                        return;
                    }
                    st.end_candidates += end_count;
                    // Conservative watermark: every magic starting strictly before `(byte_end - 8) * 8`
                    // has been found because `find_range` probes 4-byte strides up to `byte_end`.
                    let safe_bit = (byte_end.saturating_sub(8) as u64) * 8;
                    if safe_bit > st.scanned_up_to_bit {
                        st.scanned_up_to_bit = safe_bit;
                    }
                    if pushed_any {
                        cv_job_ref.notify_all();
                    }
                    cv_done_ref.notify_one();
                }

                byte_pos = byte_end;
            }

            let mut st = shared_ref.lock().unwrap();
            st.scanned_up_to_bit = total_bits + 1;
            st.scan_done = true;
            st.scanner_ns = t_scan.elapsed().as_nanos() as u64;
            cv_job_ref.notify_all();
            cv_done_ref.notify_all();
        });

        // 2. Persistent worker pool (zero per-window thread spawn/join barriers).
        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            scope.spawn(move || {
                let mut fw = FusedWorker::default();
                let mut uw = if engine == BlockEngine::UnfusedOpen {
                    Some(UnfusedWorker::default())
                } else {
                    None
                };

                loop {
                    let (sb, lvl, mut buf) = {
                        let mut st = shared_ref.lock().unwrap();
                        loop {
                            if st.aborted {
                                st.workers_done += 1;
                                cv_done_ref.notify_all();
                                return;
                            }
                            if let Some(job) = st.jobs.pop_front() {
                                let buf = st.free_bufs.pop().unwrap_or_default();
                                break (job.0, job.1, buf);
                            }
                            if st.scan_done {
                                st.workers_done += 1;
                                *heap_slot = fw.heap_breakdown();
                                cv_done_ref.notify_all();
                                return;
                            }
                            st = cv_job_ref.wait(st).unwrap();
                        }
                    };

                    let res = match engine {
                        BlockEngine::UnfusedOpen => {
                            uw.as_mut().unwrap().decode_block(data, sb, lvl, &mut buf)
                        }
                        BlockEngine::FusedStream(cfg) => {
                            fw.decode_block(data, sb, lvl, cfg, &mut buf, rt)
                        }
                    };

                    let mut st = shared_ref.lock().unwrap();
                    st.inflight.remove(&sb);
                    if st.aborted {
                        st.workers_done += 1;
                        cv_done_ref.notify_all();
                        return;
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

        // 3. Main thread: continuous ordered commit + immediate buffer recycling.
        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_fw = FusedWorker::default();
        let mut fallback_uw = if engine == BlockEngine::UnfusedOpen {
            Some(UnfusedWorker::default())
        } else {
            None
        };
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                // Wait until `cur_bit` is completed OR guaranteed absent (scanner passed it & not inflight).
                let maybe_slot: Option<CompletedBlock> = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        // Purge any stale false-magic completions strictly before `cur_bit`.
                        if !st.done.is_empty() {
                            let stale: Vec<u64> =
                                st.done.keys().copied().filter(|&b| b < cur_bit).collect();
                            if !stale.is_empty() {
                                for k in stale {
                                    if let Some(mut old) = st.done.remove(&k) {
                                        old.buf.clear();
                                        st.free_bufs.push(old.buf);
                                        st.live_slots = st.live_slots.saturating_sub(1);
                                        stats.false_magics_rejected += 1;
                                    }
                                }
                                cv_space_ref.notify_all();
                            }
                        }

                        if let Some(slot) = st.done.remove(&cur_bit) {
                            break Some(slot);
                        }
                        if (st.scanned_up_to_bit > cur_bit || st.scan_done)
                            && !st.inflight.contains(&cur_bit)
                        {
                            break None;
                        }
                        if st.workers_done == n_threads && st.jobs.is_empty() && st.scan_done {
                            break None;
                        }
                        st = cv_done_ref.wait(st).unwrap();
                    }
                };

                if let Some(mut slot) = maybe_slot {
                    let level_ok = slot.level == stream_level;
                    if level_ok {
                        match slot.res {
                            Ok(dm) => {
                                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                                sink(&slot.buf);
                                stats.real_blocks += 1;
                                cur_bit = dm.end_bit;
                                slot.buf.clear();
                                let mut st = shared_ref.lock().unwrap();
                                st.free_bufs.push(slot.buf);
                                st.live_slots = st.live_slots.saturating_sub(1);
                                cv_space_ref.notify_all();
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                cv_space_ref.notify_all();
                                return Err(e);
                            }
                        }
                    } else {
                        // Level mismatch after false-magic stream boundary: recycle and fall through.
                        slot.buf.clear();
                        let mut st = shared_ref.lock().unwrap();
                        st.free_bufs.push(slot.buf);
                        st.live_slots = st.live_slots.saturating_sub(1);
                        cv_space_ref.notify_all();
                    }
                }

                // Either END_MAGIC or an unindexed/level-mismatched block at `cur_bit`.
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
                                cv_space_ref.notify_all();
                                return Err(e);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(e);
                    }
                }

                let dm = match engine {
                    BlockEngine::UnfusedOpen => fallback_uw.as_mut().unwrap().decode_block(
                        data,
                        cur_bit,
                        stream_level,
                        &mut fallback_buf,
                    ),
                    BlockEngine::FusedStream(cfg) => fallback_fw.decode_block(
                        data,
                        cur_bit,
                        stream_level,
                        cfg,
                        &mut fallback_buf,
                        &mut stats.routes,
                    ),
                };
                match dm {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&fallback_buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                    }
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(e);
                    }
                }
            }

            // Signal any remaining scanner/workers cleanly after final stream EOS.
            let mut st = shared_ref.lock().unwrap();
            st.aborted = true;
            cv_job_ref.notify_all();
            cv_space_ref.notify_all();
            Ok(())
        })();
    });

    commit_result?;

    for r in &thread_routes {
        stats.merge_routes(r);
    }
    if let Some(h) = worker_heaps.first() {
        stats.peak_heap = *h;
    }
    let st = shared.lock().unwrap();
    stats.finder_ns = st.scanner_ns;
    stats.block_candidates = st.block_candidates;
    stats.end_candidates = st.end_candidates;
    stats.false_magics_rejected += st.done.len();
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    Ok(stats)
}

/// Overlapping zero-handover parallel decoder returning full contiguous `Vec<u8>`.
pub fn decode_overlapping_vec(
    data: &[u8],
    threads: usize,
    cfg: OpenConfig,
) -> Result<(Vec<u8>, PipelineStats), ErrorKind> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let stats = decode_overlapping_sink(data, threads, BlockEngine::FusedStream(cfg), |chunk| {
        out.extend_from_slice(chunk);
    })?;
    Ok((out, stats))
}
