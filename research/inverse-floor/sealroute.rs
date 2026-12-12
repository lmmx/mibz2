// Whole words obtained out of order. Only the three endpoint fields
// and the wire program are supplied to this reader.
use crate::perms::load;
use std::io::Read;

#[derive(Clone, Copy, Default)]
struct Cut {
    p: usize,
    lo: usize,
    hi: usize,
}
impl Cut {
    #[inline(always)]
    fn covers(self, x: usize) -> bool {
        (x < self.p) | (x.wrapping_sub(self.lo) < self.hi - self.lo)
    }
}
#[derive(Clone, Default)]
pub struct Path {
    n: usize,
    start: usize,
    skip: usize,
    second: usize,
    cut: Cut,
    edge: Vec<u32>,
    tagged: Vec<u32>,
    ends: Vec<u32>,
    words: Vec<u8>,
    wide: Vec<u64>,
    square: Vec<u64>,
}
impl Path {
    pub fn load(r: &mut impl Read, m: &mut impl Read, i: usize, crc: u32) -> Self {
        assert_eq!(load(r) as usize, i);
        let n = load(r) as usize;
        let a = load(r) as usize;
        let e = load(r) as usize;
        let w = load(r) as usize;
        let start = load(r) as usize;
        let skip = load(r) as usize;
        assert_eq!(load(r), crc);
        assert!(
            (1..=900000).contains(&n)
                && a == n.div_ceil(40)
                && start < a
                && e >= 2
                && e <= a + 1
                && w <= n
        );
        let edge = (0..a).map(|_| load(r)).collect();
        let ends = (0..e).map(|_| load(r)).collect();
        let mut words = vec![0; w + 32];
        r.read_exact(&mut words[..w]).unwrap();
        let mut point = || {
            let mut t = [0; 2];
            m.read_exact(&mut t).unwrap();
            u16::from_le_bytes(t) as usize
        };
        let cut = Cut {
            p: point(),
            lo: point(),
            hi: point(),
        };
        assert!(cut.p <= cut.lo && cut.lo <= cut.hi && cut.hi <= a);
        Self {
            n,
            start,
            skip,
            edge,
            ends,
            words,
            cut,
            ..Self::default()
        }
    }
    pub fn sizes(&self) -> [usize; 4] {
        let (a, d, p) = (self.edge.len(), self.ends.len(), self.words.len());
        // block directory, count intervals, guard and ever accessed tables.
        [
            32 + 6 + a * 4 + d * 4 + p,
            32 + a * 4 + d * 4 + p,
            32 + a * 8 + p,
            32 + 2 + a * 8 + p,
        ]
    }
    pub fn wire(&self) -> usize {
        self.sizes()[0] - 32
    }
    pub fn verify(&self, true_bytes: &[u8]) {
        assert_eq!(self.n, true_bytes.len());
        assert_eq!(self.ends.first(), Some(&0));
        assert_eq!(*self.ends.last().unwrap() as usize + 32, self.words.len());
        assert!(self.ends.windows(2).all(|w| w[0] < w[1]));
        let mut seen = vec![false; self.edge.len()];
        let mut raw = Vec::with_capacity(self.n);
        let mut marked = Vec::with_capacity(self.n);
        let mut x = self.start;
        for step in 0..self.edge.len() {
            assert!(!std::mem::replace(&mut seen[x], true));
            let v = self.edge[x];
            let j = (v >> 16) as usize;
            let d = &self.words[self.ends[j] as usize..self.ends[j + 1] as usize];
            if step == 0 {
                assert!(self.skip < d.len())
            }
            marked.push(self.cut.covers(x));
            raw.extend_from_slice(d);
            marked.resize(raw.len(), false);
            x = (v as u16) as usize;
        }
        assert_eq!(self.start, x);
        raw.rotate_left(self.skip);
        marked.rotate_left(self.skip);
        assert!(raw == true_bytes);
        for i in 0..self.n {
            let item = |j| raw[(i + 4 * self.n - j) % self.n];
            assert_eq!(marked[i], (2..=4).all(|j| item(1) == item(j)));
        }
    }
    pub fn flag(&mut self) {
        self.tagged = self
            .edge
            .iter()
            .enumerate()
            .map(|(x, &e)| e | ((self.cut.covers(x) as u32) << 31))
            .collect();
    }
    pub fn records(&self, out: &mut Vec<u64>, square: bool) {
        out.clear();
        for (x, &v) in self.edge.iter().enumerate() {
            let j = (v >> 16) as usize;
            let lo = self.ends[j];
            let n = self.ends[j + 1] - lo;
            assert!(n > 0 && n < 32768);
            let mut y = v as u16;
            if square {
                y = self.edge[usize::from(y)] as u16;
            }
            out.push(
                (u64::from(lo) << 32)
                    | ((self.cut.covers(x) as u64) << 31)
                    | (u64::from(n) << 16)
                    | u64::from(y),
            );
        }
    }
    pub fn prepare(&mut self) {
        self.flag();
        let mut v = vec![];
        self.records(&mut v, false);
        self.wide = v;
        let mut v = vec![];
        self.records(&mut v, true);
        self.square = v;
        self.second = usize::from(self.edge[self.start] as u16);
    }
}

struct Pen<'a> {
    out: &'a mut Vec<u8>,
    pos: usize,
    need: usize,
    raw: usize,
    allowed: usize,
}
impl<'a> Pen<'a> {
    #[inline]
    fn new(out: &'a mut Vec<u8>, base: usize, n: usize) -> Self {
        let need = base + n + 32;
        if out.len() < need {
            out.resize(need, 0);
        }
        Self {
            out,
            pos: base,
            need,
            raw: 0,
            allowed: 4,
        }
    }
    #[inline(always)]
    fn write<const OVER: bool>(&mut self, pool: &[u8], mut p: usize, mut n: usize, flag: bool) {
        if flag && self.raw >= self.allowed {
            let copies = usize::from(pool[p]);
            let byte = self.out[self.pos - 1];
            self.allowed = self.raw + 5;
            self.need = self.need - 1 + copies;
            if self.out.len() < self.need {
                self.out.resize(self.need, 0);
            }
            self.out[self.pos..self.pos + copies].fill(byte);
            self.pos += copies;
            self.raw += 1;
            p += 1;
            n -= 1;
        }
        let y = self.pos;
        if OVER && n <= 32 {
            self.out[y..y + 32].copy_from_slice(&pool[p..p + 32]);
        } else if OVER && n <= 64 {
            self.out[y..y + 64].copy_from_slice(&pool[p..p + 64]);
        } else {
            self.out[y..y + n].copy_from_slice(&pool[p..p + n]);
        }
        self.pos += n;
        self.raw += n;
    }
    #[inline(always)]
    fn visit<const OVER: bool>(&mut self, pool: &[u8], record: u64) {
        let off = (record >> 32) as usize;
        let control = record as u32;
        let n = ((control >> 16) & 32767) as usize;
        self.write::<OVER>(pool, off, n, control >> 31 != 0);
    }
    fn end(self, n: usize, alarm: bool) -> Option<usize> {
        assert_eq!(self.raw, n);
        assert_eq!(self.pos + 32, self.need);
        (!(alarm && self.raw >= self.allowed)).then_some(self.pos)
    }
}
impl Path {
    pub fn basic<const TAG: bool, const OVER: bool>(
        &self,
        out: &mut Vec<u8>,
        base: usize,
    ) -> Option<usize> {
        let mut pen = Pen::new(out, base, self.n);
        let src = if TAG { &self.tagged } else { &self.edge };
        let mut x = self.start;
        let head = src[x];
        let alarm = if TAG {
            head >> 31 != 0
        } else {
            self.cut.covers(x)
        };
        let mut len = src.len();
        let t = ((head >> 16) & 32767) as usize;
        let p = self.ends[t] as usize;
        if self.skip != 0 {
            let off = p + self.skip;
            pen.write::<OVER>(&self.words, off, self.ends[t + 1] as usize - off, false);
            x = head as u16 as usize;
            len -= 1;
        }
        for _ in 0..len {
            let v = src[x];
            let mark = if TAG {
                v >> 31 != 0
            } else {
                self.cut.covers(x)
            };
            x = v as u16 as usize;
            let t = ((v >> 16) & 32767) as usize;
            let p = self.ends[t] as usize;
            pen.write::<OVER>(&self.words, p, self.ends[t + 1] as usize - p, mark);
        }
        assert_eq!(x, self.start);
        if self.skip != 0 {
            pen.write::<OVER>(&self.words, p, self.skip, alarm);
        }
        pen.end(self.n, alarm && self.skip == 0)
    }
    pub fn ready<const OVER: bool, const PAIR: bool, const SQUARE: bool>(
        &self,
        out: &mut Vec<u8>,
        base: usize,
        paid: Option<&[u64]>,
    ) -> Option<usize> {
        let src = paid.unwrap_or(if SQUARE { &self.square } else { &self.wide });
        self.invoke::<OVER, PAIR, SQUARE>(src, self.second, out, base)
    }
    #[inline(never)]
    fn invoke<const OVER: bool, const PAIR: bool, const SQUARE: bool>(
        &self,
        src: &[u64],
        second: usize,
        out: &mut Vec<u8>,
        base: usize,
    ) -> Option<usize> {
        let mut pen = Pen::new(out, base, self.n);
        let mut x = self.start;
        let mut y = second;
        let head = src[x];
        let alarm = head as u32 >> 31 != 0;
        let mut len = src.len();
        let p = (head >> 32) as usize;
        if self.skip != 0 {
            let off = p + self.skip;
            let d = ((head >> 16) & 32767) as usize;
            pen.write::<OVER>(&self.words, off, d - self.skip, false);
            x = head as u16 as usize;
            len -= 1;
            if SQUARE {
                std::mem::swap(&mut x, &mut y)
            }
        }
        if PAIR {
            for _ in 0..len / 2 {
                let f = src[x];
                x = f as u16 as usize;
                let g = if SQUARE { src[y] } else { src[x] };
                if SQUARE {
                    y = g as u16 as usize
                } else {
                    x = g as u16 as usize
                }
                pen.visit::<OVER>(&self.words, f);
                pen.visit::<OVER>(&self.words, g);
            }
            len %= 2;
        }
        for _ in 0..len {
            let v = src[x];
            x = v as u16 as usize;
            pen.visit::<OVER>(&self.words, v);
            if SQUARE {
                std::mem::swap(&mut x, &mut y)
            }
        }
        assert_eq!(x, self.start);
        if SQUARE {
            assert_eq!(y, second);
        }
        if self.skip != 0 {
            pen.write::<OVER>(&self.words, p, self.skip, alarm);
        }
        pen.end(self.n, alarm && self.skip == 0)
    }

    pub fn stage(
        &self,
        m: usize,
        out: &mut Vec<u8>,
        base: usize,
        buf: &mut Vec<u64>,
    ) -> Option<usize> {
        let square = m > 5;
        let link = if square { &self.square } else { &self.wide };
        let mut v = &link[..];
        let mut second = self.second;
        let mut sum = 0u64;
        match (m - 1) % 5 {
            0 => (),
            1 => {
                for i in (0..v.len()).step_by(8) {
                    sum = sum.wrapping_add(v[i]);
                }
                std::hint::black_box(sum.wrapping_add(*v.last().unwrap()));
            }
            2 => {
                for i in (0..v.len()).rev().step_by(8) {
                    sum = sum.wrapping_add(v[i]);
                }
                std::hint::black_box(sum.wrapping_add(v[0]));
            }
            3 => {
                buf.clear();
                buf.extend_from_slice(v);
                v = buf;
            }
            4 => {
                self.records(buf, square);
                v = buf;
                second = usize::from(self.edge[self.start] as u16);
            }
            _ => unreachable!(),
        }
        if square {
            self.invoke::<true, true, true>(v, second, out, base)
        } else {
            self.invoke::<true, true, false>(v, second, out, base)
        }
    }
    pub fn play(
        &self,
        mode: usize,
        out: &mut Vec<u8>,
        base: usize,
        buf: &mut Vec<u64>,
    ) -> Option<usize> {
        match mode {
            1 => self.basic::<false, false>(out, base),
            2 => self.basic::<false, true>(out, base),
            3 => self.basic::<true, true>(out, base),
            4 => self.ready::<false, false, false>(out, base, None),
            5 => self.ready::<true, false, false>(out, base, None),
            6 => {
                self.records(buf, false);
                self.ready::<true, false, false>(out, base, Some(buf))
            }
            7 => self.ready::<true, true, true>(out, base, None),
            8 => self.ready::<true, true, false>(out, base, None),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn expected(d: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut run = 0;
        let mut prev = 0;
        for &v in d {
            if run == 4 {
                out.resize(out.len() + v as usize, prev);
                run = 0;
            } else {
                run = if v == prev { run + 1 } else { 1 };
                prev = v;
                out.push(v);
            }
        }
        (run != 4).then_some(out)
    }
    // Synthetic anchor numbers need only satisfy candidate coverage.
    fn check(d: &[u8], skip: usize, block: usize) -> bool {
        let n = d.len();
        let at = |i: usize| d[(i + n - skip) % n];
        let mark = |i: usize| (2usize..=4).all(|j| at(i + 4 * n - 1) == at(i + 4 * n - j));
        if (1..block).any(mark) {
            return false;
        }
        let raw = (0..n).map(at).collect::<Vec<_>>();
        let parts: Vec<_> = std::iter::once(0).chain(block..n).collect();
        let mut order: Vec<_> = (0..parts.len()).collect();
        order.sort_by_key(|&x| !mark(parts[x]));
        let p = order.partition_point(|&x| mark(parts[x]));
        let mut path = Path {
            n,
            skip,
            cut: Cut { p, lo: p, hi: p },
            ends: vec![0],
            ..Path::default()
        };
        for &j in &order {
            if j == 0 {
                path.start = path.edge.len();
            }
            let off = parts[j];
            path.words
                .extend_from_slice(&raw[off..*parts.get(j + 1).unwrap_or(&n)]);
            path.ends.push(path.words.len() as u32);
            let next = order
                .iter()
                .position(|&k| k == (j + 1) % parts.len())
                .unwrap();
            path.edge
                .push(((path.edge.len() as u32) << 16) | next as u32);
        }
        path.words.resize(n + 32, 0);
        path.prepare();
        path.verify(d);
        let m = expected(d);
        let mut out = vec![231; 2];
        let mut buf = vec![];
        for mode in 1..=18 {
            let size = if mode <= 8 {
                path.play(mode, &mut out, 2, &mut buf)
            } else {
                path.stage(mode - 8, &mut out, 2, &mut buf)
            };
            assert_eq!(
                size.map(|z| &out[2..z]),
                m.as_deref(),
                "mode {mode} data {d:?} skip {skip}"
            );
            assert_eq!(&out[..2], &[231, 231]);
        }
        true
    }
    #[test]
    fn all_short() {
        let mut count = 0;
        for n in 1..=12 {
            for j in 0..1 << n {
                let raw = (0..n).map(|k| ((j >> k) & 1) as u8).collect::<Vec<_>>();
                assert!(check(&raw, 0, 1));
                if n > 1 && check(&raw, 1, 2) {
                    count += 1;
                }
            }
        }
        assert!(count > 6000);
    }
    #[test]
    fn byte_counts_and_missing() {
        for i in 0..=255 {
            assert!(check(&[7, 7, 7, 7, i], 0, 1));
            assert!(check(&[3, 3, 3, 3, i, 3, 3, 3, 3], 0, 1));
            assert!(check(&[2, 2, 2, 2, i, 2, 2, 2, 2, 0, 7], 0, 1));
        }
    }
    #[test]
    fn tails() {
        for n in [2, 31, 32, 33, 63, 64, 65, 999] {
            let raw = (0..n).map(|i| (i % 3) as u8).collect::<Vec<_>>();
            for skip in 0..n {
                assert!(check(&raw, skip, n));
            }
        }
    }
}
