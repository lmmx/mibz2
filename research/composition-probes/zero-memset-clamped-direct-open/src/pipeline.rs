#![forbid(unsafe_code)]
//! Unified zero-handover decoder worker combining:
//! - M1 (`monotonic-outbuf-swar-unrle-outq`): `MonotonicOutBuf` + SWAR `u64` `unrle_swar_into_buf`
//! - M2 (`strided-direct-clamped-chase`): compile-time-`BITS`, stride-256 direct-clamped `K`-lane chase
//! - M3 (`unified-u128-directp32-header-routed-open`): `Aos6`/`Aos4` + `1 KiB u128 PerChFull` + `#2486`
//!   `open_cap_sandwich`
//! - M4 (`#2483` `V3_rescue` `32%/21%/210pm` pre-Huffman header router + lazy zero-`ll` `NonOpenRuns`)

use std::sync::{Arc, Condvar, Mutex};

use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use fused_scan_mtf::fused_mtf::{RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::{crc, mtf, rle, ErrorKind, Kernels};

use crate::fast_seg::FastSeg;
use crate::header_route::{classify_block_header, HeaderRoute, RoutePolicy};
use crate::open_core::{self, EdgesSnapshot, OpenConfig, OpenHeapBreakdown};
use crate::rle_swar::{unrle_swar_into_buf, MonotonicOutBuf};
use crate::stream_open::{
    expand_maxruns_to_ll, peek_orig_ptr, RouteStats, StreamFinished, StreamOpenSink,
};

const MIN_SEG: usize = 65_536;

/// Counting semaphore bounding concurrent `Segmented` walks (default `C = 6` from `#2436`/`#2483`).
pub struct SegGate {
    cap: usize,
    inner: Mutex<usize>,
    cv: Condvar,
}

impl SegGate {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            inner: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    pub fn acquire(&self) -> SegPermit<'_> {
        let mut active = self.inner.lock().unwrap();
        while *active >= self.cap {
            active = self.cv.wait(active).unwrap();
        }
        *active += 1;
        SegPermit { gate: self }
    }
}

pub struct SegPermit<'a> {
    gate: &'a SegGate,
}

impl Drop for SegPermit<'_> {
    fn drop(&mut self) {
        let mut active = self.gate.inner.lock().unwrap();
        *active -= 1;
        self.gate.cv.notify_one();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineStats {
    pub total_bytes: u64,
    pub blocks: usize,
    pub routes: RouteStats,
    pub blocks_hdr_nonopen: usize,
    pub peak_open_heap: OpenHeapBreakdown,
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
    let lv = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&lv) {
        return Err(err);
    }
    Ok(u32::from(lv - b'0'))
}

pub fn verify_stream_end(
    data: &[u8],
    end_magic_bit: u64,
    expected_combined_crc: u32,
) -> Result<Option<usize>, ErrorKind> {
    let mut br = Bits::at(data, end_magic_bit);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let magic = (hi << 24) | lo;
    if magic != END_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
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
    let next_byte = (br.bit_pos() as usize).div_ceil(8);
    if next_byte < data.len() {
        Ok(Some(next_byte))
    } else {
        Ok(None)
    }
}

pub fn is_end_magic_at(data: &[u8], bit_pos: u64) -> Result<bool, ErrorKind> {
    let mut br = Bits::at(data, bit_pos);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let magic = (hi << 24) | lo;
    if magic == END_MAGIC {
        Ok(true)
    } else if magic == BLOCK_MAGIC {
        Ok(false)
    } else {
        Err(ErrorKind::BadBlockMagic)
    }
}

fn expand_runs_to_ll(records: &[u16], n: usize, ll: &mut Vec<u8>) {
    ll.clear();
    if ll.capacity() < n {
        ll.reserve(n - ll.capacity());
    }
    for &rec in records {
        let b = (rec >> 8) as u8;
        let len = (rec & 0xFF) as usize;
        ll.resize(ll.len() + len, b);
    }
}

fn small_lf_invert(ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
    let n = ll.len();
    let mut starts = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        starts[c] = sum;
        sum += counts[c];
    }
    let mut t = vec![0u32; n];
    for (i, &b) in ll.iter().enumerate() {
        let idx = usize::from(b);
        t[starts[idx] as usize] = i as u32;
        starts[idx] += 1;
    }
    out.clear();
    out.reserve(n);
    let mut cur = t[orig_ptr as usize];
    for _ in 0..n {
        out.push(ll[cur as usize]);
        cur = t[cur as usize];
    }
}

pub struct FusedWorker {
    scan: FusedScanScratch,
    v2: V2MaximalSink,
    open: Option<Box<open_core::Kernel>>,
    fast_seg: FastSeg,
    prod_scan: Option<Box<ScanScratch>>,
    syms_buf: Vec<u16>,
    runs_buf: Option<Runs>,
    seg: Option<Segmented>,
    nonopen_ll: Vec<u8>,
    bwt_raw: Vec<u8>,
    kernels: Kernels,
}

impl Default for FusedWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl FusedWorker {
    pub fn new() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2: V2MaximalSink::new(RouteMode::Adaptive),
            open: None,
            fast_seg: FastSeg::default(),
            prod_scan: None,
            syms_buf: Vec::new(),
            runs_buf: None,
            seg: None,
            nonopen_ll: Vec::new(),
            bwt_raw: Vec::new(),
            kernels: Kernels::detect(),
        }
    }

    pub fn open_heap_breakdown(&self) -> OpenHeapBreakdown {
        self.open
            .as_deref()
            .map_or_else(OpenHeapBreakdown::default, |k| k.heap_breakdown())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        routes: &mut RouteStats,
        hdr_nonopen_count: &mut usize,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<DecodedMeta, ErrorKind> {
        if cfg.header_route {
            let route =
                classify_block_header(data, start_bit, level, RoutePolicy::CALIBRATED_DEFAULT);
            if route == HeaderRoute::NonOpenRuns {
                *hdr_nonopen_count += 1;
                return self
                    .decode_nonopen_direct(data, start_bit, level, cfg, mono, routes, seg_gate);
            }
        }

        let peek_p = peek_orig_ptr(data, start_bit);
        let open_k = self
            .open
            .get_or_insert_with(|| Box::new(open_core::Kernel::default()));

        let (meta, finished) = {
            let parts = open_k.prepare_deferred(&mut mono.buf, cfg);
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            let finished = sink.finish();
            (meta, finished)
        };

        let n = self.v2.total_rows;
        let orig_ptr = meta.orig_ptr;
        let stored_crc = meta.crc;
        let end_bit = meta.end_bit;

        if n == 0 {
            mono.reset_logical();
            if !cfg.outq_mode.is_mono_swar() {
                mono.buf.clear();
            }
            let actual = crc::crc32(&[], self.kernels);
            if actual != stored_crc {
                return Err(ErrorKind::BlockCrc {
                    stored: stored_crc,
                    computed: actual,
                });
            }
            return Ok(DecodedMeta {
                end_bit,
                crc: stored_crc,
            });
        }
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }

        let computed_crc = match finished {
            StreamFinished::OpenStreamDone(done) => {
                let open_k = self.open.as_deref_mut().unwrap();
                let res = if cfg.outq_mode.is_mono_swar() {
                    open_k.finish_stream_rle_crc_mono(
                        done,
                        n,
                        orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        mono,
                        self.kernels,
                    )?
                } else {
                    let r = open_k.finish_stream_rle_crc(
                        done,
                        n,
                        orig_ptr,
                        self.v2.cap_127_recs,
                        cfg,
                        &mut mono.buf,
                        self.kernels,
                    )?;
                    mono.valid_len = mono.buf.len();
                    r
                };
                if let Some(c) = res {
                    routes.blocks_open_streamed += 1;
                    c
                } else {
                    routes.blocks_chimeric_replay += 1;
                    self.decode_nonopen_direct(data, start_bit, level, cfg, mono, routes, seg_gate)?
                        .crc
                }
            }
            StreamFinished::MaxRunsReady => {
                let open_k = self.open.as_deref_mut().unwrap();
                let cap_hint = if cfg.cap_sandwich {
                    None
                } else {
                    Some(self.v2.cap_127_recs)
                };
                let res = if cfg.outq_mode.is_mono_swar() {
                    open_k.run_from_maxruns_rle_crc_mono(
                        &self.v2.maximal,
                        n,
                        orig_ptr,
                        cap_hint,
                        cfg,
                        mono,
                        self.kernels,
                    )?
                } else {
                    let r = open_k.run_from_maxruns_rle_crc(
                        &self.v2.maximal,
                        n,
                        orig_ptr,
                        cap_hint,
                        cfg,
                        &mut mono.buf,
                        self.kernels,
                    )?;
                    mono.valid_len = mono.buf.len();
                    r
                };
                if let Some(c) = res {
                    routes.blocks_open_maxruns += 1;
                    c
                } else {
                    routes.blocks_sparse_segmented += 1;
                    self.finish_maxruns_fallback(n, orig_ptr, cfg, mono, seg_gate)?
                }
            }
            StreamFinished::ColumnReady => {
                routes.blocks_col_initial += 1;
                self.finish_column_fallback(n, orig_ptr, cfg, mono, seg_gate)?
            }
        };

        if computed_crc != stored_crc {
            return Err(ErrorKind::BlockCrc {
                stored: stored_crc,
                computed: computed_crc,
            });
        }
        Ok(DecodedMeta {
            end_bit,
            crc: stored_crc,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_nonopen_direct(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        routes: &mut RouteStats,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let mut br = Bits::at(data, start_bit);
        let syms_in = std::mem::take(&mut self.syms_buf);
        let scan = self
            .prod_scan
            .get_or_insert_with(|| Box::new(ScanScratch::default()));
        let block = match block::read_item_with_scratch(&mut br, level, syms_in, scan) {
            Ok(Item::Block(b)) => b,
            Ok(Item::End(_)) => return Err(ErrorKind::BadBlockMagic),
            Err((err, returned)) => {
                self.syms_buf = returned;
                return Err(err);
            }
        };
        let end_bit = br.bit_pos();
        let stored_crc = block.crc;
        let orig_ptr = block.orig_ptr;

        let keep_mono = cfg.outq_mode.is_mono_swar() && mono.buf.len() >= 900_000;

        if runs::takes_runs(&block) {
            let runs_buf = self.runs_buf.get_or_insert_with(Runs::default);
            let n = match runs::front(&block, runs_buf, self.kernels) {
                Ok(n) => {
                    self.syms_buf = block.syms;
                    n
                }
                Err(err) => {
                    self.syms_buf = block.syms;
                    return Err(err);
                }
            };
            if n == 0 {
                if keep_mono {
                    mono.reset_logical();
                } else {
                    mono.buf.clear();
                    mono.valid_len = 0;
                }
                let actual = crc::crc32(&[], self.kernels);
                if actual != stored_crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: stored_crc,
                        computed: actual,
                    });
                }
                return Ok(DecodedMeta {
                    end_bit,
                    crc: stored_crc,
                });
            }
            if orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if n < MIN_SEG {
                expand_runs_to_ll(runs_buf.records(), n, &mut self.nonopen_ll);
                let mut counts = [0u32; 256];
                for &b in &self.nonopen_ll {
                    counts[usize::from(b)] += 1;
                }
                small_lf_invert(&self.nonopen_ll, &counts, orig_ptr, &mut self.bwt_raw);
                let raw = std::mem::take(&mut self.bwt_raw);
                let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                self.bwt_raw = raw;
                res?;
            } else {
                let _permit = seg_gate.map(|g| g.acquire());
                let seg = self.seg.get_or_insert_with(Segmented::default);
                self.nonopen_ll.clear();
                let ok = seg.invert_runs(runs_buf, n, orig_ptr, &mut self.nonopen_ll, self.kernels);
                debug_assert!(ok, "Segmented::invert_runs must accept valid Runs");
                let raw = std::mem::take(&mut self.nonopen_ll);
                let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                self.nonopen_ll = raw;
                res?;
            }
            routes.blocks_sparse_segmented += 1;
        } else {
            let mut counts = [0u32; 256];
            let n = match mtf::mtf(&block, &mut self.nonopen_ll, &mut counts, self.kernels) {
                Ok(n) => {
                    self.syms_buf = block.syms;
                    n
                }
                Err(err) => {
                    self.syms_buf = block.syms;
                    return Err(err);
                }
            };
            if n == 0 {
                if keep_mono {
                    mono.reset_logical();
                } else {
                    mono.buf.clear();
                    mono.valid_len = 0;
                }
                let actual = crc::crc32(&[], self.kernels);
                if actual != stored_crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: stored_crc,
                        computed: actual,
                    });
                }
                return Ok(DecodedMeta {
                    end_bit,
                    crc: stored_crc,
                });
            }
            if orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if n < MIN_SEG {
                small_lf_invert(&self.nonopen_ll, &counts, orig_ptr, &mut self.bwt_raw);
                let raw = std::mem::take(&mut self.bwt_raw);
                let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                self.bwt_raw = raw;
                res?;
            } else {
                let _permit = seg_gate.map(|g| g.acquire());
                let seg = self.seg.get_or_insert_with(Segmented::default);
                let ok = seg.invert_in_place(&mut self.nonopen_ll, &counts, orig_ptr);
                if ok {
                    let raw = std::mem::take(&mut self.nonopen_ll);
                    let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                    self.nonopen_ll = raw;
                    res?;
                } else {
                    self.bwt_raw.clear();
                    seg.invert(&self.nonopen_ll, &counts, orig_ptr, &mut self.bwt_raw);
                    let raw = std::mem::take(&mut self.bwt_raw);
                    let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                    self.bwt_raw = raw;
                    res?;
                }
            }
            routes.blocks_col_initial += 1;
        }

        let actual = crc::crc32(mono.as_slice(), self.kernels);
        if actual != stored_crc {
            return Err(ErrorKind::BlockCrc {
                stored: stored_crc,
                computed: actual,
            });
        }
        Ok(DecodedMeta {
            end_bit,
            crc: stored_crc,
        })
    }

    #[inline(always)]
    fn emit_rle_to_mono(
        &self,
        raw: &[u8],
        keep_mono: bool,
        mono: &mut MonotonicOutBuf,
    ) -> Result<(), ErrorKind> {
        if keep_mono {
            mono.reset_logical();
            unrle_swar_into_buf(raw, mono)
        } else {
            mono.buf.clear();
            rle::unrle(raw, &mut mono.buf, self.kernels)?;
            mono.valid_len = mono.buf.len();
            Ok(())
        }
    }

    fn finish_maxruns_fallback(
        &mut self,
        n: usize,
        orig_ptr: u32,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<u32, ErrorKind> {
        let keep_mono = cfg.outq_mode.is_mono_swar() && mono.buf.len() >= 900_000;
        if n < MIN_SEG {
            expand_maxruns_to_ll(&self.v2.maximal, n, &mut self.nonopen_ll);
            let mut counts = [0u32; 256];
            for &b in &self.nonopen_ll {
                counts[usize::from(b)] += 1;
            }
            small_lf_invert(&self.nonopen_ll, &counts, orig_ptr, &mut self.bwt_raw);
            let raw = std::mem::take(&mut self.bwt_raw);
            let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
            self.bwt_raw = raw;
            res?;
        } else {
            let _permit = seg_gate.map(|g| g.acquire());
            self.bwt_raw.clear();
            self.fast_seg.invert_from_maxruns(
                &self.v2.maximal,
                &self.v2.counts,
                n,
                orig_ptr,
                &mut self.bwt_raw,
            );
            let raw = std::mem::take(&mut self.bwt_raw);
            let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
            self.bwt_raw = raw;
            res?;
        }
        Ok(crc::crc32(mono.as_slice(), self.kernels))
    }

    fn finish_column_fallback(
        &mut self,
        n: usize,
        orig_ptr: u32,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        seg_gate: Option<&Arc<SegGate>>,
    ) -> Result<u32, ErrorKind> {
        let keep_mono = cfg.outq_mode.is_mono_swar() && mono.buf.len() >= 900_000;
        if n < MIN_SEG {
            small_lf_invert(&self.v2.ll, &self.v2.counts, orig_ptr, &mut self.bwt_raw);
            let raw = std::mem::take(&mut self.bwt_raw);
            let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
            self.bwt_raw = raw;
            res?;
        } else {
            let _permit = seg_gate.map(|g| g.acquire());
            let seg = self.seg.get_or_insert_with(Segmented::default);
            let ok = seg.invert_in_place(&mut self.v2.ll, &self.v2.counts, orig_ptr);
            if ok {
                let raw = std::mem::take(&mut self.v2.ll);
                let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                self.v2.ll = raw;
                res?;
            } else {
                self.bwt_raw.clear();
                seg.invert(&self.v2.ll, &self.v2.counts, orig_ptr, &mut self.bwt_raw);
                let raw = std::mem::take(&mut self.bwt_raw);
                let res = self.emit_rle_to_mono(&raw, keep_mono, mono);
                self.bwt_raw = raw;
                res?;
            }
        }
        Ok(crc::crc32(mono.as_slice(), self.kernels))
    }

    pub fn snapshot_open_block_edges(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        cfg: OpenConfig,
        scratch_out: &mut Vec<u8>,
    ) -> Result<(u64, Option<EdgesSnapshot>), ErrorKind> {
        let peek_p = peek_orig_ptr(data, start_bit);
        let open_k = self
            .open
            .get_or_insert_with(|| Box::new(open_core::Kernel::default()));
        let (meta, finished) = {
            let parts = open_k.prepare_deferred(scratch_out, cfg);
            let mut sink = StreamOpenSink::new(&mut self.v2, parts, peek_p, cfg);
            let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
            let meta = match item {
                FusedItem::Block(m) => m,
                FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
            };
            (meta, sink.finish())
        };
        let n = self.v2.total_rows;
        let snap = match finished {
            StreamFinished::OpenStreamDone(done) if n > 0 && (meta.orig_ptr as usize) < n => open_k
                .snapshot_edges_from_stream(
                    done,
                    n,
                    meta.orig_ptr,
                    self.v2.cap_127_recs,
                    cfg,
                    scratch_out,
                ),
            _ => None,
        };
        Ok((meta.end_bit, snap))
    }
}

/// 1T sequential decoder (supports single reusable slot or 16-slot `cold16` ring).
pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    cfg: OpenConfig,
    cold16: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut stream_level = parse_stream_header(data, 0)?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut fw = FusedWorker::new();
    let ring_len = if cold16 { 16 } else { 1 };
    let mut ring: Vec<MonotonicOutBuf> = (0..ring_len).map(|_| MonotonicOutBuf::new()).collect();
    let mut ring_idx = 0usize;
    let mut stats = PipelineStats::default();

    loop {
        if is_end_magic_at(data, cur_bit)? {
            match verify_stream_end(data, cur_bit, combined_crc)? {
                Some(next_byte) => {
                    stream_level = parse_stream_header(data, next_byte)?;
                    cur_bit = (next_byte as u64) * 8 + 32;
                    combined_crc = 0;
                    continue;
                }
                None => break,
            }
        }
        let slot = &mut ring[ring_idx];
        ring_idx = (ring_idx + 1) % ring_len;
        if !cfg.outq_mode.skips_slot_clear() {
            slot.buf.clear();
            slot.valid_len = 0;
        }
        let meta = fw.decode_block(
            data,
            cur_bit,
            stream_level,
            cfg,
            slot,
            &mut stats.routes,
            &mut stats.blocks_hdr_nonopen,
            None,
        )?;
        combined_crc = combined_crc.rotate_left(1) ^ meta.crc;
        stats.total_bytes += slot.valid_len as u64;
        stats.blocks += 1;
        sink(slot.as_slice());
        cur_bit = meta.end_bit;
    }

    stats.peak_open_heap = fw.open_heap_breakdown();
    Ok(stats)
}
