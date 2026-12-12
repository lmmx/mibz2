//! A path of child records identified by the first record and a byte count.
//! Follow the paths in LF order. Write at a retreating cursor directly.
const MASK: u64 = (1 << 20) - 1;
#[inline(always)]
fn first(x: u64) -> usize {
    (x & MASK) as usize
}
#[inline(always)]
fn len(x: u64) -> usize {
    ((x >> 20) & MASK) as usize
}
#[inline(always)]
fn next(x: u64) -> usize {
    (x >> 40) as usize
}
#[inline(always)]
fn packet(x: u64) -> usize {
    (x >> 16) as u16 as usize
}
fn u32le(p: &mut &[u8]) -> usize {
    let (q, b) = p.split_at(4);
    *p = b;
    u32::from_le_bytes(q.try_into().unwrap()) as usize
}
fn array(p: &mut &[u8]) -> Vec<u64> {
    let n = u32le(p);
    let (a, b) = p.split_at(n * 8);
    *p = b;
    a.chunks_exact(8)
        .map(|v| u64::from_le_bytes(v.try_into().unwrap()))
        .collect()
}
#[derive(Clone, Default)]
pub struct Recipe {
    n: usize,
    root: usize,
    shift: usize,
    body: Vec<u8>,
    levels: Vec<Vec<u64>>,
    slots: Vec<u64>,
    tags: Vec<u64>,
}
#[derive(Default)]
pub struct Scratch {
    ord: Vec<u16>,
    sites: Vec<u64>,
    pub aux: Vec<u8>,
    pub stage: Vec<u8>,
    pub runs: Vec<(u32, u8, u8)>,
}
impl Scratch {
    fn edit(&mut self, n: usize) -> Option<usize> {
        let mut bound = 0;
        let mut total = n;
        let mut k = 0;
        for j in 0..self.sites.len() {
            let t = self.sites[j];
            let at = (t >> 16) as usize;
            if at < bound || at + 4 > n {
                continue;
            }
            if at + 4 == n {
                return None;
            }
            bound = at + 5;
            total = total - 1 + t as u8 as usize;
            self.sites[k] = t + (4 << 16);
            k += 1;
        }
        self.sites.truncate(k);
        Some(total)
    }
}
struct Retreat<'a> {
    pool: &'a [u8],
    dst: &'a mut [u8],
    left: &'a [u64],
    raw: usize,
    d: usize,
}
impl Retreat<'_> {
    #[inline(always)]
    fn copy(&mut self, mut end: usize, mut n: usize) {
        while n > 32 {
            self.dst[self.d - 32..self.d].copy_from_slice(&self.pool[end - 32..end]);
            n -= 32;
            self.d -= 32;
            end -= 32;
        }
        if self.d >= 32 {
            self.dst[self.d - 32..self.d].copy_from_slice(&self.pool[end - 32..end]);
        } else {
            self.dst[self.d - n..self.d].copy_from_slice(&self.pool[end - n..end]);
        }
        self.d -= n;
    }
    #[inline(always)]
    fn put<const EDIT: bool>(&mut self, at: usize, n: usize) {
        let low = self.raw - n;
        if EDIT {
            if let Some(&e) = self.left.last() {
                if (e >> 16) as usize >= low {
                    self.apply(at, low);
                    return;
                }
            }
        }
        self.copy(at + n, n);
        self.raw = low;
    }
    #[inline(never)]
    fn apply(&mut self, at: usize, low: usize) {
        let mut top = self.raw;
        while let Some((&e, rest)) = self.left.split_last() {
            let p = (e >> 16) as usize;
            if p < low {
                break;
            }
            if top > p + 1 {
                self.copy(at + top - low, top - p - 1)
            }
            let n = self.pool[at + (p - low)] as usize;
            assert_eq!(n, e as u8 as usize);
            self.dst[self.d - n..self.d].fill((e >> 8) as u8);
            self.d -= n;
            top = p;
            self.left = rest;
        }
        if top > low {
            self.copy(at + top - low, top - low)
        }
        self.raw = low;
    }
}
macro_rules! level {
    ($fun:ident,$prev:ident,$layer:expr) => {
        #[inline(always)]
        fn $fun<const EDIT: bool>(&self, w: &mut Retreat<'_>, v: u64) {
            let mut left = len(v);
            let mut i = first(v);
            let v = &self.levels[$layer - 1];
            while left != 0 {
                let x = v[i];
                self.$prev::<EDIT>(w, x);
                left -= len(x);
                i = next(x);
            }
        }
    };
}
impl Recipe {
    pub fn parse(p: &mut &[u8]) -> Self {
        let (n, root, shift) = (u32le(p), u32le(p), u32le(p));
        let size = u32le(p);
        let (a, b) = p.split_at(size);
        *p = b;
        let levels = (0..u32le(p)).map(|_| array(p)).collect();
        Self {
            n,
            root,
            shift,
            body: a.to_vec(),
            levels,
            slots: array(p),
            tags: array(p),
        }
    }
    pub fn ring(&self) -> bool {
        self.slots.is_empty()
    }
    pub fn rotate(&self, dst: &mut Vec<u8>) {
        assert_eq!(self.body.len(), self.n);
        let (a, b) = self.body.split_at(self.shift);
        dst.clear();
        dst.extend_from_slice(b);
        dst.extend_from_slice(a);
    }
    fn schedule<const TAGS: bool>(&self, t: &mut Scratch) {
        t.ord.clear();
        t.sites.clear();
        let top = self.levels.last().unwrap();
        let mut x = self.root;
        let mut d = self.n - self.shift;
        for j in 0..self.slots.len() {
            let q = self.slots[x];
            let id = packet(q);
            t.ord.push(id as u16);
            if TAGS {
                let n = len(top[id]);
                d = if d < n { d + self.n - n } else { d - n };
                let lo = if x == 0 {
                    0
                } else {
                    (self.slots[x - 1] >> 32) as usize
                };
                for &h in &self.tags[lo..(q >> 32) as usize] {
                    let mut pos = d + (h >> 16) as usize;
                    if pos >= self.n {
                        pos -= self.n
                    }
                    t.sites.push(((pos as u64) << 16) | (h & 65535));
                }
            }
            x = q as u16 as usize;
            assert!(x != self.root || j + 1 == self.slots.len());
        }
        assert_eq!(x, self.root);
        if TAGS {
            t.sites.sort_unstable()
        }
    }
    #[inline(always)]
    fn l0<const EDIT: bool>(&self, w: &mut Retreat<'_>, v: u64) {
        w.put::<EDIT>(first(v), len(v));
    }
    level!(l1, l0, 1);
    level!(l2, l1, 2);
    level!(l3, l2, 3);
    level!(l4, l3, 4);
    #[inline(always)]
    fn whole<const EDIT: bool>(&self, w: &mut Retreat<'_>, l: usize, v: u64) {
        match l {
            0 => self.l0::<EDIT>(w, v),
            1 => self.l1::<EDIT>(w, v),
            2 => self.l2::<EDIT>(w, v),
            3 => self.l3::<EDIT>(w, v),
            4 => self.l4::<EDIT>(w, v),
            _ => unreachable!(),
        }
    }
    fn part<const EDIT: bool>(
        &self,
        w: &mut Retreat<'_>,
        l: usize,
        i: usize,
        lo: usize,
        hi: usize,
    ) {
        if lo == hi {
            return;
        }
        let e = self.levels[l][i];
        let mut top = len(e);
        if lo == 0 && hi == top {
            self.whole::<EDIT>(w, l, e);
            return;
        }
        assert!(lo < hi && hi <= top);
        let mut k = first(e);
        if l == 0 {
            w.put::<EDIT>(k + lo, hi - lo);
            return;
        }
        while top > lo {
            let x = self.levels[l - 1][k];
            let start = top - len(x);
            if hi > start {
                self.part::<EDIT>(w, l - 1, k, lo.saturating_sub(start), hi.min(top) - start)
            }
            top = start;
            k = next(x);
        }
    }
    #[inline(never)]
    pub fn write<const EDIT: bool>(&self, t: &mut Scratch, out: &mut Vec<u8>, base: usize) -> bool {
        self.schedule::<EDIT>(t);
        let size = if EDIT {
            let Some(n) = t.edit(self.n) else {
                return false;
            };
            n
        } else {
            self.n
        };
        out.resize(base + size, 0);
        let mut w = Retreat {
            pool: &self.body,
            dst: &mut out[base..],
            left: &t.sites,
            raw: self.n,
            d: size,
        };
        let depth = self.levels.len() - 1;
        let (&last, rest) = t.ord.split_last().unwrap();
        let end = len(self.levels[depth][last as usize]);
        self.part::<EDIT>(&mut w, depth, last as usize, 0, self.shift);
        for &id in rest {
            self.whole::<EDIT>(&mut w, depth, self.levels[depth][id as usize])
        }
        self.part::<EDIT>(&mut w, depth, last as usize, self.shift, end);
        assert!(w.raw == 0 && w.d == 0 && w.left.is_empty());
        true
    }
    pub fn check(&self, raw: &[u8]) {
        assert_eq!(raw.len(), self.n);
        let (mut tmp, mut out) = (Scratch::default(), vec![]);
        if self.ring() {
            self.rotate(&mut out);
            assert_eq!(raw, out);
            return;
        }
        assert!(self.write::<false>(&mut tmp, &mut out, 0));
        assert_eq!(raw, out);
        self.schedule::<true>(&mut tmp);
        let n = self.n;
        let mut j = 0;
        for i in 0..n {
            let a = raw[i];
            if raw[(i + 1) % n] == a && raw[(i + 2) % n] == a && raw[(i + 3) % n] == a {
                let t = ((i as u64) << 16) | ((a as u64) << 8) | raw[(i + 4) % n] as u64;
                assert_eq!(t, tmp.sites[j]);
                j += 1;
            }
        }
        assert_eq!(j, tmp.sites.len());
        let mut v = vec![7, 8, 9];
        let ok = mibz2::rle::unrle_scalar(raw, &mut v, 0).is_ok();
        out = vec![7, 8, 9];
        assert_eq!(self.write::<true>(&mut tmp, &mut out, 3), ok);
        if ok {
            assert_eq!(v, out)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn shape(x: &[u8], cut: usize, step: usize, height: usize, all: bool) {
        let n = x.len();
        let mut r = Recipe {
            n,
            body: vec![0; 32],
            levels: vec![vec![]; height + 1],
            ..Recipe::default()
        };
        r.body.extend_from_slice(x);
        let mut start = 0;
        let mut parts = [vec![], vec![]];
        for (id, end) in [cut, n].into_iter().enumerate() {
            let word = end - start;
            for i in start..end {
                if (1..4).all(|k| x[(i + k) % n] == x[i]) {
                    parts[id].push(
                        (((i - start) as u64) << 16) | ((x[i] as u64) << 8) | x[(i + 4) % n] as u64,
                    )
                }
            }
            let mut t = 0;
            for i in (start..end).step_by(step) {
                t = r.levels[0].len();
                let width = step.min(end - i);
                let j = if i == start { MASK } else { t as u64 - 1 };
                r.levels[0].push((32 + i) as u64 | ((width as u64) << 20) | (j << 40));
            }
            for d in 1..=height {
                r.levels[d].push(t as u64 | ((word as u64) << 20) | (MASK << 40));
                t = id;
            }
            start = end;
        }
        for id in [1, 0] {
            r.tags.extend_from_slice(&parts[id]);
            r.slots
                .push(id as u64 | ((id as u64) << 16) | ((r.tags.len() as u64) << 32));
        }
        let mut raw = x.to_vec();
        for i in 0..cut {
            if all || i == 0 || i == cut - 1 || i == cut / 2 {
                r.shift = i;
                r.check(&raw);
            }
            raw.rotate_left(1);
        }
    }
    #[test]
    fn all_seams() {
        for n in 2..=10 {
            for m in 0..1 << n {
                let x: Vec<u8> = (0..n).map(|i| ((m >> i) & 1) as u8).collect();
                for cut in 1..n {
                    shape(&x, cut, 1 + m % 4, 1 + m % 4, true)
                }
            }
        }
        for i in 0..=255u8 {
            let mut x = vec![255 - i; 8];
            x.extend([i, i, i, i, 0, i, 0, 0, 0, 0, 255]);
            x.extend(vec![i; 131]);
            for step in [1, 8, 31, 32, 33, 64, 125, 512] {
                shape(&x, 87, step, 1 + step % 4, false)
            }
        }
    }
}
