//! Scratch-only alternatives using the same last column, counts and primary row.
#![forbid(unsafe_code)]
use crate::bwt::{self, InverseBwt, SegScratch, Segmented, TVector};
use crate::runs::Runs;

#[derive(Default)]
pub(super) struct OtherColumns<const MODE: u8> {
    standard: Segmented,
    tt: TVector,
    seg: SegScratch,
}

impl<const MODE: u8> InverseBwt for OtherColumns<MODE> {
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        self.standard.invert_runs(r, n, p, out, k)
    }

    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.standard.invert(ll, counts, p, out);
    }

    #[inline(never)]
    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], p: u32) -> bool {
        if ll.len() < bwt::MIN_SEGMENTED {
            return self.standard.invert_in_place(ll, counts, p);
        }
        if MODE < 3 {
            bwt::build(ll, counts, &mut self.tt);
        } else if !bwt::build_lf(ll, counts, &mut self.tt) {
            return self.standard.invert_in_place(ll, counts, p);
        }
        match MODE {
            0 => bwt::walk_fast(&self.tt, p, ll, &mut self.seg),
            1 => bwt::walk_segments_flagged(&mut self.tt, p, ll, &mut self.seg),
            2 => bwt::walk_segments_room(&mut self.tt, p, ll, &mut self.seg),
            3 => bwt::walk_back(&self.tt, p, ll),
            4 => bwt::probe_reverse_without_prefetch(&mut self.tt, p, ll, &mut self.seg),
            _ => unreachable!(),
        }
        true
    }
}
