//! Each instruction covers a range mapping inside one 16-row page.
//! Its copied page mask plus one population count determines the next id.
use super::{Product, Word};
const MASK: usize = (1 << 20) - 1;
#[derive(Default)]
pub struct Record {
    pub code: Vec<u64>,
    pub directory: Vec<u64>,
    entry: (usize, u32),
}
#[derive(Default)]
pub struct Machine {
    pub words: Product,
    pub program: Record,
}
impl Record {
    #[inline(always)]
    fn write(&mut self, mut s: u32, t: u32, mut w: u32, symbol: u32) {
        let mut seed =
            ((symbol as u64) << 40) | (((t.wrapping_sub(s) & 15) as u64) << 20) | (t as u64 >> 4);
        let mut width = 16 - (t & 15);
        loop {
            self.directory[(s >> 4) as usize] |= 1u64 << (s & 15);
            self.code.push(seed);
            if w <= width {
                break;
            }
            s += width;
            w -= width;
            seed += 1;
            width = 16;
        }
    }
    // The four child sets are sorted, disjoint, nested by depth and consumed once.
    #[inline]
    fn emit<const W: usize>(
        &mut self,
        z: Word<W>,
        depth: usize,
        index: u32,
        table: &Product,
        indices: &mut [usize; 4],
    ) {
        let cmd = if depth == 0 {
            z.text[0] as u32
        } else {
            (depth as u32) << 20 | index
        };
        let mut x = z.s;
        macro_rules! children {
            ($layer:expr) => {{
                while let Some(&y) = $layer.get(indices[depth]) {
                    if y.s >= z.s + z.w {
                        break;
                    }
                    let id = indices[depth] as u32;
                    indices[depth] += 1;
                    debug_assert!(y.s >= x && y.s + y.w <= z.s + z.w);
                    if x < y.s {
                        self.write(x, x + z.t - z.s, y.s - x, cmd)
                    }
                    self.emit(y, depth + 1, id, table, indices);
                    x = y.s + y.w;
                }
            }};
        }
        match depth {
            0 => children!(table.second),
            1 => children!(table.fourth),
            2 => children!(table.eighth),
            3 => children!(table.last),
            4 => (),
            _ => unreachable!(),
        }
        if x < z.s + z.w {
            self.write(x, x + z.t - z.s, z.s + z.w - x, cmd)
        }
    }
    #[inline(always)]
    fn address(header: u64, lane: u32) -> usize {
        (header as usize & MASK) + (((header >> 24) & ((1 << lane) - 1)).count_ones() as usize)
    }
}
impl Machine {
    pub fn memory(&self) -> usize {
        self.words.memory() + 8 * (self.program.code.capacity() + self.program.directory.capacity())
    }
    pub fn fingerprint(&self) -> [usize; 3] {
        [
            self.words.final_width() as usize,
            self.program.code.len(),
            self.program.directory.len(),
        ]
    }
    #[inline(never)]
    pub fn generate(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.words.build(r, n, p) {
            return false;
        }
        let t = &self.words;
        let c = &mut self.program;
        c.directory.clear();
        c.directory.resize(n.div_ceil(16) as usize, 0);
        c.code.clear();
        c.code.reserve(r.len() + n as usize / 16);
        let (mut u, mut b) = (0usize, 0usize);
        let mut cursor = [0usize; 4];
        for byte in 0..256 {
            let mut x = t.hist[byte];
            let hi = t.hist[byte + 1];
            while x < hi {
                let stop = if let Some(z) = t.first.get(b) {
                    hi.min(z.s)
                } else {
                    hi
                };
                while x < stop {
                    let z = t.thin[u];
                    u += 1;
                    c.write(x, z >> 5, z & 31, byte as u32);
                    x += z & 31
                }
                if x < hi {
                    let z = t.first[b];
                    debug_assert_eq!(z.s, x);
                    c.emit(z, 0, b as u32, t, &mut cursor);
                    b += 1;
                    x += z.w
                }
            }
        }
        debug_assert_eq!(
            cursor,
            [t.second.len(), t.fourth.len(), t.eighth.len(), t.last.len()]
        );
        true
    }
    #[inline(never)]
    pub fn finish(&mut self) {
        let a = &mut self.program;
        let mut count = 0;
        for h in &mut a.directory {
            let bits = *h;
            *h = ((bits >> 1) << 24) | (count + (bits & 1) - 1);
            count += bits.count_ones() as u64;
        }
        assert_eq!(count as usize, a.code.len());
        for z in &mut a.code {
            let pg = *z as usize & MASK;
            *z = (*z & !(MASK as u64)) | a.directory[pg]
        }
        let p = self.words.origin;
        a.entry = (
            Record::address(a.directory[(p >> 4) as usize], p & 15),
            p & 15,
        );
    }
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.generate(r, n, p) {
            return false;
        }
        self.finish();
        true
    }
    pub fn test(&self) -> (Vec<u8>, usize) {
        let n = self.words.rows as usize;
        let mut out = Vec::with_capacity(n);
        let (mut id, mut lane) = self.program.entry;
        let mut steps = 0;
        while out.len() < n {
            let z = self.program.code[id];
            let cmd = (z >> 40) as usize;
            let j = cmd & MASK;
            match cmd >> 20 {
                0 => out.push(cmd as u8),
                1 => out.extend_from_slice(&self.words.second[j].text),
                2 => out.extend_from_slice(&self.words.fourth[j].text),
                3 => out.extend_from_slice(&self.words.eighth[j].text),
                4 => out.extend_from_slice(&self.words.last[j].text),
                _ => unreachable!(),
            }
            steps += 1;
            lane = (lane + (z >> 20) as u32) & 15;
            // The high spelling bits after shifting do not intersect the low-k mask.
            id = Record::address(z, lane);
        }
        out.truncate(n);
        (out, steps)
    }
    pub fn check(&self, n: usize) -> Vec<u8> {
        assert_eq!(n, self.words.rows as usize);
        self.test().0
    }
}
