#![forbid(unsafe_code)]
//! Unified `#![forbid(unsafe_code)]` end-to-end block & sequential stream pipelines for:
//! - `V1_dmtf_v2_inllong` / `V2_dmtf_v2_dual2inl`: Guard-clean Direct AVX2-MTF -> Forward `Slot4`
//!   (`WorkerHot` persistent `OutQ16` + `V2MaximalSink` `ColumnDirect` delegation + exact `O(pos)`
//!   in-place zero-replay `OutQ16 -> L` merge) + `#2391` `A=32, K=12, InlLong/Dual2Inl` +
//!   `mibz2::bwt::LazyCells` non-Open fallback (`0` Huffman replays, `0 B` `bwt_out`).
//! - `D1_lf_repaired`: Diagnostic repaired Backward `OpenLF` (`V2MaximalSink` `ColumnDirect` +
//!   no `chunk0_dense` trap + `InlLong` reverse spelling) isolating `#2392`'s physical Wikidata
//!   obstruction.

use crate::direct_mtf::{
    DirectMtfScratch, GuardCleanDirectSlot4Sink, GuardSlot4Finished, RepairedDirectOpenLfSink,
    RepairedLfFinished,
};
use crate::open_core::{
    mathematically_impossible_open, open_cap, CycleWalkMode, FwdStreamDone, FwdStreamPass,
    OpenFwdKernel, OpenHeapBreakdown, OpenLfDiagKernel, OutQBacking,
};
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V2MaximalSink};
use mibz2::bits::Bits;
use mibz2::block::END_MAGIC;
use mibz2::bwt::{InverseBwt, LazyCells, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};
use std::sync::{Condvar, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeEngine {
    GuardCleanFwd {
        mode: CycleWalkMode,
        backing: OutQBacking,
        use_lazy_cells: bool,
        force_scalar: bool,
    },
    /// V3 Architectural Rescue (`#![forbid(unsafe_code)]` in this crate): decouples
    /// `V2MaximalSink`'s register-dedicated AVX2 MTF from hoisted `NO_MARK`/`NO_EPOCH`
    /// 512-run `push_batch_fast` into lazy `WorkerHot` `OutQ16`, plus exact `O(pos)` in-place
    /// **Zero-Replay `OutQ16 -> L` Linear Merge** and `LazyCells` fallback.
    BatchedV2Fwd {
        mode: CycleWalkMode,
        backing: OutQBacking,
        use_lazy_cells: bool,
    },
    RepairedLf {
        use_lazy_cells: bool,
        force_scalar: bool,
    },
}

impl ProbeEngine {
    pub const V1_INLLONG: Self = Self::GuardCleanFwd {
        mode: CycleWalkMode::COMP_A32_K12_INLLONG,
        backing: OutQBacking::WorkerHot,
        use_lazy_cells: true,
        force_scalar: false,
    };
    pub const V2_DUAL2INL: Self = Self::GuardCleanFwd {
        mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
        backing: OutQBacking::WorkerHot,
        use_lazy_cells: true,
        force_scalar: false,
    };
    pub const V2_DUAL2INL_SLOTOUT: Self = Self::GuardCleanFwd {
        mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
        backing: OutQBacking::SlotOut,
        use_lazy_cells: true,
        force_scalar: false,
    };
    pub const V2_DUAL2INL_SEG: Self = Self::GuardCleanFwd {
        mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
        backing: OutQBacking::WorkerHot,
        use_lazy_cells: false,
        force_scalar: false,
    };
    pub const V3_BATCHED_INLLONG: Self = Self::BatchedV2Fwd {
        mode: CycleWalkMode::COMP_A32_K12_INLLONG,
        backing: OutQBacking::WorkerHot,
        use_lazy_cells: true,
    };
    pub const V3_BATCHED_DUAL2INL: Self = Self::BatchedV2Fwd {
        mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
        backing: OutQBacking::WorkerHot,
        use_lazy_cells: true,
    };
    pub const V3_BATCHED_DUAL2INL_SLOTOUT: Self = Self::BatchedV2Fwd {
        mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
        backing: OutQBacking::SlotOut,
        use_lazy_cells: true,
    };
    pub const D1_LF_REPAIRED: Self = Self::RepairedLf {
        use_lazy_cells: true,
        force_scalar: false,
    };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RouteStats {
    pub blocks_open_direct: usize,
    pub blocks_col_v2: usize,
    pub blocks_col_chimeric_mid: usize,
    pub blocks_col_chimeric_final: usize,
    pub blocks_replays: usize,
}

impl RouteStats {
    pub fn merge(&mut self, o: &Self) {
        self.blocks_open_direct += o.blocks_open_direct;
        self.blocks_col_v2 += o.blocks_col_v2;
        self.blocks_col_chimeric_mid += o.blocks_col_chimeric_mid;
        self.blocks_col_chimeric_final += o.blocks_col_chimeric_final;
        self.blocks_replays += o.blocks_replays;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedMeta {
    pub end_bit: u64,
    pub crc: u32,
}

/// Concurrency cap semaphore for non-Open fallback (`LazyCells`/`Segmented`) walks
/// (`MAX_CONCURRENT_FALLBACK = 6`, preventing the 3.45x L2-fill bandwidth cliff on physical i9).
pub struct FallbackSemaphore {
    state: Mutex<usize>,
    cv: Condvar,
    limit: usize,
}

impl FallbackSemaphore {
    pub fn new(limit: usize) -> Self {
        Self {
            state: Mutex::new(0),
            cv: Condvar::new(),
            limit: limit.max(1),
        }
    }

    pub fn acquire(&self) -> FallbackPermit<'_> {
        let mut active = self.state.lock().unwrap();
        while *active >= self.limit {
            active = self.cv.wait(active).unwrap();
        }
        *active += 1;
        FallbackPermit { sem: self }
    }
}

pub struct FallbackPermit<'a> {
    sem: &'a FallbackSemaphore,
}

impl Drop for FallbackPermit<'_> {
    fn drop(&mut self) {
        let mut active = self.sem.state.lock().unwrap();
        *active -= 1;
        self.sem.cv.notify_one();
    }
}

/// Peek the 24-bit `orig_ptr` from a bzip2 block header starting at `start_bit`.
#[inline]
pub fn peek_orig_ptr(data: &[u8], start_bit: u64) -> u32 {
    let bit = start_bit.saturating_add(81);
    let end_bit = bit.saturating_add(24);
    let total_bits = (data.len() as u64).saturating_mul(8);
    if end_bit > total_bits {
        return 0;
    }
    let byte = (bit >> 3) as usize;
    let shift = (bit & 7) as u32;
    let mut buf = [0u8; 4];
    let avail = (data.len() - byte).min(4);
    buf[..avail].copy_from_slice(&data[byte..byte + avail]);
    let w = u32::from_be_bytes(buf);
    (w << shift) >> 8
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
    let lvl = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&lvl) {
        return Err(err);
    }
    Ok((lvl - b'0') as u32)
}

pub fn check_end_magic(
    data: &[u8],
    bit_pos: u64,
    combined_crc: u32,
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
    let stored = br.bits(32);
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if stored != combined_crc {
        return Err(ErrorKind::StreamCrc {
            stored,
            computed: combined_crc,
        });
    }
    let next_byte = br.bit_pos().div_ceil(8) as usize;
    Ok(Some(next_byte))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatchedMode {
    ColumnDirect,
    DirectOpenPending,
    DirectOpen,
    ColumnChimericMid,
}

#[allow(clippy::large_enum_variant)]
enum BatchedV2Finished {
    Slot4 {
        done: FwdStreamDone,
        total_rows: usize,
        cap_127_recs: usize,
    },
    ColumnV2 {
        total_rows: usize,
    },
    ColumnChimeric {
        total_rows: usize,
    },
}

#[inline]
fn expand_maximal_to_ll(maximal: &[u32], total_rows: usize, ll: &mut Vec<u8>) {
    ll.clear();
    if ll.capacity() < total_rows {
        ll.reserve(total_rows - ll.capacity());
    }
    for &packed in maximal {
        let c = (packed >> 24) as u8;
        let w = (packed & 0x00FF_FFFF) as usize;
        let cur = ll.len();
        ll.resize(cur + w, c);
    }
}

/// `#![forbid(unsafe_code)]` V3 Architectural Rescue sink:
/// - Register-dedicated `V2MaximalSink` AVX2 MTF into L1d-hot `v2.maximal` (`<= 16 KiB`),
/// - Hoisted `NO_MARK`/`NO_EPOCH` 512-run `push_batch_fast` into lazy `WorkerHot` `OutQ16`
///   (`0 B` `outq_buf` on `ColumnDirect` guards, `~8 KiB` on 1-chunk blocks like `onebyte`),
/// - Exact `mathematically_impossible_open` bailout (`0` false demotions on non-stationary blocks),
/// - In-place `O(pos)` **Zero-Replay `OutQ16 -> L` Linear Merge** into `v2.ll` + live mid-block
///   `v2.route = BlockRoute::Column` switch (`0` Huffman replays!).
struct BatchedV2Slot4Sink<'a> {
    v2: &'a mut V2MaximalSink,
    fwd: Option<&'a mut OpenFwdKernel>,
    slot_out: Option<&'a mut Vec<u8>>,
    pass: Option<FwdStreamPass<'a>>,
    backing: OutQBacking,
    bound_n: usize,
    orig_ptr: u32,
    max_len: usize,
    injective: bool,
    mode: BatchedMode,
}

impl<'a> BatchedV2Slot4Sink<'a> {
    fn new(
        v2: &'a mut V2MaximalSink,
        fwd: &'a mut OpenFwdKernel,
        slot_out: &'a mut Vec<u8>,
        backing: OutQBacking,
        bound_n: usize,
        orig_ptr: u32,
    ) -> Self {
        Self {
            v2,
            fwd: Some(fwd),
            slot_out: Some(slot_out),
            pass: None,
            backing,
            bound_n,
            orig_ptr,
            max_len: bound_n,
            injective: true,
            mode: BatchedMode::DirectOpenPending,
        }
    }

    #[inline(never)]
    fn promote_lazy(&mut self, hint_bytes: usize) {
        let fwd = self.fwd.take().expect("OpenFwdKernel available once");
        let slot_out = self.slot_out.take().expect("slot_out available once");
        let parts = fwd.stream_parts_lazy(self.backing, slot_out, self.bound_n, hint_bytes);
        let cap_strips = self.max_len / 17 + 4;
        let mut pass = FwdStreamPass::new(parts, self.orig_ptr, self.max_len as u32, cap_strips);
        for sub in self.v2.maximal.chunks(512) {
            pass.push_batch_fast(sub, self.injective);
        }
        self.v2.maximal.clear();
        self.pass = Some(pass);
    }

    fn finish(mut self) -> BatchedV2Finished {
        if let Some(pass) = self.pass.take() {
            BatchedV2Finished::Slot4 {
                done: pass.finish(),
                total_rows: self.v2.total_rows,
                cap_127_recs: self.v2.cap_127_recs,
            }
        } else if self.mode == BatchedMode::ColumnChimericMid {
            BatchedV2Finished::ColumnChimeric {
                total_rows: self.v2.total_rows,
            }
        } else {
            BatchedV2Finished::ColumnV2 {
                total_rows: self.v2.total_rows,
            }
        }
    }
}

impl ChunkSink for BatchedV2Slot4Sink<'_> {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.v2.begin_block(seq_to_unseq, n_in_use, max_len, n_sel);
        self.max_len = max_len;
        let mut seen = [0u64; 4];
        let mut inj = cfg!(target_arch = "x86_64");
        if inj {
            for &b in &seq_to_unseq[..n_in_use.min(256)] {
                let word = (b >> 6) as usize;
                let bit = 1u64 << (b & 63);
                if (seen[word] & bit) != 0 {
                    inj = false;
                    break;
                }
                seen[word] |= bit;
            }
        }
        self.injective = inj;
        let est_syms = n_sel.saturating_mul(50);
        if self.v2.route == BlockRoute::Column
            || max_len > 900_000
            || est_syms * 100 >= max_len * 30
        {
            self.v2.route = BlockRoute::Column;
            self.mode = BatchedMode::ColumnDirect;
        } else {
            self.v2.route = BlockRoute::Runs;
            self.mode = BatchedMode::DirectOpenPending;
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        is_final: bool,
    ) -> Result<(), ErrorKind> {
        match self.mode {
            BatchedMode::ColumnDirect | BatchedMode::ColumnChimericMid => {
                self.v2.flush_chunk(chunk, len, patches, is_final)
            }
            BatchedMode::DirectOpenPending => {
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                if is_final {
                    if self.v2.total_rows == 0 || (self.orig_ptr as usize) >= self.v2.total_rows {
                        return Ok(());
                    }
                    if open_cap(self.v2.cap_127_recs, self.v2.total_rows, self.orig_ptr).is_none() {
                        expand_maximal_to_ll(&self.v2.maximal, self.v2.total_rows, &mut self.v2.ll);
                        self.v2.maximal.clear();
                        self.mode = BatchedMode::ColumnDirect;
                        return Ok(());
                    }
                    let hint = self
                        .v2
                        .maximal
                        .len()
                        .saturating_mul(32)
                        .saturating_add(8192);
                    self.promote_lazy(hint);
                    self.mode = BatchedMode::DirectOpen;
                    return Ok(());
                }
                if mathematically_impossible_open(self.v2.cap_127_recs, 0, 0, self.max_len) {
                    let prefix_rows: usize = self
                        .v2
                        .maximal
                        .iter()
                        .map(|&pk| (pk & 0x00FF_FFFF) as usize)
                        .sum();
                    expand_maximal_to_ll(&self.v2.maximal, prefix_rows, &mut self.v2.ll);
                    self.v2.maximal.clear();
                    self.v2.route = BlockRoute::Column;
                    self.mode = BatchedMode::ColumnChimericMid;
                    return Ok(());
                }
                self.promote_lazy(usize::MAX);
                let bail = {
                    let pass = self.pass.as_ref().expect("pass just promoted");
                    mathematically_impossible_open(
                        self.v2.cap_127_recs,
                        pass.m,
                        pass.ns,
                        self.max_len,
                    )
                };
                if bail {
                    let pass = self.pass.take().expect("pass live");
                    pass.reconstruct_ll_and_finish(&mut self.v2.ll, &mut self.v2.counts);
                    self.v2.route = BlockRoute::Column;
                    self.mode = BatchedMode::ColumnChimericMid;
                } else {
                    self.mode = BatchedMode::DirectOpen;
                }
                Ok(())
            }
            BatchedMode::DirectOpen => {
                debug_assert!(self.v2.maximal.is_empty());
                self.v2.flush_chunk(chunk, len, patches, is_final)?;
                let bail = {
                    let pass = self.pass.as_mut().expect("pass live");
                    for sub in self.v2.maximal.chunks(512) {
                        pass.push_batch_fast(sub, self.injective);
                    }
                    !is_final
                        && mathematically_impossible_open(
                            self.v2.cap_127_recs,
                            pass.m,
                            pass.ns,
                            self.max_len,
                        )
                };
                self.v2.maximal.clear();
                if bail {
                    let pass = self.pass.take().expect("pass live");
                    pass.reconstruct_ll_and_finish(&mut self.v2.ll, &mut self.v2.counts);
                    self.v2.route = BlockRoute::Column;
                    self.mode = BatchedMode::ColumnChimericMid;
                }
                Ok(())
            }
        }
    }
}

pub struct DecodeWorker {
    scan: FusedScanScratch,
    v2_col: V2MaximalSink,
    v2_batched: V2MaximalSink,
    direct_scratch: DirectMtfScratch,
    fwd: OpenFwdKernel,
    lf: OpenLfDiagKernel,
    lazy_cells: LazyCells,
    seg: Segmented,
    bwt_out: Vec<u8>,
    kernels: Kernels,
}

impl Default for DecodeWorker {
    fn default() -> Self {
        Self {
            scan: FusedScanScratch::default(),
            v2_col: V2MaximalSink::new(RouteMode::ForceColumn),
            v2_batched: V2MaximalSink::new(RouteMode::Adaptive),
            direct_scratch: DirectMtfScratch::default(),
            fwd: OpenFwdKernel::default(),
            lf: OpenLfDiagKernel::default(),
            lazy_cells: LazyCells::default(),
            seg: Segmented::default(),
            bwt_out: Vec::new(),
            kernels: Kernels::detect(),
        }
    }
}

impl DecodeWorker {
    pub fn heap_breakdown(&self) -> OpenHeapBreakdown {
        self.fwd.heap_breakdown(self.bwt_out.capacity())
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_ll_into_out(
        lazy_cells: &mut LazyCells,
        seg: &mut Segmented,
        use_lazy_cells: bool,
        ll: &mut Vec<u8>,
        counts: &[u32; 256],
        orig_ptr: u32,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
        fallback_sem: Option<&FallbackSemaphore>,
    ) -> Result<u32, ErrorKind> {
        let _permit = fallback_sem.map(FallbackSemaphore::acquire);
        out.clear();
        if use_lazy_cells {
            if lazy_cells.invert_in_place(ll, counts, orig_ptr) {
                rle::unrle(ll, out, kernels)?;
            } else {
                bwt_out.clear();
                lazy_cells.invert(ll, counts, orig_ptr, bwt_out);
                rle::unrle(bwt_out, out, kernels)?;
            }
        } else if seg.invert_in_place(ll, counts, orig_ptr) {
            rle::unrle(ll, out, kernels)?;
        } else {
            bwt_out.clear();
            seg.invert(ll, counts, orig_ptr, bwt_out);
            rle::unrle(bwt_out, out, kernels)?;
        }
        Ok(crc::crc32(out, kernels))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_block(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        engine: ProbeEngine,
        out: &mut Vec<u8>,
        routes: &mut RouteStats,
        fallback_sem: Option<&FallbackSemaphore>,
    ) -> Result<DecodedMeta, ErrorKind> {
        let bound = 100_000 * level as usize;
        let peek_p = peek_orig_ptr(data, start_bit);

        match engine {
            ProbeEngine::GuardCleanFwd {
                mode,
                backing,
                use_lazy_cells,
                force_scalar,
            } => {
                let (meta, finished) = {
                    let parts = self.fwd.stream_parts(backing, out, bound);
                    let mut sink = GuardCleanDirectSlot4Sink::new(
                        &mut self.direct_scratch,
                        &mut self.v2_col,
                        parts,
                        peek_p,
                        force_scalar,
                    );
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    GuardSlot4Finished::Slot4Ready {
                        done,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if let Some(c) = self.fwd.finish_stream_rle_crc(
                            &done,
                            backing,
                            total_rows,
                            meta.orig_ptr,
                            cap_127_recs,
                            mode,
                            out,
                            self.kernels,
                        )? {
                            routes.blocks_open_direct += 1;
                            c
                        } else {
                            // Exact `O(n)` in-place Zero-Replay `OutQ16 -> L` Linear Merge!
                            routes.blocks_col_chimeric_final += 1;
                            self.fwd.reconstruct_ll_inplace(
                                &done,
                                backing,
                                out,
                                &mut self.direct_scratch.ll,
                                &mut self.direct_scratch.counts,
                            );
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    GuardSlot4Finished::ColumnV2Ready { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_v2 += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.v2_col.ll,
                                &self.v2_col.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    GuardSlot4Finished::ColumnChimericReady { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_chimeric_mid += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                };
                if actual != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual,
                    });
                }
                Ok(DecodedMeta {
                    end_bit: meta.end_bit,
                    crc: meta.crc,
                })
            }

            ProbeEngine::BatchedV2Fwd {
                mode,
                backing,
                use_lazy_cells,
            } => {
                let (meta, finished) = {
                    let mut sink = BatchedV2Slot4Sink::new(
                        &mut self.v2_batched,
                        &mut self.fwd,
                        out,
                        backing,
                        bound,
                        peek_p,
                    );
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    BatchedV2Finished::Slot4 {
                        done,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if let Some(c) = self.fwd.finish_stream_rle_crc(
                            &done,
                            backing,
                            total_rows,
                            meta.orig_ptr,
                            cap_127_recs,
                            mode,
                            out,
                            self.kernels,
                        )? {
                            routes.blocks_open_direct += 1;
                            c
                        } else {
                            // Exact `O(n)` in-place Zero-Replay `OutQ16 -> L` Linear Merge!
                            routes.blocks_col_chimeric_final += 1;
                            self.fwd.reconstruct_ll_inplace(
                                &done,
                                backing,
                                out,
                                &mut self.v2_batched.ll,
                                &mut self.v2_batched.counts,
                            );
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.v2_batched.ll,
                                &self.v2_batched.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    BatchedV2Finished::ColumnV2 { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_v2 += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.v2_batched.ll,
                                &self.v2_batched.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    BatchedV2Finished::ColumnChimeric { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_chimeric_mid += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.v2_batched.ll,
                                &self.v2_batched.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                };
                if actual != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual,
                    });
                }
                Ok(DecodedMeta {
                    end_bit: meta.end_bit,
                    crc: meta.crc,
                })
            }

            ProbeEngine::RepairedLf {
                use_lazy_cells,
                force_scalar,
            } => {
                let (meta, finished) = {
                    let mut sink = RepairedDirectOpenLfSink::new(
                        &mut self.direct_scratch,
                        &mut self.v2_col,
                        &mut self.lf,
                        peek_p,
                        force_scalar,
                    );
                    let item = read_item_fused(data, start_bit, level, &mut self.scan, &mut sink)?;
                    let meta = match item {
                        FusedItem::Block(m) => m,
                        FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                    };
                    (meta, sink.finish())
                };
                let actual = match finished {
                    RepairedLfFinished::OpenLfReady {
                        pass,
                        total_rows,
                        cap_127_recs,
                    } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else if let Some(cap) = open_cap(cap_127_recs, total_rows, meta.orig_ptr)
                        {
                            if pass.m > 0 && pass.m <= cap.m && pass.ns <= cap.strips {
                                routes.blocks_open_direct += 1;
                                self.lf.finish_and_decode(
                                    &pass,
                                    total_rows as u32,
                                    out,
                                    self.kernels,
                                )?
                            } else {
                                routes.blocks_col_chimeric_final += 1;
                                OpenLfDiagKernel::reconstruct_ll_prefix(
                                    &pass,
                                    &self.lf.u16_buf,
                                    &self.lf.edges,
                                    &mut self.direct_scratch.ll,
                                    &mut self.direct_scratch.counts,
                                );
                                Self::finish_ll_into_out(
                                    &mut self.lazy_cells,
                                    &mut self.seg,
                                    use_lazy_cells,
                                    &mut self.direct_scratch.ll,
                                    &self.direct_scratch.counts,
                                    meta.orig_ptr,
                                    &mut self.bwt_out,
                                    out,
                                    self.kernels,
                                    fallback_sem,
                                )?
                            }
                        } else {
                            routes.blocks_col_chimeric_final += 1;
                            OpenLfDiagKernel::reconstruct_ll_prefix(
                                &pass,
                                &self.lf.u16_buf,
                                &self.lf.edges,
                                &mut self.direct_scratch.ll,
                                &mut self.direct_scratch.counts,
                            );
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    RepairedLfFinished::ColumnV2Ready { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_v2 += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.v2_col.ll,
                                &self.v2_col.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                    RepairedLfFinished::ColumnChimericReady { total_rows } => {
                        if total_rows == 0 {
                            out.clear();
                            crc::crc32(&[], self.kernels)
                        } else if meta.orig_ptr as usize >= total_rows {
                            out.clear();
                            return Err(ErrorKind::BadOrigPtr);
                        } else {
                            routes.blocks_col_chimeric_mid += 1;
                            Self::finish_ll_into_out(
                                &mut self.lazy_cells,
                                &mut self.seg,
                                use_lazy_cells,
                                &mut self.direct_scratch.ll,
                                &self.direct_scratch.counts,
                                meta.orig_ptr,
                                &mut self.bwt_out,
                                out,
                                self.kernels,
                                fallback_sem,
                            )?
                        }
                    }
                };
                if actual != meta.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: meta.crc,
                        computed: actual,
                    });
                }
                Ok(DecodedMeta {
                    end_bit: meta.end_bit,
                    crc: meta.crc,
                })
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RunStats {
    pub real_blocks: usize,
    pub streams: usize,
    pub false_magics_rejected: usize,
    pub max_live_slots: usize,
    pub routes: RouteStats,
    pub peak_heap: OpenHeapBreakdown,
}

pub fn decode_seq_sink<F: FnMut(&[u8])>(
    data: &[u8],
    engine: ProbeEngine,
    mut sink: F,
) -> Result<RunStats, ErrorKind> {
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut worker = DecodeWorker::default();
    let mut block_buf = Vec::new();
    let mut stats = RunStats::default();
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
            let dm = worker.decode_block(
                data,
                cur_bit,
                level,
                engine,
                &mut block_buf,
                &mut stats.routes,
                None,
            )?;
            combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
            sink(&block_buf);
            stats.real_blocks += 1;
            cur_bit = dm.end_bit;
        }
    }
    stats.peak_heap = worker.heap_breakdown();
    Ok(stats)
}
