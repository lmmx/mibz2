//! H2. Directly ranked edge targets from the winning H family stream.
use super::{capacity, Product};
const FLAG: u32 = 1 << 23;
const D: u32 = 1024;
#[derive(Default, Clone, Copy)]
struct Spell {
    base: u32,
    at: u32,
    len: u32,
}
#[derive(Default)]
pub struct Program<const B: u32> {
    pub windows: Product<B>,
    removed: Vec<u32>,
    shifts: Vec<(u32, u32)>,
    dictionary: Vec<Spell>,
    slots: Vec<u32>,
    first: u32,
}
impl<const B: u32> Program<B> {
    pub fn memory(&self) -> usize {
        self.windows.memory()
            + capacity(&self.removed)
            + capacity(&self.shifts)
            + capacity(&self.dictionary)
            + capacity(&self.slots)
    }
    pub fn counts(&self) -> [usize; 3] {
        [self.shifts.len(), self.dictionary.len(), self.slots.len()]
    }
    #[inline(always)]
    fn rank(&self, x: u32) -> u32 {
        let i = self.windows.single.find::<B>(x);
        x - (B - 1) - self.removed[i]
    }
    #[inline(never)]
    pub fn prepare<const FAST: bool>(
        &mut self,
        r: &[u16],
        n: u32,
        p: u32,
        start: &mut [u32; 256],
    ) -> bool {
        if !self.windows.build::<FAST>(r, n, p) {
            return false;
        }
        let a = &self.windows;
        let mut removed = 0;
        self.removed.clear();
        self.removed.push(0);
        let mut letter = 0;
        for z in &a.single.jumps[..a.cols.len()] {
            while letter <= z.letters[0] as usize {
                start[letter] = a.hist[letter] - (B - 1) - removed;
                letter += 1;
            }
            removed += (z.hi - z.lo).saturating_sub(B - 1);
            self.removed.push(removed)
        }
        for (c, t) in start.iter_mut().enumerate().skip(letter) {
            *t = a.hist[c] - (B - 1) - removed
        }
        self.first = self.rank(a.mark.wrapping_add(a.initial.delta));
        self.shifts.clear();
        self.dictionary.clear();
        let mut pos = 0u32;
        for z in &a.choices {
            let lo = z.lo.max(B - 1);
            if z.hi <= lo {
                continue;
            }
            let w = z.hi - lo;
            let target = lo.wrapping_add(z.delta);
            let x = self.rank(target);
            debug_assert_eq!(x + w - 1, self.rank(target + w - 1));
            debug_assert!(x + w <= n - removed);
            let code = if z.len == 0 {
                x
            } else {
                let first = FLAG + self.dictionary.len() as u32 * D;
                let mut i = 0;
                while i < w {
                    self.dictionary.push(Spell {
                        base: x + i,
                        at: z.at,
                        len: z.len,
                    });
                    i += D;
                }
                if self.dictionary.len() > (FLAG / D) as usize {
                    return false;
                }
                first
            };
            let shift = code.wrapping_sub(pos);
            pos += w;
            self.shifts.push((pos, shift));
        }
        if pos != n - removed || self.first >= pos {
            return false;
        }
        self.slots.resize(pos as usize, 0);
        true
    }

    #[inline(never)]
    pub fn build<const FAST: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        let mut start = [0u32; 256];
        if !self.prepare::<FAST>(r, n, p, &mut start) {
            return false;
        }
        let mut j = 0;
        let mut q = 0;
        let mut i = 0;
        let (mut end, mut delta) = self.shifts[0];
        while i < r.len() {
            let t = r[i];
            let c = (t >> 8) as usize;
            i += 1;
            let mut w = (t & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == t >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1;
                }
            }
            w = w.min(2 * (B - 1));
            let mut to = start[c] as usize;
            start[c] += w;
            let limit = q + w;
            loop {
                if q == end {
                    j += 1;
                    (end, delta) = self.shifts[j]
                }
                let stop = limit.min(end);
                let count = (stop - q) as usize;
                let first = (c as u32) << 24 | q.wrapping_add(delta);
                self.slots[to] = first;
                if count > 1 {
                    for (k, t) in self.slots[to + 1..to + count].iter_mut().enumerate() {
                        *t = first + 1 + k as u32;
                    }
                }
                q = stop;
                if stop == limit {
                    break;
                }
                to += count;
            }
        }
        q == self.slots.len() as u32
    }
    // Deliberately simple, for checking every byte and the finite mark.
    pub fn test(&self, r: &[u16]) -> (Vec<u8>, usize) {
        let a = &self.windows;
        let n = (a.limit - (B - 1)) as usize;
        let mut out = a.initial.slice(&a.words).to_vec();
        let mut idx = self.first;
        let mut visits = 1;
        while out.len() < n {
            let t = self.slots[idx as usize];
            out.push((t >> 24) as u8);
            if out.len() == n {
                break;
            }
            let key = t & 0xffffff;
            visits += 1;
            if key < FLAG {
                idx = key;
            } else {
                let d = self.dictionary[((key - FLAG) / D) as usize];
                idx = d.base + key % D;
                out.extend_from_slice(&a.words[d.at as usize..(d.at + d.len) as usize]);
            }
        }
        out.truncate(n);
        debug_assert_eq!(a.test(r), (out.clone(), visits));
        (out, visits)
    }
}
