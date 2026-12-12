//! Unordered grammar packet programs. The ordered u64 scratch is the
//! result of walking the short upper graph from the projected cut.
use crate::tape::Tape;
#[derive(Default, Clone)]
pub struct Program {
    pub n: usize,
    root: usize,
    split: u32,
    pool: Vec<u8>,
    units: Vec<u32>,
    index: Vec<u16>,
    ops: Vec<u32>,
    start: Vec<u32>,
    alarms: Vec<u32>,
    slots: Vec<u64>,
}
fn word(x: &mut &[u8]) -> u32 {
    let (a, b) = x.split_at(4);
    *x = b;
    u32::from_le_bytes(a.try_into().unwrap())
}
fn words(x: &mut &[u8]) -> Vec<u32> {
    (0..word(x)).map(|_| word(x)).collect()
}
#[derive(Default)]
pub struct Scratch {
    order: Vec<u64>,
    pub aux: Vec<u8>,
    pub runs: Vec<(u32, u8, u8)>,
    pub stage: Vec<u8>,
}
#[derive(Clone, Default)]
pub struct Linear {
    pub tape: Tape,
    pub alarms: Vec<u32>,
}
#[inline(always)]
fn four(dst: &[u8], d: usize, reset: usize) -> bool {
    if d - reset < 4 {
        return false;
    }
    let q = u32::from_ne_bytes(dst[d - 4..d].try_into().unwrap());
    q == q.rotate_left(8)
}
struct Write<'a> {
    out: &'a mut Vec<u8>,
    d: usize,
    reset: usize,
    limit: usize,
}
impl Write<'_> {
    #[inline(always)]
    fn fragment(&mut self, src: &[u8], op: u32, from: usize, n: usize) {
        let p = (op >> 6) as usize + from;
        self.out[self.d..self.d + 32].copy_from_slice(&src[p..p + 32]);
        self.d += n;
    }
    #[inline(always)]
    fn count(&mut self, n: u8) {
        let n = n as usize;
        let c = self.out[self.d - 1];
        self.limit = self.limit + n - 1;
        if self.limit > self.out.len() {
            self.out.resize(self.limit, 0);
        }
        self.out[self.d..self.d + n].fill(c);
        self.d += n;
        self.reset = self.d;
    }
}
impl Program {
    pub fn parse(input: &mut &[u8]) -> Self {
        let n = word(input) as usize;
        let root = word(input) as usize;
        let split = word(input);
        let size = word(input) as usize;
        let (a, b) = input.split_at(size);
        *input = b;
        let pool = a.to_vec();
        let units = words(input);
        let ids = words(input);
        let ops = ids.iter().map(|&i| units[i as usize]).collect();
        let index = ids.into_iter().map(|i| u16::try_from(i).unwrap()).collect();
        let start = words(input);
        let alarms = words(input);
        let slots = (0..word(input))
            .map(|_| word(input) as u64 | ((word(input) as u64) << 32))
            .collect();
        Self {
            n,
            root,
            split,
            pool,
            units,
            index,
            ops,
            start,
            alarms,
            slots,
        }
    }
    fn order(&self, order: &mut Vec<u64>) {
        let m = self.slots.len();
        order.resize(m, 0);
        let mut x = self.root;
        for (j, elem) in order.iter_mut().rev().enumerate() {
            let y = self.slots[x];
            *elem = y;
            x = (y as u16) as usize;
            assert!(x != self.root || j + 1 == m);
        }
        assert_eq!(x, self.root);
    }
    #[inline]
    fn bounds(&self, x: u64) -> (u32, u32) {
        let i = (x >> 16) as u16 as usize;
        (self.start[i] << 5, self.start[i + 1] << 5)
    }
    #[inline]
    fn tests(&self, x: u64) -> &[u32] {
        &self.alarms[(x >> 32) as u16 as usize..(x >> 48) as usize]
    }
    #[inline]
    fn through<const CHECK: bool>(&self, order: &[u64], mut part: impl FnMut(u32, u32, &[u32])) {
        let (&first, rest) = order.split_first().unwrap();
        let (start, end) = self.bounds(first);
        let alarms = if CHECK { self.tests(first) } else { &[] };
        let cut = alarms.partition_point(|&q| q < self.split);
        part(self.split, end, &alarms[cut..]);
        for &p in rest {
            let (lo, hi) = self.bounds(p);
            part(lo, hi, if CHECK { self.tests(p) } else { &[] });
        }
        if self.split != start {
            part(start, self.split, &alarms[..cut]);
        }
    }
    pub fn ring(&self) -> bool {
        self.slots.is_empty()
    }
    pub fn rotate(&self, v: &mut Vec<u8>) {
        let (a, b) = self.pool.split_at(self.split as usize);
        v.clear();
        v.extend_from_slice(b);
        v.extend_from_slice(a);
        assert_eq!(v.len(), self.n);
    }
    pub fn linear(&self, pre: &[u8]) -> Linear {
        let mut f = Linear::default();
        f.tape.n = self.n;
        if self.ring() {
            self.rotate(&mut f.tape.pool);
            assert_eq!(&f.tape.pool, pre);
            return f;
        }
        f.tape.pool = self.pool.clone();
        let mut order = vec![];
        self.order(&mut order);
        self.through::<true>(&order, |lo, hi, qs| {
            let mut j = 0;
            for op in lo >> 5..hi.div_ceil(32) {
                let x = self.ops[op as usize];
                let from = if op == lo >> 5 { lo & 31 } else { 0 };
                let stop = if op == hi >> 5 { hi & 31 } else { x & 63 };
                assert!(from < stop && stop <= x & 63);
                while j < qs.len() && qs[j] >> 5 == op {
                    let k = qs[j] & 31;
                    assert!(k >= from && k < stop);
                    f.alarms.push(((f.tape.ops.len() as u32) << 5) + (k - from));
                    j += 1;
                }
                f.tape.ops.push((((x >> 6) + from) << 6) + (stop - from));
            }
            assert_eq!(j, qs.len());
        });
        let mut w = vec![];
        f.tape.supply(&mut w);
        assert_eq!(w, pre);
        // All possible internal quartets, including overlaps, must have
        // their prospective count in the resulting marked linear program.
        let mut j = 0;
        let mut locate = 0;
        for (i, &op) in f.tape.ops.iter().enumerate() {
            let w = (op & 63) as usize;
            for l in 0..w {
                let at = ((i as u32) << 5) + l as u32;
                if four(pre, j + l, 0) {
                    assert_eq!(f.alarms[locate], at);
                }
                if f.alarms.get(locate) == Some(&at) {
                    locate += 1;
                }
            }
            j += w;
        }
        assert_eq!(locate, f.alarms.len());
        f
    }
    #[inline(always)]
    fn op<const INDIRECT: bool>(&self, i: usize) -> u32 {
        if INDIRECT {
            self.units[self.index[i] as usize]
        } else {
            self.ops[i]
        }
    }
    #[inline(always)]
    fn burst<const INDIRECT: bool>(&self, head: usize, tail: usize, w: &mut Write<'_>) {
        let mut d = w.d;
        let dst = &mut *w.out;
        let mut send = |op: u32| {
            let p = (op >> 6) as usize;
            dst[d..d + 32].copy_from_slice(&self.pool[p..p + 32]);
            d += (op & 63) as usize;
        };
        if INDIRECT {
            for &id in &self.index[head..tail] {
                send(self.units[id as usize]);
            }
        } else {
            for &op in &self.ops[head..tail] {
                send(op);
            }
        }
        w.d = d;
    }
    #[inline(always)]
    fn part<const INDIRECT: bool>(&self, lo: u32, hi: u32, alarms: &[u32], w: &mut Write<'_>) {
        let mut i = (lo >> 5) as usize;
        let mut from = (lo & 31) as usize;
        let last = (hi >> 5) as usize;
        for &q in alarms {
            let j = (q >> 5) as usize;
            if i < j {
                if from != 0 {
                    let x = self.op::<INDIRECT>(i);
                    w.fragment(&self.pool, x, from, (x & 63) as usize - from);
                    from = 0;
                    i += 1;
                }
                self.burst::<INDIRECT>(i, j, w);
                i = j;
            }
            let x = self.op::<INDIRECT>(i);
            let lane = (q & 31) as usize;
            w.fragment(&self.pool, x, from, lane - from);
            if four(w.out, w.d, w.reset) {
                w.count(self.pool[(x >> 6) as usize + lane]);
                from = lane + 1;
            } else {
                from = lane;
            }
        }
        if i < last {
            if from != 0 {
                let x = self.op::<INDIRECT>(i);
                w.fragment(&self.pool, x, from, (x & 63) as usize - from);
                from = 0;
                i += 1;
            }
            self.burst::<INDIRECT>(i, last, w);
        }
        if hi & 31 != 0 {
            let x = self.op::<INDIRECT>(last);
            w.fragment(&self.pool, x, from, (hi & 31) as usize - from);
        }
    }
    #[inline(never)]
    pub fn run<const INDIRECT: bool, const CHECK: bool>(
        &self,
        tmp: &mut Scratch,
        out: &mut Vec<u8>,
        base: usize,
    ) -> bool {
        assert!(!self.ring());
        self.order(&mut tmp.order);
        let limit = base + self.n + 32;
        out.resize(limit, 0);
        let mut w = Write {
            out,
            d: base,
            reset: base,
            limit,
        };
        self.through::<CHECK>(&tmp.order, |lo, hi, alarms| {
            self.part::<INDIRECT>(lo, hi, alarms, &mut w);
        });
        assert_eq!(w.d + 32, w.limit);
        w.out.truncate(w.d);
        !CHECK || !four(w.out, w.d, w.reset)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn each(w: &[u8], cut: usize, step: usize) {
        let n = w.len();
        let mut p = Program {
            n,
            pool: w.to_vec(),
            ..Program::default()
        };
        p.pool.resize(n + 32, 0);
        let mut at = 0usize;
        let mut codes = vec![];
        let mut alarms = [vec![], vec![]];
        for (id, bound) in [cut, n].into_iter().enumerate() {
            p.start.push(p.ops.len() as u32);
            while at < bound {
                let len = step.min(bound - at);
                for h in 0..len {
                    let q = ((p.ops.len() as u32) << 5) + h as u32;
                    codes.push(q);
                    alarms[id].push(q);
                }
                p.ops.push(((at << 6) + len) as u32);
                at += len;
            }
        }
        p.start.push(p.ops.len() as u32);
        p.units = p.ops.clone();
        p.index = (0..p.units.len() as u16).collect();
        for j in [1, 0] {
            let start = p.alarms.len();
            p.alarms.extend_from_slice(&alarms[j]);
            p.slots.push(
                j as u64
                    | ((j as u64) << 16)
                    | ((start as u64) << 32)
                    | ((p.alarms.len() as u64) << 48),
            );
        }
        let mut tmp = Scratch::default();
        for i in 0..cut {
            p.split = codes[i];
            let mut raw = w.to_vec();
            raw.rotate_left(i);
            let mut expected = vec![7, 8];
            let ok = mibz2::rle::unrle_scalar(&raw, &mut expected, 0).is_ok();
            let mut out = vec![7, 8];
            assert_eq!(p.run::<false, true>(&mut tmp, &mut out, 2), ok);
            if ok {
                assert_eq!(out, expected);
            }
            assert_eq!(p.run::<true, true>(&mut tmp, &mut out, 2), ok);
            if ok {
                assert_eq!(out, expected);
            }
            assert!(p.run::<false, false>(&mut tmp, &mut out, 2));
            assert_eq!(raw, &out[2..]);
        }
    }
    #[test]
    fn split_and_order() {
        for n in 2..=10 {
            for m in 0..1usize << n {
                let w: Vec<u8> = (0..n).map(|i| ((m >> i) & 1) as u8).collect();
                for cut in 1..n {
                    each(&w, cut, n.min(1 + cut % 3));
                }
            }
        }
        for a in 0..=255u8 {
            let mut w = vec![a; 64];
            w.extend([255 - a, a, a, a, a, 0, 22, 22, 22, 22, 255]);
            for step in [1, 5, 16, 31, 32] {
                each(&w, 54, step);
            }
        }
    }
}

#[path = "layout.rs"]
pub mod layout;
