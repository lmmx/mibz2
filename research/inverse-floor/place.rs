// Worker-facing first-write plans. No raw truth or precalculated seed bytes here.
use crate::chronicle::Scheme;
use mibz2::Kernels;
pub const PAD: usize = 128;
pub const START: usize = PAD * 2;
const LEN: u64 = (1 << 15) - 1;
const SRC: u64 = (1 << 20) - 1;
#[derive(Clone)]
pub struct Pairs {
    ops: Vec<u64>,
}
#[derive(Clone)]
pub struct Bursts {
    pub ops: Vec<u32>,
}
#[derive(Clone)]
pub struct Housing {
    pub seed: Vec<u8>,
    pub raw: usize,
}
#[derive(Default)]
pub struct Scratch {
    runs: Vec<(u32, u8, u8)>,
    delta: Vec<isize>,
    tmp: Vec<u8>,
}
#[derive(Default)]
pub struct Window(pub Vec<u8>);
impl std::ops::Index<std::ops::Range<usize>> for Window {
    type Output = [u8];
    fn index(&self, r: std::ops::Range<usize>) -> &[u8] {
        &self.0[START + r.start..START + r.end]
    }
}
fn sized(x: &mut Vec<u8>, n: usize) {
    if x.len() < n {
        x.resize(n, 0);
    }
}
fn expand(seed: &[u8], at: usize, out: &mut [u8], runs: &[(u32, u8, u8)]) -> usize {
    let (mut a, mut b) = (0, at);
    for &(p, c, e) in runs {
        let p = p as usize;
        let j = b + p - a + 4;
        out[b..j].copy_from_slice(&seed[a..p + 4]);
        b = j + e as usize;
        out[j..b].fill(c);
        a = p + 5;
    }
    let j = b + seed.len() - a;
    out[b..j].copy_from_slice(&seed[a..]);
    j
}
fn correction(runs: &[(u32, u8, u8)]) -> isize {
    runs.iter().map(|r| r.2 as isize - 1).sum()
}
impl Housing {
    pub fn new(s: Scheme) -> Self {
        Self {
            seed: s.seed,
            raw: s.raw,
        }
    }
    #[inline]
    fn stage<const WEIGHT: bool>(
        &self,
        out: &mut Vec<u8>,
        base: usize,
        runs: &mut Vec<(u32, u8, u8)>,
        k: Kernels,
    ) -> (usize, usize) {
        if WEIGHT {
            mibz2::scan_counts(&self.seed, runs, k).unwrap();
            let n = self.raw.checked_add_signed(correction(runs)).unwrap();
            sized(out, base + n);
            let end = expand(&self.seed, base - PAD, out, runs);
            (end, base + n)
        } else {
            sized(out, base + self.raw);
            let end = base - PAD + self.seed.len();
            out[base - PAD..end].copy_from_slice(&self.seed);
            (end, base + self.raw)
        }
    }
}
impl Pairs {
    // A raw descriptor has a 16-bit fresh gap, dummy, 15-bit
    // copy length, 20-bit source and 12-bit phase.
    pub fn new<const WEIGHT: bool, const PHASE: bool>(s: &Scheme) -> Self {
        assert!(!s.forward);
        let ops = s
            .pairs
            .iter()
            .rev()
            .map(|z| {
                let (gap, src) = if WEIGHT {
                    (z.gap, z.weighted)
                } else {
                    (z.raw_gap, z.src)
                };
                let phase = if PHASE { z.phase } else { 0 };
                assert!(
                    gap <= 65535
                        && src < (1 << 20)
                        && phase < 4096
                        && z.dummy <= 1
                        && z.n <= LEN as usize
                );
                (gap as u64)
                    | ((z.dummy as u64) << 16)
                    | ((z.n as u64) << 17)
                    | ((src as u64) << 32)
                    | ((phase as u64) << 52)
            })
            .collect();
        Self { ops }
    }
    pub fn bytes(&self) -> usize {
        self.ops.len() * 8
    }
    fn put<const WEIGHT: bool, const PHASE: bool>(
        &self,
        f: &Housing,
        out: &mut Vec<u8>,
        base: usize,
        runs: &mut Vec<(u32, u8, u8)>,
        shifts: &mut Vec<isize>,
        k: Kernels,
    ) -> usize {
        let (mut seed, last) = f.stage::<WEIGHT>(out, base, runs, k);
        let mut ev = runs.len();
        let mut cursor = f.seed.len();
        if PHASE {
            shifts.clear();
            shifts.push(0);
            for &(_, _, n) in runs.iter() {
                shifts.push(*shifts.last().unwrap() + n as isize - 1);
            }
        }
        let mut dst = last;
        for &op in &self.ops {
            let mut gap = (op & 65535) as usize;
            let dummy = ((op >> 16) & 1) as usize;
            let n = ((op >> 17) & LEN) as usize;
            let mut from = base + ((op >> 32) & SRC) as usize;
            if PHASE {
                // The zero-length final record has no donor or phase.
                if n != 0 {
                    from = from
                        .checked_add_signed(shifts[runs.len() - (op >> 52) as usize])
                        .unwrap();
                }
                cursor -= gap;
                let old = ev;
                while ev > 0 && (runs[ev - 1].0 as usize) >= cursor {
                    ev -= 1;
                }
                gap = gap.checked_add_signed(shifts[old] - shifts[ev]).unwrap();
                cursor -= dummy;
            }
            dst -= n;
            out.copy_within(from..from + n, dst);
            dst -= gap;
            out.copy_within(seed - gap..seed, dst);
            seed -= gap + dummy;
        }
        if PHASE {
            assert_eq!((ev, cursor), (0, 0));
        }
        assert_eq!((dst, seed), (base, base - PAD));
        last
    }
    pub fn put_weighted<const PHASE: bool>(
        &self,
        f: &Housing,
        out: &mut Vec<u8>,
        base: usize,
        t: &mut Scratch,
        k: Kernels,
    ) -> usize {
        let old: [u8; START] = out[base - START..base].try_into().unwrap();
        let end = self.put::<true, PHASE>(f, out, base, &mut t.runs, &mut t.delta, k);
        out[base - START..base].copy_from_slice(&old);
        end
    }
    pub fn put_raw(
        &self,
        f: &Housing,
        out: &mut Vec<u8>,
        base: usize,
        t: &mut Scratch,
        k: Kernels,
    ) -> usize {
        let end = self.put::<false, false>(f, &mut t.tmp, START, &mut t.runs, &mut t.delta, k);
        t.finish(out, base, end, k)
    }
}
impl Scratch {
    fn finish(&mut self, out: &mut Vec<u8>, base: usize, end: usize, k: Kernels) -> usize {
        let raw = &self.tmp[START..end];
        mibz2::scan_counts(raw, &mut self.runs, k).unwrap();
        let n = raw
            .len()
            .checked_add_signed(correction(&self.runs))
            .unwrap();
        sized(out, base + n);
        expand(raw, base, out, &self.runs)
    }
}
impl Bursts {
    pub fn new<const W: usize, const WEIGHT: bool>(s: &Scheme) -> Self {
        assert!(!s.forward && W <= PAD);
        let mut ops = vec![];
        let mut at = if WEIGHT {
            s.seed.len() + s.n - s.raw
        } else {
            s.seed.len()
        };
        let mut apos = if WEIGHT { s.n } else { s.raw };
        let mut emit = |mut end: usize, mut n: usize| {
            while n > 0 {
                assert!(end >= W && end < 1 << 24);
                let len = n.min(W);
                ops.push(((end as u32) << 8) | (len as u32));
                n -= len;
                end -= len;
            }
        };
        for z in s.pairs.iter().rev() {
            let (n, p) = if WEIGHT {
                (z.gap, z.weighted)
            } else {
                (z.raw_gap, z.src)
            };
            if z.n != 0 {
                assert!(p >= apos);
            }
            emit(START + p + z.n, z.n);
            apos -= z.n;
            emit(PAD + at, n);
            apos -= n;
            at -= n + z.dummy;
            assert!(at <= apos);
        }
        assert_eq!((at, apos), (0, 0));
        Self { ops }
    }
    pub fn bytes(&self) -> usize {
        self.ops.len() * 4
    }
    #[inline(never)]
    fn write<const W: usize>(&self, buf: &mut [u8], start: usize, mut pos: usize) {
        for &word in &self.ops {
            let src = start + ((word >> 8) as usize);
            let x: [u8; W] = buf[src - W..src].try_into().unwrap();
            buf[pos - W..pos].copy_from_slice(&x);
            pos -= (word & 255) as usize;
        }
        assert_eq!(pos, start + START);
    }
    pub fn put<const W: usize, const WEIGHT: bool>(
        &self,
        f: &Housing,
        out: &mut Vec<u8>,
        base: usize,
        t: &mut Scratch,
        k: Kernels,
    ) -> usize {
        if WEIGHT {
            let old: [u8; START] = out[base - START..base].try_into().unwrap();
            let (_, stop) = f.stage::<true>(out, base, &mut t.runs, k);
            self.write::<W>(out, base - START, stop);
            out[base - START..base].copy_from_slice(&old);
            stop
        } else {
            let (_, stop) = f.stage::<false>(&mut t.tmp, START, &mut t.runs, k);
            self.write::<W>(&mut t.tmp, 0, stop);
            t.finish(out, base, stop, k)
        }
    }
}
#[cfg(test)]
mod verify {
    use super::*;
    use crate::chronicle::{Move, Protect};
    fn cycle(s: &[u8], ln: usize, raw: &[u8]) {
        let p = Protect::build(s);
        let mut v = vec![];
        let mut i = 0;
        while i + 2 * ln <= s.len() {
            v.push(Move {
                dst: i,
                src: i + ln,
                n: ln,
            });
            i += ln;
        }
        let m = Scheme::compile(s, &v, &p, 1, false);
        let a = Pairs::new::<true, false>(&m);
        let b = Pairs::new::<false, true>(&m);
        let c = Pairs::new::<false, false>(&m);
        let x = Bursts::new::<128, true>(&m);
        let y = Bursts::new::<32, false>(&m);
        let f = Housing::new(m);
        let mut t = Scratch::default();
        let k = Kernels::detect();
        let mut base = START;
        let mut out = vec![7; START];
        for mode in [0, 1, 2, 3, 4, 4, 0] {
            let old = out[..base].to_vec();
            let stop = match mode {
                0 => a.put_weighted::<false>(&f, &mut out, base, &mut t, k),
                1 => b.put_weighted::<true>(&f, &mut out, base, &mut t, k),
                2 => c.put_raw(&f, &mut out, base, &mut t, k),
                3 => x.put::<128, true>(&f, &mut out, base, &mut t, k),
                _ => y.put::<32, false>(&f, &mut out, base, &mut t, k),
            };
            assert_eq!(old, out[..base]);
            assert_eq!(raw, &out[base..stop]);
            base = stop;
        }
    }
    #[test]
    fn zero_count_ends() {
        let k = Kernels::detect();
        let x = [9, 9, 9, 9, 0].repeat(1800);
        let mut raw = vec![];
        mibz2::rle::unrle(&x, &mut raw, k).unwrap();
        cycle(&x, x.len(), &raw);
    }
    #[test]
    fn many() {
        let k = Kernels::detect();
        for a in 0..=255u8 {
            let mut z = vec![2, 2, 2, 2, a, 3, 2];
            for n in [0, 1, 17, 31, 63, 65, 129, 333] {
                z.extend((0..n).map(|x| x as u8));
                let s = z.repeat(3);
                let mut out = vec![];
                mibz2::rle::unrle(&s, &mut out, k).unwrap();
                cycle(&s, z.len(), &out);
            }
        }
        for n in 1..80 {
            let z: Vec<u8> = (0..n).map(|i| i as u8).collect();
            let s = z.repeat(5);
            if n > 1 {
                cycle(&s, n, &s);
            }
        }
    }
}
