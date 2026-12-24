//! I2. A width-B word index is only a construction accelerator. The
//! resulting programme is the direct maximal D_T dictionary.
const MASK: u32 = (1 << 20) - 1;
#[derive(Default, Clone, Copy)]
struct Raw {
    s: u32,
    w: u32,
    letter_before: u32,
    small_before: u32,
}
#[derive(Default, Clone, Copy)]
struct Part {
    lo: u32,
    hi: u32,
    shift: u32,
    // High byte is the letter, low 20 bits are omitted lanes before lo.
    stamp: u32,
}
#[derive(Default)]
struct Field {
    rows: Vec<Part>,
    dir: Vec<u16>,
}
impl Field {
    fn index<const K: u32>(&mut self, n: u32) {
        let count = n.div_ceil(K) as usize;
        self.dir.clear();
        self.dir.reserve(count);
        for (i, h) in self.rows.iter().enumerate() {
            self.dir.resize(h.hi.div_ceil(K) as usize, i as u16);
        }
        self.dir.resize(count, self.rows.len() as u16);
        self.rows.push(Part {
            lo: n,
            hi: n + 1,
            shift: 0,
            stamp: 0,
        });
    }
    #[inline(always)]
    fn locate<const K: u32>(&self, x: u32) -> Part {
        let j = self.dir[(x / K) as usize] as usize;
        let z = self.rows[j];
        if z.hi > x {
            z
        } else {
            self.rows[j + 1]
        }
    }
}
#[derive(Default, Clone, Copy)]
struct Word {
    lo: u32,
    hi: u32,
    shift: u32,
    right: u32,
    addr: u32,
    len: u32,
}
#[derive(Default, Clone, Copy)]
struct Mask {
    bits: u64,
    prev: u32,
}
#[derive(Default)]
struct Wide {
    f: Field,
    source: Vec<(u32, u32)>,
    words: Vec<u8>,
    pieces: Vec<Word>,
    mask: Vec<Mask>,
    initial: Option<Word>,
    symbols: u32,
    paths: u32,
}
impl Wide {
    #[inline(always)]
    fn trace<const B: u32>(&mut self, q: u32, bound: u32, n: u32) -> (Word, u32) {
        let mut x = q;
        let mut right = n;
        let at = self.words.len() as u32;
        let width = loop {
            let z = self.f.locate::<B>(x);
            if x < z.lo {
                break right.min(bound).min(z.lo - x);
            }
            right = right.min(z.hi - x);
            self.words.push((z.stamp >> 24) as u8);
            x = x.wrapping_add(z.shift);
        };
        let len = self.words.len() as u32 - at;
        let w = Word {
            lo: q,
            hi: q + width + B - 1,
            shift: x.wrapping_sub(q),
            right: q + right + B - 1,
            addr: at,
            len,
        };
        (w, width)
    }
    fn accept(&mut self, mut w: Word) {
        // Positive ranges only. The inflated right ends increase.
        while let Some(p) = self.pieces.last_mut() {
            if p.hi <= w.lo {
                break;
            }
            if p.len >= w.len {
                w.lo = p.hi;
                break;
            }
            if p.lo < w.lo {
                p.hi = w.lo;
                break;
            }
            self.pieces.pop();
        }
        if w.lo < w.hi {
            self.pieces.push(w)
        }
    }
    #[inline(never)]
    fn build<const B: u32, const MOVING: bool>(&mut self, detail: &Field, n: u32, p: u32) -> bool {
        self.f.rows.clear();
        let mut target = 0;
        for mut f in detail.rows.iter().copied() {
            if f.hi - f.lo >= B {
                f.hi -= B - 1;
                target += f.hi - f.lo;
                self.f.rows.push(f)
            }
        }
        self.f.index::<B>(n);
        self.pieces.clear();
        self.words.clear();
        self.paths = 0;
        let (mut q, mut mass) = (0, 0u64);
        let mut outside = false;
        for j in 0..=self.source.len() {
            let (s, w) = if j == self.source.len() {
                (n, 0)
            } else {
                self.source[j]
            };
            outside |= s + B - 1 <= p && p < s + w;
            while q < s {
                let (a, u) = self.trace::<B>(q, s - q, n);
                if a.len > 0 {
                    self.paths += 1;
                    mass += a.len as u64 * u as u64;
                    self.accept(a);
                }
                q += u;
            }
            q = s + w;
        }
        if mass != target as u64 {
            return false;
        }
        self.symbols = self.words.len() as u32;
        self.initial = if outside {
            Some(self.trace::<B>(p, 1, n).0)
        } else {
            None
        };
        if MOVING {
            self.pieces.push(Word {
                lo: n,
                ..Word::default()
            });
            return true;
        }
        self.mask.clear();
        self.mask.resize(n.div_ceil(64) as usize, Mask::default());
        for a in &self.pieces {
            let x = a.hi - 1;
            self.mask[(x >> 6) as usize].bits |= 1 << (x & 63)
        }
        let mut prev = 0;
        for m in &mut self.mask {
            m.prev = prev;
            prev += m.bits.count_ones()
        }
        self.pieces.push(Word {
            lo: n,
            ..Word::default()
        });
        true
    }
    #[inline(always)]
    fn get(&self, x: u32) -> Word {
        let m = self.mask[(x >> 6) as usize];
        let j = m.prev + (m.bits & ((1u64 << (x & 63)) - 1)).count_ones();
        self.pieces[j as usize]
    }
}
#[derive(Default, Clone, Copy)]
struct Found {
    to: u32,
    width: u32,
    at: u32,
    len: u32,
}
#[derive(Default)]
struct Output {
    words: Vec<u8>,
    jumps: u32,
    steps: u32,
}
impl Output {
    #[inline(always)]
    fn find<const B: u32, const T: u32, const JUMP: bool, const INIT: bool>(
        &mut self,
        detail: &Field,
        coarse: &Wide,
        q: u32,
        mut width: u32,
    ) -> Found {
        let mut x = q;
        let at = self.words.len() as u32;
        let mut initial = INIT;
        loop {
            let mut z = detail.locate::<T>(x);
            if JUMP && x >= z.lo && z.hi - z.lo >= B {
                let k = if initial {
                    coarse.initial.unwrap_or_else(|| coarse.get(x))
                } else {
                    coarse.get(x)
                };
                if k.lo <= x && k.len != 0 {
                    width = width.min(k.right - x);
                    x = x.wrapping_add(k.shift);
                    self.words.extend_from_slice(
                        &coarse.words[k.addr as usize..(k.addr + k.len) as usize],
                    );
                    self.jumps += 1;
                    z = detail.locate::<T>(x);
                }
            }
            initial = false;
            if x < z.lo {
                return Found {
                    to: x - (z.stamp & MASK),
                    width: width.min(z.lo - x),
                    at,
                    len: self.words.len() as u32 - at,
                };
            }
            width = width.min(z.hi - x);
            x = x.wrapping_add(z.shift);
            self.words.push((z.stamp >> 24) as u8);
            self.steps += 1;
        }
    }
}
#[derive(Default)]
pub struct Fold<const B: u32, const T: u32> {
    input: Vec<Raw>,
    handoff: Vec<u32>,
    groups: Vec<u32>,
    detail: Field,
    coarse: Wide,
    output: Output,
    equations: Vec<Found>,
    prog: Vec<u64>,
    m: u32,
    n: u32,
    initial: Found,
    positive: u32,
}
fn mem<X>(x: &Vec<X>) -> usize {
    x.capacity() * std::mem::size_of::<X>()
}
impl<const B: u32, const T: u32> Fold<B, T> {
    pub fn memory(&self) -> usize {
        let c = &self.coarse;
        mem(&self.input)
            + mem(&self.handoff)
            + mem(&self.groups)
            + mem(&self.detail.rows)
            + mem(&self.detail.dir)
            + mem(&c.f.rows)
            + mem(&c.f.dir)
            + mem(&c.source)
            + mem(&c.words)
            + mem(&c.pieces)
            + mem(&c.mask)
            + mem(&self.output.words)
            + mem(&self.equations)
            + mem(&self.prog)
    }
    pub fn counts(&self) -> [usize; 10] {
        [
            self.input.len(),
            self.m as usize,
            self.coarse.source.len(),
            self.coarse.symbols as usize,
            self.equations.len(),
            self.positive as usize,
            self.initial.at as usize,
            self.initial.len as usize,
            self.output.steps as usize,
            self.output.jumps as usize,
        ]
    }
    #[inline(never)]
    fn gather<const JUMP: bool, const MOVING: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || r.len() > n as usize || T < 2 || T > 8 || B < T {
            return false;
        }
        let mut hist = [0u64; 256];
        let (mut s, mut m, mut i) = (0u32, 0usize, 0usize);
        self.n = n;
        self.input.clear();
        self.coarse.source.clear();
        self.handoff.resize(n as usize + 8, 0);
        while i < r.len() {
            let v = r[i];
            i += 1;
            let c = (v >> 8) as usize;
            let mut w = (v & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == v >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1;
                }
            }
            if w == 0 || s + w > n {
                return false;
            }
            let a = hist[c];
            let letter = (c as u32) << 24;
            let before = (a >> 20) as u32 & MASK;
            if w < T {
                let k = letter | before;
                let u = &mut self.handoff[m..m + 8];
                u.copy_from_slice(&[k, k + 1, k + 2, k + 3, k + 4, k + 5, k + 6, k + 7]);
                m += w as usize;
                hist[c] = a + (w as u64) * ((1 << 20) + 1);
            } else {
                self.input.push(Raw {
                    s,
                    w,
                    letter_before: letter | (a as u32 & MASK),
                    small_before: before,
                });
                hist[c] = a + w as u64 + (1u64 << 40);
                if JUMP && w >= B {
                    self.coarse.source.push((s, w - (B - 1)))
                }
            }
            s += w;
        }
        if s != n || m == 0 || self.input.len() > 65535 {
            return false;
        }
        self.m = m as u32;
        let (mut a, mut b, mut d) = (0u32, 0u32, 0usize);
        let mut full = [0u32; 256];
        let mut wide = [0usize; 256];
        self.groups.resize(256, 0);
        for c in 0..256 {
            full[c] = a;
            self.groups[c] = b;
            wide[c] = d;
            a += hist[c] as u32 & MASK;
            b += (hist[c] >> 20) as u32 & MASK;
            d += (hist[c] >> 40) as usize;
        }
        self.detail.rows.resize(d, Part::default());
        for r in &self.input {
            let c = (r.letter_before >> 24) as usize;
            let x = full[c] + (r.letter_before & MASK);
            let y = self.groups[c] + r.small_before;
            let j = wide[c];
            wide[c] += 1;
            self.detail.rows[j] = Part {
                lo: x,
                hi: x + r.w,
                shift: r.s.wrapping_sub(x),
                stamp: (r.letter_before & 0xff000000) | (x - y),
            };
        }
        if MOVING {
            self.detail.rows.push(Part {
                lo: n,
                hi: n + 1,
                ..Part::default()
            });
        } else {
            self.detail.index::<T>(n);
        }
        self.detail.rows[d].stamp = n - self.m;
        true
    }
    pub fn base<const JUMP: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        self.gather::<JUMP, false>(r, n, p)
    }
    pub fn index<const JUMP: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        self.base::<JUMP>(r, n, p) && (!JUMP || self.coarse.build::<B, false>(&self.detail, n, p))
    }
    #[inline(never)]
    pub fn trace<const JUMP: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.index::<JUMP>(r, n, p) {
            return false;
        }
        self.equations.clear();
        self.output.words.clear();
        self.output.steps = 0;
        self.output.jumps = 0;
        self.positive = 0;
        let (mut q, mut mass, mut ports) = (0, 0u64, 0);
        for j in 0..=self.input.len() {
            let (s, w) = if j < self.input.len() {
                let a = self.input[j];
                (a.s, a.w)
            } else {
                (n, 0)
            };
            while q < s {
                let z = self
                    .output
                    .find::<B, T, JUMP, false>(&self.detail, &self.coarse, q, s - q);
                mass += z.len as u64 * z.width as u64;
                q += z.width;
                ports += z.width;
                self.positive += u32::from(z.len != 0);
                if z.len > 65535 {
                    return false;
                }
                self.equations.push(z)
            }
            q = s + w
        }
        if mass != (n - self.m) as u64 || ports != self.m {
            return false;
        }
        self.initial = self
            .output
            .find::<B, T, JUMP, true>(&self.detail, &self.coarse, p, 1);
        true
    }
    #[inline(never)]
    pub fn build<const JUMP: bool>(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.trace::<JUMP>(r, n, p) {
            return false;
        }
        self.publish()
    }
    fn publish(&mut self) -> bool {
        self.prog.resize(self.m as usize, 0);
        let mut q = 0;
        for z in &self.equations {
            let code = z.to as u64 | (z.len as u64) << 20 | (z.at as u64) << 36;
            let end = q + z.width as usize;
            for (i, &a) in self.handoff[q..end].iter().enumerate() {
                let c = (a >> 24) as usize;
                let k = self.groups[c] + (a & MASK);
                self.prog[k as usize] = (c as u64) << 56 | (code + i as u64);
            }
            q = end;
        }
        true
    }
    // Diagnostic scalar reading only. Its time cannot be used as a caller benchmark.
    pub fn test(&self) -> (Vec<u8>, usize) {
        let mut x = self.initial.to as usize;
        let mut out = self.output.words[self.initial.at as usize..].to_vec();
        let mut steps = 0;
        while out.len() < self.n as usize {
            let z = self.prog[x];
            out.push((z >> 56) as u8);
            let len = ((z >> 20) & 65535) as usize;
            let at = ((z >> 36) & MASK as u64) as usize;
            out.extend_from_slice(&self.output.words[at..at + len]);
            x = (z & MASK as u64) as usize;
            steps += 1
        }
        out.truncate(self.n as usize);
        (out, steps)
    }
}

#[cfg(mov)]
#[path = "moveoracle.rs"]
mod moveoracle;

#[cfg(moving)]
#[path = "mover.rs"]
pub mod mover;

#[cfg(spelling)]
#[path = "reader.rs"]
mod reader;
