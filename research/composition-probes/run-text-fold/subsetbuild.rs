//! L1. Gather packets with one open interval per letter. Traverse ordered
//! subsets of L, keeping an origin ordinal and emitting the text of all
//! still live occurrences together, even when they are not adjacent.
const MASK: u32 = (1 << 20) - 1;
fn bits(w: u32) -> u64 {
    if w >= 64 {
        u64::MAX
    } else {
        (1 << w) - 1
    }
}
fn deposit(mut subset: u64, mut m: u64) -> u64 {
    let mut r = 0;
    while subset != 0 {
        r |= (m & m.wrapping_neg()) & 0u64.wrapping_sub(subset & 1);
        subset >>= 1;
        m &= m - 1;
    }
    r
}
#[derive(Clone, Copy, Default)]
struct Packet {
    start: u32,
    width: u32,
    image: u64,
}
#[derive(Clone, Copy, Default)]
struct Slot {
    lo: u32,
    hi: u32,
    base: u32,
    tag: u32,
    mask: u64,
}
#[derive(Clone, Copy, Default)]
struct Bucket {
    rows: u32,
    holes: u32,
    large: u32,
    open: Packet,
}
#[derive(Clone, Copy, Default)]
struct Branch {
    x: u32,
    mask: u64,
    len: u32,
    at: u32,
}
#[derive(Clone, Copy, Default)]
struct Eqn {
    y: u32,
    lanes: u64,
    len: u32,
    at: u32,
}
#[derive(Default)]
pub struct Product<const T: u32, const JOIN: bool> {
    pending: Vec<Slot>,
    small: Vec<u32>,
    origin: Vec<u64>,
    slot: Vec<Slot>,
    lookup: Vec<u16>,
    token: Vec<u32>,
    work: Vec<Branch>,
    words: Vec<u8>,
    eq: Vec<Eqn>,
    prog: Vec<u64>,
    n: u32,
    m: u32,
    first: Eqn,
    steps: usize,
    roots: usize,
}
fn space<A>(v: &Vec<A>) -> usize {
    v.capacity() * std::mem::size_of::<A>()
}
fn occupy(bitmap: &mut [u64], a: u32, w: u32, mask: u64) {
    let i = (a / 64) as usize;
    let shift = a & 63;
    if w > 64 {
        bitmap[i] &= bits(shift);
        let j = ((a + w) >> 6) as usize;
        bitmap[i + 1..j].fill(0);
        bitmap[j] &= !bits((a + w) & 63);
    } else {
        bitmap[i] &= !(mask << shift);
        if shift > 0 {
            bitmap[i + 1] &= !(mask >> (64 - shift))
        }
    }
}
impl<const T: u32, const JOIN: bool> Product<T, JOIN> {
    pub fn memory(&self) -> usize {
        space(&self.pending)
            + space(&self.small)
            + space(&self.origin)
            + space(&self.slot)
            + space(&self.lookup)
            + space(&self.token)
            + space(&self.work)
            + space(&self.words)
            + space(&self.eq)
            + space(&self.prog)
    }
    #[inline(always)]
    fn close(&mut self, b: &mut Bucket, c: usize) {
        let Packet {
            start,
            width,
            image,
        } = b.open;
        if width < T {
            b.holes += width;
        } else {
            b.large += 1;
            let pure = !JOIN || image == bits(width);
            self.pending.push(Slot {
                lo: b.rows,
                hi: b.rows + width,
                base: start,
                mask: if pure { 0 } else { image },
                tag: ((c as u32) << 24) | (b.rows - b.holes),
            });
            occupy(&mut self.origin, start, width, image);
        }
        b.rows += width;
    }
    #[inline(never)]
    pub fn base(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if p >= n || n > 900000 || r.len() > n as usize || T > 16 || T < 2 {
            return false;
        }
        let mut b = [Bucket::default(); 256];
        self.pending.clear();
        self.small.clear();
        self.small.reserve(r.len());
        self.origin.clear();
        self.origin.resize((n as usize / 64) + 2, !0);
        self.origin[n as usize / 64] = bits(n & 63);
        self.origin[n as usize / 64 + 1] = 0;
        let mut i = 0;
        let mut s = 0u32;
        while i < r.len() {
            let code = r[i];
            i += 1;
            let mut w = (code & 255) as u32;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == code >> 8 {
                    w += (r[i] & 255) as u32;
                    i += 1
                }
            }
            if w == 0 || s + w > n {
                return false;
            }
            let c = (code >> 8) as usize;
            let z = &mut b[c];
            if w < T {
                self.small.push((s << 12) | ((w - 1) << 8) | c as u32)
            }
            if JOIN && z.open.width != 0 && s + w <= z.open.start + 64 {
                z.open.width += w;
                z.open.image |= bits(w) << (s - z.open.start)
            } else if JOIN {
                self.close(z, c);
                z.open = Packet {
                    start: s,
                    width: w,
                    image: bits(w),
                };
            } else if w < T {
                z.rows += w;
                z.holes += w;
            } else {
                z.open = Packet {
                    start: s,
                    width: w,
                    image: bits(w),
                };
                self.close(z, c);
            }
            s += w;
        }
        if s != n {
            return false;
        }
        let mut heads = [0u32; 256];
        let (mut total, mut m, mut large) = (0, 0, 0);
        for (c, z) in b.iter_mut().enumerate() {
            if JOIN {
                self.close(z, c)
            }
            let (rows, holes, big) = (z.rows, z.holes, z.large);
            z.rows = total;
            z.holes = m;
            heads[c] = large;
            total += rows;
            m += holes;
            large += big;
        }
        if total != n || m == 0 || large > 65535 {
            return false;
        }
        self.slot.resize(large as usize, Slot::default());
        for &a in &self.pending {
            let c = (a.tag >> 24) as usize;
            let h = &mut heads[c];
            let shift = b[c].rows;
            self.slot[*h as usize] = Slot {
                lo: a.lo + shift,
                hi: a.hi + shift,
                tag: a.tag + shift - b[c].holes,
                ..a
            };
            *h += 1
        }
        self.lookup.clear();
        self.lookup.reserve(n.div_ceil(T) as usize);
        for (j, a) in self.slot.iter().enumerate() {
            self.lookup.resize(a.hi.div_ceil(T) as usize, j as u16)
        }
        self.lookup.resize(n.div_ceil(T) as usize, large as u16);
        self.slot.push(Slot {
            lo: n,
            hi: n + 1,
            tag: n - m,
            ..Slot::default()
        });
        self.token.resize(m as usize, 0);
        let mut count = 0;
        for &code in &self.small {
            let s = code >> 12;
            if JOIN && self.origin[(s >> 6) as usize] >> (s & 63) & 1 == 0 {
                continue;
            }
            let width = ((code >> 8) & 15) + 1;
            let c = (code & 255) as usize;
            let pos = &mut b[c].holes;
            for q in 0..width {
                self.token[count] = ((c as u32) << 24) | (*pos + q);
                count += 1;
            }
            *pos += width;
        }
        self.n = n;
        self.m = m;
        count == m as usize
    }
    #[inline(always)]
    fn next(&self, x: u32) -> Slot {
        let i = self.lookup[(x / T) as usize] as usize;
        let a = self.slot[i];
        if a.hi > x {
            a
        } else {
            self.slot[i + 1]
        }
    }
    #[inline(never)]
    pub fn trace(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.base(r, n, p) {
            return false;
        }
        let mut oid = 0u32;
        let (mut marked, mut cut) = (u32::MAX, 0u32);
        self.words.clear();
        self.eq.clear();
        self.work.clear();
        self.first = Eqn::default();
        self.roots = 0;
        self.steps = 0;
        let mut mass = 0u64;
        for i in 0..n.div_ceil(64) as usize {
            let word = self.origin[i];
            if word == 0 {
                continue;
            }
            self.roots += 1;
            let skip = word.trailing_zeros();
            let mut x = (i as u32) * 64 + skip;
            let mut mask = word >> skip;
            if skip != 0 {
                mask |= self.origin[i + 1] << (64 - skip);
                self.origin[i + 1] &= !bits(skip);
            }
            let mut at = self.words.len() as u32;
            loop {
                let z = self.next(x);
                let active = x >= z.lo;
                let len = self.words.len() as u32 - at;
                if len > 65535 {
                    return false;
                }
                let end = if active { z.hi } else { z.lo };
                let usebits = mask & bits(end - x);
                if usebits != mask {
                    let rest = mask ^ usebits;
                    let d = rest.trailing_zeros();
                    self.work.push(Branch {
                        x: x + d,
                        mask: rest >> d,
                        len,
                        at,
                    });
                }
                let mp = p.wrapping_sub(x);
                if mp < 64 && (usebits >> mp) & 1 != 0 {
                    debug_assert_eq!(marked, u32::MAX);
                    marked = oid + (usebits & bits(mp)).count_ones();
                    cut = len;
                }
                if active {
                    self.steps += 1;
                    self.words.push((z.tag >> 24) as u8);
                    let off = x - z.lo;
                    if JOIN && z.mask != 0 {
                        let next = deposit(usebits << off, z.mask);
                        let d = next.trailing_zeros();
                        x = z.base + d;
                        mask = next >> d;
                    } else {
                        x = z.base + off;
                        mask = usebits;
                    }
                    continue;
                }
                let y = x - (z.tag & MASK);
                let width = usebits.count_ones();
                self.eq.push(Eqn {
                    y,
                    lanes: usebits,
                    len,
                    at,
                });
                mass += width as u64 * len as u64;
                if marked >= oid && marked < oid + width {
                    let pos = deposit(1 << (marked - oid), usebits).trailing_zeros();
                    self.first = Eqn {
                        y: y + pos,
                        lanes: 1,
                        len: len - cut,
                        at: at + cut,
                    };
                }
                oid += width;
                let Some(z) = self.work.pop() else { break };
                x = z.x;
                mask = z.mask;
                at = self.words.len() as u32;
                self.words
                    .extend_from_within(z.at as usize..(z.at + z.len) as usize);
            }
        }
        oid == self.m && mass + self.m as u64 == n as u64 && marked < oid
    }
    #[inline(never)]
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.trace(r, n, p) {
            return false;
        }
        self.prog.resize(self.m as usize, 0);
        let mut i = 0;
        for z in &self.eq {
            let code = z.y as u64 | (z.len as u64) << 20 | (z.at as u64) << 36;
            let mut bits = z.lanes;
            while bits != 0 {
                let t = self.token[i];
                self.prog[(t & MASK) as usize] =
                    ((t >> 24) as u64) << 56 | (code + bits.trailing_zeros() as u64);
                bits &= bits - 1;
                i += 1;
            }
        }
        i == self.m as usize
    }
    pub fn counts(&self) -> [usize; 7] {
        [
            self.m as usize,
            self.slot.len() - 1,
            self.roots,
            self.steps,
            self.eq.len(),
            self.words.len(),
            self.first.len as usize,
        ]
    }
    pub fn test(&self) -> (Vec<u8>, usize) {
        let mut out =
            self.words[self.first.at as usize..(self.first.at + self.first.len) as usize].to_vec();
        let mut x = self.first.y;
        let mut visits = 0;
        while out.len() < self.n as usize {
            let item = self.prog[x as usize];
            let len = (item >> 20) as usize & 65535;
            let at = (item >> 36) as usize & MASK as usize;
            out.push((item >> 56) as u8);
            out.extend_from_slice(&self.words[at..at + len]);
            x = item as u32 & MASK;
            visits += 1;
        }
        out.truncate(self.n as usize);
        (out, visits)
    }
}
