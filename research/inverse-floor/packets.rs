//! Evaluate trusted lexical graphs on their full-circuit arm, with the
//! primary projected but the order of packets absent. All data is pre-RLE1.
use crate::{cursor::Cursor, tape::Tape};
use mibz2::{rle::unrle_scalar, Kernels};
const RED: usize = 64;
const SENT: u16 = u16::MAX;
const LANES: usize = 8;
const WIDTH: usize = 32;
const ANCHORS: usize = 96;

#[derive(Default, Clone)]
pub struct Packets {
    pub n: usize,
    pub root: usize,
    pub delta: i32,
    pub m: usize,
    // (first destination, multiplicity)
    pub meta: Vec<u32>,
    // (code, width)
    pub fragments: Vec<u32>,
    pub pos: Vec<u32>,
    pub raw: Vec<u8>,
    pub used: usize,
}
fn word(f: &mut &[u8]) -> usize {
    let (a, b) = f.split_at(4);
    *f = b;
    u32::from_le_bytes(a.try_into().unwrap()) as usize
}
fn bytes<'a>(f: &mut &'a [u8]) -> &'a [u8] {
    let n = word(f);
    let (a, b) = f.split_at(n);
    *f = b;
    a
}
fn descriptor(at: usize, len: usize) -> u32 {
    assert!(at < (1 << 20) && len < (1 << 12));
    ((at << 12) + len) as u32
}
#[derive(Clone, Default)]
pub struct Ideal {
    pub t: Tape,
    pub c: Cursor,
    pub order: Vec<u16>,
    pub live: Vec<u16>,
    pub links: Vec<u32>,
}
#[derive(Default)]
pub struct Tour {
    parts: Vec<Vec<u16>>,
    pub ids: Vec<u16>,
}
impl Tour {
    pub fn serial(&mut self, links: &[u32], root: usize) {
        let mut i = root;
        self.ids.resize(links.len(), 0);
        for (count, p) in self.ids.iter_mut().rev().enumerate() {
            let e = links[i];
            *p = (e >> 16) as u16;
            i = (e as u16) as usize;
            assert!(i != root || count + 1 == links.len());
        }
        assert_eq!(i, root);
    }
    pub fn parallel(&mut self, t: &mut [u32], root: usize) {
        let m = t.len();
        if m < ANCHORS {
            return self.serial(t, root);
        }
        if self.parts.is_empty() {
            self.parts.resize_with(ANCHORS, Vec::new);
        }
        let mut begins = [0; ANCHORS];
        let seed: [u32; ANCHORS] = std::array::from_fn(|i| {
            self.parts[i].clear();
            let p = (root + i * m / ANCHORS) % m;
            begins[i] = p;
            std::mem::replace(&mut t[p], ((SENT as u32) << 16) | p as u32)
        });
        let mut joint = [ANCHORS; ANCHORS];
        let mut x: [u32; LANES] = std::array::from_fn(|i| seed[i]);
        let mut who: [usize; LANES] = std::array::from_fn(|i| i);
        let (mut nxt, mut left, mut total) = (LANES, ANCHORS, 0);
        let mut tile = [[0u16; WIDTH]; LANES];
        while left > 0 && total <= m {
            for k in 0..WIDTH {
                for j in 0..LANES {
                    let q = x[j];
                    tile[j][k] = (q >> 16) as u16;
                    x[j] = t[(q as u16) as usize];
                }
            }
            for j in 0..LANES {
                let f = who[j];
                if f == ANCHORS {
                    continue;
                }
                if (x[j] >> 16) as u16 == SENT {
                    let n = tile[j].iter().position(|&q| q == SENT).unwrap_or(WIDTH);
                    self.parts[f].extend_from_slice(&tile[j][..n]);
                    total += n;
                    left -= 1;
                    let p = (x[j] as u16) as usize;
                    let a = (((p + m - root) % m) * ANCHORS).div_ceil(m);
                    assert!(a < ANCHORS && begins[a] == p);
                    joint[f] = a;
                    if nxt < ANCHORS {
                        x[j] = seed[nxt];
                        who[j] = nxt;
                        nxt += 1;
                    } else {
                        who[j] = ANCHORS;
                    }
                } else {
                    self.parts[f].extend_from_slice(&tile[j]);
                    total += WIDTH;
                }
            }
        }
        assert_eq!((total, left), (m, 0));
        for i in 0..ANCHORS {
            t[begins[i]] = seed[i];
        }
        self.ids.resize(m, 0);
        let mut p = m;
        let mut f = 0;
        for i in 0..ANCHORS {
            let part = &self.parts[f];
            for (d, &a) in self.ids[p - part.len()..p]
                .iter_mut()
                .zip(part.iter().rev())
            {
                *d = a;
            }
            p -= part.len();
            f = joint[f];
            assert!(f != 0 || i + 1 == ANCHORS);
        }
        assert_eq!((p, f), (0, 0));
    }
}
struct Plan<'a> {
    front: &'a [u8],
    a: &'a [u16],
    b: &'a [u16],
    back: &'a [u8],
}
impl Packets {
    pub fn parse(f: &mut &[u8]) -> Self {
        let mut s = Self {
            n: word(f),
            m: word(f),
            ..Self::default()
        };
        if s.m == 0 {
            s.delta = word(f) as i32;
            s.raw = bytes(f).to_vec();
            assert_eq!(s.n, s.raw.len());
            return s;
        }
        s.root = word(f);
        s.delta = word(f) as i32;
        let count = word(f);
        for _ in 0..count {
            s.meta.push(word(f) as u32);
            let w = bytes(f);
            let mut sep = s.raw.last().copied().unwrap_or(0).wrapping_add(1);
            if Some(&sep) == w.first() {
                sep = sep.wrapping_add(1);
            }
            s.raw.push(sep);
            s.pos.push(descriptor(s.raw.len(), w.len()));
            s.raw.extend_from_slice(w);
        }
        s.used = s.raw.len();
        s.raw.resize(s.used + RED, 0);
        let nf = word(f);
        s.fragments.extend((0..nf).map(|_| word(f) as u32));
        s
    }
    pub fn wire(&self, cur: &mut Vec<u32>, table: &mut Vec<u32>) {
        cur.clear();
        cur.extend_from_slice(&self.meta);
        table.resize(self.m, 0);
        let mut p = 0;
        for &x in &self.fragments {
            let id = x & 65535;
            let w = (x >> 16) as usize;
            let base = &mut cur[id as usize];
            let code = (id << 16) | (*base & 65535);
            for (j, e) in table[p..p + w].iter_mut().enumerate() {
                *e = code + j as u32;
            }
            *base += w as u32;
            p += w;
        }
        assert_eq!(p, self.m);
    }
    #[inline]
    fn label(&self, id: u16) -> &[u8] {
        let a = self.pos[id as usize];
        &self.raw[(a >> 12) as usize..][..(a & 4095) as usize]
    }
    fn split<'a>(&'a self, ids: &'a [u16]) -> Plan<'a> {
        let mut h = self.delta.unsigned_abs() as usize;
        let mut i = 0;
        if self.delta >= 0 {
            while h > 0 {
                let w = self.label(ids[i]);
                if h < w.len() {
                    let (u, v) = w.split_at(h);
                    return Plan {
                        front: v,
                        a: &ids[i + 1..],
                        b: &ids[..i],
                        back: u,
                    };
                }
                h -= w.len();
                i += 1;
            }
        } else {
            i = ids.len();
            while h > 0 {
                i -= 1;
                let w = self.label(ids[i]);
                if h < w.len() {
                    let (u, v) = w.split_at(w.len() - h);
                    return Plan {
                        front: v,
                        a: &ids[i + 1..],
                        b: &ids[..i],
                        back: u,
                    };
                }
                h -= w.len();
            }
        }
        Plan {
            front: &[],
            a: &ids[i..],
            b: &ids[..i],
            back: &[],
        }
    }
    pub fn ring(&self, buf: &mut Vec<u8>) {
        buf.clear();
        let (a, b) = self.raw.split_at(self.delta as usize);
        buf.extend_from_slice(b);
        buf.extend_from_slice(a);
    }
    pub fn ideal(&self, pre: &[u8]) -> Ideal {
        let mut r = Ideal::default();
        r.t.n = self.n;
        let mut add = |w: &[u8], mut p: usize| {
            for x in w.chunks(32) {
                r.t.ops.push(((p << 6) | x.len()) as u32);
                p += x.len();
            }
        };
        if self.m == 0 {
            self.ring(&mut r.t.pool);
            add(&r.t.pool, 0);
        } else {
            self.wire(&mut vec![], &mut r.links);
            let mut x = Tour::default();
            x.serial(&r.links, self.root);
            r.order = x.ids;
            r.live = r
                .order
                .iter()
                .copied()
                .filter(|&id| !self.label(id).is_empty())
                .collect();
            let plan = self.split(&r.order);
            let mut at = Vec::new();
            for i in 0..self.meta.len() {
                at.push(r.t.pool.len());
                r.t.pool.extend_from_slice(self.label(i as u16));
            }
            let extra = r.t.pool.len();
            add(plan.front, extra);
            r.t.pool.extend_from_slice(plan.front);
            for &id in plan.a.iter().chain(plan.b) {
                add(self.label(id), at[id as usize]);
            }
            add(plan.back, r.t.pool.len());
            r.t.pool.extend_from_slice(plan.back);
        }
        r.t.pool.resize(r.t.pool.len() + 32, 0);
        let mut raw = vec![];
        r.t.supply(&mut raw);
        assert_eq!(raw, pre);
        r.c = Cursor::attach(&mut r.t, &Cursor::classify(&raw));
        r
    }
    pub fn ledger(&self, f: &Ideal) -> [usize; 12] {
        let base = self.raw.len() + 4 * (self.pos.len() + self.meta.len());
        let size = f.t.pool.len() + 4 * f.t.ops.len() + 8 * f.c.stops.len();
        [
            self.n,
            self.raw.len(),
            self.pos.len(),
            self.m,
            self.fragments.len(),
            f.t.ops.len(),
            f.c.stops.len(),
            size,
            base + 2 * f.live.len(),
            base + 2 * self.m,
            base + 4 * f.links.len(),
            base + 4 * self.fragments.len(),
        ]
    }
}

#[derive(Default)]
pub struct Dictionary {
    runs: Vec<(u32, u8, u8)>,
    raw: Vec<u8>,
    pos: Vec<u32>,
}
impl Dictionary {
    fn prepare<'a>(&'a mut self, p: &'a Packets, k: Kernels) -> (&'a [u8], &'a [u32], usize) {
        mibz2::scan_counts(&p.raw[..p.used], &mut self.runs, k).unwrap();
        if self.runs.is_empty() {
            return (&p.raw, &p.pos, 0);
        }
        self.raw.clear();
        self.pos.clear();
        self.raw.extend_from_slice(&p.raw[..p.used]);
        self.pos.extend_from_slice(&p.pos);
        let (mut prev, mut bound) = (usize::MAX, 0);
        for &(at, _, count) in &self.runs {
            let j = p.pos.partition_point(|&z| z >> 12 <= at) - 1;
            let len = p.pos[j] & 4095;
            assert!(at + 4 < (p.pos[j] >> 12) + len);
            if count > 1 {
                bound += (count as usize - 1) * (p.meta[j] >> 16) as usize;
            }
            if j != prev {
                prev = j;
                let start = self.raw.len();
                unrle_scalar(p.label(j as u16), &mut self.raw, 0).unwrap();
                self.pos[j] = descriptor(start, self.raw.len() - start);
            }
        }
        self.raw.resize(self.raw.len() + RED, 0);
        (&self.raw, &self.pos, bound)
    }
}
#[inline]
fn emit(ids: &[u16], dst: &mut [u8], mut d: usize, pool: &[u8], pos: &[u32]) -> usize {
    for &id in ids {
        let z = pos[id as usize];
        let p = (z >> 12) as usize;
        let w = (z & 4095) as usize;
        // Always allow a wholly overwritten empty label on the full list.
        let width = 32;
        dst[d..d + width].copy_from_slice(&pool[p..p + width]);
        if w > width {
            dst[d + width..d + w].copy_from_slice(&pool[p + width..p + w]);
        }
        d += w;
    }
    d
}
#[derive(Default)]
pub struct Scratch {
    pub tour: Tour,
    pub dict: Dictionary,
    pub links: Vec<u32>,
    pub cur: Vec<u32>,
    front: Vec<u8>,
}
impl Packets {
    #[inline(never)]
    pub fn evaluate(
        &self,
        oracle: &Ideal,
        mode: usize,
        tmp: &mut Scratch,
        out: &mut Vec<u8>,
        base: usize,
        k: Kernels,
    ) {
        if mode == 0 {
            oracle.c.direct_into(&oracle.t, out, base);
            return;
        }
        if self.m == 0 {
            self.ring(&mut tmp.dict.raw);
            out.truncate(base);
            unrle_scalar(&tmp.dict.raw, out, 0).unwrap();
            return;
        }
        let keep = mode >= 6;
        let mode = mode % 6;
        let order = match mode {
            1 => &oracle.live,
            2 => &oracle.order,
            3 => {
                tmp.tour.serial(&oracle.links, self.root);
                &tmp.tour.ids
            }
            4 | 5 => {
                if mode == 4 {
                    tmp.links.clear();
                    tmp.links.extend_from_slice(&oracle.links);
                } else {
                    self.wire(&mut tmp.cur, &mut tmp.links);
                }
                tmp.tour.parallel(&mut tmp.links, self.root);
                &tmp.tour.ids
            }
            _ => unreachable!(),
        };
        let s = self.split(order);
        let (pool, pos, extra) = tmp.dict.prepare(self, k);
        let mut d = if keep {
            tmp.front.clear();
            unrle_scalar(s.front, &mut tmp.front, 0).unwrap();
            let start = base + tmp.front.len();
            out.resize(start + self.n + RED + extra, 0);
            out[base..start].copy_from_slice(&tmp.front);
            start
        } else {
            out.truncate(base);
            unrle_scalar(s.front, out, 0).unwrap();
            let start = out.len();
            out.resize(start + self.n + RED + extra, 0);
            start
        };
        d = emit(s.a, out, d, pool, pos);
        d = emit(s.b, out, d, pool, pos);
        out.truncate(d);
        unrle_scalar(s.back, out, 0).unwrap();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders() {
        let mut r = 53u64;
        for n in [1, 17, 95, 96, 113, 2304, 4097, 46005, 65535] {
            let mut t: Vec<_> = (0..n).collect();
            for j in (1..n).rev() {
                r ^= r << 13;
                r ^= r >> 7;
                r ^= r << 17;
                t.swap(j, (r as usize) % (j + 1));
            }
            let mut h = vec![0; n];
            for i in 0..n {
                h[t[i]] = ((i << 16) | t[(i + 1) % n]) as u32;
            }
            let saved = h.clone();
            let mut tour = Tour::default();
            for j in [0, n / 2, 2 * n / 3, n - 1] {
                tour.serial(&h, t[j]);
                let truth = tour.ids.clone();
                tour.parallel(&mut h, t[j]);
                assert_eq!(tour.ids, truth);
                assert_eq!(h, saved);
            }
        }
    }
    fn push(w: &mut Vec<u8>, v: u32) {
        w.extend_from_slice(&v.to_le_bytes())
    }
    #[test]
    fn seams() {
        let mut tmp = Scratch::default();
        let k = Kernels::detect();
        for a in 0..=255u8 {
            let b = a.wrapping_add(1);
            let c = b.wrapping_add(1);
            let words = [
                vec![a, a, a, a, 0, b],
                vec![],
                vec![a, a, a, a, a, b],
                vec![c, b],
                vec![a, a, a, a, 255, b, c, b],
            ];
            let orig: Vec<u8> = words.iter().flatten().copied().collect();
            for shift in -(orig.len() as i32) + 1..orig.len() as i32 {
                let mut wire = vec![];
                for x in [orig.len() as u32, 5, 4, shift as u32, 5] {
                    push(&mut wire, x);
                }
                for (i, w) in words.iter().enumerate() {
                    push(&mut wire, (1 << 16) + ((i as u32 + 4) % 5));
                    push(&mut wire, w.len() as u32);
                    wire.extend_from_slice(w);
                }
                push(&mut wire, 5);
                for i in 0..5 {
                    push(&mut wire, (1 << 16) + i);
                }
                let p = Packets::parse(&mut &wire[..]);
                let mut pre = orig.clone();
                pre.rotate_left(shift.rem_euclid(orig.len() as i32) as usize);
                let mut want = vec![8];
                if unrle_scalar(&pre, &mut want, 0).is_err() {
                    continue;
                }
                let ideal = p.ideal(&pre);
                for q in (0..6).chain(7..12) {
                    let mut out = vec![8];
                    p.evaluate(&ideal, q, &mut tmp, &mut out, 1, k);
                    assert_eq!(out, want, "a {a} shift {shift} cell {q}");
                }
            }
        }
    }
}
