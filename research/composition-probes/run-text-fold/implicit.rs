//! Lazy reverse expressions. A u32 names one predecessor and its byte,
//! or a terminal output port. There is one entry per original maximal run.
use super::acquire::A;
const ID: u32 = (1 << 20) - 1;
const STOP: u32 = 1 << 31;
#[derive(Default)]
pub struct B {
    domain: Vec<u32>,
    image: Vec<u64>,
    pub back: Vec<u32>,
    pub groups: Vec<[u32; 3]>,
    pub args: Vec<u32>,
    pub primary: (u32, u32),
}
impl B {
    pub fn memory(&self) -> usize {
        4 * (self.domain.capacity()
            + self.back.capacity()
            + self.args.capacity()
            + 3 * self.groups.capacity())
            + 8 * self.image.capacity()
    }
    #[inline(never)]
    pub fn scatter(&mut self, raw: &[u16], p: u32) {
        let mut counts = [0usize; 256];
        self.domain.clear();
        self.domain.reserve(raw.len());
        let mut pos = 0;
        let mut it = raw.iter().copied().peekable();
        while let Some(x) = it.next() {
            let c = (x >> 8) as usize;
            let mut w = (x & 255) as u32;
            // Real bzip2 alphabet is injective. Only a capped record
            // can have the same successor, checked when loading blocks.
            if w == 127 {
                while let Some(&y) = it.peek() {
                    if y >> 8 != x >> 8 {
                        break;
                    }
                    w += (y & 255) as u32;
                    it.next();
                }
            }
            if p.wrapping_sub(pos) < w {
                self.primary = (self.domain.len() as u32, p - pos)
            }
            pos += w;
            self.domain.push((w << 8) | c as u32);
            counts[c] += 1;
        }
        let mut sum = 0;
        for x in &mut counts {
            let y = *x;
            *x = sum;
            sum += y
        }
        self.image.resize(sum, 0);
        for (i, &r) in self.domain.iter().enumerate() {
            let c = r as u8;
            let pos = &mut counts[c as usize];
            self.image[*pos] = ((r as u64 >> 8) << 32) | ((c as u64) << 20) | i as u64;
            *pos += 1
        }
    }
    #[inline(never)]
    pub fn zip(&mut self) {
        self.groups.clear();
        self.args.clear();
        let r = self.domain.len();
        self.back.resize(r, 0);
        let mut i = 0;
        let mut j = 0;
        while j < r {
            let x = self.image[i];
            let mut a = (x >> 32) as u32;
            let mut b = self.domain[j] >> 8;
            self.back[j] = x as u32;
            i += 1;
            j += 1;
            if a != b {
                let u = j - 1;
                let s = self.args.len();
                self.args.push(x as u32);
                while a != b {
                    if a < b {
                        let x = self.image[i];
                        i += 1;
                        self.args.push(x as u32);
                        a += (x >> 32) as u32;
                    } else {
                        b += self.domain[j] >> 8;
                        j += 1;
                    }
                }
                self.back[u..j].fill(STOP | self.groups.len() as u32);
                self.groups.push([s as u32, u as u32, (j - u) as u32])
            }
        }
    }
    // Optimistic: visit every dependency, do not emit, do not count the
    // cost of making these bytes part of a completed parent expression.
    #[inline(never)]
    pub fn touch(&self) -> (usize, u32) {
        let mut len = 0;
        let mut sum = 0u32;
        for &x in &self.args {
            let mut u = x;
            while u < STOP {
                len += 1;
                sum = sum.wrapping_add(u >> 20);
                u = self.back[(u & ID) as usize]
            }
        }
        (len, sum)
    }
    pub fn check(&self, a: &A) {
        assert_eq!(a.runs, self.domain);
        assert_eq!(a.back, self.back);
        assert_eq!(a.primary, self.primary);
        assert_eq!(self.args.len(), a.chains.len());
        assert_eq!(self.groups.len(), a.groups.len());
        let mut k = 0;
        for (h, g) in self.groups.iter().zip(&a.groups) {
            assert_eq!(h, &[k, g.output, g.b]);
            for &x in &a.image[g.input as usize..(g.input + g.a) as usize] {
                assert_eq!(self.args[k as usize], x as u32);
                k += 1;
            }
        }
        assert_eq!(
            self.touch(),
            (a.runs.len(), a.tape.iter().map(|&v| v as u32).sum())
        )
    }
}
