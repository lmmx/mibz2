#![forbid(unsafe_code)]
//! Matched overlapping zero-handover streaming parallel pool (`SafeF4`) for 2T comparison
//! against `C0_ship` (`mibz2::BzReader::parallel`) and `#2391` (`C1_v2_base`).

use crate::pipeline::{
    check_end_magic, decode_seq_sink, parse_stream_header, ArmKind, Rle2Config, Rle2Worker,
};
use denser_anchor_quadspell_cycle_pool::open_core::HeapBreakdown;
use denser_anchor_quadspell_cycle_pool::pipeline::{
    BlockEngine as RefBlockEngine, DecodedMeta, PipelineStats,
};
use denser_anchor_quadspell_cycle_pool::pool::decode_overlapping_sink as ref_overlapping_sink;
use denser_anchor_quadspell_cycle_pool::stream_open::RouteStats;
use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

const SCAN_WINDOW_BYTES: usize = 256 * 1024;

struct CompletedBlock {
    level: u32,
    res: Result<DecodedMeta, ErrorKind>,
    buf: Vec<u8>,
}

struct SharedState {
    jobs: VecDeque<(u64, u32)>,
    inflight: HashSet<u64>,
    done: HashMap<u64, CompletedBlock>,
    free_bufs: Vec<Vec<u8>>,
    live_slots: usize,
    scanned_up_to_bit: u64,
    scan_done: bool,
    workers_done: usize,
    aborted: bool,
    block_candidates: usize,
    end_candidates: usize,
    scanner_ns: u64,
}

pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    arm: ArmKind,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let n_threads = threads.max(1);
    if n_threads == 1 {
        return decode_seq_sink(data, arm, sink);
    }
    match arm {
        ArmKind::Shipped => {
            let t0 = Instant::now();
            let decoded = mibz2::decode_parallel(data, n_threads).map_err(|e| e.kind)?;
            sink(&decoded);
            let ns = t0.elapsed().as_nanos() as u64;
            Ok(PipelineStats {
                decode_ns: ns,
                total_ns: ns,
                streams: 1,
                ..PipelineStats::default()
            })
        }
        ArmKind::Ref2391(cfg) => {
            ref_overlapping_sink(data, n_threads, RefBlockEngine::FusedStream(cfg), sink)
        }
        ArmKind::Rle2Composed(cfg) => decode_rle2_overlapping_sink(data, n_threads, cfg, sink),
    }
}

fn decode_rle2_overlapping_sink<F: FnMut(&[u8])>(
    data: &[u8],
    n_threads: usize,
    cfg: Rle2Config,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    let t_total = Instant::now();
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;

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
    let mut worker_heaps = vec![HeapBreakdown::default(); n_threads];
    let mut fallback_rt = RouteStats::default();
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    let t_dec = Instant::now();
    std::thread::scope(|scope| {
        let shared_ref = &shared;
        let cv_job_ref = &cv_job;
        let cv_space_ref = &cv_space;
        let cv_done_ref = &cv_done;

        // 1. Streaming SWAR magic-boundary producer (identical to `#2391` `pool.rs`).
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

        // 2. Persistent worker pool.
        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            scope.spawn(move || {
                let mut w = Rle2Worker::default();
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
                                *heap_slot = w.heap_breakdown();
                                cv_done_ref.notify_all();
                                return;
                            }
                            st = cv_job_ref.wait(st).unwrap();
                        }
                    };

                    let res = w.decode_block(data, sb, lvl, cfg, &mut buf, rt);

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

        // 3. Ordered commit loop on main thread.
        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_w = Rle2Worker::default();
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                let maybe_slot: Option<CompletedBlock> = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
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
                                cv_space_ref.notify_one();
                                continue;
                            }
                            Err(err) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_job_ref.notify_all();
                                cv_space_ref.notify_all();
                                return Err(err);
                            }
                        }
                    }
                    slot.buf.clear();
                    let mut st = shared_ref.lock().unwrap();
                    st.free_bufs.push(slot.buf);
                    st.live_slots = st.live_slots.saturating_sub(1);
                    cv_space_ref.notify_one();
                }

                if let Some((stored_crc, end_bit)) = check_end_magic(data, cur_bit) {
                    if stored_crc != combined_crc {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(ErrorKind::StreamCrc {
                            stored: stored_crc,
                            computed: combined_crc,
                        });
                    }
                    let next_byte = end_bit.div_ceil(8) as usize;
                    if next_byte >= data.len() {
                        break;
                    }
                    if data[next_byte..].starts_with(b"BZh") {
                        stream_level = parse_stream_header(data, next_byte)?;
                        cur_bit = (next_byte as u64) * 8 + 32;
                        combined_crc = 0;
                        stats.streams += 1;
                        continue;
                    }
                    let mut st = shared_ref.lock().unwrap();
                    st.aborted = true;
                    cv_job_ref.notify_all();
                    cv_space_ref.notify_all();
                    return Err(ErrorKind::TrailingData);
                }

                // Fallback decode for missed magic or level mismatch.
                match fallback_w.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    cfg,
                    &mut fallback_buf,
                    &mut fallback_rt,
                ) {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&fallback_buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                    }
                    Err(err) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_job_ref.notify_all();
                        cv_space_ref.notify_all();
                        return Err(err);
                    }
                }
            }

            let mut st = shared_ref.lock().unwrap();
            st.aborted = true;
            cv_job_ref.notify_all();
            cv_space_ref.notify_all();
            Ok(())
        })();
    });

    commit_result?;

    let st = shared.into_inner().unwrap();
    stats.block_candidates = st.block_candidates;
    stats.end_candidates = st.end_candidates;
    stats.finder_ns = st.scanner_ns;
    stats.decode_ns = t_dec.elapsed().as_nanos() as u64;
    stats.total_ns = t_total.elapsed().as_nanos() as u64;
    for rt in thread_routes.iter().chain(std::iter::once(&fallback_rt)) {
        stats.routes.blocks_open_streamed += rt.blocks_open_streamed;
        stats.routes.blocks_open_maxruns += rt.blocks_open_maxruns;
        stats.routes.blocks_col_initial += rt.blocks_col_initial;
        stats.routes.blocks_col_early_bailout += rt.blocks_col_early_bailout;
        stats.routes.blocks_sparse_segmented += rt.blocks_sparse_segmented;
        stats.routes.blocks_chimeric_fallback += rt.blocks_chimeric_fallback;
    }
    for h in worker_heaps {
        if h.total() > stats.peak_heap.total() {
            stats.peak_heap = h;
        }
    }
    Ok(stats)
}
