//! Count the union of starts without inferring price from the consumer.
use super::*;
impl Book<16> {
    pub fn census(&self) -> [usize; 11] {
        let mut cut = vec![0u8; self.m as usize];
        let mut origin = 0;
        for &tok in &self.raw {
            cut[origin] |= 1;
            origin += (((tok >> 20) & 15) + 1) as usize;
        }
        let (mut base, mut new) = (0, 0);
        let mut positive = 0;
        for z in &self.eq {
            let mut y = z.y;
            let end = z.end;
            if z.word.len != 0 {
                positive += end - base
            }
            while base < end {
                cut[base as usize] |= 2;
                new += 1;
                let c = self.group.partition_point(|&x| x <= y) - 1;
                let w = (end - base).min(self.group[c + 1] - y);
                base += w;
                y += w;
            }
        }
        let both = cut.iter().filter(|&&b| b == 3).count();
        let stamps = cut.iter().filter(|&&b| b != 0).count();
        assert_eq!(self.raw.len() + new - both, stamps);
        let mut outputs = 0;
        let mut q = self.initial.y;
        let mut bytes = self.initial.word.len + 1;
        while bytes < self.n {
            let a = self.prog[q as usize];
            let id = (a >> 18) as usize;
            outputs += usize::from(id >= 256);
            bytes += self.words[id].word.len + 1;
            q = a & DST;
        }
        assert!(outputs == positive as usize || outputs + 1 == positive as usize);
        let mut lines = [0u32; 16];
        let mut nbyte = 0;
        for c in 0..256 {
            let start = self.group[c] + 15 * c as u32;
            let end = self.group[c + 1] + 15 * c as u32;
            if end == start {
                continue;
            }
            nbyte += 1;
            for (o, k) in lines.iter_mut().enumerate() {
                *k += (end + o as u32).div_ceil(16) - (start + o as u32) / 16
            }
        }
        let cold = (lines.into_iter().min().unwrap() as usize).saturating_sub(4096 + 1);
        let slots = self.m as usize + 15 * 256;
        let legal = usize::from(slots <= 1 << 18 && self.words.len() <= 1 << 14);
        [
            self.raw.len(),
            new,
            both,
            stamps,
            outputs,
            positive as usize,
            nbyte,
            slots,
            cold,
            self.words.len(),
            legal,
        ]
    }
}
