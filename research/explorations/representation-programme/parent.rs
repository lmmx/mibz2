// Scratch-only access at the exact cut before try_walk_settle.
impl Kernel {
    pub(crate) fn programme_parent(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<usize> {
        let recs = r.records();
        let cap = OpenCells::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        let built = self.construct_and_record::<true, true>(
            recs,
            r.is_injective() || records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            out,
            k.avx2,
        )?;
        std::hint::black_box((&*self, &*out, built));
        Some(built.0.retained)
    }
}
