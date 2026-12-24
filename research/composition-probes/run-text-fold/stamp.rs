//! M2. Every equation/letter boundary sets a value difference. Every
//! terminal-run start sets a slot difference. Only their union writes.
use super::*;
const GUARD: u32 = 15;
#[inline(always)]
fn rise(prog: &mut [u32], slot: u32, item: u32) {
    let a: [u32; 16] = std::array::from_fn(|i| item.wrapping_add(i as u32));
    prog[slot as usize..slot as usize + 16].copy_from_slice(&a)
}
impl Book<16> {
    #[inline(never)]
    pub fn starts(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.trace(r, n, p) || self.m + 256 * GUARD > DST + 1 {
            return false;
        }
        self.first.clear();
        let mut bases = [0u32; 256];
        for (i, b) in bases.iter_mut().enumerate() {
            *b = self.group[i] + GUARD * i as u32;
            self.first
                .resize(self.group[i + 1].div_ceil(64) as usize, i as u8);
        }
        self.words.clear();
        for c in 0..256 {
            self.words.push(Code {
                word: Word::default(),
                c: c as u8,
            })
        }
        self.prog.resize((self.m + 256 * GUARD) as usize, 0);
        let mut raw = self.raw.iter();
        let mut next = 0;
        let mut ordinal = 0u32;
        let mut carry = 0u32;
        for e in &self.eq {
            let mut y = e.y;
            let mut c = self.first[(y >> 6) as usize] as usize;
            while ordinal < e.end {
                while y >= self.group[c + 1] {
                    c += 1
                }
                let w = (e.end - ordinal).min(self.group[c + 1] - y);
                let id = if e.word.len == 0 {
                    c as u32
                } else {
                    let id = self.words.len() as u32;
                    if id >= 1 << 14 {
                        return false;
                    }
                    self.words.push(Code {
                        word: e.word,
                        c: c as u8,
                    });
                    id
                };
                let first = (id << 18) | (y + GUARD * c as u32);
                if next > ordinal {
                    rise(&mut self.prog, carry - (next - ordinal), first);
                }
                let shift = first.wrapping_sub(ordinal);
                ordinal += w;
                y += w;
                while next < ordinal {
                    let Some(&tok) = raw.next() else { return false };
                    let slot = bases[(tok >> 24) as usize] + (tok & ROW);
                    let width = ((tok >> 20) & 15) + 1;
                    rise(&mut self.prog, slot, next.wrapping_add(shift));
                    next += width;
                    carry = slot + width;
                }
            }
        }
        next == self.m && raw.len() == 0
    }
    pub fn verify(&self, reference: &Self) {
        assert_eq!((self.m, self.n), (reference.m, reference.n));
        assert_eq!(self.text, reference.text);
        assert_eq!(self.words.len(), reference.words.len());
        for (a, b) in self.words.iter().zip(&reference.words) {
            assert_eq!((a.word.at, a.word.len, a.c), (b.word.at, b.word.len, b.c))
        }
        for c in 0..256 {
            for q in self.group[c]..self.group[c + 1] {
                let z = reference.prog[q as usize];
                let next = z & DST;
                let t = self.group.partition_point(|&x| x <= next) - 1;
                assert_eq!(
                    self.prog[(q + GUARD * c as u32) as usize],
                    z + GUARD * t as u32
                )
            }
        }
    }
    pub(super) fn entry(&self) -> (u32, u8) {
        let q = self.initial.y;
        let c = self.group.partition_point(|&a| a <= q) - 1;
        (q + GUARD * c as u32, c as u8)
    }
    pub fn test_starts(&self) -> (Vec<u8>, usize) {
        let (mut q, c) = self.entry();
        let mut out = self.text[self.initial.word.at as usize..].to_vec();
        out.push(c);
        let mut steps = 0;
        while out.len() < self.n as usize {
            let a = self.prog[q as usize];
            let z = self.words[(a >> 18) as usize];
            out.extend_from_slice(
                &self.text[z.word.at as usize..(z.word.at + z.word.len) as usize],
            );
            out.push(z.c);
            q = a & DST;
            steps += 1;
        }
        out.truncate(self.n as usize);
        (out, steps)
    }
}
