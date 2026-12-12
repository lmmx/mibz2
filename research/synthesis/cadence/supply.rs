// Appended to the archived open.rs after the seam and tour adaptations.
#[derive(Clone)]
pub struct Sheet {
    pub slots: Vec<[u8; 16]>,
    pub lens: Vec<u8>,
    pub raw: Vec<u8>,
    pub ids: Vec<u16>,
    pub n: usize,
}

impl Sheet {
    #[inline(always)]
    pub fn lookup(&self, i: usize) -> &[u8] {
        let l = self.lens[i];
        if l == LONG {
            long_word(&self.slots[i], &self.raw)
        } else {
            &self.slots[i][..l as usize]
        }
    }
    pub fn resident(&self) -> usize {
        self.slots.len() * 16 + self.lens.len() + self.raw.len() + self.ids.len() * 2
    }
    pub fn render(&self, out: &mut Vec<u8>, base: usize) {
        out.resize(base + self.n + 16, 0);
        let mut t = base;
        for &num in &self.ids {
            let i = num as usize;
            let l = self.lens[i];
            if l <= 16 {
                out[t..t + 16].copy_from_slice(&self.slots[i]);
                t += l as usize;
            } else {
                let x = long_word(&self.slots[i], &self.raw);
                out[t..t + x.len()].copy_from_slice(x);
                t += x.len();
            }
        }
        assert_eq!(t, base + self.n);
        out.truncate(t);
    }
}
pub struct Snapshots {
    raw: Runs,
    k: Kernel,
    out: Vec<u8>,
}
impl Default for Snapshots {
    fn default() -> Self {
        Self {
            raw: Runs::default(),
            k: Kernel::default(),
            out: vec![],
        }
    }
}
impl Snapshots {
    pub fn read(
        &mut self,
        b: &crate::block::Symbols,
        kr: crate::Kernels,
    ) -> Option<(Sheet, Sheet)> {
        if !crate::runs::takes_runs(b) {
            return None;
        }
        let n = crate::runs::front(b, &mut self.raw, kr).unwrap();
        let p = b.orig_ptr;
        if n < 65536 {
            return None;
        }
        let r = self.raw.records();
        let cap = OpenCellsOf::<false>::cap(r.len(), n, p)?;
        let k = &mut self.k;
        let (stats, mark, bits) = k.construct_capped::<true, true>(
            r,
            records_injective(r),
            n as u32,
            p,
            LIMIT,
            cap,
            &mut self.out,
        )?;
        let m = stats.retained;
        if k.predecessor.is_some() || !k.extra.is_empty() {
            return None;
        }
        let project = |k: &mut Kernel, n: usize| -> Option<Sheet> {
            let ids = tour::capture(k, n, m, mark, bits)?;
            Some(Sheet {
                slots: k.inline16.clone(),
                lens: k.lens.clone(),
                raw: k.spelling.clone(),
                ids,
                n,
            })
        };
        let a = project(k, n)?;
        let (l, _) = compile_seams(k, stats, mark, bits, n)?;
        let z = project(k, l)?;
        Some((a, z))
    }
}
