//! Paid single-block and whole-stream decoders for `decoder-composition-capability`:
//! - `unfused_local`: local copy of production `Huff -> Vec<u16> -> runs::front/mtf -> Open/Segmented -> RLE1+CRC`
//! - `fused`: zero-`syms` L1d-chunked `Huff -> ChunkMtf -> OpenFold / SegmentedLL -> RLE1+CRC`
//!   (plus configurable `CHUNK_POW2`, optional V2 early bailout / `n_sel` prescreen, and optional
//!   `SegmentedRuns` path).

use crate::bits::Bits;
use crate::block_parse::{decode_payload, read_header, HeaderItem, PayloadOut, ScanScratch};
use crate::chunk_mtf::{ChunkMtf, ChunkMtfColumn, OpenFoldTarget};
use crate::huff::{SinkStop, VecU16Sink};
use crate::open;
use crate::seg_runs::{fill_and_walk_packed_runs, LocalSegScratch, PackedRunsTarget};
use mibz2::{bwt, crc, mtf, rle, runs, Error, ErrorKind, Kernels};

#[derive(Clone, Copy, Debug)]
pub struct FusedConfig {
    /// Early heuristic bailout after 4 chunks inside `OpenFoldTarget`.
    pub early_bail: bool,
    /// Skip attempting `OpenFold` when `n_sel >= direct_seg_nsel` (0 = pure sound streaming).
    pub direct_seg_nsel: usize,
    /// Force scalar ChunkMtf (for differential testing against AVX2).
    pub force_scalar_mtf: bool,
}

impl Default for FusedConfig {
    fn default() -> Self {
        Self {
            early_bail: false,
            direct_seg_nsel: 0,
            force_scalar_mtf: false,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct CensusStats {
    pub blocks: usize,
    pub open_folded: usize,
    pub direct_seg_runt: usize,
    pub direct_seg_nsel: usize,
    pub direct_seg_col: usize,
    pub bail_replay_seg: usize,
    pub final_cap_replay_seg: usize,
    pub total_chunks: usize,
    pub bail_chunks_wasted: usize,
    pub peak_scratch_bytes: usize,
    pub open_max_nsel: usize,
    pub nonopen_full_min_nsel: usize,
}

pub struct WorkerScratch {
    pub scan: ScanScratch,
    pub open: open::Kernel,
    pub buf: Vec<u8>,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub packed_runs: Vec<u32>,
    pub probe_runs: Vec<u32>,
    pub runs_u16: Vec<u16>,
    pub local_seg: LocalSegScratch,
    // Unfused-only buffers (remain capacity 0 on fused path!)
    pub syms: Vec<u16>,
    pub runs: runs::Runs,
    pub seg_inv: bwt::Segmented,
}

impl Default for WorkerScratch {
    fn default() -> Self {
        Self {
            scan: ScanScratch::default(),
            open: open::Kernel::default(),
            buf: Vec::new(),
            ll: Vec::new(),
            counts: [0u32; 256],
            packed_runs: Vec::new(),
            probe_runs: Vec::new(),
            runs_u16: Vec::new(),
            local_seg: LocalSegScratch::default(),
            syms: Vec::new(),
            runs: runs::Runs::default(),
            seg_inv: bwt::Segmented::default(),
        }
    }
}

impl WorkerScratch {
    /// Tracked peak heap bytes currently allocated inside this worker's scratch.
    pub fn scratch_bytes(&self) -> usize {
        self.scan.scratch_bytes()
            + self.open.scratch_bytes()
            + self.buf.capacity()
            + self.ll.capacity()
            + self.packed_runs.capacity() * 4
            + self.probe_runs.capacity() * 4
            + self.runs_u16.capacity() * 2
            + self.local_seg.scratch_bytes()
            + self.syms.capacity() * 2
            + self.runs.records().len() * 2
    }
}

/// Finish RLE1 + CRC32 from BWT-inverted bytes in `bwt_out` directly appended to `out`.
#[inline(always)]
fn finish_block(
    bwt_out: &[u8],
    stored_crc: u32,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    let from = out.len();
    rle::unrle(bwt_out, out, k)?;
    let computed = crc::crc32(&out[from..], k);
    if computed != stored_crc {
        return Err(ErrorKind::BlockCrc {
            stored: stored_crc,
            computed,
        });
    }
    Ok(computed)
}

/// Exact fallback for malformed/overflow blocks so `ErrorKind` matches `mibz2::decode` bit-for-bit.
#[cold]
#[inline(never)]
fn fallback_error_block(
    data: &[u8],
    block_bit: u64,
    level: u32,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<(u64, u32), ErrorKind> {
    let base = (block_bit / 8) as usize;
    let slice = data.get(base..).unwrap_or(&[]);
    let mut br = mibz2::bits::Bits::at(slice, block_bit % 8);
    let mut sc = mibz2::block::ScanScratch::default();
    let item = mibz2::block::read_item_with_scratch(&mut br, level, Vec::new(), &mut sc);
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    let end_bit = block_bit + (br.bit_pos() - block_bit % 8);
    let syms = match item {
        Ok(mibz2::block::Item::Block(b)) => b,
        Ok(mibz2::block::Item::End(_)) => return Err(ErrorKind::BadBlockMagic),
        Err((kind, _)) => return Err(kind),
    };
    let mut scratch = mibz2::Scratch::<bwt::Segmented>::default();
    let crc = mibz2::decode_block(&syms, k, &mut scratch, out)?;
    Ok((end_bit, crc))
}

/// Decode one block (starting at `block_bit`) via the zero-`syms` fused pipeline, appending
/// its final RLE1-expanded, CRC-verified bytes to `out`.
/// Returns `Ok(ItemResult::Block { end_bit, crc })` or `Ok(ItemResult::End { end_bit, stored_crc })`.
pub enum ItemResult {
    Block { end_bit: u64, crc: u32 },
    End { end_bit: u64, stored_crc: u32 },
}

pub fn decode_one_item_fused<const CHUNK_POW2: usize>(
    data: &[u8],
    block_bit: u64,
    level: u32,
    k: Kernels,
    cfg: FusedConfig,
    ws: &mut WorkerScratch,
    out: &mut Vec<u8>,
    mut stats: Option<&mut CensusStats>,
) -> Result<ItemResult, ErrorKind> {
    let base = (block_bit / 8) as usize;
    let slice = data.get(base..).unwrap_or(&[]);
    let start_rem = block_bit % 8;
    let mut br = Bits::at(slice, start_rem);

    let hdr = match read_header(&mut br, level, &mut ws.scan) {
        Ok(HeaderItem::End(stored_crc)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            let end_bit = block_bit + (br.bit_pos() - start_rem);
            return Ok(ItemResult::End {
                end_bit,
                stored_crc,
            });
        }
        Ok(HeaderItem::Block(h)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            h
        }
        Err(kind) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            return Err(kind);
        }
    };

    if let Some(st) = stats.as_deref_mut() {
        st.blocks += 1;
    }

    let bound = hdr.max_len;
    // Exact header-time equivalent of `runs::takes_runs` (`syms <= 0.75 * max_len`):
    let is_column_block = hdr.n_sel * 50 > bound * 3 / 4;
    let try_open = if is_column_block {
        if let Some(st) = stats.as_deref_mut() {
            st.direct_seg_col += 1;
            if st.nonopen_full_min_nsel == 0 || hdr.n_sel < st.nonopen_full_min_nsel {
                st.nonopen_full_min_nsel = hdr.n_sel;
            }
        }
        false
    } else if bound > 900_000 || hdr.n_sel * 50 < 4096 {
        if let Some(st) = stats.as_deref_mut() {
            st.direct_seg_runt += 1;
        }
        false
    } else if cfg.direct_seg_nsel != 0 && hdr.n_sel >= cfg.direct_seg_nsel {
        if let Some(st) = stats.as_deref_mut() {
            st.direct_seg_nsel += 1;
            if st.nonopen_full_min_nsel == 0 || hdr.n_sel < st.nonopen_full_min_nsel {
                st.nonopen_full_min_nsel = hdr.n_sel;
            }
        }
        false
    } else {
        true
    };

    if try_open {
        let strips = bound / (open::LIMIT as usize + 1) + 2;
        let room = bound + bound / 16 + 64;
        if ws.buf.capacity() < room {
            ws.buf.reserve_exact(room - ws.buf.len());
        }
        ws.buf.resize(bound + open::INLINE, 0);

        let fold_res = {
            let sink = ws
                .open
                .begin_fold_sink(&mut ws.buf[..], bound as u32, strips, hdr.orig_ptr);
            let target = OpenFoldTarget::new(sink, bound, cfg.early_bail);
            let mut mtf_sink = ChunkMtf::new(
                &hdr.seq_to_unseq,
                hdr.n_in_use,
                bound,
                target,
                !cfg.force_scalar_mtf,
            );
            let (res, end_reg) =
                decode_payload::<CHUNK_POW2, _>(slice, &hdr, &mut ws.scan, &mut mtf_sink);
            let overran = end_reg.overran(slice);
            let end_bit = block_bit + (end_reg.bit_pos() - start_rem);
            let n = mtf_sink.n as usize;
            let recs = mtf_sink.recs;
            let chunks = mtf_sink.chunks_seen;
            let (f, ns, heads, over) = mtf_sink.target.sink.into_state();
            (res, overran, end_bit, n, recs, chunks, f, ns, heads, over)
        };

        let (res, overran, end_bit, n, recs, chunks, f, ns, heads, over) = fold_res;
        match res {
            Ok(PayloadOut::Eob) => {
                if overran {
                    return Err(ErrorKind::Truncated);
                }
                if n == 0 || hdr.orig_ptr as usize >= n || over || ns > strips {
                    let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
                    return Ok(ItemResult::Block {
                        end_bit: fb_end,
                        crc: fb_crc,
                    });
                }
                if let Some(c) = open::cap(recs, n, hdr.orig_ptr) {
                    if f.m <= c.m && ns <= c.strips {
                        if let Some(st) = stats.as_deref_mut() {
                            st.open_folded += 1;
                            st.open_max_nsel = st.open_max_nsel.max(hdr.n_sel);
                            st.total_chunks += chunks;
                            st.peak_scratch_bytes = st.peak_scratch_bytes.max(ws.scratch_bytes());
                        }
                        ws.open.finish_and_walk_folded(
                            &f,
                            ns,
                            &heads,
                            n,
                            hdr.orig_ptr,
                            &mut ws.buf,
                        );
                        let crc = finish_block(&ws.buf[..n], hdr.crc, k, out)?;
                        return Ok(ItemResult::Block { end_bit, crc });
                    }
                }
                if let Some(st) = stats.as_deref_mut() {
                    st.final_cap_replay_seg += 1;
                    st.bail_chunks_wasted += chunks;
                    if n >= 65_536
                        && (st.nonopen_full_min_nsel == 0 || hdr.n_sel < st.nonopen_full_min_nsel)
                    {
                        st.nonopen_full_min_nsel = hdr.n_sel;
                    }
                }
            }
            Ok(PayloadOut::Stopped(SinkStop::NotOpen)) => {
                if let Some(st) = stats.as_deref_mut() {
                    st.bail_replay_seg += 1;
                    st.bail_chunks_wasted += chunks;
                    if st.nonopen_full_min_nsel == 0 || hdr.n_sel < st.nonopen_full_min_nsel {
                        st.nonopen_full_min_nsel = hdr.n_sel;
                    }
                }
            }
            Ok(PayloadOut::Stopped(SinkStop::Overflow)) => {
                let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
                return Ok(ItemResult::Block {
                    end_bit: fb_end,
                    crc: fb_crc,
                });
            }
            Err(kind) => {
                if overran {
                    return Err(ErrorKind::Truncated);
                }
                return Err(kind);
            }
        }
    }

    if !is_column_block {
        // Zero-`syms`, zero-`ll`, zero-cap-127-split run-route Segmented path (`text`, `runs`, `pattern`, `onebyte`).
        let (res, end_reg, n, chunks) = {
            let target = PackedRunsTarget::new(&mut ws.packed_runs, &mut ws.counts);
            let mut mtf_sink = ChunkMtf::new(
                &hdr.seq_to_unseq,
                hdr.n_in_use,
                bound,
                target,
                !cfg.force_scalar_mtf,
            );
            let (res, end_reg) =
                decode_payload::<CHUNK_POW2, _>(slice, &hdr, &mut ws.scan, &mut mtf_sink);
            (res, end_reg, mtf_sink.n as usize, mtf_sink.chunks_seen)
        };
        let overran = end_reg.overran(slice);
        return match res {
            Ok(PayloadOut::Eob) => {
                if overran {
                    return Err(ErrorKind::Truncated);
                }
                if n == 0 || hdr.orig_ptr as usize >= n {
                    return Err(ErrorKind::BadOrigPtr);
                }
                if let Some(st) = stats.as_deref_mut() {
                    st.total_chunks += chunks;
                    st.peak_scratch_bytes = st.peak_scratch_bytes.max(ws.scratch_bytes());
                }
                let end_bit = block_bit + (end_reg.bit_pos() - start_rem);
                fill_and_walk_packed_runs(
                    &ws.packed_runs,
                    &ws.counts,
                    n,
                    hdr.orig_ptr,
                    &mut ws.buf,
                    &mut ws.local_seg,
                    k,
                );
                let crc = finish_block(&ws.buf[..n], hdr.crc, k, out)?;
                Ok(ItemResult::Block { end_bit, crc })
            }
            Ok(PayloadOut::Stopped(_)) => {
                let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
                Ok(ItemResult::Block {
                    end_bit: fb_end,
                    crc: fb_crc,
                })
            }
            Err(kind) => {
                if overran {
                    Err(ErrorKind::Truncated)
                } else {
                    Err(kind)
                }
            }
        };
    }

    // Zero-`syms`, zero-`runs` Column Segmented path (`random`, `records`):
    // direct `Huff -> ChunkMtfColumn -> ll + counts -> Segmented::invert_in_place`.
    let (res, end_reg, n, chunks) = {
        let mut mtf_sink = ChunkMtfColumn::new(
            &hdr.seq_to_unseq,
            bound,
            &mut ws.ll,
            &mut ws.counts,
            !cfg.force_scalar_mtf,
        );
        let (res, end_reg) =
            decode_payload::<CHUNK_POW2, _>(slice, &hdr, &mut ws.scan, &mut mtf_sink);
        (res, end_reg, mtf_sink.n, mtf_sink.chunks_seen)
    };
    let overran = end_reg.overran(slice);
    match res {
        Ok(PayloadOut::Eob) => {
            if overran {
                return Err(ErrorKind::Truncated);
            }
            if n == 0 || hdr.orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            if let Some(st) = stats.as_deref_mut() {
                st.total_chunks += chunks;
                st.peak_scratch_bytes = st.peak_scratch_bytes.max(ws.scratch_bytes());
            }
            let end_bit = block_bit + (end_reg.bit_pos() - start_rem);
            use mibz2::bwt::InverseBwt;
            ws.seg_inv
                .invert_in_place(&mut ws.ll, &ws.counts, hdr.orig_ptr);
            let crc = finish_block(&ws.ll[..n], hdr.crc, k, out)?;
            Ok(ItemResult::Block { end_bit, crc })
        }
        Ok(PayloadOut::Stopped(_)) => {
            let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
            Ok(ItemResult::Block {
                end_bit: fb_end,
                crc: fb_crc,
            })
        }
        Err(kind) => {
            if overran {
                return Err(ErrorKind::Truncated);
            }
            Err(kind)
        }
    }
}

/// Whole multi-stream `.bz2` decode via the zero-`syms` fused pipeline.
pub fn decode_stream_fused<const CHUNK_POW2: usize>(
    data: &[u8],
    k: Kernels,
    cfg: FusedConfig,
    mut stats: Option<&mut CensusStats>,
) -> Result<Vec<u8>, Error> {
    let mut ws = WorkerScratch::default();
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let mut bit: u64 = 0;
    let mut first = true;
    let mut blocks: u64 = 0;

    loop {
        let byte_pos = (bit / 8) as usize;
        let rem = data.get(byte_pos..).unwrap_or(&[]);
        if rem.is_empty() {
            if first {
                return Err(Error {
                    kind: ErrorKind::Empty,
                    block: None,
                    bit: Some(bit),
                });
            }
            return Ok(out);
        }
        let level = match rem {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => {
                return Err(Error {
                    kind: if first {
                        ErrorKind::NotBz2
                    } else {
                        ErrorKind::TrailingData
                    },
                    block: None,
                    bit: Some(bit),
                });
            }
        };
        first = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let at = bit;
            let index = blocks;
            match decode_one_item_fused::<CHUNK_POW2>(
                data,
                at,
                level,
                k,
                cfg,
                &mut ws,
                &mut out,
                stats.as_deref_mut(),
            ) {
                Ok(ItemResult::End {
                    end_bit,
                    stored_crc,
                }) => {
                    if stored_crc != combined {
                        return Err(Error {
                            kind: ErrorKind::StreamCrc {
                                stored: stored_crc,
                                computed: combined,
                            },
                            block: Some(index),
                            bit: Some(at),
                        });
                    }
                    bit = end_bit.div_ceil(8) * 8;
                    break;
                }
                Ok(ItemResult::Block { end_bit, crc }) => {
                    combined = combined.rotate_left(1) ^ crc;
                    bit = end_bit;
                    blocks += 1;
                }
                Err(kind) => {
                    return Err(Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    });
                }
            }
        }
    }
}

/// Matched local unfused control (`unfused_local_1t`): identical vendored `Huff`, `Open`, and
/// `Segmented` kernels in this crate, materialising `syms: Vec<u16>` and `runs: Vec<u16>` across
/// the stage boundaries exactly as production `OpenCells` does.
pub fn decode_stream_unfused_local(
    data: &[u8],
    k: Kernels,
    mut peak_scratch_out: Option<&mut usize>,
) -> Result<Vec<u8>, Error> {
    let mut ws = WorkerScratch::default();
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let mut bit: u64 = 0;
    let mut first = true;
    let mut blocks: u64 = 0;

    loop {
        let byte_pos = (bit / 8) as usize;
        let rem = data.get(byte_pos..).unwrap_or(&[]);
        if rem.is_empty() {
            if first {
                return Err(Error {
                    kind: ErrorKind::Empty,
                    block: None,
                    bit: Some(bit),
                });
            }
            return Ok(out);
        }
        let level = match rem {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => {
                return Err(Error {
                    kind: if first {
                        ErrorKind::NotBz2
                    } else {
                        ErrorKind::TrailingData
                    },
                    block: None,
                    bit: Some(bit),
                });
            }
        };
        first = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let at = bit;
            let index = blocks;
            let base = (at / 8) as usize;
            let slice = data.get(base..).unwrap_or(&[]);
            let start_rem = at % 8;
            let mut br = Bits::at(slice, start_rem);

            let hdr = match read_header(&mut br, level, &mut ws.scan) {
                Ok(HeaderItem::End(stored_crc)) => {
                    if br.overran() {
                        return Err(Error {
                            kind: ErrorKind::Truncated,
                            block: Some(index),
                            bit: Some(at),
                        });
                    }
                    if stored_crc != combined {
                        return Err(Error {
                            kind: ErrorKind::StreamCrc {
                                stored: stored_crc,
                                computed: combined,
                            },
                            block: Some(index),
                            bit: Some(at),
                        });
                    }
                    let end_bit = at + (br.bit_pos() - start_rem);
                    bit = end_bit.div_ceil(8) * 8;
                    break;
                }
                Ok(HeaderItem::Block(h)) => {
                    if br.overran() {
                        return Err(Error {
                            kind: ErrorKind::Truncated,
                            block: Some(index),
                            bit: Some(at),
                        });
                    }
                    h
                }
                Err(kind) => {
                    return Err(Error {
                        kind: if br.overran() {
                            ErrorKind::Truncated
                        } else {
                            kind
                        },
                        block: Some(index),
                        bit: Some(at),
                    });
                }
            };

            ws.syms.clear();
            if ws.syms.capacity() < mibz2::block::MAX_SYMS {
                ws.syms.reserve(mibz2::block::MAX_SYMS);
            }
            let (res, end_reg) = {
                let mut sink = VecU16Sink(&mut ws.syms);
                decode_payload::<1024, _>(slice, &hdr, &mut ws.scan, &mut sink)
            };
            if end_reg.overran(slice) {
                return Err(Error {
                    kind: ErrorKind::Truncated,
                    block: Some(index),
                    bit: Some(at),
                });
            }
            if let Err(kind) = res {
                return Err(Error {
                    kind,
                    block: Some(index),
                    bit: Some(at),
                });
            }
            let end_bit = at + (end_reg.bit_pos() - start_rem);

            let syms_val = mibz2::block::Symbols {
                crc: hdr.crc,
                orig_ptr: hdr.orig_ptr,
                seq_to_unseq: hdr.seq_to_unseq,
                syms: std::mem::take(&mut ws.syms),
                eob: hdr.eob,
                max_len: hdr.max_len,
            };

            let block_crc = if runs::takes_runs(&syms_val) {
                let n = runs::front(&syms_val, &mut ws.runs, k).map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(at),
                })?;
                if syms_val.orig_ptr as usize >= n {
                    return Err(Error {
                        kind: ErrorKind::BadOrigPtr,
                        block: Some(index),
                        bit: Some(at),
                    });
                }
                let ok =
                    ws.open
                        .try_run_unfused(ws.runs.records(), n, syms_val.orig_ptr, &mut ws.buf);
                if !ok {
                    use mibz2::bwt::InverseBwt;
                    ws.seg_inv
                        .invert_runs(&ws.runs, n, syms_val.orig_ptr, &mut ws.buf, k);
                }
                finish_block(&ws.buf[..n], syms_val.crc, k, &mut out).map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(at),
                })?
            } else {
                let n =
                    mtf::mtf(&syms_val, &mut ws.ll, &mut ws.counts, k).map_err(|kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    })?;
                if syms_val.orig_ptr as usize >= n {
                    return Err(Error {
                        kind: ErrorKind::BadOrigPtr,
                        block: Some(index),
                        bit: Some(at),
                    });
                }
                use mibz2::bwt::InverseBwt;
                ws.seg_inv
                    .invert_in_place(&mut ws.ll, &ws.counts, syms_val.orig_ptr);
                finish_block(&ws.ll[..n], syms_val.crc, k, &mut out).map_err(|kind| Error {
                    kind,
                    block: Some(index),
                    bit: Some(at),
                })?
            };
            ws.syms = syms_val.syms;
            if let Some(pk) = peak_scratch_out.as_deref_mut() {
                *pk = (*pk).max(ws.scratch_bytes());
            }
            combined = combined.rotate_left(1) ^ block_crc;
            bit = end_bit;
            blocks += 1;
        }
    }
}

/// Single-item unfused local decoder (for matched 2T `unfused_par_2t` control alongside `v4_par_2t`).
pub fn decode_one_item_unfused_local(
    data: &[u8],
    block_bit: u64,
    level: u32,
    k: Kernels,
    ws: &mut WorkerScratch,
    out: &mut Vec<u8>,
) -> Result<ItemResult, ErrorKind> {
    let base = (block_bit / 8) as usize;
    let slice = data.get(base..).unwrap_or(&[]);
    let start_rem = block_bit % 8;
    let mut br = Bits::at(slice, start_rem);

    let hdr = match read_header(&mut br, level, &mut ws.scan) {
        Ok(HeaderItem::End(stored_crc)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            let end_bit = block_bit + (br.bit_pos() - start_rem);
            return Ok(ItemResult::End {
                end_bit,
                stored_crc,
            });
        }
        Ok(HeaderItem::Block(h)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            h
        }
        Err(kind) => {
            return Err(if br.overran() {
                ErrorKind::Truncated
            } else {
                kind
            });
        }
    };

    ws.syms.clear();
    if ws.syms.capacity() < mibz2::block::MAX_SYMS {
        ws.syms.reserve(mibz2::block::MAX_SYMS);
    }
    let (res, end_reg) = {
        let mut sink = VecU16Sink(&mut ws.syms);
        decode_payload::<1024, _>(slice, &hdr, &mut ws.scan, &mut sink)
    };
    if end_reg.overran(slice) {
        return Err(ErrorKind::Truncated);
    }
    res?;
    let end_bit = block_bit + (end_reg.bit_pos() - start_rem);

    let syms_val = mibz2::block::Symbols {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        seq_to_unseq: hdr.seq_to_unseq,
        syms: std::mem::take(&mut ws.syms),
        eob: hdr.eob,
        max_len: hdr.max_len,
    };

    let block_crc = if runs::takes_runs(&syms_val) {
        let n = runs::front(&syms_val, &mut ws.runs, k)?;
        if syms_val.orig_ptr as usize >= n {
            ws.syms = syms_val.syms;
            return Err(ErrorKind::BadOrigPtr);
        }
        let ok = ws
            .open
            .try_run_unfused(ws.runs.records(), n, syms_val.orig_ptr, &mut ws.buf);
        if !ok {
            use mibz2::bwt::InverseBwt;
            ws.seg_inv
                .invert_runs(&ws.runs, n, syms_val.orig_ptr, &mut ws.buf, k);
        }
        finish_block(&ws.buf[..n], syms_val.crc, k, out)
    } else {
        let n = mtf::mtf(&syms_val, &mut ws.ll, &mut ws.counts, k)?;
        if syms_val.orig_ptr as usize >= n {
            ws.syms = syms_val.syms;
            return Err(ErrorKind::BadOrigPtr);
        }
        use mibz2::bwt::InverseBwt;
        ws.seg_inv
            .invert_in_place(&mut ws.ll, &ws.counts, syms_val.orig_ptr);
        finish_block(&ws.ll[..n], syms_val.crc, k, out)
    };
    ws.syms = syms_val.syms;
    Ok(ItemResult::Block {
        end_bit,
        crc: block_crc?,
    })
}

/// V7 single-item decoder:
/// - Zero-replay Chunk-0 adaptive routing (`AdaptiveChunkMtf`) with inlined `second_inline`,
///   direct single-pass `u16` `Runs` emission, and unified `LocalSegScratch` (no `ws.seg_inv`).
/// - When `FUSED_POSTWALK` is true (V7b), streams `Open` 4-lane chunks and `Segmented` reversed
///   segments directly into `RleCrcStream`, eliminating chunk permutation, backward tail-shift,
///   `900 KiB` `ws.buf` materialisation on Segmented blocks, and cold L2/L3 CRC32 reads.
pub fn decode_one_item_v7<const CHUNK_POW2: usize, const FUSED_POSTWALK: bool>(
    data: &[u8],
    block_bit: u64,
    level: u32,
    k: Kernels,
    force_scalar_mtf: bool,
    ws: &mut WorkerScratch,
    out: &mut Vec<u8>,
    mut stats: Option<&mut CensusStats>,
) -> Result<ItemResult, ErrorKind> {
    use crate::adaptive_mtf::{AdaptiveChunkMtf, AdaptiveOutcome};
    use crate::seg_runs::{
        build_lf_and_walk_column, build_lf_and_walk_column_to_rle_crc, fill_and_walk_u16_runs,
        fill_and_walk_u16_runs_to_rle_crc,
    };

    let base = (block_bit / 8) as usize;
    let slice = data.get(base..).unwrap_or(&[]);
    let start_rem = block_bit % 8;
    let mut br = Bits::at(slice, start_rem);

    let hdr = match read_header(&mut br, level, &mut ws.scan) {
        Ok(HeaderItem::End(stored_crc)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            let end_bit = block_bit + (br.bit_pos() - start_rem);
            return Ok(ItemResult::End {
                end_bit,
                stored_crc,
            });
        }
        Ok(HeaderItem::Block(h)) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            h
        }
        Err(kind) => {
            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            return Err(kind);
        }
    };

    if let Some(st) = stats.as_deref_mut() {
        st.blocks += 1;
    }

    let bound = hdr.max_len;
    let is_column_block = hdr.n_sel * 50 > bound * 3 / 4;

    if !is_column_block {
        let is_runt = bound > 900_000 || hdr.n_sel * 50 < 4096;
        // Whole-block structural symbol bound: an Open block has `recs < 0.21 * n`, and
        // header `n_sel * 50` upper-bounds total symbols (literals + RUNA/RUNB). Routing
        // `n_sel * 50 > 0.28 * bound` straight to `CompactU16Runs` avoids both BWT-prefix
        // chunk-0 bias and `ws.open` allocation/replay on full non-Open blocks (`text`).
        let is_dense_hdr = !is_runt && hdr.n_sel * 50 > bound * 28 / 100;
        let try_open = !is_runt && !is_dense_hdr;
        if is_runt {
            if let Some(st) = stats.as_deref_mut() {
                st.direct_seg_runt += 1;
            }
        } else if is_dense_hdr {
            if let Some(st) = stats.as_deref_mut() {
                st.direct_seg_nsel += 1;
            }
        }
        let mut try_now = try_open;
        loop {
            let (res, overran, end_bit, n, recs, chunks, probe_routed_runs, outcome) = {
                let mut mtf_sink = AdaptiveChunkMtf::new(
                    &hdr.seq_to_unseq,
                    hdr.n_in_use,
                    bound,
                    hdr.n_sel,
                    hdr.orig_ptr,
                    try_now,
                    &mut ws.open,
                    &mut ws.buf,
                    &mut ws.probe_runs,
                    &mut ws.runs_u16,
                    &mut ws.counts,
                    !force_scalar_mtf,
                );
                let (res, end_reg) =
                    decode_payload::<CHUNK_POW2, _>(slice, &hdr, &mut ws.scan, &mut mtf_sink);
                let overran = end_reg.overran(slice);
                let end_bit = block_bit + (end_reg.bit_pos() - start_rem);
                let n = mtf_sink.n as usize;
                let recs = mtf_sink.recs;
                let chunks = mtf_sink.chunks_seen;
                let probe_routed_runs = mtf_sink.probe_routed_runs;
                let outcome = mtf_sink.into_outcome();
                (
                    res,
                    overran,
                    end_bit,
                    n,
                    recs,
                    chunks,
                    probe_routed_runs,
                    outcome,
                )
            };

            match res {
                Ok(PayloadOut::Eob) => {
                    if overran {
                        return Err(ErrorKind::Truncated);
                    }
                    match outcome {
                        AdaptiveOutcome::Open { f, ns, heads, over } => {
                            let strips = bound / (open::LIMIT as usize + 1) + 2;
                            if n == 0 || hdr.orig_ptr as usize >= n || over || ns > strips {
                                let (fb_end, fb_crc) =
                                    fallback_error_block(data, block_bit, level, k, out)?;
                                return Ok(ItemResult::Block {
                                    end_bit: fb_end,
                                    crc: fb_crc,
                                });
                            }
                            if let Some(c) = open::cap(recs, n, hdr.orig_ptr) {
                                if f.m <= c.m && ns <= c.strips {
                                    if let Some(st) = stats.as_deref_mut() {
                                        st.open_folded += 1;
                                        st.open_max_nsel = st.open_max_nsel.max(hdr.n_sel);
                                        st.total_chunks += chunks;
                                        st.peak_scratch_bytes =
                                            st.peak_scratch_bytes.max(ws.scratch_bytes());
                                    }
                                    let crc = if FUSED_POSTWALK {
                                        let computed = ws.open.finish_and_walk_folded_to_rle_crc(
                                            &f,
                                            ns,
                                            &heads,
                                            n,
                                            hdr.orig_ptr,
                                            &mut ws.buf,
                                            k,
                                            out,
                                        )?;
                                        if computed != hdr.crc {
                                            return Err(ErrorKind::BlockCrc {
                                                stored: hdr.crc,
                                                computed,
                                            });
                                        }
                                        computed
                                    } else {
                                        ws.open.finish_and_walk_folded(
                                            &f,
                                            ns,
                                            &heads,
                                            n,
                                            hdr.orig_ptr,
                                            &mut ws.buf,
                                        );
                                        finish_block(&ws.buf[..n], hdr.crc, k, out)?
                                    };
                                    return Ok(ItemResult::Block { end_bit, crc });
                                }
                            }
                            // Hybrid block passed Chunk-0 probe but missed final `open::cap`: exact replay.
                            if let Some(st) = stats.as_deref_mut() {
                                st.final_cap_replay_seg += 1;
                                st.bail_chunks_wasted += chunks;
                            }
                            try_now = false;
                            continue;
                        }
                        AdaptiveOutcome::Runs => {
                            if n == 0 || hdr.orig_ptr as usize >= n {
                                return Err(ErrorKind::BadOrigPtr);
                            }
                            if let Some(st) = stats.as_deref_mut() {
                                if probe_routed_runs {
                                    st.direct_seg_nsel += 1;
                                }
                                st.total_chunks += chunks;
                                st.peak_scratch_bytes =
                                    st.peak_scratch_bytes.max(ws.scratch_bytes());
                            }
                            let crc = if FUSED_POSTWALK {
                                let computed = fill_and_walk_u16_runs_to_rle_crc(
                                    &ws.runs_u16,
                                    &ws.counts,
                                    n,
                                    hdr.orig_ptr,
                                    &mut ws.buf,
                                    out,
                                    &mut ws.local_seg,
                                    k,
                                )?;
                                if computed != hdr.crc {
                                    return Err(ErrorKind::BlockCrc {
                                        stored: hdr.crc,
                                        computed,
                                    });
                                }
                                computed
                            } else {
                                fill_and_walk_u16_runs(
                                    &ws.runs_u16,
                                    &ws.counts,
                                    n,
                                    hdr.orig_ptr,
                                    &mut ws.buf,
                                    &mut ws.local_seg,
                                    k,
                                );
                                finish_block(&ws.buf[..n], hdr.crc, k, out)?
                            };
                            if let Some(st) = stats.as_deref_mut() {
                                st.peak_scratch_bytes =
                                    st.peak_scratch_bytes.max(ws.scratch_bytes());
                            }
                            return Ok(ItemResult::Block { end_bit, crc });
                        }
                    }
                }
                Ok(PayloadOut::Stopped(SinkStop::NotOpen)) => {
                    if let Some(st) = stats.as_deref_mut() {
                        st.bail_replay_seg += 1;
                        st.bail_chunks_wasted += chunks;
                    }
                    try_now = false;
                    continue;
                }
                Ok(PayloadOut::Stopped(SinkStop::Overflow)) => {
                    let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
                    return Ok(ItemResult::Block {
                        end_bit: fb_end,
                        crc: fb_crc,
                    });
                }
                Err(kind) => {
                    if overran {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(kind);
                }
            }
        }
    }

    // Column Segmented path (`random`, `records`): unified `ws.local_seg` (zero `ws.seg_inv`).
    if let Some(st) = stats.as_deref_mut() {
        st.direct_seg_col += 1;
    }
    let (res, end_reg, n, chunks) = {
        let mut mtf_sink = ChunkMtfColumn::new(
            &hdr.seq_to_unseq,
            bound,
            &mut ws.ll,
            &mut ws.counts,
            !force_scalar_mtf,
        );
        let (res, end_reg) =
            decode_payload::<CHUNK_POW2, _>(slice, &hdr, &mut ws.scan, &mut mtf_sink);
        (res, end_reg, mtf_sink.n, mtf_sink.chunks_seen)
    };
    let overran = end_reg.overran(slice);
    match res {
        Ok(PayloadOut::Eob) => {
            if overran {
                return Err(ErrorKind::Truncated);
            }
            if n == 0 || hdr.orig_ptr as usize >= n {
                return Err(ErrorKind::BadOrigPtr);
            }
            let end_bit = block_bit + (end_reg.bit_pos() - start_rem);
            let crc = if FUSED_POSTWALK {
                let computed = build_lf_and_walk_column_to_rle_crc(
                    &mut ws.ll,
                    &ws.counts,
                    hdr.orig_ptr,
                    out,
                    &mut ws.local_seg,
                    k,
                )?;
                if computed != hdr.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: hdr.crc,
                        computed,
                    });
                }
                computed
            } else {
                build_lf_and_walk_column(&mut ws.ll, &ws.counts, hdr.orig_ptr, &mut ws.local_seg, k);
                finish_block(&ws.ll[..n], hdr.crc, k, out)?
            };
            if let Some(st) = stats.as_deref_mut() {
                st.total_chunks += chunks;
                st.peak_scratch_bytes = st.peak_scratch_bytes.max(ws.scratch_bytes());
            }
            Ok(ItemResult::Block { end_bit, crc })
        }
        Ok(PayloadOut::Stopped(_)) => {
            let (fb_end, fb_crc) = fallback_error_block(data, block_bit, level, k, out)?;
            Ok(ItemResult::Block {
                end_bit: fb_end,
                crc: fb_crc,
            })
        }
        Err(kind) => {
            if overran {
                Err(ErrorKind::Truncated)
            } else {
                Err(kind)
            }
        }
    }
}

/// Whole multi-stream `.bz2` decode via V7 (`FUSED_POSTWALK = false` for V7a, `true` for V7b).
pub fn decode_stream_v7<const CHUNK_POW2: usize, const FUSED_POSTWALK: bool>(
    data: &[u8],
    k: Kernels,
    force_scalar_mtf: bool,
    mut stats: Option<&mut CensusStats>,
) -> Result<Vec<u8>, Error> {
    let mut ws = WorkerScratch::default();
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    let mut bit: u64 = 0;
    let mut first = true;
    let mut blocks: u64 = 0;

    loop {
        let byte_pos = (bit / 8) as usize;
        let rem = data.get(byte_pos..).unwrap_or(&[]);
        if rem.is_empty() {
            if first {
                return Err(Error {
                    kind: ErrorKind::Empty,
                    block: None,
                    bit: Some(bit),
                });
            }
            return Ok(out);
        }
        let level = match rem {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => {
                return Err(Error {
                    kind: if first {
                        ErrorKind::NotBz2
                    } else {
                        ErrorKind::TrailingData
                    },
                    block: None,
                    bit: Some(bit),
                });
            }
        };
        first = false;
        bit += 32;
        let mut combined: u32 = 0;

        loop {
            let at = bit;
            let index = blocks;
            match decode_one_item_v7::<CHUNK_POW2, FUSED_POSTWALK>(
                data,
                at,
                level,
                k,
                force_scalar_mtf,
                &mut ws,
                &mut out,
                stats.as_deref_mut(),
            ) {
                Ok(ItemResult::End {
                    end_bit,
                    stored_crc,
                }) => {
                    if stored_crc != combined {
                        return Err(Error {
                            kind: ErrorKind::StreamCrc {
                                stored: stored_crc,
                                computed: combined,
                            },
                            block: Some(index),
                            bit: Some(at),
                        });
                    }
                    bit = end_bit.div_ceil(8) * 8;
                    break;
                }
                Ok(ItemResult::Block { end_bit, crc }) => {
                    combined = combined.rotate_left(1) ^ crc;
                    bit = end_bit;
                    blocks += 1;
                }
                Err(kind) => {
                    return Err(Error {
                        kind,
                        block: Some(index),
                        bit: Some(at),
                    });
                }
            }
        }
    }
}
