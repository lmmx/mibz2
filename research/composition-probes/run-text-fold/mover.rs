//! J2. A weighted move on a partial, potentially overlapping cover.
//! Endpoints choose an acceleration. Only support limits the output family.
use super::{mem, Fold, Found, Mask, Part, Word, MASK};
const CAP: u32 = 128;
#[derive(Clone, Copy, Default)]
struct Decision {
    lo: u32,
    hi: u32,
    shift: u32,
    right: u32,
    removed: u32,
    code: u32, // initially token, then token:hint
}
#[derive(Default)]
pub struct Machine<const B: u32, const T: u32> {
    pub data: Fold<B, T>,
    index: Vec<Mask>,
    moves: Vec<Decision>,
    pub advance: usize,
    pub initlen: u32,
}
#[inline(always)]
fn add(out: &mut Vec<Decision>, d: Decision, mut lo: u32) {
    while lo < d.hi {
        let hi = d.hi.min(lo + CAP);
        out.push(Decision {
            hi,
            shift: d.shift,
            code: d.code,
            lo,
            ..d
        });
        lo = hi;
    }
}
#[inline(always)]
fn plain<const B: u32>(out: &mut Vec<Decision>, f: Part, x: u32, y: u32) {
    let z = Decision {
        lo: x,
        hi: y,
        shift: f.shift,
        right: f.hi,
        removed: f.stamp & MASK,
        code: f.stamp >> 24,
    };
    if f.hi - f.lo <= 2 * (B - 1) {
        add(out, z, x)
    } else {
        add(
            out,
            Decision {
                hi: y.min(f.lo + B - 1),
                ..z
            },
            x,
        );
        add(out, z, x.max(f.hi - (B - 1)));
    }
}
#[inline(always)]
fn locate(index: &[Mask], x: u32) -> u32 {
    let m = index[(x >> 6) as usize];
    m.prev + (m.bits & ((1u64 << (x & 63)) - 1)).count_ones()
}
impl<const B: u32, const T: u32> Machine<B, T> {
    pub fn memory(&self) -> usize {
        self.data.memory() + mem(&self.index) + mem(&self.moves)
    }
    pub fn counts(&self) -> [usize; 3] {
        [self.moves.len() - 1, self.advance, self.initlen as usize]
    }
    #[inline(never)]
    pub fn assemble(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        self.data.gather::<true, true>(r, n, p)
            && self.data.coarse.build::<B, true>(&self.data.detail, n, p)
    }
    #[inline(never)]
    pub fn wire(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.assemble(r, n, p) {
            return false;
        }
        let w = &self.data.coarse;
        if w.pieces.len() > 65536 - 256 {
            return false;
        }
        let v = &mut self.moves;
        v.clear();
        let mut j = 0;
        for &f in &self.data.detail.rows[..self.data.input.len()] {
            if f.hi - f.lo < B {
                plain::<B>(v, f, f.lo, f.hi);
                continue;
            }
            let mut x = f.lo;
            while w.pieces[j].lo < f.hi {
                let Word {
                    lo,
                    hi,
                    shift,
                    right,
                    ..
                } = w.pieces[j];
                plain::<B>(v, f, x, lo);
                add(
                    v,
                    Decision {
                        lo,
                        hi,
                        shift,
                        right,
                        removed: f.stamp & MASK,
                        code: 256 + j as u32,
                    },
                    lo,
                );
                x = hi;
                j += 1;
            }
            plain::<B>(v, f, x, f.hi);
        }
        if v.len() > 65535 {
            return false;
        }
        self.index.clear();
        self.index.resize(n.div_ceil(64) as usize, Mask::default());
        for a in v.iter() {
            let x = a.hi - 1;
            self.index[(x >> 6) as usize].bits |= 1u64 << (x & 63)
        }
        let mut prev = 0;
        for a in &mut self.index {
            a.prev = prev;
            prev += a.bits.count_ones()
        }
        for a in v.iter_mut() {
            let target = a.lo.wrapping_add(a.shift);
            let hint = locate(&self.index, target);
            a.code = (a.code << 16) | hint;
        }
        v.push(Decision {
            lo: n,
            hi: n + 1,
            removed: n - self.data.m,
            ..Decision::default()
        });
        true
    }
    #[inline(always)]
    fn follow<const INIT: bool>(&mut self, mut x: u32, mut width: u32, mut j: usize) -> Found {
        let c = &self.data.coarse;
        let out = &mut self.data.output;
        let at = out.words.len() as u32;
        if INIT {
            if let Some(z) = c.initial {
                out.words
                    .extend_from_slice(&c.words[z.addr as usize..(z.addr + z.len) as usize]);
                x = x.wrapping_add(z.shift);
                self.initlen = z.len
            }
            j = locate(&self.index, x) as usize;
        }
        loop {
            let z = self.moves[j];
            debug_assert!(z.hi > x);
            if z.lo > x {
                return Found {
                    to: x - z.removed,
                    width: width.min(z.lo - x),
                    at,
                    len: out.words.len() as u32 - at,
                };
            }
            let token = z.code >> 16;
            if token < 256 {
                out.words.push(token as u8);
                out.steps += 1;
            } else {
                let w = c.pieces[(token - 256) as usize];
                out.words
                    .extend_from_slice(&c.words[w.addr as usize..(w.addr + w.len) as usize]);
                out.jumps += 1;
            }
            width = width.min(z.right - x);
            x = x.wrapping_add(z.shift);
            let hint = (z.code & 65535) as usize;
            j = hint;
            while self.moves[j].hi <= x {
                j += 1
            }
            self.advance += j - hint;
        }
    }
    #[inline(never)]
    pub fn recover(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.wire(r, n, p) {
            return false;
        }
        self.advance = 0;
        self.initlen = 0;
        self.data.output.words.clear();
        self.data.output.jumps = 0;
        self.data.output.steps = 0;
        self.data.positive = 0;
        self.data.equations.clear();
        let (mut q, mut mass, mut ports, mut hint) = (0, 0u64, 0, 0);
        for k in 0..=self.data.input.len() {
            let (s, w) = if k == self.data.input.len() {
                (n, 0)
            } else {
                let a = self.data.input[k];
                (a.s, a.w)
            };
            while q < s {
                while self.moves[hint].hi <= q {
                    hint += 1
                }
                let z = self.follow::<false>(q, s - q, hint);
                if z.len > 65535 {
                    return false;
                }
                mass += z.width as u64 * z.len as u64;
                ports += z.width;
                self.data.positive += u32::from(z.len != 0);
                self.data.equations.push(z);
                q += z.width;
            }
            q = s + w
        }
        if mass != (n - self.data.m) as u64 || ports != self.data.m {
            return false;
        }
        self.data.initial = self.follow::<true>(p, 1, 0);
        true
    }
    #[inline(never)]
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        self.recover(r, n, p) && self.data.publish()
    }
}

impl<const B: u32, const T: u32> Machine<B, T> {
    pub fn matched(&self, prior: &Fold<B, T>) -> bool {
        let a = &self.data;
        let tup = |v: &Found| (v.at, v.width, v.to, v.len);
        a.equations.len() == prior.equations.len()
            && a.equations
                .iter()
                .zip(&prior.equations)
                .all(|(x, y)| tup(x) == tup(y))
            && tup(&a.initial) == tup(&prior.initial)
            && a.output.words == prior.output.words
            && a.prog == prior.prog
    }
}
