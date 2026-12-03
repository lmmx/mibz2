#![forbid(unsafe_code)]
//! Separable `#2391` dense-anchor kernel adapter plugged directly into production's
//! `mibz2::bwt::InverseBwt` / `mibz2::parallel::StreamDecoder::new_lazy_as` scanner-worker
//! pipeline (`P1_ship_v2kernel`).
//!
//! Quantifies the separable kernel gain inside production's existing `InverseBwt` trait boundary
//! (where `StreamDecoder` still materializes `bwt_out` and runs separate `unrle` + `crc32`),
//! contrasting directly against `V1`/`V2` (where `CO-L1RC` fuses `RLE1+CRC32` into the 16 KiB
//! L1d slab with `0 B` `bwt_out`).

use crate::open_core::{CycleWalkMode, OpenFwdKernel};
use mibz2::bwt::{InverseBwt, LazyCells};
use mibz2::parallel::{self, StreamDecoder};
use mibz2::runs::Runs;
use mibz2::{ErrorKind, Kernels};

#[derive(Default)]
pub struct DenseAnchorOpenCells {
    open: OpenFwdKernel,
    fallback: LazyCells,
}

impl InverseBwt for DenseAnchorOpenCells {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.fallback.invert(ll, counts, orig_ptr, out);
    }

    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {
        self.fallback.invert_in_place(ll, counts, orig_ptr)
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        if self
            .open
            .invert_runs_bwt_only(r, n, orig_ptr, CycleWalkMode::COMP_A32_K12_DUAL2INL, out)
        {
            return true;
        }
        self.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}

/// Decode a `.bz2` stream through production's exact `StreamDecoder::new_lazy_as` (for `t > 1`)
/// or `mibz2::decode_with` (for `t == 1`) using `DenseAnchorOpenCells` (`P1_ship_v2kernel`).
pub fn decode_stream_adapter_into(
    data: &[u8],
    threads: usize,
    out: &mut Vec<u8>,
) -> Result<(), ErrorKind> {
    out.clear();
    let k = Kernels::detect();
    if threads <= 1 {
        let decoded = mibz2::decode_with::<DenseAnchorOpenCells>(data, k).map_err(|e| e.kind)?;
        out.extend_from_slice(&decoded);
        return Ok(());
    }
    let slots = parallel::SLOTS_PER_THREAD * threads.max(1);
    let dec = StreamDecoder::new_lazy_as::<DenseAnchorOpenCells>(threads, slots, k);
    let res = std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let r = loop {
            match dec.read_block(spent) {
                Ok(None) => break Ok(()),
                Ok(Some(b)) => {
                    out.extend_from_slice(&b);
                    spent = b;
                }
                Err(e) => break Err(e.kind),
            }
        };
        dec.cancel();
        r
    });
    res
}
