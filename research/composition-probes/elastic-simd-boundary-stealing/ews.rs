//! Elastic Dual-Tier Output-Cap Work-Stealing (`EWS`) decoder and streaming sliding-window reader.
//!
//! Compares paid architectures with zero dedicated scanner thread:
//! - `P_tight`: exact-shift AVX2 `D4` discovery + header pre-filter + tight L3 output window
//!   (`out_window = W + 2`) + `SymU8` local scan-to-invert (NO opportunistic stealing).
//! - `EWS_u8`: same tight L3 output window (`out_window = W + 2`), EXCEPT when `out_window` fills
//!   (head-of-line slow block at `base`), workers opportunistically steal upcoming entropy scans
//!   into compact `SymU8` work certificates (~58 KiB vs 900 KiB output buffer) up to `scan_ahead`.
//! - `EWS_stream`: `EWS_u8` over a bounded `impl Read` sliding compressed epoch window (4 MiB
//!   epochs; never requires the entire compressed input in memory).
//!
//! Every mode reconciles the exact bit-chain (`BZh[1-9]` -> `BLOCK_MAGIC` -> `end_bit` -> ... ->
//! `END_MAGIC` + combined CRC) and falls back cleanly to production `decode_parallel` on any
//! malformed/unaccepted input, preserving 100% byte and error-kind parity.

use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::discovery::{
    find_d0_pooled, find_d4_avx2_shift3, find_d4_parallel, header_level, header_plausible, read48,
};
use crate::sym_u8::{decode_owned_u8, read_item_u8_with_scratch, ItemU8, SymbolsU8};
use crate::{bwt, Error, Kernels, Scratch};

/// Read `/proc/thread-self/schedstat` -> `(run_ns, wait_ns)`.
pub fn thread_schedstat() -> (u64, u64) {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

#[derive(Clone, Copy, Debug)]
pub struct EwsConfig {
    pub workers: usize,
    pub out_window: usize,
    pub scan_ahead: usize,
    pub enable_stealing: bool,
    pub use_d4_simd: bool,
    pub use_header_filter: bool,
    /// For `EWS_stream`: compressed epoch size in bytes (e.g. 4 MiB).
    pub stream_epoch_bytes: usize,
}

impl EwsConfig {
    pub fn p_tight(workers: usize) -> Self {
        let w = workers.max(1);
        Self {
            workers: w,
            out_window: w + 2,
            scan_ahead: 0,
            enable_stealing: false,
            use_d4_simd: true,
            use_header_filter: true,
            stream_epoch_bytes: 4 * 1024 * 1024,
        }
    }

    pub fn ews_u8(workers: usize) -> Self {
        let w = workers.max(1);
        Self {
            workers: w,
            out_window: w + 2,
            scan_ahead: (2 * w).max(4),
            enable_stealing: true,
            use_d4_simd: true,
            use_header_filter: true,
            stream_epoch_bytes: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EwsStats {
    pub discovery_ns: u64,
    pub candidates_found: u64,
    pub candidates_filtered: u64,
    pub blocks_delivered: u64,
    pub false_magics_skipped: u64,
    pub fused_local_blocks: u64,
    pub stolen_scans: u64,
    pub stolen_scans_consumed: u64,
    pub stolen_scans_wasted: u64,
    pub hol_stalls: u64,
    pub peak_live_out_bufs: usize,
    pub peak_live_out_bytes: usize,
    pub peak_live_sym_pkts: usize,
    pub peak_live_sym_bytes: usize,
    pub worker_run_ns: u64,
    pub worker_wait_ns: u64,
    pub worker_scan_ns: u64,
    pub worker_invert_ns: u64,
    pub caller_run_ns: u64,
    pub caller_wait_ns: u64,
    pub fallback: bool,
    pub epochs: u64,
}

struct DoneBlock {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

enum Slot {
    Pending,
    Inverting,
    Scanning,
    Scanned {
        end: u64,
        level: u32,
        syms: SymbolsU8,
    },
    Invalid,
    Done(DoneBlock),
}

struct SharedState {
    slots: Vec<Slot>,
    base: usize,
    live_out_bufs: usize,
    live_out_bytes: usize,
    live_sym_pkts: usize,
    live_sym_bytes: usize,
    free_out: Vec<Vec<u8>>,
    free_u8: Vec<Vec<u8>>,
    free_p256: Vec<Vec<u32>>,
    stats: EwsStats,
}

struct Engine<'a> {
    data: &'a [u8],
    cands: &'a [u64],
    levels: &'a [u32],
    cfg: EwsConfig,
    stop: AtomicBool,
    state: Mutex<SharedState>,
    cv: Condvar,
}

enum WorkItem {
    /// Already pre-scanned `SymU8` certificate ready for immediate BWT inversion.
    InvertPreScanned {
        idx: usize,
        end: u64,
        level: u32,
        syms: SymbolsU8,
        out_buf: Option<Vec<u8>>,
    },
    /// Zero-channel local fused scan-to-invert inside `out_window`.
    FusedLocal {
        idx: usize,
        out_buf: Option<Vec<u8>>,
    },
    /// Opportunistic entropy-only steal outside `out_window`.
    StealScan {
        idx: usize,
        syms_buf: Vec<u8>,
        p256_buf: Vec<u32>,
    },
}

impl Engine<'_> {
    fn acquire_work(&self, local_u8: &mut Vec<u8>, local_p256: &mut Vec<u32>) -> Option<WorkItem> {
        let mut st = self.state.lock().unwrap();
        let n = self.cands.len();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            let base = st.base;
            if base >= n {
                return None;
            }
            let out_end = (base + self.cfg.out_window).min(n);

            // Priority 1a: Invert any already pre-scanned `SymU8` inside `out_window` (lowest index first).
            let mut chosen_scanned = None;
            for i in base..out_end {
                if matches!(st.slots[i], Slot::Scanned { .. }) {
                    chosen_scanned = Some(i);
                    break;
                }
            }
            if let Some(i) = chosen_scanned {
                let prev = std::mem::replace(&mut st.slots[i], Slot::Inverting);
                if let Slot::Scanned { end, level, syms } = prev {
                    st.live_sym_pkts = st.live_sym_pkts.saturating_sub(1);
                    st.live_sym_bytes = st.live_sym_bytes.saturating_sub(syms.byte_len());
                    st.stats.stolen_scans_consumed += 1;
                    let out_buf = st.free_out.pop();
                    return Some(WorkItem::InvertPreScanned {
                        idx: i,
                        end,
                        level,
                        syms,
                        out_buf,
                    });
                }
            }

            // Priority 1b: Local zero-channel fused scan+invert for lowest `Pending` inside `out_window`.
            let mut chosen_pending = None;
            for i in base..out_end {
                if matches!(st.slots[i], Slot::Pending) {
                    chosen_pending = Some(i);
                    break;
                }
            }
            if let Some(i) = chosen_pending {
                st.slots[i] = Slot::Inverting;
                st.stats.fused_local_blocks += 1;
                let out_buf = st.free_out.pop();
                return Some(WorkItem::FusedLocal { idx: i, out_buf });
            }

            // Priority 2: Output window is full! Opportunistically steal an entropy scan ahead.
            if self.cfg.enable_stealing && self.cfg.scan_ahead > 0 && out_end < n {
                let scan_end = (out_end + self.cfg.scan_ahead).min(n);
                let mut chosen_steal = None;
                for j in out_end..scan_end {
                    if matches!(st.slots[j], Slot::Pending) {
                        chosen_steal = Some(j);
                        break;
                    }
                }
                if let Some(j) = chosen_steal {
                    st.slots[j] = Slot::Scanning;
                    st.stats.stolen_scans += 1;
                    let syms_buf = st.free_u8.pop().unwrap_or_else(|| std::mem::take(local_u8));
                    let p256_buf = st
                        .free_p256
                        .pop()
                        .unwrap_or_else(|| std::mem::take(local_p256));
                    return Some(WorkItem::StealScan {
                        idx: j,
                        syms_buf,
                        p256_buf,
                    });
                }
            }

            // Check if any work remains at all (`Pending` or `Scanned` anywhere >= base).
            let any_left = (base..n)
                .any(|k| matches!(st.slots[k], Slot::Pending | Slot::Scanned { .. }));
            if !any_left {
                // If everything remaining is either `Inverting`, `Scanning`, `Done`, or `Invalid`:
                // check if any `Scanning` could turn into `Scanned` for us later.
                let any_scanning = (base..n).any(|k| matches!(st.slots[k], Slot::Scanning));
                if !any_scanning {
                    return None;
                }
            }

            // Head-of-line stall: output window full (and steal window full or disabled).
            st.stats.hol_stalls += 1;
            st = self.cv.wait(st).unwrap();
        }
    }

    fn worker(&self, k: Kernels) {
        let (r0, w0) = thread_schedstat();
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut local_u8 = Vec::<u8>::new();
        let mut local_p256 = Vec::<u32>::new();
        let mut u16_scratch = Vec::<u16>::new();
        let mut scan_ns = 0u64;
        let mut invert_ns = 0u64;

        while let Some(item) = self.acquire_work(&mut local_u8, &mut local_p256) {
            match item {
                WorkItem::InvertPreScanned {
                    idx,
                    end,
                    level,
                    syms,
                    out_buf,
                } => {
                    let crc = syms.crc;
                    let t0 = Instant::now();
                    let res = catch_unwind(AssertUnwindSafe(|| {
                        decode_owned_u8(syms, k, &mut scratch, &mut u16_scratch, out_buf)
                    }));
                    invert_ns += t0.elapsed().as_nanos() as u64;
                    let (done, ret_u8, ret_p256) = match res {
                        Ok(Ok((bytes, u8b, p256))) => (
                            Some(DoneBlock {
                                end,
                                level,
                                bytes,
                                crc,
                            }),
                            Some(u8b),
                            Some(p256),
                        ),
                        Ok(Err((_, u8b, p256))) => (None, Some(u8b), Some(p256)),
                        Err(_) => {
                            scratch = Scratch::default();
                            (None, None, None)
                        }
                    };
                    self.finish_invert(idx, done, ret_u8, ret_p256);
                }
                WorkItem::FusedLocal { idx, out_buf } => {
                    let bit = self.cands[idx];
                    let level = self.levels[idx];
                    let t0 = Instant::now();
                    let scan_res = catch_unwind(AssertUnwindSafe(|| {
                        let mut br = Bits::at(self.data, bit);
                        let it = read_item_u8_with_scratch(
                            &mut br,
                            level,
                            std::mem::take(&mut local_u8),
                            std::mem::take(&mut local_p256),
                            &mut scan,
                        );
                        let overran = br.overran();
                        let end = br.bit_pos();
                        (it, overran, end)
                    }));
                    let t1 = Instant::now();
                    scan_ns += (t1 - t0).as_nanos() as u64;

                    let done = match scan_res {
                        Ok((Ok(ItemU8::Block(b)), false, end)) => {
                            let crc = b.crc;
                            let inv_res = catch_unwind(AssertUnwindSafe(|| {
                                decode_owned_u8(b, k, &mut scratch, &mut u16_scratch, out_buf)
                            }));
                            invert_ns += t1.elapsed().as_nanos() as u64;
                            match inv_res {
                                Ok(Ok((bytes, u8b, p256))) => {
                                    local_u8 = u8b;
                                    local_p256 = p256;
                                    Some(DoneBlock {
                                        end,
                                        level,
                                        bytes,
                                        crc,
                                    })
                                }
                                Ok(Err((_, u8b, p256))) => {
                                    local_u8 = u8b;
                                    local_p256 = p256;
                                    None
                                }
                                Err(_) => {
                                    scratch = Scratch::default();
                                    None
                                }
                            }
                        }
                        Ok((Ok(ItemU8::Block(b)), true, _)) => {
                            local_u8 = b.syms;
                            local_p256 = b.patches_256;
                            None
                        }
                        Ok((Err((_, u8b, p256)), _, _)) => {
                            local_u8 = u8b;
                            local_p256 = p256;
                            None
                        }
                        Ok((Ok(ItemU8::End(_)), _, _)) => None,
                        Err(_) => {
                            scan = ScanScratch::default();
                            None
                        }
                    };
                    self.finish_invert(idx, done, None, None);
                }
                WorkItem::StealScan {
                    idx,
                    syms_buf,
                    p256_buf,
                } => {
                    let bit = self.cands[idx];
                    let level = self.levels[idx];
                    let t0 = Instant::now();
                    let scan_res = catch_unwind(AssertUnwindSafe(|| {
                        let mut br = Bits::at(self.data, bit);
                        let it = read_item_u8_with_scratch(
                            &mut br,
                            level,
                            syms_buf,
                            p256_buf,
                            &mut scan,
                        );
                        let overran = br.overran();
                        let end = br.bit_pos();
                        (it, overran, end)
                    }));
                    scan_ns += t0.elapsed().as_nanos() as u64;

                    let mut st = self.state.lock().unwrap();
                    match scan_res {
                        Ok((Ok(ItemU8::Block(b)), false, end)) => {
                            if idx >= st.base {
                                let blen = b.byte_len();
                                st.slots[idx] = Slot::Scanned {
                                    end,
                                    level,
                                    syms: b,
                                };
                                st.live_sym_pkts += 1;
                                st.live_sym_bytes += blen;
                                st.stats.peak_live_sym_pkts =
                                    st.stats.peak_live_sym_pkts.max(st.live_sym_pkts);
                                st.stats.peak_live_sym_bytes =
                                    st.stats.peak_live_sym_bytes.max(st.live_sym_bytes);
                            } else {
                                st.stats.stolen_scans_wasted += 1;
                                Self::recycle_u8(&mut st, self.cfg.scan_ahead + 2, b.syms, b.patches_256);
                            }
                        }
                        Ok((Ok(ItemU8::Block(b)), true, _)) => {
                            st.slots[idx] = Slot::Invalid;
                            Self::recycle_u8(&mut st, self.cfg.scan_ahead + 2, b.syms, b.patches_256);
                        }
                        Ok((Err((_, u8b, p256)), _, _)) => {
                            st.slots[idx] = Slot::Invalid;
                            Self::recycle_u8(&mut st, self.cfg.scan_ahead + 2, u8b, p256);
                        }
                        Ok((Ok(ItemU8::End(_)), _, _)) => {
                            st.slots[idx] = Slot::Invalid;
                        }
                        Err(_) => {
                            scan = ScanScratch::default();
                            st.slots[idx] = Slot::Invalid;
                        }
                    }
                    drop(st);
                    self.cv.notify_all();
                }
            }
        }

        let (r1, w1) = thread_schedstat();
        let mut st = self.state.lock().unwrap();
        st.stats.worker_run_ns += r1.saturating_sub(r0);
        st.stats.worker_wait_ns += w1.saturating_sub(w0);
        st.stats.worker_scan_ns += scan_ns;
        st.stats.worker_invert_ns += invert_ns;
    }

    fn finish_invert(
        &self,
        idx: usize,
        done: Option<DoneBlock>,
        ret_u8: Option<Vec<u8>>,
        ret_p256: Option<Vec<u32>>,
    ) {
        let mut st = self.state.lock().unwrap();
        if let (Some(u8b), Some(p256)) = (ret_u8, ret_p256) {
            Self::recycle_u8(&mut st, self.cfg.scan_ahead + 2, u8b, p256);
        }
        if idx >= st.base {
            match done {
                Some(d) => {
                    let blen = d.bytes.len();
                    st.slots[idx] = Slot::Done(d);
                    st.live_out_bufs += 1;
                    st.live_out_bytes += blen;
                    st.stats.peak_live_out_bufs =
                        st.stats.peak_live_out_bufs.max(st.live_out_bufs);
                    st.stats.peak_live_out_bytes =
                        st.stats.peak_live_out_bytes.max(st.live_out_bytes);
                }
                None => {
                    st.slots[idx] = Slot::Invalid;
                }
            }
        } else if let Some(d) = done {
            Self::recycle_out(&mut st, self.cfg.out_window, d.bytes);
        }
        drop(st);
        self.cv.notify_all();
    }

    fn recycle_out(st: &mut SharedState, cap: usize, v: Vec<u8>) {
        if st.free_out.len() < cap {
            st.free_out.push(v);
        }
    }

    fn recycle_u8(st: &mut SharedState, cap: usize, u8b: Vec<u8>, p256: Vec<u32>) {
        if st.free_u8.len() < cap {
            st.free_u8.push(u8b);
            st.free_p256.push(p256);
        }
    }

    fn take(&self, i: usize) -> Option<DoneBlock> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            for j in st.base..i {
                match std::mem::replace(&mut st.slots[j], Slot::Invalid) {
                    Slot::Done(d) => {
                        st.live_out_bufs = st.live_out_bufs.saturating_sub(1);
                        st.live_out_bytes = st.live_out_bytes.saturating_sub(d.bytes.len());
                        Self::recycle_out(&mut st, self.cfg.out_window, d.bytes);
                        st.stats.false_magics_skipped += 1;
                    }
                    Slot::Scanned { syms, .. } => {
                        st.live_sym_pkts = st.live_sym_pkts.saturating_sub(1);
                        st.live_sym_bytes = st.live_sym_bytes.saturating_sub(syms.byte_len());
                        st.stats.stolen_scans_wasted += 1;
                        Self::recycle_u8(&mut st, self.cfg.scan_ahead + 2, syms.syms, syms.patches_256);
                        st.stats.false_magics_skipped += 1;
                    }
                    Slot::Pending | Slot::Invalid | Slot::Inverting | Slot::Scanning => {
                        st.stats.false_magics_skipped += 1;
                    }
                }
            }
            st.base = i;
            self.cv.notify_all();
        }
        loop {
            match &st.slots[i] {
                Slot::Done(_) => {
                    let Slot::Done(d) = std::mem::replace(&mut st.slots[i], Slot::Invalid) else {
                        unreachable!()
                    };
                    st.live_out_bufs = st.live_out_bufs.saturating_sub(1);
                    st.live_out_bytes = st.live_out_bytes.saturating_sub(d.bytes.len());
                    st.base = i + 1;
                    st.stats.blocks_delivered += 1;
                    self.cv.notify_all();
                    return Some(d);
                }
                Slot::Invalid => {
                    st.base = i + 1;
                    self.cv.notify_all();
                    return None;
                }
                Slot::Pending | Slot::Inverting | Slot::Scanning | Slot::Scanned { .. } => {
                    st = self.cv.wait(st).unwrap();
                }
            }
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        Self::recycle_out(&mut st, self.cfg.out_window, v);
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.cv.notify_all();
    }
}

struct Fallback;

fn chain_slice(data: &[u8], eng: &Engine, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let len_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    let mut first = true;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            return Ok(());
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(Fallback),
        };
        first = false;
        bit += 32;
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits {
                        return Err(Fallback);
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return Err(Fallback),
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Ok(i) = eng.cands.binary_search(&bit) else {
                        return Err(Fallback);
                    };
                    let Some(done) = eng.take(i) else {
                        return Err(Fallback);
                    };
                    if done.level != level {
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ done.crc;
                    sink(&done.bytes);
                    bit = done.end;
                    eng.give_back(done.bytes);
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// Whole-slice `EWS_u8` / `P_tight` decode with full exact bit-chain reconciliation and
/// production `decode_parallel` fallback on any error/malformed input.
pub fn decode_ews_slice(
    data: &[u8],
    cfg: EwsConfig,
    fallback_threads: usize,
    extra_false_cands: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<EwsStats, Error> {
    let (cr0, cw0) = thread_schedstat();
    let t_disc = Instant::now();
    let mut raw_cands = if cfg.use_d4_simd {
        find_d4_parallel(data, cfg.workers)
    } else {
        let mut v = Vec::new();
        find_d0_pooled(data, &mut v);
        v
    };
    if !extra_false_cands.is_empty() {
        raw_cands.extend_from_slice(extra_false_cands);
        raw_cands.sort_unstable();
        raw_cands.dedup();
    }
    let candidates_found = raw_cands.len() as u64;

    // Assign speculative stream level and apply zero-alloc header pre-filter.
    let mut cands = Vec::with_capacity(raw_cands.len());
    let mut levels = Vec::with_capacity(raw_cands.len());
    let mut last_level = None;
    let mut filtered = 0u64;
    for c in raw_cands {
        if let Some(l) = header_level(data, c) {
            last_level = Some(l);
        }
        let lvl = last_level.unwrap_or(9);
        if cfg.use_header_filter && !header_plausible(data, c, lvl) {
            filtered += 1;
            continue;
        }
        cands.push(c);
        levels.push(lvl);
    }
    let discovery_ns = t_disc.elapsed().as_nanos() as u64;

    let eng = Engine {
        data,
        cands: &cands,
        levels: &levels,
        cfg,
        stop: AtomicBool::new(false),
        state: Mutex::new(SharedState {
            slots: (0..cands.len()).map(|_| Slot::Pending).collect(),
            base: 0,
            live_out_bufs: 0,
            live_out_bytes: 0,
            live_sym_pkts: 0,
            live_sym_bytes: 0,
            free_out: Vec::new(),
            free_u8: Vec::new(),
            free_p256: Vec::new(),
            stats: EwsStats {
                discovery_ns,
                candidates_found,
                candidates_filtered: filtered,
                epochs: 1,
                ..EwsStats::default()
            },
        }),
        cv: Condvar::new(),
    };

    let k = Kernels::detect();
    let mut delivered = 0usize;
    let eng_ref = &eng;
    let res = std::thread::scope(|s| {
        for _ in 0..cfg.workers {
            s.spawn(move || eng_ref.worker(k));
        }
        struct Halt<'e, 'a>(&'e Engine<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&eng);
        chain_slice(data, &eng, |b| {
            delivered += b.len();
            sink(b);
        })
    });

    let (cr1, cw1) = thread_schedstat();
    let mut stats = eng.state.lock().unwrap().stats.clone();
    stats.caller_run_ns = cr1.saturating_sub(cr0);
    stats.caller_wait_ns = cw1.saturating_sub(cw0);

    match res {
        Ok(()) => Ok(stats),
        Err(Fallback) => {
            stats.fallback = true;
            let out = crate::decode_parallel(data, fallback_threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(stats)
        }
    }
}

/// Bounded streaming `impl Read` sliding-window `EWS_stream` decoder.
///
/// Reads compressed input in bounded `stream_epoch_bytes` epochs (default 4 MiB, retiring
/// consumed bytes every epoch so live compressed input never exceeds ~4 MiB + 1 partial block),
/// runs exact-shift AVX2 `D4` discovery + `EWS_u8` elastic worker pool per epoch, and preserves
/// 100% exact bit-chain continuity and malformed-input parity across arbitrary stream boundaries.
pub fn decode_ews_stream<R: Read>(
    mut reader: R,
    cfg: EwsConfig,
    fallback_threads: usize,
    mut sink: impl FnMut(&[u8]),
) -> Result<EwsStats, Error> {
    let (cr0, cw0) = thread_schedstat();
    let epoch_target = cfg.stream_epoch_bytes.max(1024 * 1024);
    let mut buf = Vec::<u8>::with_capacity(epoch_target + 65536);
    let mut eof = false;

    // Stream-level state persisted across epochs
    let mut in_stream = false;
    let mut first_stream = true;
    let mut cur_level = 9u32;
    let mut cur_combined = 0u32;
    let mut cur_bit = 0u64; // relative to `buf[0]`

    let mut total_stats = EwsStats::default();
    let k = Kernels::detect();

    // Helper to fill `buf` up to `target_len` from `reader`
    let fill_to = |reader: &mut R, buf: &mut Vec<u8>, target: usize, eof: &mut bool| -> Result<(), Error> {
        let mut tmp = [0u8; 65536];
        while !*eof && buf.len() < target {
            let want = (target - buf.len()).min(tmp.len());
            match reader.read(&mut tmp[..want]) {
                Ok(0) => *eof = true,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(Error::new(crate::ErrorKind::Io(e.kind(), e.to_string()))),
            }
        }
        Ok(())
    };

    // On fallback (malformed stream), read remainder and diagnose exact production error on the unconsumed tail.
    let delivered_any_err = |buf: &mut Vec<u8>, reader: &mut R, cur_bit: u64, in_stream: bool, level: u32, combined: u32, first_stream_flag: bool, sink: &mut dyn FnMut(&[u8])| -> Result<(), Error> {
        let mut rest = Vec::new();
        let _ = reader.read_to_end(&mut rest);
        buf.extend_from_slice(&rest);
        if !in_stream && cur_bit == 0 && first_stream_flag {
            let _ = crate::decode_parallel(buf, fallback_threads)?;
            return Ok(());
        }
        // Validate from exact stream state using production `block::read_item` + `decode_owned`.
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms = Vec::new();
        let mut bit = cur_bit;
        let mut in_s = in_stream;
        let mut lvl = level;
        let mut comb = combined;
        let len_bits = (buf.len() as u64) * 8;
        loop {
            if !in_s {
                let at = (bit / 8) as usize;
                if at == buf.len() {
                    return Ok(());
                }
                match buf.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        lvl = (l - b'0') as u32;
                        bit = ((at + 4) as u64) * 8;
                        comb = 0;
                        in_s = true;
                    }
                    _ => {
                        return Err(Error::new(crate::ErrorKind::TrailingData));
                    }
                }
            }
            let mut br = Bits::at(buf, bit);
            match block::read_item_with_scratch(&mut br, lvl, std::mem::take(&mut syms), &mut scan) {
                Ok(Item::End(stored)) => {
                    if br.overran() || br.bit_pos() > len_bits {
                        return Err(Error::new(crate::ErrorKind::Truncated));
                    }
                    if stored != comb {
                        return Err(Error::new(crate::ErrorKind::StreamCrc {
                            stored,
                            computed: comb,
                        }));
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    in_s = false;
                }
                Ok(Item::Block(mut b)) => {
                    if br.overran() || br.bit_pos() > len_bits {
                        return Err(Error::new(crate::ErrorKind::Truncated));
                    }
                    let end = br.bit_pos();
                    let crc = b.crc;
                    let bytes = crate::decode_owned(&mut b, k, &mut scratch, |n, s| {
                        syms = s;
                        Vec::with_capacity(n)
                    })
                    .map_err(Error::new)?;
                    if syms.capacity() == 0 {
                        syms = std::mem::take(&mut b.syms);
                    }
                    comb = comb.rotate_left(1) ^ crc;
                    sink(&bytes);
                    bit = end;
                }
                Err((ek, s)) => {
                    syms = s;
                    if br.overran() {
                        return Err(Error::new(crate::ErrorKind::Truncated));
                    }
                    return Err(Error::new(ek));
                }
            }
        }
    };

    loop {
        fill_to(&mut reader, &mut buf, epoch_target, &mut eof)?;
        if buf.is_empty() && first_stream {
            total_stats.fallback = true;
            return Err(Error::new(crate::ErrorKind::Empty));
        }

        // Discover candidates in current epoch buffer using `D4`.
        let t_disc = Instant::now();
        let raw_cands = if cfg.use_d4_simd {
            let mut v = Vec::new();
            find_d4_avx2_shift3(&buf, &mut v);
            v
        } else {
            let mut v = Vec::new();
            find_d0_pooled(&buf, &mut v);
            v
        };
        let mut cands = Vec::with_capacity(raw_cands.len());
        let mut levels = Vec::with_capacity(raw_cands.len());
        let mut last_lvl = cur_level;
        let mut filtered = 0u64;
        for c in raw_cands {
            if c < cur_bit {
                continue;
            }
            if let Some(l) = header_level(&buf, c) {
                last_lvl = l;
            }
            if cfg.use_header_filter && !header_plausible(&buf, c, last_lvl) {
                filtered += 1;
                continue;
            }
            cands.push(c);
            levels.push(last_lvl);
        }
        let disc_ns = t_disc.elapsed().as_nanos() as u64;
        total_stats.discovery_ns += disc_ns;
        total_stats.candidates_found += cands.len() as u64 + filtered;
        total_stats.candidates_filtered += filtered;
        total_stats.epochs += 1;

        let eng = Engine {
            data: &buf,
            cands: &cands,
            levels: &levels,
            cfg,
            stop: AtomicBool::new(false),
            state: Mutex::new(SharedState {
                slots: (0..cands.len()).map(|_| Slot::Pending).collect(),
                base: 0,
                live_out_bufs: 0,
                live_out_bytes: 0,
                live_sym_pkts: 0,
                live_sym_bytes: 0,
                free_out: Vec::new(),
                free_u8: Vec::new(),
                free_p256: Vec::new(),
                stats: EwsStats::default(),
            }),
            cv: Condvar::new(),
        };

        enum EpochOutcome {
            DoneStream,
            NeedMoreBytes,
            NeedFallback,
        }

        let eng_ref = &eng;
        let outcome = std::thread::scope(|s| {
            for _ in 0..cfg.workers {
                s.spawn(move || eng_ref.worker(k));
            }
            struct Halt<'e, 'a>(&'e Engine<'a>);
            impl Drop for Halt<'_, '_> {
                fn drop(&mut self) {
                    self.0.halt();
                }
            }
            let _halt = Halt(&eng);

            let len_bits = (buf.len() as u64) * 8;
            loop {
                if !in_stream {
                    let at = (cur_bit / 8) as usize;
                    if at == buf.len() {
                        if eof && !first_stream {
                            return EpochOutcome::DoneStream;
                        }
                        if !eof {
                            return EpochOutcome::NeedMoreBytes;
                        }
                        return EpochOutcome::NeedFallback;
                    }
                    if !eof && at + 4 > buf.len() {
                        return EpochOutcome::NeedMoreBytes;
                    }
                    match buf.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            cur_level = (l - b'0') as u32;
                            cur_bit = ((at + 4) as u64) * 8;
                            cur_combined = 0;
                            in_stream = true;
                            first_stream = false;
                        }
                        _ => return EpochOutcome::NeedFallback,
                    }
                }

                // Inside a stream: need at least 48 bits to inspect magic.
                if !eof && cur_bit + 80 > len_bits {
                    return EpochOutcome::NeedMoreBytes;
                }
                match read48(&buf, cur_bit) {
                    Some(END_MAGIC) => {
                        let mut br = Bits::at(&buf, cur_bit);
                        let item = block::read_item(&mut br, cur_level, Vec::new());
                        if br.overran() || br.bit_pos() > len_bits {
                            return if !eof {
                                EpochOutcome::NeedMoreBytes
                            } else {
                                EpochOutcome::NeedFallback
                            };
                        }
                        match item {
                            Ok(Item::End(stored)) if stored == cur_combined => {
                                cur_bit = br.bit_pos().div_ceil(8) * 8;
                                in_stream = false;
                            }
                            _ => return EpochOutcome::NeedFallback,
                        }
                    }
                    Some(BLOCK_MAGIC) => {
                        let Ok(i) = eng.cands.binary_search(&cur_bit) else {
                            return if !eof {
                                EpochOutcome::NeedMoreBytes
                            } else {
                                EpochOutcome::NeedFallback
                            };
                        };
                        let Some(done) = eng.take(i) else {
                            // If not EOF, this block likely ran past the epoch buffer end!
                            return if !eof {
                                EpochOutcome::NeedMoreBytes
                            } else {
                                EpochOutcome::NeedFallback
                            };
                        };
                        if done.level != cur_level {
                            return EpochOutcome::NeedFallback;
                        }
                        cur_combined = cur_combined.rotate_left(1) ^ done.crc;
                        sink(&done.bytes);
                        cur_bit = done.end;
                        eng.give_back(done.bytes);
                    }
                    _ => return EpochOutcome::NeedFallback,
                }
            }
        });

        let st = eng.state.lock().unwrap().stats.clone();
        total_stats.blocks_delivered += st.blocks_delivered;
        total_stats.false_magics_skipped += st.false_magics_skipped;
        total_stats.fused_local_blocks += st.fused_local_blocks;
        total_stats.stolen_scans += st.stolen_scans;
        total_stats.stolen_scans_consumed += st.stolen_scans_consumed;
        total_stats.stolen_scans_wasted += st.stolen_scans_wasted;
        total_stats.hol_stalls += st.hol_stalls;
        total_stats.peak_live_out_bufs = total_stats.peak_live_out_bufs.max(st.peak_live_out_bufs);
        total_stats.peak_live_out_bytes =
            total_stats.peak_live_out_bytes.max(st.peak_live_out_bytes);
        total_stats.peak_live_sym_pkts = total_stats.peak_live_sym_pkts.max(st.peak_live_sym_pkts);
        total_stats.peak_live_sym_bytes =
            total_stats.peak_live_sym_bytes.max(st.peak_live_sym_bytes);
        total_stats.worker_run_ns += st.worker_run_ns;
        total_stats.worker_wait_ns += st.worker_wait_ns;
        total_stats.worker_scan_ns += st.worker_scan_ns;
        total_stats.worker_invert_ns += st.worker_invert_ns;

        match outcome {
            EpochOutcome::DoneStream => {
                let (cr1, cw1) = thread_schedstat();
                total_stats.caller_run_ns = cr1.saturating_sub(cr0);
                total_stats.caller_wait_ns = cw1.saturating_sub(cw0);
                return Ok(total_stats);
            }
            EpochOutcome::NeedMoreBytes => {
                let drop_bytes = (cur_bit / 8) as usize;
                if drop_bytes > 0 {
                    buf.drain(..drop_bytes);
                    cur_bit -= (drop_bytes as u64) * 8;
                } else {
                    // Single block larger than epoch_target: grow target slightly.
                    let grow = buf.len() + 1024 * 1024;
                    fill_to(&mut reader, &mut buf, grow, &mut eof)?;
                }
            }
            EpochOutcome::NeedFallback => {
                total_stats.fallback = true;
                delivered_any_err(
                    &mut buf,
                    &mut reader,
                    cur_bit,
                    in_stream,
                    cur_level,
                    cur_combined,
                    first_stream,
                    &mut sink,
                )?;
                let (cr1, cw1) = thread_schedstat();
                total_stats.caller_run_ns = cr1.saturating_sub(cr0);
                total_stats.caller_wait_ns = cw1.saturating_sub(cw0);
                return Ok(total_stats);
            }
        }
    }
}
