#![forbid(unsafe_code)]
//! Paid parallel decoders driven by Header-Only Kraft Jump-Scout (`JumpScout`):
//!
//! 1. `decode_js_raw_h` (`JS_RawH`): Inline on-demand `JumpScout` handing `(start_bit, level)`
//!    to `mibz2::block::read_item_with_scratch` + `decode_owned::<OpenCells>`. Isolates sparse
//!    discovery + zero-`Vec<u16>` handover while still re-parsing headers on workers.
//! 2. `decode_js_pull` (`JS_Pull`): Inline on-demand `JumpScout` publishing pre-parsed `BlockCert`s
//!    (zero header re-parse, zero `Vec<u16>` handover) with runt-block coalescing (`n_sel < 64`),
//!    bounded decoded byte window (`READY_BYTES`), and exact bit-chain reconciliation with
//!    inexpensive speculative rollback.
//! 3. `decode_js_stream` (`JS_Stream`): Streaming `impl Read` decoder operating over a bounded
//!    `4 MiB` sliding compressed input window (never holding the whole file in RAM), running
//!    `JumpScout` + `W` pull workers per window with exact tail carry and exact error parity.

use crate::cert::{
    magic_at, read_stream_header, BlockCert, JumpScout, ScoutOutput, ScoutStats,
};
use crate::finder::MagicKind;
use crate::huff_cert::{decode_symbols_from_cert, CertHuffScratch};
use crate::stats::thread_schedstat;
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch};
use mibz2::bwt::OpenCells;
use mibz2::parallel::READY_BYTES;
use mibz2::{decode_block, Error, ErrorKind, Kernels, Scratch};

#[inline]
fn mk_err(kind: ErrorKind, block: u64, bit: u64) -> Error {
    Error {
        kind,
        block: Some(block),
        bit: Some(bit),
    }
}
use std::collections::{BTreeMap, VecDeque};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

const POOLED_FROM: usize = 64 << 10;
const MAX_FREE_OUT_BYTES: usize = 16 << 20;
const MAX_RUNT_BATCH: usize = 8;
const STREAM_WIN_TARGET: usize = 4 << 20;

#[derive(Clone, Debug, Default)]
pub struct DecodeTelemetry {
    pub scout: ScoutStats,
    pub blocks_decoded: u64,
    pub bytes_decoded: u64,
    pub handover_bytes: u64,
    pub runt_batches: u64,
    pub runt_blocks_coalesced: u64,
    pub rollbacks: u64,
    pub skipped_false_blocks: u64,
    pub serial_fallbacks: u64,
    pub scout_ns: u64,
    pub worker_huff_ns: u64,
    pub worker_bwt_ns: u64,
    pub worker_wait_ns: u64,
    pub worker_exec_ns: u64,
    pub worker_delay_ns: u64,
    pub main_exec_ns: u64,
    pub main_delay_ns: u64,
    pub time_to_first_cert_ns: u64,
    pub max_compressed_window_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct JsConfig {
    pub workers: usize,
    pub use_preparsed_cert: bool,
    pub coalesce_runts: bool,
    pub calibrated: bool,
    pub budget_guard: bool,
    pub ready_bytes_cap: usize,
}

impl JsConfig {
    pub fn js_pull(workers: usize) -> Self {
        Self {
            workers: workers.max(1),
            use_preparsed_cert: true,
            coalesce_runts: true,
            calibrated: true,
            budget_guard: true,
            ready_bytes_cap: READY_BYTES,
        }
    }

    pub fn js_raw_h(workers: usize) -> Self {
        Self {
            workers: workers.max(1),
            use_preparsed_cert: false,
            coalesce_runts: false,
            calibrated: true,
            budget_guard: true,
            ready_bytes_cap: READY_BYTES,
        }
    }
}

enum WorkItem {
    Single {
        seq: u64,
        epoch: u64,
        cert: BlockCert,
    },
    RuntBatch {
        epoch: u64,
        items: Vec<(u64, BlockCert)>,
    },
}

struct DoneBlock {
    start_bit: u64,
    level: u32,
    result: Result<(u64, u32, Vec<u8>), ErrorKind>,
}

struct SharedState {
    queue: VecDeque<WorkItem>,
    ready: BTreeMap<u64, DoneBlock>,
    ready_bytes: usize,
    free_out: Vec<Vec<u8>>,
    free_out_bytes: usize,
    inflight_blocks: usize,
    next_seq: u64,
    consume_seq: u64,
    epoch: u64,
    scout_cursor: Option<(u64, u32)>,
    scout_done: bool,
    scouting: bool,
    stop: bool,
    first_cert_ns: u64,
    handover_bytes: u64,
    runt_batches: u64,
    runt_blocks_coalesced: u64,
    scout_ns: u64,
}

struct Coordinator {
    mu: Mutex<SharedState>,
    work_cv: Condvar,
    ready_cv: Condvar,
    scout_mu: Mutex<JumpScout>,
    worker_huff_ns: AtomicU64,
    worker_bwt_ns: AtomicU64,
    worker_wait_ns: AtomicU64,
    worker_exec_ns: AtomicU64,
    worker_delay_ns: AtomicU64,
}

impl Coordinator {
    fn new(start_bit: u64, start_level: u32, cfg: JsConfig) -> Self {
        Self {
            mu: Mutex::new(SharedState {
                queue: VecDeque::with_capacity(64),
                ready: BTreeMap::new(),
                ready_bytes: 0,
                free_out: Vec::with_capacity(32),
                free_out_bytes: 0,
                inflight_blocks: 0,
                next_seq: 0,
                consume_seq: 0,
                epoch: 0,
                scout_cursor: Some((start_bit, start_level)),
                scout_done: false,
                scouting: false,
                stop: false,
                first_cert_ns: 0,
                handover_bytes: 0,
                runt_batches: 0,
                runt_blocks_coalesced: 0,
                scout_ns: 0,
            }),
            work_cv: Condvar::new(),
            ready_cv: Condvar::new(),
            scout_mu: Mutex::new(JumpScout::new(cfg.calibrated, cfg.budget_guard)),
            worker_huff_ns: AtomicU64::new(0),
            worker_bwt_ns: AtomicU64::new(0),
            worker_wait_ns: AtomicU64::new(0),
            worker_exec_ns: AtomicU64::new(0),
            worker_delay_ns: AtomicU64::new(0),
        }
    }

    fn take_out_buf(&self, want_pooled: bool) -> Vec<u8> {
        if !want_pooled {
            return Vec::new();
        }
        let mut st = self.mu.lock().unwrap();
        if let Some(mut v) = st.free_out.pop() {
            st.free_out_bytes = st.free_out_bytes.saturating_sub(v.capacity());
            v.clear();
            v
        } else {
            Vec::new()
        }
    }

    fn return_out_buf(st: &mut SharedState, mut buf: Vec<u8>) {
        let cap = buf.capacity();
        if cap >= POOLED_FROM && st.free_out_bytes + cap <= MAX_FREE_OUT_BYTES {
            buf.clear();
            st.free_out_bytes += cap;
            st.free_out.push(buf);
        }
    }

    /// Try to run one inline scout step (outside the main mutex) to refill the certificate queue.
    /// Returns `true` if scouting was attempted.
    fn try_scout_some(
        &self,
        data: &[u8],
        cfg: JsConfig,
        t0: Instant,
        max_bit_limit: Option<u64>,
    ) -> bool {
        let max_inflight = (cfg.workers * 4).max(8);
        let (cursor, epoch) = {
            let mut st = self.mu.lock().unwrap();
            if st.stop || st.scouting || st.scout_done {
                return false;
            }
            let queued_and_ready = st.next_seq.saturating_sub(st.consume_seq) as usize;
            if queued_and_ready >= max_inflight {
                return false;
            }
            // Respect READY_BYTES cap while keeping at least `workers + 2` blocks in flight.
            let floor = cfg.workers + 2;
            if st.ready_bytes >= cfg.ready_bytes_cap && queued_and_ready >= floor {
                return false;
            }
            let Some(cur) = st.scout_cursor else {
                st.scout_done = true;
                self.work_cv.notify_all();
                return false;
            };
            st.scouting = true;
            (cur, st.epoch)
        };

        // Run scout outside `self.mu` so workers/consumer never block on scouting.
        let t_scout = Instant::now();
        let mut batch_certs: Vec<BlockCert> = Vec::with_capacity(8);
        let mut next_cursor: Option<(u64, u32)> = Some(cursor);
        let mut hit_done = false;
        let target_batch = if cfg.coalesce_runts { 8 } else { 4 };

        {
            let mut scout = self.scout_mu.lock().unwrap();
            let mut large_count = 0usize;
            while let Some((mut bit, mut level)) = next_cursor {
                if let Some(lim) = max_bit_limit {
                    if bit >= lim {
                        hit_done = true;
                        next_cursor = None;
                        break;
                    }
                }
                match scout.scout_at(data, bit, level) {
                    ScoutOutput::Block { cert, next_hit } => {
                        if let Some(lim) = max_bit_limit {
                            // For streaming bounded windows (not EOF), stop if block might extend past window.
                            match next_hit {
                                Some(h) if h.bit <= lim => {
                                    let is_large = !cert.is_runt();
                                    batch_certs.push(cert);
                                    if is_large {
                                        large_count += 1;
                                    }
                                    next_cursor = Some((h.bit, level));
                                }
                                _ => {
                                    // Incomplete block at window tail: stop scouting this window.
                                    hit_done = true;
                                    next_cursor = None;
                                    break;
                                }
                            }
                        } else {
                            let is_large = !cert.is_runt();
                            batch_certs.push(cert);
                            if is_large {
                                large_count += 1;
                            }
                            next_cursor = next_hit.map(|h| (h.bit, level));
                            if next_cursor.is_none() {
                                hit_done = true;
                                break;
                            }
                        }
                        if large_count >= 2 || batch_certs.len() >= target_batch {
                            break;
                        }
                    }
                    ScoutOutput::StreamEnd {
                        next_stream,
                        ..
                    } => {
                        if let Some((nb, nl)) = next_stream {
                            bit = nb;
                            level = nl;
                            next_cursor = Some((bit, level));
                        } else {
                            next_cursor = None;
                            hit_done = true;
                            break;
                        }
                    }
                    ScoutOutput::Error(_) => {
                        // Stop speculative scouting; exact consumer will validate from `expected_bit`.
                        next_cursor = None;
                        hit_done = true;
                        break;
                    }
                }
            }
        }
        let scout_elapsed = t_scout.elapsed().as_nanos() as u64;

        let mut st = self.mu.lock().unwrap();
        st.scouting = false;
        st.scout_ns += scout_elapsed;
        if st.stop || st.epoch != epoch {
            // A rollback happened while we were scouting; discard stale certs.
            self.work_cv.notify_all();
            self.ready_cv.notify_all();
            return true;
        }
        st.scout_cursor = next_cursor;
        if hit_done {
            st.scout_done = true;
        }
        if !batch_certs.is_empty() && st.first_cert_ns == 0 {
            st.first_cert_ns = t0.elapsed().as_nanos() as u64;
        }

        // Enqueue certificates (coalescing consecutive runts when enabled).
        let mut i = 0;
        while i < batch_certs.len() {
            if cfg.coalesce_runts && batch_certs[i].is_runt() {
                let mut runts = Vec::with_capacity(MAX_RUNT_BATCH);
                while i < batch_certs.len()
                    && batch_certs[i].is_runt()
                    && runts.len() < MAX_RUNT_BATCH
                {
                    let c = batch_certs[i].clone();
                    let seq = st.next_seq;
                    st.next_seq += 1;
                    st.handover_bytes += if cfg.use_preparsed_cert {
                        c.handover_bytes() as u64
                    } else {
                        16 // (start_bit, level)
                    };
                    runts.push((seq, c));
                    i += 1;
                }
                if runts.len() == 1 {
                    let (seq, cert) = runts.pop().unwrap();
                    st.queue.push_back(WorkItem::Single { seq, epoch, cert });
                } else {
                    st.runt_batches += 1;
                    st.runt_blocks_coalesced += runts.len() as u64;
                    st.queue.push_back(WorkItem::RuntBatch {
                        epoch,
                        items: runts,
                    });
                }
            } else {
                let c = batch_certs[i].clone();
                let seq = st.next_seq;
                st.next_seq += 1;
                st.handover_bytes += if cfg.use_preparsed_cert {
                    c.handover_bytes() as u64
                } else {
                    16
                };
                st.queue.push_back(WorkItem::Single {
                    seq,
                    epoch,
                    cert: c,
                });
                i += 1;
            }
        }
        self.work_cv.notify_all();
        self.ready_cv.notify_all();
        true
    }

    fn worker_loop(
        &self,
        data: &[u8],
        cfg: JsConfig,
        kernels: Kernels,
        t0: Instant,
        max_bit_limit: Option<u64>,
    ) {
        let (s0_exec, s0_delay, _) = thread_schedstat();
        let mut open_scratch = Scratch::<OpenCells>::default();
        let mut cert_huff_scratch = CertHuffScratch::default();
        let mut raw_scan_scratch = ScanScratch::default();
        let mut syms: Vec<u16> = Vec::new();
        let mut local_huff_ns = 0u64;
        let mut local_bwt_ns = 0u64;
        let mut local_wait_ns = 0u64;

        loop {
            let item = {
                let t_wait = Instant::now();
                let mut st = self.mu.lock().unwrap();
                loop {
                    if st.stop {
                        local_wait_ns += t_wait.elapsed().as_nanos() as u64;
                        drop(st);
                        let (s1_exec, s1_delay, _) = thread_schedstat();
                        self.worker_huff_ns.fetch_add(local_huff_ns, Ordering::Relaxed);
                        self.worker_bwt_ns.fetch_add(local_bwt_ns, Ordering::Relaxed);
                        self.worker_wait_ns.fetch_add(local_wait_ns, Ordering::Relaxed);
                        self.worker_exec_ns
                            .fetch_add(s1_exec.saturating_sub(s0_exec), Ordering::Relaxed);
                        self.worker_delay_ns
                            .fetch_add(s1_delay.saturating_sub(s0_delay), Ordering::Relaxed);
                        return;
                    }
                    if let Some(w) = st.queue.pop_front() {
                        let count = match &w {
                            WorkItem::Single { .. } => 1,
                            WorkItem::RuntBatch { items, .. } => items.len(),
                        };
                        st.inflight_blocks += count;
                        local_wait_ns += t_wait.elapsed().as_nanos() as u64;
                        break w;
                    }
                    // Queue is empty: if scouting can produce more work, scout inline!
                    let can_scout = !st.scouting
                        && !st.scout_done
                        && (st.next_seq.saturating_sub(st.consume_seq) as usize)
                            < (cfg.workers * 4).max(8)
                        && (st.ready_bytes < cfg.ready_bytes_cap
                            || (st.next_seq.saturating_sub(st.consume_seq) as usize)
                                < cfg.workers + 2);
                    if can_scout {
                        drop(st);
                        self.try_scout_some(data, cfg, t0, max_bit_limit);
                        st = self.mu.lock().unwrap();
                        continue;
                    }
                    if st.scout_done && st.inflight_blocks == 0 {
                        // Nothing left unless consumer rolls back or stops.
                        st = self.work_cv.wait(st).unwrap();
                    } else {
                        st = self.work_cv.wait(st).unwrap();
                    }
                }
            };

            let process_one = |cert: &BlockCert,
                               syms: &mut Vec<u16>,
                               open_scratch: &mut Scratch<OpenCells>,
                               cert_huff_scratch: &mut CertHuffScratch,
                               raw_scan_scratch: &mut ScanScratch,
                               local_huff_ns: &mut u64,
                               local_bwt_ns: &mut u64|
             -> DoneBlock {
                let t_h = Instant::now();
                let taken_syms = std::mem::take(syms);
                let huff_res = if cfg.use_preparsed_cert {
                    decode_symbols_from_cert(data, cert, taken_syms, cert_huff_scratch)
                } else {
                    let mut br = Bits::at(data, cert.start_bit);
                    match read_item_with_scratch(&mut br, cert.level, taken_syms, raw_scan_scratch)
                    {
                        Ok(Item::Block(s)) if !br.overran() => Ok((s, br.bit_pos())),
                        Ok(Item::Block(s)) => Err((ErrorKind::Truncated, s.syms)),
                        Ok(Item::End(_)) => Err((ErrorKind::BadBlockMagic, Vec::new())),
                        Err((k, s)) => Err((k, s)),
                    }
                };
                *local_huff_ns += t_h.elapsed().as_nanos() as u64;

                match huff_res {
                    Ok((mut block_syms, end_bit)) => {
                        let t_b = Instant::now();
                        let mut out_buf = self.take_out_buf(!cert.is_runt());
                        let res = match decode_block(
                            &block_syms,
                            kernels,
                            open_scratch,
                            &mut out_buf,
                        ) {
                            Ok(crc) => Ok((end_bit, crc, out_buf)),
                            Err(k) => {
                                let mut st = self.mu.lock().unwrap();
                                Self::return_out_buf(&mut st, out_buf);
                                Err(k)
                            }
                        };
                        *syms = std::mem::take(&mut block_syms.syms);
                        *local_bwt_ns += t_b.elapsed().as_nanos() as u64;
                        DoneBlock {
                            start_bit: cert.start_bit,
                            level: cert.level,
                            result: res,
                        }
                    }
                    Err((k, s)) => {
                        *syms = s;
                        DoneBlock {
                            start_bit: cert.start_bit,
                            level: cert.level,
                            result: Err(k),
                        }
                    }
                }
            };

            match item {
                WorkItem::Single { seq, epoch, cert } => {
                    let done = process_one(
                        &cert,
                        &mut syms,
                        &mut open_scratch,
                        &mut cert_huff_scratch,
                        &mut raw_scan_scratch,
                        &mut local_huff_ns,
                        &mut local_bwt_ns,
                    );
                    let mut st = self.mu.lock().unwrap();
                    st.inflight_blocks = st.inflight_blocks.saturating_sub(1);
                    if st.epoch == epoch && !st.stop && seq >= st.consume_seq {
                        if let Ok((_, _, ref buf)) = done.result {
                            st.ready_bytes += buf.len();
                        }
                        st.ready.insert(seq, done);
                        self.ready_cv.notify_one();
                    } else if let Ok((_, _, buf)) = done.result {
                        Self::return_out_buf(&mut st, buf);
                    }
                }
                WorkItem::RuntBatch { epoch, items } => {
                    let n_items = items.len();
                    let mut results = Vec::with_capacity(n_items);
                    for (seq, cert) in items {
                        let done = process_one(
                            &cert,
                            &mut syms,
                            &mut open_scratch,
                            &mut cert_huff_scratch,
                            &mut raw_scan_scratch,
                            &mut local_huff_ns,
                            &mut local_bwt_ns,
                        );
                        results.push((seq, done));
                    }
                    let mut st = self.mu.lock().unwrap();
                    st.inflight_blocks = st.inflight_blocks.saturating_sub(n_items);
                    if st.epoch == epoch && !st.stop {
                        for (seq, done) in results {
                            if seq >= st.consume_seq {
                                if let Ok((_, _, ref buf)) = done.result {
                                    st.ready_bytes += buf.len();
                                }
                                st.ready.insert(seq, done);
                            } else if let Ok((_, _, buf)) = done.result {
                                Self::return_out_buf(&mut st, buf);
                            }
                        }
                        self.ready_cv.notify_one();
                    } else {
                        for (_, done) in results {
                            if let Ok((_, _, buf)) = done.result {
                                Self::return_out_buf(&mut st, buf);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Exact serial fallback on error paths so `Error { kind, block, bit }` matches `mibz2::decode_parallel` 100%.
fn exact_serial_error(data: &[u8]) -> Error {
    match mibz2::decode(data) {
        Ok(_) => Error::new(ErrorKind::BadBlockMagic),
        Err(e) => e,
    }
}

/// Decode a complete `&[u8]` bzip2 stream (or multi-stream) using `JumpScout` + pull workers,
/// delivering verified decoded blocks in exact order to `sink`.
pub fn decode_js_slice<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: JsConfig,
    kernels: Kernels,
    mut sink: F,
) -> Result<DecodeTelemetry, Error> {
    let (m0_exec, m0_delay, _) = thread_schedstat();
    let t0 = Instant::now();
    if data.is_empty() {
        return Err(exact_serial_error(data));
    }
    let Some(init_level) = read_stream_header(data, 0) else {
        return Err(exact_serial_error(data));
    };

    // Fast check: empty stream (BZhN immediately followed by END_MAGIC)?
    // Let the normal loop handle it cleanly too via exact chain checks!
    let coord = Coordinator::new(32, init_level, cfg);

    // Prime the first batch of certificates before spawning workers so workers start immediately!
    coord.try_scout_some(data, cfg, t0, None);

    let mut telemetry = DecodeTelemetry {
        max_compressed_window_bytes: data.len() as u64,
        ..Default::default()
    };

    let result: Result<(), Error> = std::thread::scope(|s| {
        for _ in 0..cfg.workers {
            s.spawn(|| coord.worker_loop(data, cfg, kernels, t0, None));
        }

        let mut expected_bit: u64 = 32;
        let mut active_level: u32 = init_level;
        let mut combined_crc: u32 = 0;
        let mut last_rescout_bit: Option<u64> = None;

        let res = loop {
            // Check if expected_bit is END_MAGIC (handles empty streams and stream boundaries).
            if magic_at(data, expected_bit) == Some(MagicKind::End) {
                if expected_bit + 80 > (data.len() as u64) * 8 {
                    break Err(exact_serial_error(data));
                }
                let mut r = crate::bits_local::Reg::at(data, expected_bit + 48);
                let stored_crc = r.bits(data, 32);
                if stored_crc != combined_crc {
                    break Err(exact_serial_error(data));
                }
                let next_byte = (expected_bit + 80).div_ceil(8) as usize;
                if next_byte == data.len() {
                    break Ok(());
                }
                if let Some(nl) = read_stream_header(data, next_byte) {
                    expected_bit = (next_byte as u64 + 4) * 8;
                    active_level = nl;
                    combined_crc = 0;
                    continue;
                } else {
                    break Err(exact_serial_error(data));
                }
            }

            // Wait for `consume_seq` from workers (helping scout inline if needed).
            let done = loop {
                let mut st = coord.mu.lock().unwrap();
                let cseq = st.consume_seq;
                if let Some(d) = st.ready.remove(&cseq) {
                    if let Ok((_, _, ref buf)) = d.result {
                        st.ready_bytes = st.ready_bytes.saturating_sub(buf.len());
                    }
                    st.consume_seq += 1;
                    // Wake workers if we freed byte-cap headroom.
                    coord.work_cv.notify_all();
                    break Some(d);
                }
                // If scouting stopped and nothing is queued or in flight, check if we need to reset scout at expected_bit!
                if st.scout_done && st.queue.is_empty() && st.inflight_blocks == 0 && !st.scouting {
                    if let Some(d) = st.ready.remove(&cseq) {
                        if let Ok((_, _, ref buf)) = d.result {
                            st.ready_bytes = st.ready_bytes.saturating_sub(buf.len());
                        }
                        st.consume_seq += 1;
                        break Some(d);
                    }
                    break None;
                }
                let need_scout = !st.scouting
                    && !st.scout_done
                    && st.queue.is_empty()
                    && st.ready.is_empty();
                if need_scout {
                    drop(st);
                    coord.try_scout_some(data, cfg, t0, None);
                    continue;
                }
                drop(coord.ready_cv.wait(st).unwrap());
            };

            let Some(done) = done else {
                // If JumpScout jumped past a real block (e.g. adversarial early-EOB jumping to END_MAGIC),
                // re-scout once from exact `expected_bit` before falling back to serial error check!
                if last_rescout_bit != Some(expected_bit)
                    && magic_at(data, expected_bit) == Some(MagicKind::Block)
                {
                    last_rescout_bit = Some(expected_bit);
                    telemetry.rollbacks += 1;
                    {
                        let mut st = coord.mu.lock().unwrap();
                        st.epoch += 1;
                        st.queue.clear();
                        st.ready.clear();
                        st.ready_bytes = 0;
                        st.next_seq = st.consume_seq;
                        st.scout_cursor = Some((expected_bit, active_level));
                        st.scout_done = false;
                    }
                    coord.try_scout_some(data, cfg, t0, None);
                    continue;
                }
                telemetry.serial_fallbacks += 1;
                break Err(exact_serial_error(data));
            };

            // Verify exact bit-chain continuity and stream level!
            if done.start_bit != expected_bit || done.level != active_level {
                // Speculative misprediction (e.g. false BLOCK_MAGIC inside previous block or early EOB)!
                let mut st = coord.mu.lock().unwrap();
                if let Ok((_, _, buf)) = done.result {
                    Coordinator::return_out_buf(&mut st, buf);
                }
                // Check if a later already-ready block matches `(expected_bit, active_level)`!
                let found_seq = st
                    .ready
                    .iter()
                    .find(|(_, d)| d.start_bit == expected_bit && d.level == active_level)
                    .map(|(&k, _)| k);
                if let Some(target_seq) = found_seq {
                    // Fast-forward past skipped false-magic results!
                    let drop_keys: Vec<u64> = st
                        .ready
                        .range(..target_seq)
                        .map(|(&k, _)| k)
                        .collect();
                    for k in drop_keys {
                        if let Some(d) = st.ready.remove(&k) {
                            if let Ok((_, _, buf)) = d.result {
                                st.ready_bytes = st.ready_bytes.saturating_sub(buf.len());
                                Coordinator::return_out_buf(&mut st, buf);
                            }
                            telemetry.skipped_false_blocks += 1;
                        }
                    }
                    st.consume_seq = target_seq;
                    telemetry.skipped_false_blocks += 1;
                    continue;
                }

                // True rollback: discard stale speculative certificates and re-scout from exact `expected_bit`!
                telemetry.rollbacks += 1;
                st.epoch += 1;
                st.queue.clear();
                let old_ready = std::mem::take(&mut st.ready);
                for (_, d) in old_ready {
                    if let Ok((_, _, buf)) = d.result {
                        Coordinator::return_out_buf(&mut st, buf);
                    }
                }
                st.ready_bytes = 0;
                st.next_seq = st.consume_seq;
                st.scout_cursor = Some((expected_bit, active_level));
                st.scout_done = false;
                drop(st);
                coord.try_scout_some(data, cfg, t0, None);
                continue;
            }

            // Exact bit-chain match! Check decode outcome.
            match done.result {
                Ok((actual_end_bit, block_crc, out_buf)) => {
                    sink(&out_buf);
                    telemetry.blocks_decoded += 1;
                    telemetry.bytes_decoded += out_buf.len() as u64;
                    combined_crc = combined_crc.rotate_left(1) ^ block_crc;
                    expected_bit = actual_end_bit;
                    let mut st = coord.mu.lock().unwrap();
                    Coordinator::return_out_buf(&mut st, out_buf);
                    coord.work_cv.notify_all();
                }
                Err(_) => {
                    telemetry.serial_fallbacks += 1;
                    break Err(exact_serial_error(data));
                }
            }
        };

        // Signal workers to stop cleanly before scope joins them.
        {
            let mut st = coord.mu.lock().unwrap();
            st.stop = true;
            coord.work_cv.notify_all();
        }
        res
    });

    let (m1_exec, m1_delay, _) = thread_schedstat();
    let st = coord.mu.lock().unwrap();
    let scout = coord.scout_mu.lock().unwrap();
    telemetry.scout = scout.stats;
    telemetry.handover_bytes = st.handover_bytes;
    telemetry.runt_batches = st.runt_batches;
    telemetry.runt_blocks_coalesced = st.runt_blocks_coalesced;
    telemetry.scout_ns = st.scout_ns;
    telemetry.time_to_first_cert_ns = st.first_cert_ns;
    telemetry.worker_huff_ns = coord.worker_huff_ns.load(Ordering::Relaxed);
    telemetry.worker_bwt_ns = coord.worker_bwt_ns.load(Ordering::Relaxed);
    telemetry.worker_wait_ns = coord.worker_wait_ns.load(Ordering::Relaxed);
    telemetry.worker_exec_ns = coord.worker_exec_ns.load(Ordering::Relaxed);
    telemetry.worker_delay_ns = coord.worker_delay_ns.load(Ordering::Relaxed);
    telemetry.main_exec_ns = m1_exec.saturating_sub(m0_exec);
    telemetry.main_delay_ns = m1_delay.saturating_sub(m0_delay);

    result.map(|()| telemetry)
}

/// Streaming `impl Read` bounded-window `JumpScout` decoder (`JS_Stream`).
/// Never holds the entire compressed input in memory: reads into a bounded ~4 MiB sliding
/// compressed buffer, scouts & decodes all complete blocks in parallel across `cfg.workers`
/// threads, retains only the `< 1`-block tail across window refills, and preserves exact bytes
/// and exact malformed-input errors.
pub fn decode_js_stream<R: Read, F: FnMut(&[u8])>(
    mut reader: R,
    cfg: JsConfig,
    kernels: Kernels,
    mut sink: F,
) -> Result<DecodeTelemetry, Error> {
    let (m0_exec, m0_delay, _) = thread_schedstat();
    let t0 = Instant::now();
    let mut telemetry = DecodeTelemetry::default();

    let mut win: Vec<u8> = Vec::with_capacity(STREAM_WIN_TARGET + (256 << 10));
    let mut tmp = vec![0u8; 256 << 10];
    let mut eof = false;

    let fill_window = |reader: &mut R, win: &mut Vec<u8>, tmp: &mut [u8], eof: &mut bool, target: usize| {
        while !*eof && win.len() < target {
            let want = (target - win.len()).min(tmp.len());
            match reader.read(&mut tmp[..want]) {
                Ok(0) => {
                    *eof = true;
                    break;
                }
                Ok(n) => win.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    *eof = true;
                    break;
                }
            }
        }
    };

    fill_window(&mut reader, &mut win, &mut tmp, &mut eof, STREAM_WIN_TARGET);
    if win.is_empty() {
        return Err(Error::new(ErrorKind::Empty));
    }
    let Some(mut active_level) = read_stream_header(&win, 0) else {
        return Err(exact_serial_error(&win));
    };

    let mut base_byte: u64 = 0;
    let mut local_bit: u64 = 32;
    let mut combined_crc: u32 = 0;
    let mut block_idx: u64 = 0;
    let mut serial_scratch = ScanScratch::default();
    let mut serial_open = Scratch::<OpenCells>::default();
    let mut serial_syms: Vec<u16> = Vec::new();
    let mut serial_out: Vec<u8> = Vec::new();

    loop {
        if (win.len() as u64) > telemetry.max_compressed_window_bytes {
            telemetry.max_compressed_window_bytes = win.len() as u64;
        }

        // First handle any immediate stream END_MAGIC at `local_bit`.
        let mut stream_finished = false;
        while magic_at(&win, local_bit) == Some(MagicKind::End) {
            if local_bit + 80 > (win.len() as u64) * 8 {
                if !eof {
                    let target = win.len() + STREAM_WIN_TARGET;
                    fill_window(&mut reader, &mut win, &mut tmp, &mut eof, target);
                    continue;
                }
                return Err(mk_err(
                    ErrorKind::Truncated,
                    block_idx,
                    base_byte * 8 + local_bit,
                ));
            }
            let mut r = crate::bits_local::Reg::at(&win, local_bit + 48);
            let stored_crc = r.bits(&win, 32);
            if stored_crc != combined_crc {
                return Err(mk_err(
                    ErrorKind::StreamCrc {
                        stored: stored_crc,
                        computed: combined_crc,
                    },
                    block_idx,
                    base_byte * 8 + local_bit,
                ));
            }
            let next_byte = (local_bit + 80).div_ceil(8) as usize;
            if next_byte == win.len() && !eof {
                // Refill to check if another concatenated stream follows!
                let drop_b = next_byte;
                win.clear();
                base_byte += drop_b as u64;
                local_bit = 0;
                fill_window(&mut reader, &mut win, &mut tmp, &mut eof, STREAM_WIN_TARGET);
                if win.is_empty() {
                    stream_finished = true;
                    break;
                }
                if let Some(nl) = read_stream_header(&win, 0) {
                    active_level = nl;
                    local_bit = 32;
                    combined_crc = 0;
                    continue;
                } else {
                    return Err(mk_err(
                        ErrorKind::TrailingData,
                        block_idx,
                        base_byte * 8,
                    ));
                }
            }
            if next_byte == win.len() && eof {
                stream_finished = true;
                break;
            }
            if next_byte + 4 > win.len() && !eof {
                let target = win.len() + STREAM_WIN_TARGET;
                fill_window(&mut reader, &mut win, &mut tmp, &mut eof, target);
            }
            if let Some(nl) = read_stream_header(&win, next_byte) {
                active_level = nl;
                local_bit = (next_byte as u64 + 4) * 8;
                combined_crc = 0;
                continue;
            } else {
                return Err(mk_err(
                    ErrorKind::TrailingData,
                    block_idx,
                    base_byte * 8 + (next_byte as u64) * 8,
                ));
            }
        }
        if stream_finished {
            break;
        }

        // Run JumpScout + W workers in parallel over all complete blocks currently in `win`!
        let max_bit_limit = if eof {
            None
        } else {
            // Leave a 64-byte safety guard at the end of a non-EOF window so no complete block
            // is misclassified as truncated.
            Some(((win.len().saturating_sub(64)) as u64) * 8)
        };

        let coord = Coordinator::new(local_bit, active_level, cfg);
        coord.try_scout_some(&win, cfg, t0, max_bit_limit);

        let mut progressed_in_window = false;
        let window_res: Result<(), Error> = std::thread::scope(|s| {
            for _ in 0..cfg.workers {
                s.spawn(|| coord.worker_loop(&win, cfg, kernels, t0, max_bit_limit));
            }

            let res = loop {
                if magic_at(&win, local_bit) == Some(MagicKind::End) {
                    // Let outer loop handle END_MAGIC & possible stream refill cleanly!
                    break Ok(());
                }

                let done = loop {
                    let mut st = coord.mu.lock().unwrap();
                    let cseq = st.consume_seq;
                    if let Some(d) = st.ready.remove(&cseq) {
                        if let Ok((_, _, ref buf)) = d.result {
                            st.ready_bytes = st.ready_bytes.saturating_sub(buf.len());
                        }
                        st.consume_seq += 1;
                        coord.work_cv.notify_all();
                        break Some(d);
                    }
                    if st.scout_done
                        && st.queue.is_empty()
                        && st.inflight_blocks == 0
                        && !st.scouting
                    {
                        break None;
                    }
                    let need_scout =
                        !st.scouting && !st.scout_done && st.queue.is_empty() && st.ready.is_empty();
                    if need_scout {
                        drop(st);
                        coord.try_scout_some(&win, cfg, t0, max_bit_limit);
                        continue;
                    }
                    drop(coord.ready_cv.wait(st).unwrap());
                };

                let Some(done) = done else {
                    // Window's complete blocks exhausted (or EOF error).
                    break Ok(());
                };

                if done.start_bit != local_bit || done.level != active_level {
                    let mut st = coord.mu.lock().unwrap();
                    if let Ok((_, _, buf)) = done.result {
                        Coordinator::return_out_buf(&mut st, buf);
                    }
                    let found_seq = st
                        .ready
                        .iter()
                        .find(|(_, d)| d.start_bit == local_bit && d.level == active_level)
                        .map(|(&k, _)| k);
                    if let Some(target_seq) = found_seq {
                        let drop_keys: Vec<u64> =
                            st.ready.range(..target_seq).map(|(&k, _)| k).collect();
                        for k in drop_keys {
                            if let Some(d) = st.ready.remove(&k) {
                                if let Ok((_, _, buf)) = d.result {
                                    st.ready_bytes = st.ready_bytes.saturating_sub(buf.len());
                                    Coordinator::return_out_buf(&mut st, buf);
                                }
                                telemetry.skipped_false_blocks += 1;
                            }
                        }
                        st.consume_seq = target_seq;
                        telemetry.skipped_false_blocks += 1;
                        continue;
                    }
                    telemetry.rollbacks += 1;
                    st.epoch += 1;
                    st.queue.clear();
                    let old_ready = std::mem::take(&mut st.ready);
                    for (_, d) in old_ready {
                        if let Ok((_, _, buf)) = d.result {
                            Coordinator::return_out_buf(&mut st, buf);
                        }
                    }
                    st.ready_bytes = 0;
                    st.next_seq = st.consume_seq;
                    st.scout_cursor = Some((local_bit, active_level));
                    st.scout_done = false;
                    drop(st);
                    coord.try_scout_some(&win, cfg, t0, max_bit_limit);
                    continue;
                }

                match done.result {
                    Ok((actual_end_bit, block_crc, out_buf)) => {
                        sink(&out_buf);
                        telemetry.blocks_decoded += 1;
                        telemetry.bytes_decoded += out_buf.len() as u64;
                        combined_crc = combined_crc.rotate_left(1) ^ block_crc;
                        local_bit = actual_end_bit;
                        block_idx += 1;
                        progressed_in_window = true;
                        let mut st = coord.mu.lock().unwrap();
                        Coordinator::return_out_buf(&mut st, out_buf);
                        coord.work_cv.notify_all();
                    }
                    Err(k) => {
                        if !eof && k == ErrorKind::Truncated {
                            // Straddling block at window end; refill in outer loop.
                            break Ok(());
                        }
                        telemetry.serial_fallbacks += 1;
                        break Err(mk_err(k, block_idx, base_byte * 8 + local_bit));
                    }
                }
            };

            {
                let mut st = coord.mu.lock().unwrap();
                st.stop = true;
                coord.work_cv.notify_all();
            }
            res
        });

        // Accumulate window telemetry.
        {
            let st = coord.mu.lock().unwrap();
            let sc = coord.scout_mu.lock().unwrap();
            telemetry.scout.blocks_scouted += sc.stats.blocks_scouted;
            telemetry.scout.streams_scouted += sc.stats.streams_scouted;
            telemetry.scout.probe_bytes_scanned += sc.stats.probe_bytes_scanned;
            telemetry.scout.probe_cache_lines += sc.stats.probe_cache_lines;
            telemetry.scout.header_bytes_parsed += sc.stats.header_bytes_parsed;
            telemetry.scout.first_shell_hits += sc.stats.first_shell_hits;
            telemetry.scout.guard_fallbacks += sc.stats.guard_fallbacks;
            telemetry.scout.false_hits_prefiltered += sc.stats.false_hits_prefiltered;
            telemetry.handover_bytes += st.handover_bytes;
            telemetry.runt_batches += st.runt_batches;
            telemetry.runt_blocks_coalesced += st.runt_blocks_coalesced;
            telemetry.scout_ns += st.scout_ns;
            if telemetry.time_to_first_cert_ns == 0 {
                telemetry.time_to_first_cert_ns = st.first_cert_ns;
            }
            telemetry.worker_huff_ns += coord.worker_huff_ns.load(Ordering::Relaxed);
            telemetry.worker_bwt_ns += coord.worker_bwt_ns.load(Ordering::Relaxed);
            telemetry.worker_wait_ns += coord.worker_wait_ns.load(Ordering::Relaxed);
            telemetry.worker_exec_ns += coord.worker_exec_ns.load(Ordering::Relaxed);
            telemetry.worker_delay_ns += coord.worker_delay_ns.load(Ordering::Relaxed);
        }

        window_res?;

        // Compact consumed bytes from the front of `win`.
        let drop_bytes = (local_bit / 8) as usize;
        if drop_bytes > 0 {
            let rem = win.len() - drop_bytes;
            win.copy_within(drop_bytes.., 0);
            win.truncate(rem);
            base_byte += drop_bytes as u64;
            local_bit &= 7;
        }

        if !eof {
            let target = if progressed_in_window {
                STREAM_WIN_TARGET
            } else {
                // Current single block is larger than remaining window; grow window for this block.
                win.len() + STREAM_WIN_TARGET
            };
            fill_window(&mut reader, &mut win, &mut tmp, &mut eof, target);
            continue;
        }

        // At EOF: if any block remains (e.g. final block without a trailing magic hit or malformed),
        // decode serially from `local_bit` using `mibz2::block::read_item_with_scratch` for exact parity!
        if !progressed_in_window {
            let mut br = Bits::at(&win, local_bit);
            let taken = std::mem::take(&mut serial_syms);
            match read_item_with_scratch(&mut br, active_level, taken, &mut serial_scratch) {
                Ok(Item::Block(b)) if !br.overran() => {
                    let end_b = br.bit_pos();
                    match decode_block(&b, kernels, &mut serial_open, &mut serial_out) {
                        Ok(crc) => {
                            sink(&serial_out);
                            telemetry.blocks_decoded += 1;
                            telemetry.bytes_decoded += serial_out.len() as u64;
                            combined_crc = combined_crc.rotate_left(1) ^ crc;
                            local_bit = end_b;
                            block_idx += 1;
                            serial_syms = b.syms;
                        }
                        Err(k) => {
                            return Err(mk_err(k, block_idx, base_byte * 8 + local_bit));
                        }
                    }
                }
                Ok(Item::Block(_)) => {
                    return Err(mk_err(
                        ErrorKind::Truncated,
                        block_idx,
                        base_byte * 8 + local_bit,
                    ));
                }
                Ok(Item::End(_)) => {
                    // Handled at top of loop.
                }
                Err((k, _)) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { k };
                    return Err(mk_err(kind, block_idx, base_byte * 8 + local_bit));
                }
            }
        }
    }

    let (m1_exec, m1_delay, _) = thread_schedstat();
    telemetry.main_exec_ns = m1_exec.saturating_sub(m0_exec);
    telemetry.main_delay_ns = m1_delay.saturating_sub(m0_delay);
    Ok(telemetry)
}
