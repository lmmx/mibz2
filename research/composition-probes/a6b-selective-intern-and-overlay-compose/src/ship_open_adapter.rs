#![forbid(unsafe_code)]
//! Shipped-pipeline `InverseBwt` adapter (`OptOpenCells<POLICY>`) plugging our experimental
//! A6b `EndpointMode` engines directly into unmodified `mibz2::BzReader::parallel_workers_with`
//! with exact `OpenCells` admission (`open_cap`, `within_cap` in `[0.15, 0.21)`), `Slot4 OutQ16`,
//! `W4` lanes, and `Segmented` fallback.

use crate::open_core::{A6bEngine, DictPolicy, EndpointMode, Kernel, OpenConfig};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;

/// Policy tags for const-generic `OptOpenCells<const TAG: u8>` instantiation.
pub const SHIP_ORIG_NARROW: u8 = 0;
pub const SHIP_AOS6_ORIG24K: u8 = 1;
pub const SHIP_AOS6H_ORIG24K: u8 = 2;
pub const SHIP_AOS6H_ZEROHASH: u8 = 3;
pub const SHIP_AOS6H_PERCH_FULL: u8 = 4;
pub const SHIP_AOS6H_PERCH_SHORT: u8 = 5;
pub const SHIP_AOS6H_DIGRAM: u8 = 6;
pub const SHIP_AOS6H_DIGRAM_SHORT: u8 = 7;
pub const SHIP_AOS8I7_ZEROHASH: u8 = 8;
pub const SHIP_AOS8I7_PERCH_FULL: u8 = 9;
pub const SHIP_AOS8I7_PERCH_SHORT: u8 = 10;
pub const SHIP_AOS8I7_DIGRAM: u8 = 11;
pub const SHIP_AOS8I7_DIGRAM_SHORT: u8 = 12;
pub const SHIP_AOS6FP_U128: u8 = 13;
pub const SHIP_AOS6FP_LPAIR: u8 = 14;
pub const SHIP_AOS6FP_ALLPAIR: u8 = 15;

#[inline(always)]
pub const fn endpoint_for_tag(tag: u8) -> EndpointMode {
    match tag {
        SHIP_ORIG_NARROW => EndpointMode::PackedNarrow,
        SHIP_AOS6_ORIG24K => EndpointMode::OverlaidAos6,
        SHIP_AOS6H_ORIG24K => EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::Orig24K)),
        SHIP_AOS6H_ZEROHASH => EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::ZeroHash)),
        SHIP_AOS6H_PERCH_FULL => EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChFull)),
        SHIP_AOS6H_PERCH_SHORT => EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::PerChShortOnly)),
        SHIP_AOS6H_DIGRAM => EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramDirect)),
        SHIP_AOS6H_DIGRAM_SHORT => {
            EndpointMode::Exp(A6bEngine::Aos6Hot(DictPolicy::DigramPlusPerChShort))
        }
        SHIP_AOS8I7_ZEROHASH => EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::ZeroHash)),
        SHIP_AOS8I7_PERCH_FULL => EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChFull)),
        SHIP_AOS8I7_PERCH_SHORT => {
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::PerChShortOnly))
        }
        SHIP_AOS8I7_DIGRAM => EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramDirect)),
        SHIP_AOS8I7_DIGRAM_SHORT => {
            EndpointMode::Exp(A6bEngine::Aos8Inline7(DictPolicy::DigramPlusPerChShort))
        }
        SHIP_AOS6FP_U128 => EndpointMode::Exp(A6bEngine::Aos6FastPerCh(0)),
        SHIP_AOS6FP_LPAIR => EndpointMode::Exp(A6bEngine::Aos6FastPerCh(1)),
        SHIP_AOS6FP_ALLPAIR => EndpointMode::Exp(A6bEngine::Aos6FastPerCh(2)),
        _ => EndpointMode::OverlaidAos6,
    }
}

/// Drop-in `InverseBwt` adapter matching shipped `mibz2::bwt::OpenCells` admission,
/// `Slot4 OutQ16` first pass, `W4` lanes walk, and `Segmented` fallback, varying ONLY A6b.
#[derive(Default)]
pub struct OptOpenCells<const TAG: u8> {
    open: Kernel,
    fallback: Segmented,
}

impl<const TAG: u8> InverseBwt for OptOpenCells<TAG> {
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let recs = r.records();
        let cfg = OpenConfig::for_ship_open(endpoint_for_tag(TAG));
        if self.open.try_run_records(recs, n, p, cfg, out) {
            return true;
        }
        self.fallback.invert_runs(r, n, p, out, k)
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }

    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        self.fallback.invert_in_place(l, c, p)
    }

    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        self.fallback
            .invert_checkpointed(l, c, checkpoints, p, out);
    }
}
