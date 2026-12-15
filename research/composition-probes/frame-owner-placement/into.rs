//! Sole call site for the safe slice version. The caller still owns the
//! unmodified records on refusal and can reconstruct any discarded scratch.
#![forbid(unsafe_code)]
use super::*;

impl OpenCellsOf<false> {
    pub(crate) fn direct_slice(&mut self, r: &Runs, n: usize, p: u32, out: &mut [u8]) -> bool {
        let records = r.records();
        let Some(cap) = Self::cap(records.len(), n, p) else {
            return false;
        };
        if n > out.len() {
            return false;
        }
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(records.len(), n)
            && !within_cap(records, p, LIMIT, cap)
        {
            return false;
        }
        let target = &mut out[..n];
        let open = &mut self.open;
        let Some((stats, mark, bits)) = open.construct_slice::<true, true>(
            records,
            records_injective(records),
            n as u32,
            p,
            LIMIT,
            cap,
            target,
        ) else {
            return false;
        };
        open.tour.slice_walk(
            &mut open.edges[..stats.retained],
            open.predecessor.is_none() && open.extra.is_empty(),
            mark,
            bits,
            &open.inline16,
            &open.lens,
            &open.spelling,
            n,
            target,
        )
    }
}
