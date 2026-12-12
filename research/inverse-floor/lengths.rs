// Weighted first-use histories. Trusted research data; preserve the
// distinction between an expanded fresh seed and all still empty targets.
pub const GUARD: usize = 32;
fn read_u32(s: &mut &[u8]) -> u32 {
    let (v, b) = s.split_at(4);
    *s = b;
    u32::from_le_bytes(v.try_into().unwrap())
}
#[derive(Clone)]
pub struct Book {
    pub size: usize,
    pub raw: usize,
    pub literal: Vec<u8>,
    pub code: Vec<u32>,
}
#[derive(Debug, Copy, Clone)]
pub struct Request {
    pub dst: usize,
    pub src: usize,
    pub n: usize,
}
#[derive(Clone, Default)]
pub struct Forms {
    pub gaps: Vec<Request>,
    pub copies: Vec<Request>,
}
impl Book {
    pub fn load(s: &mut &[u8], i: usize) -> Self {
        assert_eq!(read_u32(s) as usize, i);
        let raw = read_u32(s) as usize;
        let size = read_u32(s) as usize;
        let n = read_u32(s) as usize;
        let (v, b) = s.split_at(n);
        *s = b;
        assert_eq!(&v[..8], &[0; 8]);
        assert!(size < 1 << 20 && raw <= 900000);
        let mut literal = Vec::with_capacity(n - 8 + GUARD);
        literal.resize(GUARD, 0);
        literal.extend(v[8..].iter().rev().copied());
        let code = (0..read_u32(s)).map(|_| read_u32(s)).collect();
        Self {
            size,
            raw,
            literal,
            code,
        }
    }
    pub fn visit(&self, mut gap: impl FnMut(Request), mut action: impl FnMut(Request)) {
        let mut left = self.size;
        let mut seed = self.literal.len();
        let mut k = 0;
        while k < self.code.len() {
            let v = self.code[k];
            k += 1;
            let mut n = (v & 63) as usize;
            let mut g = (v >> 6 & 63) as usize;
            if n == 0 {
                if g == 0 {
                    let x = self.code[k];
                    k += 1;
                    n = (x & 65535) as usize;
                    g = (x >> 16) as usize
                } else {
                    g = self.code[k] as usize;
                    n = self.code[k + 1] as usize;
                    k += 2
                }
            }
            assert!(n > 0);
            n += 8;
            let a = (v >> 12) as usize;
            assert!(left >= g + n && seed >= GUARD + g);
            left -= g;
            seed -= g;
            if g != 0 {
                gap(Request {
                    dst: left,
                    src: seed,
                    n: g,
                });
            }
            assert!(a + n <= self.size - left);
            left -= n;
            action(Request {
                dst: left,
                src: self.size - a - n,
                n,
            });
        }
        assert_eq!(left + GUARD, seed);
        if left != 0 {
            gap(Request {
                dst: 0,
                src: GUARD,
                n: left,
            });
        }
    }
    pub fn forms(&self) -> Forms {
        let mut f = Forms::default();
        self.visit(|r| f.gaps.push(r), |r| f.copies.push(r));
        f
    }
    pub fn bytes(&self) -> usize {
        self.literal.len() + self.code.len() * 4 + 4
    }
}
#[derive(Copy, Clone, Debug)]
pub enum Width {
    All,
    Dyadic,
    Hybrid,
    Few,
    Many,
}
impl Width {
    pub fn bucket(self, n: usize) -> usize {
        assert!(n >= 8);
        match self {
            Self::All => 0,
            Self::Dyadic => (n.ilog2() as usize - 3).min(6),
            Self::Few => (n.ilog2() as usize - 3).min(3),
            Self::Hybrid => {
                if n < 32 {
                    n.ilog2() as usize - 3
                } else {
                    (n / 32 + 1).min(6)
                }
            }
            Self::Many => {
                if n < 32 {
                    n.ilog2() as usize - 3
                } else {
                    (n / 32 + 1).min(33)
                }
            }
        }
    }
    pub fn groups(self) -> usize {
        self.bucket(1 << 20) + 1
    }
    pub fn load(self, k: usize) -> Option<(usize, usize)> {
        if k + 1 == self.groups() {
            return None;
        }
        let n = match self {
            Self::Many | Self::Hybrid if k >= 2 => 32 * (k - 1),
            _ => 8 << k,
        };
        Some((
            n,
            if k < 2 || matches!(self, Self::Dyadic) {
                n
            } else {
                32
            },
        ))
    }
    pub fn bits(self) -> usize {
        self.groups() * 4
    }
    pub fn price(self, n: usize) -> usize {
        self.load(self.bucket(n)).map_or(n, |(a, b)| a + b)
    }
    pub const ALL: [Self; 5] = [Self::All, Self::Dyadic, Self::Hybrid, Self::Few, Self::Many];
}
#[derive(Clone)]
pub struct Schedule {
    pub ops: Vec<u64>,
    pub stop: Vec<u32>,
}
impl Request {
    pub fn pack(self) -> u64 {
        assert!(self.src < 1 << 20 && self.dst < 1 << 20 && self.n < 1 << 20);
        self.src as u64 | ((self.dst as u64) << 20) | ((self.n as u64) << 40)
    }
    #[inline(always)]
    pub fn unpack(v: u64) -> Self {
        Self {
            src: v as usize & 0xfffff,
            dst: (v >> 20) as usize & 0xfffff,
            n: (v >> 40) as usize,
        }
    }
}
impl Schedule {
    pub fn from(f: &Forms, w: Width) -> Self {
        let mut stop = vec![0u32; w.groups()];
        for r in &f.copies {
            stop[w.bucket(r.n)] += 1
        }
        let mut total = 0;
        let mut next: Vec<_> = stop
            .iter_mut()
            .map(|v| {
                let base = total;
                total += *v;
                *v = total;
                base
            })
            .collect();
        let mut ops = vec![0; total as usize];
        for &r in &f.copies {
            let k = w.bucket(r.n);
            ops[next[k] as usize] = r.pack();
            next[k] += 1;
        }
        assert_eq!(stop, next);
        Self { ops, stop }
    }
    pub fn bytes(&self) -> usize {
        self.ops.len() * 8 + self.stop.len() * 4
    }
}
#[derive(Default)]
pub struct Audit {
    pub reads: usize,
    pub parent: usize,
    pub arcs: usize,
    pub equal: usize,
    pub gap: usize,
    pub depth: usize,
    pub peak: usize,
    pub deposit: usize,
    pub bucket: [usize; 5],
}
impl Forms {
    pub fn check(&self, n: usize) -> Audit {
        let mut a = Audit::default();
        let mut owner = vec![0u32; n];
        let mut interior = vec![false; n + 1];
        let mut literal = vec![false; n];
        for r in &self.gaps {
            assert!(r.n != 0);
            a.gap += r.n;
            for p in &mut literal[r.dst..r.dst + r.n] {
                assert!(!*p);
                *p = true
            }
        }
        let mut rank = vec![0usize; self.copies.len() + 1];
        for (j, r) in self.copies.iter().enumerate() {
            assert!(r.dst + r.n <= r.src && r.src + r.n <= n);
            assert!(!interior[r.src] && !interior[r.src + r.n]);
            let mut depth = 1;
            let mut last = 0;
            for x in r.src..r.src + r.n {
                a.reads += 1;
                let id = owner[x];
                assert!(id != 0 || literal[x]);
                if id != 0 && id != last {
                    assert!(id as usize <= j);
                    let m = self.copies[id as usize - 1];
                    assert!(r.src <= m.dst && m.dst + m.n <= r.src + r.n);
                    assert!(m.n <= r.n);
                    a.equal += usize::from(m.n == r.n);
                    depth = depth.max(1 + rank[id as usize]);
                    for (k, w) in Width::ALL.iter().enumerate() {
                        a.bucket[k] += usize::from(w.bucket(m.n) == w.bucket(r.n))
                    }
                    a.arcs += 1;
                }
                a.parent += usize::from(id != 0);
                last = id;
            }
            rank[j + 1] = depth;
            a.depth = a.depth.max(depth);
            a.peak = a.peak.max(r.n);
            for x in r.dst..r.dst + r.n {
                assert!(!literal[x] && owner[x] == 0);
                owner[x] = j as u32 + 1;
            }
            interior[r.dst + 1..r.dst + r.n].fill(true);
        }
        assert_eq!(a.gap + a.reads, n);
        a.deposit = self.gaps.len();
        assert!((0..n).all(|i| literal[i] ^ (owner[i] > 0)));
        a
    }
    pub fn fresh(&self, width: usize) -> Vec<u32> {
        assert!(width <= 32 && width > 0);
        let mut v = vec![];
        for r in &self.gaps {
            let mut at = r.dst + r.n;
            while at > r.dst {
                let w = (at - r.dst).min(width);
                v.push(((at as u32) << 6) | w as u32);
                at -= w;
            }
        }
        v
    }
    pub fn verify(&self, b: &Book, w: Width, width: usize, raw: &[u8]) {
        let mut v = vec![0xe9; GUARD + b.size];
        let mut ready = vec![false; GUARD + b.size];
        let mut k = b.literal.len();
        for op in self.fresh(width) {
            let p = (op >> 6) as usize + GUARD;
            let n = (op & 63) as usize;
            v[p - width..p].copy_from_slice(&b.literal[k - width..k]);
            k -= n;
            ready[p - n..p].fill(true);
        }
        assert_eq!(k, GUARD);
        let plan = Schedule::from(self, w);
        let mut i = 0;
        for (j, &stop) in plan.stop.iter().enumerate() {
            for &op in &plan.ops[i..stop as usize] {
                let r = Request::unpack(op);
                let a = r.src + GUARD;
                let p = r.dst + GUARD;
                assert_eq!(w.bucket(r.n), j);
                assert!(ready[a..a + r.n].iter().all(|t| *t));
                assert!(ready[p..p + r.n].iter().all(|t| !*t));
                if let Some((l, h)) = w.load(j) {
                    assert!(r.n >= l.max(h) && r.n <= l + h);
                    v.copy_within(a..a + l, p);
                    v.copy_within(a + r.n - h..a + r.n, p + r.n - h);
                } else {
                    v.copy_within(a..a + r.n, p);
                }
                ready[p..p + r.n].fill(true);
            }
            i = stop as usize;
        }
        assert!(ready[GUARD..].iter().all(|t| *t));
        assert_eq!(&v[GUARD..], raw)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn containment_matters() {
        // 24 fresh bytes, then 24 copied, then the first 9 bytes
        // of the new range copied. The last choice breaks containment.
        let mut v = vec![0; 57];
        v[33..].fill(19);
        let a = Request {
            src: 33,
            dst: 9,
            n: 24,
        };
        let b = Request {
            src: 9,
            dst: 0,
            n: 9,
        };
        assert!(Width::Dyadic.bucket(a.n) > Width::Dyadic.bucket(b.n));
        let mut other = v.clone();
        for r in [a, b] {
            v.copy_within(r.src..r.src + r.n, r.dst)
        }
        for r in [b, a] {
            other.copy_within(r.src..r.src + r.n, r.dst)
        }
        assert_ne!(v, other);
        assert_eq!(v, vec![19; 57]);
    }
    #[test]
    fn equal_needs_order() {
        for n in 9..1024 {
            let seed: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let g = Request {
                src: GUARD,
                dst: 2 * n,
                n,
            };
            let a = Request {
                src: 2 * n,
                dst: n,
                n,
            };
            let b = Request { src: n, dst: 0, n };
            let f = Forms {
                gaps: vec![g],
                copies: vec![a, b],
            };
            let z = f.check(3 * n);
            assert_eq!(z.equal, 1);
            let mut literal = vec![0; GUARD];
            literal.extend_from_slice(&seed);
            let book = Book {
                literal,
                raw: 3 * n,
                size: 3 * n,
                code: vec![],
            };
            for w in Width::ALL {
                for width in [16, 32] {
                    f.verify(&book, w, width, &seed.repeat(3))
                }
            }
        }
    }
}
