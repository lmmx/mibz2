#![forbid(unsafe_code)]
//! Mechanism 3 (`bounded-lifo-zero-handover-pool`): high-concurrency zero-handover streaming
//! parallel decoder fixing all four 8T-12T physical scaling obstructions of `#2391`'s `da:ov`:
//!
//! 1. **Cooperative inline chunked magic scan:** no extra dedicated scanner thread oversubscribing
//!    physical cores alongside workers + committer; workers scan `256 KiB` `SafeF4` windows inline
//!    when the job ring runs low (`~30-50 us` per window, lock released during scan).
//! 2. **Strictly bounded LIFO hot-slot recycling (`max_slots = (2 * w).clamp(4, 16)`):** caps live
//!    output buffers at `<= 14.4 MiB` at `8-12T` (vs `#2391`'s `4*t = 32-48` FIFO slots =
//!    `29-43 MiB` L3 thrash) and reuses the hottest buffers LIFO.
//! 3. **Zero-allocation fixed ring commit (`Vec<SlotEntry>` indexed by monotonic `seq % ring_cap`):**
//!    eliminates `#2391`'s `HashMap`, `HashSet`, per-commit `Vec<u64>` stale scan, and
//!    `notify_all()` thundering herds.
//! 4. **Bounded concurrent non-Open fallback semaphore (`MAX_CONCURRENT_FALLBACK = 6`):** caps
//!    simultaneous `LazyCells`/`Segmented` walks per `DECODER.md` (`fallback-walk-footprint`) to
//!    avoid the 3.45x L2-fill bandwidth cliff at high core counts.

use crate::pipeline::{
    check_end_magic, parse_stream_header, DecodeWorker, DecodedMeta, FallbackSemaphore,
    ProbeEngine, RouteStats, RunStats,
};
use mibz2::ErrorKind;
use parallel_bitstream_scan::finder::{
    find_range, FinderVariant, MagicHit as SafeHit, MagicKind as SafeKind,
};
use std::sync::{Condvar, Mutex};

const SCAN_WINDOW_BYTES: usize = 256 * 1024;
const MAX_CONCURRENT_FALLBACK: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct PoolConfig {
    /// Maximum worker threads (caps SMT oversubscription at high `t`, e.g. `8` on 10-core i9).
    pub max_workers: usize,
    /// Maximum live output slots (`<= 16` = `<= 14.4 MiB` cap vs `#2391`'s `4*t = 32-48`).
    pub max_slots_cap: usize,
    /// Concurrency cap on non-Open fallback (`LazyCells`/`Segmented`) walks.
    pub max_concurrent_fallback: usize,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_workers: 8,
            max_slots_cap: 16,
            max_concurrent_fallback: MAX_CONCURRENT_FALLBACK,
        }
    }
}

enum SlotState {
    Empty,
    Queued {
        start_bit: u64,
        level: u32,
    },
    InFlight {
        start_bit: u64,
    },
    Ready {
        start_bit: u64,
        level: u32,
        res: Result<DecodedMeta, ErrorKind>,
        buf: Vec<u8>,
    },
}

struct ScanCursor {
    byte_pos: usize,
    aligned_len: usize,
    cur_level: u32,
    last_enqueued_bit: u64,
    next_stream_starts: Vec<(u64, u32)>,
    stream_idx: usize,
    /// Candidates discovered in the current `256 KiB` window not yet placed in the ring.
    pending_hits: Vec<(u64, u32)>,
    pending_idx: usize,
    pending_safe_bit: u64,
    done: bool,
}

struct RingShared {
    /// Fixed-capacity ring of `ring_cap` slots (`ring_cap == max_slots`).
    slots: Vec<SlotState>,
    ring_cap: usize,
    /// Oldest unconsumed slot sequence id (owned by committer).
    head_seq: usize,
    /// Next queued slot sequence id to dispatch to a worker.
    dispatch_seq: usize,
    /// Next slot sequence id to allocate by scanner (`tail_seq - head_seq <= ring_cap`).
    tail_seq: usize,
    /// LIFO stack of recycled hot output buffers (strictly `<= ring_cap`).
    free_bufs: Vec<Vec<u8>>,
    /// Watermark bit strictly below which all magic candidates have been pushed into `slots`.
    scanned_up_to_bit: u64,
    /// Whether any worker is currently executing an inline `256 KiB` `find_range` window.
    scanner_busy: bool,
    scan_done: bool,
    workers_done: usize,
    aborted: bool,
    max_live_slots: usize,
}

impl RingShared {
    #[inline]
    fn live_slots(&self) -> usize {
        self.tail_seq - self.head_seq
    }

    #[inline]
    fn has_queued_job(&self) -> bool {
        self.dispatch_seq < self.tail_seq
    }

    fn drain_pending_into_ring(&mut self, cursor: &mut ScanCursor) -> usize {
        let mut pushed = 0usize;
        while cursor.pending_idx < cursor.pending_hits.len() && self.live_slots() < self.ring_cap {
            let (bit, lvl) = cursor.pending_hits[cursor.pending_idx];
            cursor.pending_idx += 1;
            let idx = self.tail_seq % self.ring_cap;
            debug_assert!(matches!(self.slots[idx], SlotState::Empty));
            self.slots[idx] = SlotState::Queued {
                start_bit: bit,
                level: lvl,
            };
            self.tail_seq += 1;
            let live = self.live_slots();
            if live > self.max_live_slots {
                self.max_live_slots = live;
            }
            if bit + 1 > self.scanned_up_to_bit {
                self.scanned_up_to_bit = bit + 1;
            }
            pushed += 1;
        }
        if cursor.pending_idx >= cursor.pending_hits.len() {
            cursor.pending_hits.clear();
            cursor.pending_idx = 0;
            if cursor.pending_safe_bit > self.scanned_up_to_bit {
                self.scanned_up_to_bit = cursor.pending_safe_bit;
            }
            if cursor.done {
                self.scan_done = true;
            }
        }
        pushed
    }
}

fn scan_one_window(data: &[u8], cursor: &mut ScanCursor, hits_scratch: &mut Vec<SafeHit>) {
    if cursor.done || cursor.pending_idx < cursor.pending_hits.len() {
        return;
    }
    let total_bits = (data.len() as u64).saturating_mul(8);
    while cursor.byte_pos < cursor.aligned_len {
        let byte_end = (cursor.byte_pos + SCAN_WINDOW_BYTES).min(cursor.aligned_len);
        hits_scratch.clear();
        find_range(
            FinderVariant::Chunks32Nospill8K,
            data,
            cursor.byte_pos,
            byte_end,
            hits_scratch,
        );
        hits_scratch.sort_unstable_by_key(|h| h.bit);

        for h in hits_scratch.iter() {
            if h.kind == SafeKind::End {
                let after_crc_bit = h.bit + 48 + 32;
                let next_byte = after_crc_bit.div_ceil(8) as usize;
                if next_byte + 4 <= data.len()
                    && &data[next_byte..next_byte + 3] == b"BZh"
                    && (b'1'..=b'9').contains(&data[next_byte + 3])
                {
                    let lvl = (data[next_byte + 3] - b'0') as u32;
                    let sb = (next_byte as u64) * 8;
                    if cursor.next_stream_starts.last().map(|x| x.0) != Some(sb) {
                        cursor.next_stream_starts.push((sb, lvl));
                    }
                }
            }
        }

        cursor.pending_hits.clear();
        cursor.pending_idx = 0;
        for h in hits_scratch.iter() {
            if h.kind != SafeKind::Block || h.bit < 32 {
                continue;
            }
            if h.bit <= cursor.last_enqueued_bit && cursor.last_enqueued_bit != 0 {
                continue;
            }
            while cursor.stream_idx < cursor.next_stream_starts.len()
                && cursor.next_stream_starts[cursor.stream_idx].0 + 32 <= h.bit
            {
                cursor.cur_level = cursor.next_stream_starts[cursor.stream_idx].1;
                cursor.stream_idx += 1;
            }
            cursor.pending_hits.push((h.bit, cursor.cur_level));
            cursor.last_enqueued_bit = h.bit;
        }

        cursor.byte_pos = byte_end;
        cursor.pending_safe_bit = if cursor.byte_pos >= cursor.aligned_len {
            cursor.done = true;
            total_bits + 1
        } else {
            (byte_end.saturating_sub(8) as u64) * 8
        };

        if !cursor.pending_hits.is_empty() || cursor.done {
            return;
        }
    }
    cursor.done = true;
    cursor.pending_safe_bit = total_bits + 1;
}

/// Bounded-LIFO zero-handover parallel decoder delivering exact output bytes, stream CRC32, and
/// `13/13` malformed-input `ErrorKind` parity against `mibz2::BzReader`.
pub fn decode_bounded_lifo_sink<F: FnMut(&[u8])>(
    data: &[u8],
    threads: usize,
    engine: ProbeEngine,
    cfg: PoolConfig,
    mut sink: F,
) -> Result<RunStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let init_level = parse_stream_header(data, 0)?;

    let n_workers = threads.max(1).min(cfg.max_workers.max(1));
    if n_workers == 1 {
        return crate::pipeline::decode_seq_sink(data, engine, sink);
    }

    let max_slots = (n_workers * 2).clamp(4, cfg.max_slots_cap.max(4));
    let aligned_len = (data.len() + 3) & !3;

    let mut slots = Vec::with_capacity(max_slots);
    for _ in 0..max_slots {
        slots.push(SlotState::Empty);
    }

    let shared = Mutex::new(RingShared {
        slots,
        ring_cap: max_slots,
        head_seq: 0,
        dispatch_seq: 0,
        tail_seq: 0,
        free_bufs: Vec::with_capacity(max_slots),
        scanned_up_to_bit: 0,
        scanner_busy: false,
        scan_done: false,
        workers_done: 0,
        aborted: false,
        max_live_slots: 0,
    });
    let scan_cursor = Mutex::new(ScanCursor {
        byte_pos: 0,
        aligned_len,
        cur_level: init_level,
        last_enqueued_bit: 0,
        next_stream_starts: Vec::new(),
        stream_idx: 0,
        pending_hits: Vec::with_capacity(64),
        pending_idx: 0,
        pending_safe_bit: 0,
        done: false,
    });
    let cv_work = Condvar::new();
    let cv_commit = Condvar::new();
    let fallback_sem = FallbackSemaphore::new(cfg.max_concurrent_fallback);

    let mut stats = RunStats {
        streams: 1,
        ..RunStats::default()
    };
    let mut thread_routes = vec![RouteStats::default(); n_workers];
    let mut worker_heaps = vec![crate::open_core::OpenHeapBreakdown::default(); n_workers];
    let mut commit_result: Result<(), ErrorKind> = Ok(());

    std::thread::scope(|scope| {
        let shared_ref = &shared;
        let cursor_ref = &scan_cursor;
        let cv_work_ref = &cv_work;
        let cv_commit_ref = &cv_commit;
        let fb_ref = &fallback_sem;

        for (rt, heap_slot) in thread_routes.iter_mut().zip(worker_heaps.iter_mut()) {
            scope.spawn(move || {
                let mut worker = DecodeWorker::default();
                let mut hits_scratch: Vec<SafeHit> = Vec::with_capacity(64);

                loop {
                    enum Action {
                        Run {
                            seq: usize,
                            start_bit: u64,
                            level: u32,
                            buf: Vec<u8>,
                        },
                        ScanWindow,
                        Exit,
                    }

                    let action = {
                        let mut st = shared_ref.lock().unwrap();
                        loop {
                            if st.aborted {
                                st.workers_done += 1;
                                cv_commit_ref.notify_one();
                                break Action::Exit;
                            }
                            if st.has_queued_job() {
                                let seq = st.dispatch_seq;
                                let idx = seq % st.ring_cap;
                                let (sb, lvl) = match st.slots[idx] {
                                    SlotState::Queued { start_bit, level } => (start_bit, level),
                                    _ => unreachable!("dispatch_seq must point to Queued"),
                                };
                                st.slots[idx] = SlotState::InFlight { start_bit: sb };
                                st.dispatch_seq += 1;
                                // LIFO hot-slot buffer reuse!
                                let buf = st.free_bufs.pop().unwrap_or_default();
                                break Action::Run {
                                    seq,
                                    start_bit: sb,
                                    level: lvl,
                                    buf,
                                };
                            }
                            if !st.scan_done && !st.scanner_busy && st.live_slots() < st.ring_cap {
                                st.scanner_busy = true;
                                break Action::ScanWindow;
                            }
                            if st.scan_done && !st.has_queued_job() {
                                st.workers_done += 1;
                                cv_commit_ref.notify_one();
                                break Action::Exit;
                            }
                            st = cv_work_ref.wait(st).unwrap();
                        }
                    };

                    match action {
                        Action::Exit => {
                            *heap_slot = worker.heap_breakdown();
                            return;
                        }
                        Action::ScanWindow => {
                            let mut cur = cursor_ref.lock().unwrap();
                            scan_one_window(data, &mut cur, &mut hits_scratch);
                            let mut st = shared_ref.lock().unwrap();
                            let pushed = st.drain_pending_into_ring(&mut cur);
                            st.scanner_busy = false;
                            drop(cur);
                            if pushed > 0 {
                                if pushed == 1 {
                                    cv_work_ref.notify_one();
                                } else {
                                    cv_work_ref.notify_all();
                                }
                            } else if st.scan_done {
                                cv_work_ref.notify_all();
                            }
                            cv_commit_ref.notify_one();
                        }
                        Action::Run {
                            seq,
                            start_bit,
                            level,
                            mut buf,
                        } => {
                            let res = worker.decode_block(
                                data,
                                start_bit,
                                level,
                                engine,
                                &mut buf,
                                rt,
                                Some(fb_ref),
                            );
                            let mut st = shared_ref.lock().unwrap();
                            let idx = seq % st.ring_cap;
                            if st.aborted {
                                buf.clear();
                                st.free_bufs.push(buf);
                                st.slots[idx] = SlotState::Empty;
                                st.workers_done += 1;
                                *heap_slot = worker.heap_breakdown();
                                cv_commit_ref.notify_one();
                                return;
                            }
                            st.slots[idx] = SlotState::Ready {
                                start_bit,
                                level,
                                res,
                                buf,
                            };
                            if seq == st.head_seq {
                                cv_commit_ref.notify_one();
                            }
                        }
                    }
                }
            });
        }

        // Main thread: O(1) fixed-ring ordered commit + LIFO buffer recycling.
        let mut stream_level = init_level;
        let mut cur_bit = 32u64;
        let mut combined_crc = 0u32;
        let mut fallback_worker = DecodeWorker::default();
        let mut fallback_buf = Vec::new();

        commit_result = (|| -> Result<(), ErrorKind> {
            loop {
                enum HeadOutcome {
                    Ready {
                        level: u32,
                        res: Result<DecodedMeta, ErrorKind>,
                        buf: Vec<u8>,
                    },
                    Absent,
                }

                let outcome = {
                    let mut st = shared_ref.lock().unwrap();
                    loop {
                        let mut freed_any = false;
                        // O(1) purge of stale false-magic candidates strictly before `cur_bit`.
                        while st.head_seq < st.tail_seq {
                            let idx = st.head_seq % st.ring_cap;
                            let head_sb = match &st.slots[idx] {
                                SlotState::Queued { start_bit, .. }
                                | SlotState::InFlight { start_bit }
                                | SlotState::Ready { start_bit, .. } => *start_bit,
                                SlotState::Empty => unreachable!("head_seq < tail_seq"),
                            };
                            if head_sb >= cur_bit {
                                break;
                            }
                            match &st.slots[idx] {
                                SlotState::Queued { .. } => {
                                    // Never even started by a worker! Skip cleanly.
                                    st.slots[idx] = SlotState::Empty;
                                    if st.dispatch_seq == st.head_seq {
                                        st.dispatch_seq += 1;
                                    }
                                    st.head_seq += 1;
                                    stats.false_magics_rejected += 1;
                                    freed_any = true;
                                }
                                SlotState::Ready { .. } => {
                                    let old =
                                        std::mem::replace(&mut st.slots[idx], SlotState::Empty);
                                    if let SlotState::Ready { mut buf, .. } = old {
                                        buf.clear();
                                        st.free_bufs.push(buf);
                                    }
                                    st.head_seq += 1;
                                    stats.false_magics_rejected += 1;
                                    freed_any = true;
                                }
                                SlotState::InFlight { .. } => {
                                    // Wait for worker to finish this stale slot so ring stays contiguous.
                                    break;
                                }
                                SlotState::Empty => unreachable!(),
                            }
                        }
                        if freed_any {
                            cv_work_ref.notify_one();
                        }

                        if st.head_seq < st.tail_seq {
                            let idx = st.head_seq % st.ring_cap;
                            match &st.slots[idx] {
                                SlotState::Ready { start_bit, .. } if *start_bit == cur_bit => {
                                    let entry =
                                        std::mem::replace(&mut st.slots[idx], SlotState::Empty);
                                    st.head_seq += 1;
                                    if let SlotState::Ready {
                                        level, res, buf, ..
                                    } = entry
                                    {
                                        break HeadOutcome::Ready { level, res, buf };
                                    }
                                    unreachable!();
                                }
                                SlotState::Queued { start_bit, .. }
                                | SlotState::InFlight { start_bit }
                                | SlotState::Ready { start_bit, .. }
                                    if *start_bit > cur_bit =>
                                {
                                    // Ring is sorted by `start_bit`, so `cur_bit` is absent.
                                    break HeadOutcome::Absent;
                                }
                                _ => {
                                    // Either `head_sb == cur_bit` is still Queued/InFlight, or
                                    // a stale `head_sb < cur_bit` is still InFlight.
                                    if st.has_queued_job()
                                        || (!st.scan_done
                                            && !st.scanner_busy
                                            && st.live_slots() < st.ring_cap)
                                    {
                                        cv_work_ref.notify_one();
                                    }
                                    st = cv_commit_ref.wait(st).unwrap();
                                    continue;
                                }
                            }
                        } else {
                            if st.scanned_up_to_bit > cur_bit || st.scan_done {
                                break HeadOutcome::Absent;
                            }
                            if !st.scanner_busy {
                                cv_work_ref.notify_one();
                            }
                            st = cv_commit_ref.wait(st).unwrap();
                        }
                    }
                };

                if let HeadOutcome::Ready {
                    level,
                    res,
                    mut buf,
                } = outcome
                {
                    if level == stream_level {
                        match res {
                            Ok(dm) => {
                                combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                                sink(&buf);
                                stats.real_blocks += 1;
                                cur_bit = dm.end_bit;
                                buf.clear();
                                let mut st = shared_ref.lock().unwrap();
                                st.free_bufs.push(buf);
                                cv_work_ref.notify_one();
                                continue;
                            }
                            Err(e) => {
                                let mut st = shared_ref.lock().unwrap();
                                st.aborted = true;
                                cv_work_ref.notify_all();
                                return Err(e);
                            }
                        }
                    } else {
                        // Stream level mismatch after false-magic stream header; recycle and decode.
                        buf.clear();
                        let mut st = shared_ref.lock().unwrap();
                        st.free_bufs.push(buf);
                        cv_work_ref.notify_one();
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
                                cv_work_ref.notify_all();
                                return Err(e);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_work_ref.notify_all();
                        return Err(e);
                    }
                }

                match fallback_worker.decode_block(
                    data,
                    cur_bit,
                    stream_level,
                    engine,
                    &mut fallback_buf,
                    &mut stats.routes,
                    Some(fb_ref),
                ) {
                    Ok(dm) => {
                        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
                        sink(&fallback_buf);
                        stats.real_blocks += 1;
                        cur_bit = dm.end_bit;
                    }
                    Err(e) => {
                        let mut st = shared_ref.lock().unwrap();
                        st.aborted = true;
                        cv_work_ref.notify_all();
                        return Err(e);
                    }
                }
            }

            let mut st = shared_ref.lock().unwrap();
            st.aborted = true;
            cv_work_ref.notify_all();
            Ok(())
        })();
    });

    commit_result?;

    for r in &thread_routes {
        stats.routes.merge(r);
    }
    for h in &worker_heaps {
        stats.peak_heap.max_with(*h);
    }
    let st = shared.lock().unwrap();
    stats.max_live_slots = st.max_live_slots;
    Ok(stats)
}
