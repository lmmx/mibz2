// Per-block disjoint loans, aligned in the logical stream.
use mibz2::{crc, ErrorKind, Kernels};
const PATCH: u32 = 1 << 31;
#[derive(Default)]
pub struct Windows {
    pub body: Vec<u8>,
    pub patch: Vec<u8>,
    pub views: Vec<(u32, u32)>,
}
impl Windows {
    pub fn begin(&mut self) {
        self.patch.clear();
        self.views.clear();
    }
    #[inline]
    fn add(&mut self, a: usize, b: usize, patch: bool) {
        if a < b {
            assert!(b < PATCH as usize);
            self.views
                .push((a as u32 | if patch { PATCH } else { 0 }, b as u32));
        }
    }
    pub fn whole(&mut self, a: usize) {
        self.add(a, self.body.len(), false);
    }
    pub fn view(&self, i: usize) -> &[u8] {
        let (a, b) = self.views[i];
        let v = if a & PATCH != 0 {
            &self.patch
        } else {
            &self.body
        };
        &v[(a & !PATCH) as usize..b as usize]
    }
    pub fn checksum(&self, start: usize, k: Kernels) -> u32 {
        let mut v = !0;
        for i in start..self.views.len() {
            v = crc::update_with(v, self.view(i), k);
        }
        !v
    }
    // Appended block occupies body[base..]. A determines the logical
    // endpoint alignment, not the actual pointer alignment.
    pub fn cut<const A: usize>(
        &mut self,
        base: usize,
        tmp: &mut Vec<(u32, u8, u8)>,
        k: Kernels,
    ) -> Result<usize, ErrorKind> {
        mibz2::scan_counts(&self.body[base..], tmp, k)?;
        Ok(self.cut_known::<A>(base, tmp))
    }
    fn cut_known<const A: usize>(&mut self, base: usize, events: &[(u32, u8, u8)]) -> usize {
        assert!(A > 0 && A % 8 == 0);
        let mut copied = 0;
        let mut lo = base;
        let mut pending: Option<usize> = None;
        for &(j, c, extra) in events {
            let p = base + j as usize + 4;
            if let Some(a) = pending {
                let count = (A - (self.patch.len() - a) % A) % A;
                let take = count.min(p - lo);
                self.patch.extend_from_slice(&self.body[lo..lo + take]);
                copied += take;
                lo += take;
                if count > take {
                    self.patch.resize(self.patch.len() + extra as usize, c);
                    lo = p + 1;
                    continue;
                }
                self.add(a, self.patch.len(), true);
                pending = None;
            }
            if extra == 1 {
                self.body[p] = c;
                continue;
            }
            let len = (p - lo) % A;
            let limit = p - len;
            self.add(lo, limit, false);
            copied += len;
            if extra == 0 {
                self.body.copy_within(limit..p, limit + 1);
                lo = limit + 1;
            } else {
                let a = self.patch.len();
                self.patch.extend_from_slice(&self.body[limit..p]);
                self.patch.resize(self.patch.len() + extra as usize, c);
                pending = Some(a);
                lo = p + 1;
            }
        }
        let e = self.body.len();
        if let Some(a) = pending {
            let take = ((A - (self.patch.len() - a) % A) % A).min(e - lo);
            self.patch.extend_from_slice(&self.body[lo..lo + take]);
            copied += take;
            lo += take;
            self.add(a, self.patch.len(), true);
        }
        self.add(lo, e, false);
        copied
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check<const A: usize>(b: &mut Windows, raw: &[u8], k: Kernels) {
        let start = b.body.len();
        let first = b.views.len();
        b.body.extend_from_slice(raw);
        let mut v = vec![];
        let mut want = vec![];
        let result = b.cut::<A>(start, &mut v, k);
        assert_eq!(
            result.is_ok(),
            mibz2::rle::unrle_scalar(raw, &mut want, 0).is_ok()
        );
        if let Ok(moves) = result {
            let mut got = vec![];
            assert!(moves <= v.len() * 2 * (A - 1));
            assert!(b.views.len() - first <= 2 * v.len() + 1);
            for i in first..b.views.len() {
                let w = b.view(i);
                assert!(!w.is_empty());
                if i + 1 < b.views.len() {
                    assert_eq!(w.len() % A, 0);
                }
                got.extend_from_slice(w);
            }
            assert_eq!(got, want);
            assert_eq!(b.checksum(first, k), crc::crc32(&want, k));
        }
    }
    #[test]
    fn exhaust() {
        let mut b = Windows::default();
        let k = Kernels::detect();
        for n in 0..=15 {
            for word in 0..1usize << n {
                let x: Vec<_> = (0..n).map(|i| ((word >> i) & 1) as u8).collect();
                b.begin();
                b.body.clear();
                check::<8>(&mut b, &x, k);
                check::<64>(&mut b, &x, k);
            }
        }
    }
    #[test]
    fn tight_runs() {
        let mut b = Windows::default();
        let k = Kernels::detect();
        for c in 0u8..=255 {
            for n in 0..=70 {
                let mut raw: Vec<_> = (0..n).map(|i| i as u8).collect();
                for a in [0, 1, 2, 3, 7, 8, 9, 63, 64, 65, 255] {
                    raw.extend_from_slice(&[a, a, a, a, c, 4, 4, 4, 4, a, 7, 7, 7, 7, 0]);
                }
                b.body.clear();
                b.begin();
                check::<8>(&mut b, &raw, k);
                check::<64>(&mut b, &raw, k);
                check::<128>(&mut b, &raw, k);
            }
        }
    }
}
