//! Enclose a monotone occurrence graph by little rectangles.
//! A rectangle can be long at almost no cost in rank uncertainty.
use crate::suspect::Ranges;
const M: u64 = (1 << 20) - 1;
#[derive(Clone, Copy, Debug)]
struct Band(u64);
impl Band {
    #[inline]
    fn new(x: u32, z: u32, r: u32) -> Self {
        debug_assert!(x < z && z < 1 << 20 && r < 1 << 20);
        Self((x as u64) | ((z as u64) << 20) | ((r as u64) << 40))
    }
    #[inline]
    fn get(self) -> (u32, u32, u32) {
        (
            (self.0 & M) as u32,
            ((self.0 >> 20) & M) as u32,
            (self.0 >> 40) as u32,
        )
    }
}
pub struct Cover {
    bands: [Vec<Band>; 256],
    pub c: [u32; 257],
}
impl Default for Cover {
    fn default() -> Self {
        Self {
            bands: std::array::from_fn(|_| Vec::new()),
            c: [0; 257],
        }
    }
}
impl Cover {
    pub fn fill(&mut self, g: u32, limit: u32, runs: impl Iterator<Item = (u8, u32)>) {
        for b in &mut self.bands {
            b.clear();
        }
        self.c.fill(0);
        let mut x = 0;
        for (a, w) in runs {
            let i = a as usize;
            let b = &mut self.bands[i];
            let r = self.c[i + 1];
            self.c[i + 1] += w;
            let z = x + w;
            if let Some(last) = b.last_mut() {
                let (begin, prev, y) = last.get();
                let h = r + w - y;
                if x - prev < limit && h.min(z - begin - h) <= g {
                    *last = Band::new(begin, z, y);
                    x = z;
                    continue;
                }
            }
            b.push(Band::new(x, z, r));
            x = z;
        }
        for i in 0..256 {
            self.c[i + 1] += self.c[i];
        }
    }
    pub fn count(&self) -> usize {
        self.bands.iter().map(Vec::len).sum()
    }
    pub fn capacity(&self) -> usize {
        self.bands.iter().map(Vec::capacity).sum()
    }
    pub fn bracket(&self, a: usize, p: u32) -> (u32, u32) {
        let b = &self.bands[a];
        let i = b.partition_point(|q| (q.0 & M) < p as u64);
        if i == 0 {
            return (0, 0);
        }
        let (x, z, r) = b[i - 1].get();
        let s = b.get(i).map_or(self.c[a + 1] - self.c[a], |v| v.get().2);
        if p >= z {
            return (s, s);
        }
        // x<p<z and both x,z-1 contribute a.
        let lo = (r + 1).max(s.saturating_sub(z - p));
        let hi = (s - 1).min(r + (p - x));
        (lo, hi)
    }
    pub fn equal(&self, k: usize) -> Ranges {
        assert!(k > 0);
        std::array::from_fn(|a| {
            let start = self.c[a];
            let (mut lo, mut hi) = (start, self.c[a + 1]);
            for _ in 1..k {
                if lo == hi {
                    break;
                }
                lo = start + self.bracket(a, lo).0;
                hi = start + self.bracket(a, hi).1;
            }
            (lo, hi)
        })
    }
}
