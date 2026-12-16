// Included in the staged open.rs, which owns the private OSF tour.
impl<const FORCED: bool> OpenCellsOf<FORCED> {
    pub(crate) fn invert_projected(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
        runs: &mut Vec<crate::rle::Run>,
    ) -> (bool, Option<(usize, u32)>) {
        use commit::Status;
        self.open.tour.status = Status::Project(k);
        runs.clear();
        std::mem::swap(&mut self.open.tour.runs, runs);
        let ok = self.invert_runs(r, n, p, out, k);
        std::mem::swap(&mut self.open.tour.runs, runs);
        match std::mem::take(&mut self.open.tour.status) {
            Status::Ready(length, sum) => (ok, Some((length, sum))),
            Status::Rebuild => {
                out.clear();
                (self.invert_runs(r, n, p, out, k), None)
            }
            _ => (ok, None),
        }
    }
}
