use crate::rolling::Roll;
const LITERAL: u32 = 1 << 31;
#[derive(Clone, Default)]
pub struct Dual {
    pub words: Vec<u32>,
    pub source: Vec<u8>,
    pub n: usize,
}
impl Dual {
    pub fn make(r: &Roll) -> Self {
        let mut d = 0;
        let mut t = Self {
            source: r.seed.clone(),
            n: r.n,
            ..Default::default()
        };
        for &op in &r.map.ops {
            let p = (op >> 6) as usize;
            let arg = if p > d {
                assert!(p >= d + 32);
                LITERAL | (op - ((r.map.start as u32) << 6))
            } else {
                assert!(p < d);
                op
            };
            t.words.push(arg);
            d += (op & 63) as usize;
        }
        t.source.resize(r.seed.len() + 32, 0);
        assert_eq!(d, r.n);
        t
    }
    pub fn expand(&self, out: &mut Vec<u8>, base: usize) {
        out.resize(base + self.n + 32, 0);
        self.fill(&mut out[base..]);
        out.truncate(base + self.n);
    }
    #[inline(never)]
    pub fn fill(&self, dst: &mut [u8]) {
        let mut d = 0;
        for &op in &self.words {
            let p = ((op & !LITERAL) >> 6) as usize;
            let src = if op & LITERAL != 0 {
                &self.source[..]
            } else {
                &dst[..]
            };
            let word: [u8; 32] = src[p..p + 32].try_into().unwrap();
            dst[d..d + 32].copy_from_slice(&word);
            d += (op & 63) as usize;
        }
        assert_eq!(d, self.n);
    }
}
