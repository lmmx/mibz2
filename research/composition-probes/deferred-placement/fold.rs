// The pinned reader resets its byte tail at a block end, never at an
// address discontinuity. At most seven bytes survive between pieces.
#[derive(Default)]
pub struct Fold {
    sum: u64,
    tail: [u8; 8],
    n: usize,
}

impl Fold {
    pub fn feed(&mut self, mut bytes: &[u8]) {
        if self.n != 0 {
            let k = (8 - self.n).min(bytes.len());
            self.tail[self.n..self.n + k].copy_from_slice(&bytes[..k]);
            self.n += k;
            if self.n < 8 {
                return;
            }
            self.sum = self.sum.wrapping_add(u64::from_le_bytes(self.tail));
            bytes = &bytes[k..];
        }
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for word in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
        }
        self.sum = sum;
        let last = words.remainder();
        self.n = last.len();
        self.tail[..self.n].copy_from_slice(last);
    }
    pub fn finish(self) -> u64 {
        self.tail[..self.n]
            .iter()
            .fold(self.sum, |a, &b| a.wrapping_add(u64::from(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(x: &[u8], parts: impl Iterator<Item = usize>) {
        let mut oracle = 0u64;
        for (i, &b) in x.iter().enumerate() {
            let shift = if i < (x.len() & !7) { (i % 8) * 8 } else { 0 };
            oracle = oracle.wrapping_add(u64::from(b) << shift);
        }
        let mut f = Fold::default();
        let mut i = 0;
        for j in parts.chain(std::iter::once(x.len())) {
            f.feed(&x[i..j]);
            i = j;
        }
        assert_eq!(f.finish(), oracle);
    }

    #[test]
    fn every_seam_and_tail() {
        let buf: Vec<_> = (0..80).map(|i| (i * 37 + 197) as u8).collect();
        for n in 0..=buf.len() {
            for i in 0..=n {
                for j in i..=n {
                    check(&buf[..n], [i, j].into_iter());
                }
            }
            check(&buf[..n], 0..n);
        }
    }

    #[test]
    fn all_short_partitions() {
        let x = [0xff; 17];
        for mask in 0..(1u32 << 16) {
            check(&x, (1..17).filter(|i| (mask >> (i - 1)) & 1 != 0));
        }
    }
}
