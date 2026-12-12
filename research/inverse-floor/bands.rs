// Extra inspection in a separate scratch build, never in src/.
impl Supply {
    pub fn arbitrary(&mut self, col: &[u8], p: u32, h: u32) {
        let mut r: Vec<u16> = vec![];
        for &a in col {
            let b = u16::from(a) << 8;
            if let Some(x) = r.last_mut() {
                if *x & 0xff00 == b && *x & 255 < 127 {
                    *x += 1;
                    continue;
                }
            }
            r.push(b + 1);
        }
        self.n = col.len();
        let (stats, mark, bits) = self
            .kernel
            .construct_capped::<true, true>(
                &r,
                records_injective(&r),
                col.len() as u32,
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
    pub fn kept(&self, p: u32, h: u32, mut f: impl FnMut(u8, u32, u32)) {
        each_run(self.runs.records(), p, h, |a, x, w, keep| {
            if keep {
                f(a, x, w)
            }
        });
    }
    pub fn column_bytes(&self) -> Vec<u8> {
        let mut col = Vec::with_capacity(self.n);
        maximal(self.runs.records(), |a, _, w| {
            col.resize(col.len() + w as usize, a)
        });
        col
    }
    pub fn ribbons(&self, mut f: impl FnMut(usize, usize, usize, u32)) {
        let mut at = 0;
        for &b in &self.kernel.bands {
            let end = b.end() as usize;
            f(at, b.dst() as usize, end - at, b.code());
            at = end;
        }
        assert_eq!(at, self.m);
    }
}
