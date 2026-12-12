// Appended in a scratch copy of open.rs.
#[derive(Default)]
pub struct Supply {
    kernel: Kernel,
    runs: Runs,
    buffer: Vec<u8>,
    m: usize,
    n: usize,
    mark: u32,
    bits: u32,
}
pub struct View<'a> {
    pub edges: &'a [u32],
    pub extra: &'a [u32],
    pub slots: &'a [[u8; INLINE]],
    pub lens: &'a [u8],
    pub spelling: &'a [u8],
    pub before: Option<u32>,
    pub mark: u32,
    pub n: usize,
    pub bits: u32,
}
impl Supply {
    pub fn front(&mut self, b: &crate::block::Symbols, k: Kernels) {
        self.n = crate::runs::front(b, &mut self.runs, k).unwrap();
    }
    pub fn construct(&mut self, p: u32, h: u32) {
        assert!(p < self.n as u32);
        let r = self.runs.records();
        let (stats, mark, bits) = self
            .kernel
            .construct_capped::<true, true>(
                r,
                records_injective(r),
                self.n as u32,
                p,
                h,
                Cap::NONE,
                &mut self.buffer,
            )
            .unwrap();
        self.m = stats.retained;
        self.mark = mark;
        self.bits = bits;
    }
    pub fn view(&self) -> View<'_> {
        let a = &self.kernel;
        View {
            edges: &a.edges[..self.m],
            extra: &a.extra,
            slots: &a.inline16,
            lens: &a.lens,
            spelling: &a.spelling,
            before: a.predecessor,
            mark: self.mark,
            n: self.n,
            bits: self.bits,
        }
    }
    pub fn walk(&mut self) -> &[u8] {
        self.kernel
            .walk(self.n, self.m, self.mark, self.bits, &mut self.buffer);
        &self.buffer
    }
}
impl View<'_> {
    #[inline(always)]
    pub fn word(&self, i: usize) -> &[u8] {
        let len = self.lens[i];
        if len == LONG {
            long_word(&self.slots[i], self.spelling)
        } else {
            &self.slots[i][..len as usize]
        }
    }
    // Deliver whole codes, then at most one proper prefix.
    pub fn visit(&self, mut f: impl FnMut(usize, &[u8])) {
        let mask = (1 << self.bits) - 1;
        let mut before = self.before.unwrap_or(0);
        let mut j = self.mark;
        let mut remain = self.n;
        while remain > 0 {
            let edge = self.edges[j as usize];
            let code = if self.extra.is_empty() {
                edge >> self.bits
            } else {
                self.extra[j as usize]
            } as usize;
            let s = self.word(code);
            let size = s.len().min(remain);
            assert!(size > 0);
            f(code, &s[..size]);
            remain -= size;
            (before, j) = (
                if self.before.is_some() { j } else { 0 },
                (edge & mask) ^ before,
            );
        }
    }
}
impl Supply {
    pub fn links(&mut self) -> &mut [u32] {
        &mut self.kernel.edges[..self.m]
    }
}
