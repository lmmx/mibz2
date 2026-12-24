//! K1 paid dictionary. Each name is local to one connected string
//! interval. Spelling and reachability are separate.
const B: u32 = 32;
const G: i32 = 4;
const SEED: u32 = B.div_ceil(1 + G as u32);
const MASK: u64 = (1 << 20) - 1;
#[derive(Default, Clone, Copy)]
struct Atom {
    a: u32,
    b: u32,
    delta: i32,
    name: u32,
}
#[derive(Default, Clone, Copy)]
struct Contact {
    a: u32,
    b: u32,
    delta: i32,
    left: u32,
    right: u32,
}
#[derive(Default)]
struct Level {
    atoms: Vec<Atom>,
    words: Vec<[u8; 16]>,
}
#[derive(Default, Clone, Copy)]
struct Mask {
    bits: u64,
    before: u32,
}
#[derive(Default)]
pub struct Product {
    hist: [Vec<u32>; 2], // F starts, run starts
    unsorted: Vec<(u64, u8)>,
    raw: Vec<u64>,
    levels: [Level; 5],
    temp: Vec<Contact>,
    rank: Vec<Mask>,
    n: u32,
    p: u32,
    contacts: usize,
    events: usize,
}
fn size<T>(v: &Vec<T>) -> usize {
    v.capacity() * std::mem::size_of::<T>()
}
#[inline(always)]
fn unpack(word: u64, offset: u32) -> (u32, u32, i32) {
    let a = offset + ((word >> 20) & MASK) as u32;
    let end = a + (word >> 40) as u32;
    (a, end, (word & MASK) as i32 - a as i32)
}
// Advance the earliest still feasible left endpoint as the rightmost
// displacement grows. Newly qualified atoms are always an appended suffix.
fn trim<const H: usize>(source: &[Contact], prev: &Level, out: &mut Level) {
    out.atoms.clear();
    out.words.clear();
    let mut last = Contact::default();
    let (mut lo, mut used) = (0, 0);
    let mut fresh = true;
    for (i, &z) in source.iter().enumerate() {
        if z.a != last.b || z.left != last.left || z.right != last.right {
            lo = i;
            fresh = true;
        } else {
            while source[lo].delta + G < z.delta {
                lo += 1
            }
        }
        last = z;
        if z.b - source[lo].a < B {
            continue;
        }
        let from = lo.max(used);
        if fresh || from > used {
            let mut word = [0u8; 16];
            if H == 0 {
                word[0] = z.left as u8
            } else {
                word[..H].copy_from_slice(&prev.words[z.left as usize][..H]);
                word[H..2 * H].copy_from_slice(&prev.words[z.right as usize][..H])
            }
            out.words.push(word);
            fresh = false;
        }
        let name = out.words.len() as u32 - 1;
        for &x in &source[from..=i] {
            out.atoms.push(Atom {
                a: x.a,
                b: x.b,
                delta: x.delta,
                name,
            })
        }
        used = i + 1;
    }
}
#[inline(never)]
fn square<const H: usize>(
    prev: &Level,
    out: &mut Level,
    tmp: &mut Vec<Contact>,
    rank: &mut [Mask],
) -> usize {
    let source = &prev.atoms;
    tmp.clear();
    rank.fill(Mask::default());
    for z in source {
        let q = z.b - 1;
        rank[(q >> 6) as usize].bits |= 1u64 << (q & 63);
    }
    let mut n = 0;
    for z in rank.iter_mut() {
        z.before = n;
        n += z.bits.count_ones()
    }
    debug_assert_eq!(n as usize, source.len());
    for x in source {
        let lo = (x.a as i32 + x.delta) as u32;
        let hi = lo + x.b - x.a;
        let z = rank[(lo >> 6) as usize];
        let i = z.before + (z.bits & ((1u64 << (lo & 63)) - 1)).count_ones();
        for y in &source[i as usize..] {
            if y.a >= hi {
                break;
            }
            let a = (y.a.max(lo) as i32 - x.delta) as u32;
            let b = (y.b.min(hi) as i32 - x.delta) as u32;
            tmp.push(Contact {
                a,
                b,
                delta: x.delta + y.delta,
                left: x.name,
                right: y.name,
            });
        }
    }
    trim::<H>(tmp, prev, out);
    tmp.len()
}
impl Product {
    pub fn memory(&self) -> usize {
        size(&self.raw)
            + size(&self.unsorted)
            + size(&self.rank)
            + size(&self.temp)
            + self.hist.iter().map(size).sum::<usize>()
            + self
                .levels
                .iter()
                .map(|l| size(&l.atoms) + size(&l.words))
                .sum::<usize>()
    }
    #[inline(never)]
    pub fn parse(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if n > 900000 || n <= p || r.len() > n as usize {
            return false;
        }
        self.p = p;
        self.n = n;
        self.unsorted.clear();
        self.unsorted.reserve(r.len());
        let mut totals = [0u64; 256];
        let mut s = 0u64;
        let mut i = 0;
        while i < r.len() {
            let x = r[i];
            i += 1;
            let c = (x >> 8) as usize;
            let mut w = (x & 255) as u64;
            if w == 127 {
                while i < r.len() && r[i] >> 8 == x >> 8 {
                    w += (r[i] & 255) as u64;
                    i += 1;
                }
            }
            if w == 0 {
                return false;
            }
            let count = totals[c];
            totals[c] = count + w + (1 << 20);
            self.unsorted
                .push((s | ((count & MASK) << 20) | (w << 40), c as u8));
            s += w;
        }
        if s != n as u64 {
            return false;
        }
        let [hist, runs] = &mut self.hist;
        hist.resize(257, 0);
        runs.resize(257, 0);
        let mut heads = [0usize; 256];
        let mut sum = 0u64;
        for (i, &x) in totals.iter().enumerate() {
            hist[i] = (sum & MASK) as u32;
            runs[i] = (sum >> 20) as u32;
            heads[i] = (sum >> 20) as usize;
            sum += x
        }
        hist[256] = n;
        runs[256] = (sum >> 20) as u32;
        self.raw.resize(self.unsorted.len(), 0);
        for &(x, c) in &self.unsorted {
            let t = &mut heads[c as usize];
            self.raw[*t] = x;
            *t += 1;
        }
        true
    }
    #[inline(never)]
    pub fn base(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.parse(r, n, p) {
            return false;
        }
        let [hist, runs] = &self.hist;
        self.temp.clear();
        for c in 0..256 {
            let a = hist[c];
            let src = &self.raw[runs[c] as usize..runs[c + 1] as usize];
            let mut upto = 0;
            for (i, &x) in src.iter().enumerate() {
                if x < ((SEED as u64) << 40) {
                    continue;
                }
                let mut j = i;
                let delta = unpack(x, a).2;
                while j > upto && unpack(src[j - 1], a).2 >= delta - G {
                    j -= 1
                }
                let mut e = (i + 1).max(upto);
                while e < src.len() && unpack(src[e], a).2 <= delta + G {
                    e += 1
                }
                for &y in &src[j.max(upto)..e] {
                    let (a, b, delta) = unpack(y, a);
                    self.temp.push(Contact {
                        a,
                        b,
                        delta,
                        left: c as u32,
                        right: 0,
                    })
                }
                upto = e;
            }
        }
        self.events = self.temp.len();
        trim::<0>(&self.temp, &Level::default(), &mut self.levels[0]);
        self.rank.resize(n.div_ceil(64) as usize, Mask::default());
        true
    }
    pub fn build(&mut self, r: &[u16], n: u32, p: u32) -> bool {
        if !self.base(r, n, p) {
            return false;
        }
        let [a, b, c, d, e] = &mut self.levels;
        self.contacts = square::<1>(a, b, &mut self.temp, &mut self.rank)
            + square::<2>(b, c, &mut self.temp, &mut self.rank)
            + square::<4>(c, d, &mut self.temp, &mut self.rank)
            + square::<8>(d, e, &mut self.temp, &mut self.rank);
        true
    }
    pub fn final_width(&self) -> u32 {
        self.levels[4].atoms.iter().map(|x| x.b - x.a).sum()
    }
    pub fn fingerprint(&self) -> [usize; 8] {
        let (mut a, mut g, mut bytes) = (0, 0, 0);
        for (i, l) in self.levels.iter().enumerate() {
            a += l.atoms.len();
            g += l.words.len();
            bytes += l.words.len() << i;
        }
        [
            self.raw.len(),
            self.events,
            a,
            self.contacts,
            g,
            bytes,
            self.levels[4].atoms.len(),
            self.final_width() as usize,
        ]
    }
    // Diagnostic expansion verifies all atoms. None of these arrays are
    // used to acquire, trim, name, or combine words.
    pub fn test(&self) -> (Vec<u8>, usize, usize) {
        let n = self.n as usize;
        let mut f = vec![u32::MAX; n];
        let mut letter = vec![0u8; n];
        let [hist, runs] = &self.hist;
        for c in 0..256 {
            for &z in &self.raw[runs[c] as usize..runs[c + 1] as usize] {
                let (a, b, d) = unpack(z, hist[c]);
                for q in a..b {
                    f[q as usize] = (q as i32 + d) as u32;
                    letter[q as usize] = c as u8
                }
            }
        }
        let mut covered = vec![(0usize, 0u32, 0i32); n];
        let mut next = f.clone();
        for (i, l) in self.levels.iter().enumerate() {
            let h = 1usize << i;
            if i > 0 {
                next = next.iter().map(|&q| next[q as usize]).collect()
            }
            for z in &l.atoms {
                let bytes = &l.words[z.name as usize][..h];
                // W is monotone. Checking both endpoints certifies every rank.
                for mut x in [z.a, z.b - 1] {
                    for &c in bytes {
                        assert_eq!(letter[x as usize], c);
                        x = f[x as usize]
                    }
                }
                for y in z.a..z.b {
                    assert_eq!(next[y as usize], (y as i32 + z.delta) as u32);
                    if i > 0 {
                        let (pi, old, _) = covered[y as usize];
                        assert_eq!(pi, i - 1);
                        if i == 1 {
                            assert_eq!(letter[y as usize], bytes[0])
                        } else {
                            assert_eq!(
                                &self.levels[i - 1].words[old as usize][..h / 2],
                                &bytes[..h / 2]
                            )
                        }
                    }
                    covered[y as usize] = (i, z.name, z.delta)
                }
            }
        }
        let mut x = self.p;
        let mut ret = Vec::new();
        let (mut jumps, mut single) = (0, 0);
        while ret.len() < n {
            let (i, name, d) = covered[x as usize];
            jumps += 1;
            let len = (1 << i).min(n - ret.len());
            single += usize::from(len == 1);
            if i == 0 {
                ret.push(letter[x as usize]);
                x = f[x as usize]
            } else {
                ret.extend_from_slice(&self.levels[i].words[name as usize][..len]);
                x = (x as i32 + d) as u32;
            }
        }
        (ret, jumps, single)
    }
    #[allow(dead_code)]
    pub fn check(&self, n: usize) -> Vec<u8> {
        assert_eq!(n, self.n as usize);
        self.test().0
    }
}
