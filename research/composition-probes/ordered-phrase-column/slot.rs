// Appended to open.rs in the disposable export only.
#[derive(Default)]
pub struct PassProbe {
    decoder: OpenCells,
    out: Vec<u8>,
    avx2: bool,
}
impl PassProbe {
    pub fn setup(&mut self, records: &[u16], n: usize) {
        assert!(records_injective(records));
        self.avx2 = crate::Kernels::detect().avx2;
        assert!(self.avx2);
        self.out.resize(n + INLINE, 0);
    }
    #[inline(never)]
    pub fn slot(&mut self, records: &[u16], p: u32) -> (usize, usize) {
        let cap = OpenCells::cap(records.len(), self.out.len() - INLINE, p).unwrap();
        let (first, ns, heads, over) =
            self.decoder
                .open
                .construct_first_slot8(records, p, cap, &mut self.out, self.avx2);
        assert!(!over && first.m <= cap.m && ns <= cap.strips);
        std::hint::black_box((&first, &heads, &self.out, &self.decoder.open.edges));
        (first.m as usize, ns)
    }
}
