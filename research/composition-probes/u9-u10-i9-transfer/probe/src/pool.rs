#![forbid(unsafe_code)]
//! L3-bounded zero-handover parallel decoder pool (`cap8 + SegGate`, `#2436`/`#2483`) supporting
//! `MonotonicOutBuf` slot recycling so `MonoOutSwar` keeps `buf.len() >= 900_016` across parallel
//! workers with `0` recycled-slot `OutQ16` `memset(0)` and `0 B` extra heap.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{find_range, FinderVariant, MagicHit, MagicKind};

use crate::open_core::OpenConfig;
use crate::pipeline::{
    is_end_magic_at, parse_stream_header, verify_stream_end, FusedWorker, PipelineStats, SegGate,
};
use crate::rle_swar::MonotonicOutBuf;
use crate::stream_open::RouteStats;

const DEFAULT_SEG_CAP: usize = 6;

#[derive(Clone, Copy, Debug)]
struct Job {
    seq: usize,
    start_bit: u64,
    level: u32,
}

struct ReadySlot {
    seq: usize,
    end_bit: u64,
    crc: u32,
    out: MonotonicOutBuf,
}

struct SharedState {
    jobs: VecDeque<Job>,
    jobs_done: bool,
    in_flight: usize,
    max_in_flight: usize,
    free_bufs: Vec<MonotonicOutBuf>,
    ready: Vec<Option<ReadySlot>>,
    next_emit: usize,
    error: Option<ErrorKind>,
}

struct Pool {
    state: Mutex<SharedState>,
    cv_work: Condvar,
    cv_emit: Condvar,
}

impl Pool {
    fn new(max_in_flight: usize) -> Self {
        Self {
            state: Mutex::new(SharedState {
                jobs: VecDeque::new(),
                jobs_done: false,
                in_flight: 0,
                max_in_flight: max_in_flight.max(1),
                free_bufs: Vec::new(),
                ready: Vec::new(),
                next_emit: 0,
                error: None,
            }),
            cv_work: Condvar::new(),
            cv_emit: Condvar::new(),
        }
    }

    fn take_job(&self) -> Option<(Job, MonotonicOutBuf)> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.error.is_some() {
                return None;
            }
            if st.in_flight < st.max_in_flight {
                if let Some(job) = st.jobs.pop_front() {
                    st.in_flight += 1;
                    let buf = st.free_bufs.pop().unwrap_or_default();
                    // u9-u10-i9-transfer liveness repair: with more workers than in-flight
                    // slots, workers park here on the cap and each recycle wakes only one;
                    // once the last job is taken nothing else would wake the rest, and the
                    // caller's join waits forever. Wake every parked worker so each sees the
                    // drained queue and exits. Decoding and emission are unchanged.
                    if st.jobs_done && st.jobs.is_empty() {
                        self.cv_work.notify_all();
                    }
                    return Some((job, buf));
                }
            }
            if st.jobs_done && st.jobs.is_empty() {
                return None;
            }
            st = self.cv_work.wait(st).unwrap();
        }
    }

    fn finish_job(&self, slot: ReadySlot) {
        let mut st = self.state.lock().unwrap();
        let idx = slot.seq - st.next_emit;
        if st.ready.len() <= idx {
            st.ready.resize_with(idx + 1, || None);
        }
        st.ready[idx] = Some(slot);
        self.cv_emit.notify_one();
    }

    fn fail(&self, err: ErrorKind) {
        let mut st = self.state.lock().unwrap();
        if st.error.is_none() {
            st.error = Some(err);
        }
        self.cv_work.notify_all();
        self.cv_emit.notify_all();
    }

    fn pop_next_ready(&self) -> Result<Option<ReadySlot>, ErrorKind> {
        let mut st = self.state.lock().unwrap();
        loop {
            if let Some(ref err) = st.error {
                return Err(err.clone());
            }
            if !st.ready.is_empty() && st.ready[0].is_some() {
                let slot = st.ready.remove(0).unwrap();
                st.next_emit += 1;
                return Ok(Some(slot));
            }
            if st.jobs_done && st.jobs.is_empty() && st.in_flight == 0 {
                return Ok(None);
            }
            st = self.cv_emit.wait(st).unwrap();
        }
    }

    fn recycle_buf(&self, mut buf: MonotonicOutBuf, skips_clear: bool) {
        if !skips_clear {
            buf.buf.clear();
            buf.valid_len = 0;
        }
        let mut st = self.state.lock().unwrap();
        st.in_flight = st.in_flight.saturating_sub(1);
        if st.free_bufs.len() < st.max_in_flight {
            st.free_bufs.push(buf);
        }
        self.cv_work.notify_one();
    }
}

/// Decode a bzip2 byte slice (single or concatenated multi-stream) on `threads` workers using
/// the L3-bounded zero-handover pool (`max_in_flight = cap` slots, `SegGate(6)`).
pub fn decode_parallel_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    cap_in_flight: Option<usize>,
    cfg: OpenConfig,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    if threads <= 1 {
        return crate::pipeline::decode_seq_sink(data, cfg, false, sink);
    }

    let first_level = parse_stream_header(data, 0)?;
    if is_end_magic_at(data, 32)? {
        return crate::pipeline::decode_seq_sink(data, cfg, false, sink);
    }

    // Parallel bitstream magic scan (independent of Huffman decoding).
    let mut hits: Vec<MagicHit> = Vec::new();
    find_range(
        FinderVariant::Chunks32Nospill8K,
        data,
        0,
        data.len(),
        &mut hits,
    );
    hits.sort_unstable_by_key(|h| h.bit);

    let mut jobs: Vec<Job> = Vec::with_capacity(hits.len());
    let mut cur_level = first_level;
    for h in &hits {
        if h.kind == MagicKind::End {
            let after_crc_bit = h.bit + 48 + 32;
            let next_byte = (after_crc_bit as usize).div_ceil(8);
            if next_byte + 4 <= data.len()
                && &data[next_byte..next_byte + 3] == b"BZh"
                && (b'1'..=b'9').contains(&data[next_byte + 3])
            {
                cur_level = u32::from(data[next_byte + 3] - b'0');
            }
            continue;
        }
        if h.bit < 32 {
            continue;
        }
        let seq = jobs.len();
        jobs.push(Job {
            seq,
            start_bit: h.bit,
            level: cur_level,
        });
    }

    // For multi-stream or edge-case inputs where exact chaining is safer sequentially,
    // verify the first job starts right at bit 32; otherwise use sequential exact parser.
    if jobs.is_empty() || jobs[0].start_bit != 32 {
        return crate::pipeline::decode_seq_sink(data, cfg, false, sink);
    }

    let max_in_flight = cap_in_flight.unwrap_or_else(|| threads.min(8));
    let pool = Arc::new(Pool::new(max_in_flight));
    {
        let mut st = pool.state.lock().unwrap();
        for j in &jobs {
            st.jobs.push_back(*j);
        }
        st.jobs_done = true;
    }

    let seg_gate = Arc::new(SegGate::new(DEFAULT_SEG_CAP));
    let skips_clear = cfg.outq_mode.skips_slot_clear();

    let mut stats = PipelineStats::default();
    let mut expected_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut need_seq_fallback = false;
    let mut worker_errors: Option<ErrorKind> = None;

    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(threads);
        for _ in 0..threads {
            let pool_ref = Arc::clone(&pool);
            let gate_ref = Arc::clone(&seg_gate);
            handles.push(s.spawn(move || {
                let mut fw = FusedWorker::new();
                let mut local_routes = RouteStats::default();
                let mut local_hdr_nonopen = 0usize;
                while let Some((job, mut buf)) = pool_ref.take_job() {
                    match fw.decode_block(
                        data,
                        job.start_bit,
                        job.level,
                        cfg,
                        &mut buf,
                        &mut local_routes,
                        &mut local_hdr_nonopen,
                        Some(&gate_ref),
                    ) {
                        Ok(meta) => {
                            pool_ref.finish_job(ReadySlot {
                                seq: job.seq,
                                end_bit: meta.end_bit,
                                crc: meta.crc,
                                out: buf,
                            });
                        }
                        Err(e) => {
                            pool_ref.fail(e);
                            break;
                        }
                    }
                }
                (local_routes, local_hdr_nonopen, fw.open_heap_breakdown())
            }));
        }

        // Ordered consumer loop: verifies exact bit chaining and stream end markers.
        let mut emitted = 0usize;
        while emitted < jobs.len() {
            match pool.pop_next_ready() {
                Ok(Some(slot)) => {
                    let job = jobs[slot.seq];
                    if job.start_bit != expected_bit {
                        // Stream boundary or false magic between blocks: check exact stream end.
                        if expected_bit < job.start_bit {
                            match is_end_magic_at(data, expected_bit) {
                                Ok(true) => {
                                    match verify_stream_end(data, expected_bit, combined_crc) {
                                        Ok(Some(next_byte)) => {
                                            if (next_byte as u64) * 8 + 32 == job.start_bit {
                                                combined_crc = 0;
                                            } else {
                                                need_seq_fallback = true;
                                                pool.fail(ErrorKind::BadBlockMagic);
                                                pool.recycle_buf(slot.out, skips_clear);
                                                break;
                                            }
                                        }
                                        Ok(None) => {
                                            need_seq_fallback = true;
                                            pool.fail(ErrorKind::BadBlockMagic);
                                            pool.recycle_buf(slot.out, skips_clear);
                                            break;
                                        }
                                        Err(e) => {
                                            worker_errors = Some(e.clone());
                                            pool.fail(e);
                                            pool.recycle_buf(slot.out, skips_clear);
                                            break;
                                        }
                                    }
                                }
                                Ok(false) => {
                                    need_seq_fallback = true;
                                    pool.fail(ErrorKind::BadBlockMagic);
                                    pool.recycle_buf(slot.out, skips_clear);
                                    break;
                                }
                                Err(e) => {
                                    worker_errors = Some(e.clone());
                                    pool.fail(e);
                                    pool.recycle_buf(slot.out, skips_clear);
                                    break;
                                }
                            }
                        } else {
                            // False magic inside prior block: skip its output.
                            pool.recycle_buf(slot.out, skips_clear);
                            emitted += 1;
                            continue;
                        }
                    }
                    combined_crc = combined_crc.rotate_left(1) ^ slot.crc;
                    stats.total_bytes += slot.out.valid_len as u64;
                    stats.blocks += 1;
                    sink(slot.out.as_slice());
                    expected_bit = slot.end_bit;
                    pool.recycle_buf(slot.out, skips_clear);
                    emitted += 1;
                }
                Ok(None) => break,
                Err(e) => {
                    worker_errors = Some(e);
                    break;
                }
            }
        }

        for h in handles {
            let (r, hn, hb) = h.join().unwrap();
            stats.routes.blocks_open_streamed += r.blocks_open_streamed;
            stats.routes.blocks_open_maxruns += r.blocks_open_maxruns;
            stats.routes.blocks_col_initial += r.blocks_col_initial;
            stats.routes.blocks_col_early_bailout += r.blocks_col_early_bailout;
            stats.routes.blocks_sparse_segmented += r.blocks_sparse_segmented;
            stats.routes.blocks_chimeric_replay += r.blocks_chimeric_replay;
            stats.blocks_hdr_nonopen += hn;
            if hb.total_bytes > stats.peak_open_heap.total_bytes {
                stats.peak_open_heap = hb;
            }
        }
    });

    if worker_errors.is_some() || need_seq_fallback {
        // Re-run sequentially to guarantee exact first-error-in-stream-order parity (or clean
        // handling of unusual concatenated stream boundaries / speculative false-magic errors).
        return crate::pipeline::decode_seq_sink(data, cfg, false, sink);
    }

    // Verify final stream end marker and combined CRC.
    match verify_stream_end(data, expected_bit, combined_crc)? {
        None => Ok(stats),
        Some(next_byte) => {
            // Trailing concatenated stream(s) after the last scanned block: finish sequentially.
            let mut cur_bit = (next_byte as u64) * 8;
            let mut stream_level = parse_stream_header(data, next_byte)?;
            cur_bit += 32;
            let mut crc_acc = 0u32;
            let mut fw = FusedWorker::new();
            let mut mono = MonotonicOutBuf::new();
            loop {
                if is_end_magic_at(data, cur_bit)? {
                    match verify_stream_end(data, cur_bit, crc_acc)? {
                        Some(nb) => {
                            stream_level = parse_stream_header(data, nb)?;
                            cur_bit = (nb as u64) * 8 + 32;
                            crc_acc = 0;
                            continue;
                        }
                        None => break,
                    }
                }
                let meta = fw.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    cfg,
                    &mut mono,
                    &mut stats.routes,
                    &mut stats.blocks_hdr_nonopen,
                    None,
                )?;
                crc_acc = crc_acc.rotate_left(1) ^ meta.crc;
                stats.total_bytes += mono.valid_len as u64;
                stats.blocks += 1;
                sink(mono.as_slice());
                cur_bit = meta.end_bit;
            }
            Ok(stats)
        }
    }
}
