//! Check both directions of the stable permutation against independently
//! enumerated arrays. The synthetic test omits only hardware prefetching.
#![forbid(unsafe_code)]
#![allow(dead_code)]

#[derive(Default)]
struct SegScratch {
    bufs: Vec<Vec<u8>>,
    next: Vec<usize>,
    first: usize,
    n: usize,
}
const PF_L1: u8 = 1;
fn prefetch<const H: u8>(_: *const u32, _: u32) {}
mod forward;
use forward::Forward;

struct Case {
    counts: [u32; 256],
    records: Vec<u16>,
    lf: Vec<u32>,
    psi: Vec<usize>,
}

impl Case {
    fn new(last: &[u8]) -> Self {
        let mut counts = [0u32; 256];
        let mut records = Vec::<u16>::new();
        for &b in last {
            counts[b as usize] += 1;
            if let Some(v) = records
                .last_mut()
                .filter(|p| (**p >> 8) as u8 == b && **p & 255 < 127)
            {
                *v += 1;
            } else {
                records.push((u16::from(b) << 8) | 1);
            }
        }
        let mut cursor = [0usize; 256];
        for i in 1..256 {
            cursor[i] = cursor[i - 1] + counts[i - 1] as usize;
        }
        let mut lf = vec![0u32; last.len()];
        let mut psi = vec![usize::MAX; last.len()];
        for (r, &c) in last.iter().enumerate() {
            let j = &mut cursor[c as usize];
            assert_eq!(psi[*j], usize::MAX);
            psi[*j] = r;
            lf[r] = ((*j as u32) << 8) | u32::from(c);
            *j += 1;
        }
        assert!(!psi.contains(&usize::MAX));
        Self {
            counts,
            records,
            lf,
            psi,
        }
    }

    fn check(&self, f: &mut Forward, s: &mut SegScratch, p: usize) -> bool {
        let n = self.lf.len();
        if !f.build::<true>(&self.records, &self.counts, n, p as u32) {
            return false;
        }
        assert!(f.bytes() <= 66 * 32768 + 256 * 1024);
        f.verify(&self.lf, p as u32);
        let mut out = vec![0xaa; 31];
        assert!(f.walk(&mut out, s));
        assert_eq!(out.len(), n);
        let mut at = p;
        for (i, b) in out.into_iter().enumerate() {
            at = self.psi[at];
            assert_eq!(b, self.lf[at] as u8, "n {n} primary {p} output {i}");
        }
        f.verify(&self.lf, p as u32);
        true
    }
}

#[test]
fn exhaustive() {
    let (mut f, mut s) = (Forward::default(), SegScratch::default());
    let mut tests = 0;
    for n in 1..=8usize {
        for mut v in 0..3usize.pow(n as u32) {
            let bytes: Vec<u8> = (0..n)
                .map(|_| {
                    let x = (v % 3) as u8;
                    v /= 3;
                    x
                })
                .collect();
            let mut c = Case::new(&bytes);
            for p in 0..n {
                assert!(c.check(&mut f, &mut s, p));
                tests += 1;
            }
            c.records = bytes.iter().map(|&b| (u16::from(b) << 8) | 1).collect();
            for p in 0..n {
                assert!(c.check(&mut f, &mut s, p));
                tests += 1;
            }
        }
    }
    println!("ternary through 8, all primaries, two partitions {tests} walks");
    assert_eq!(tests, 147624);
}

#[test]
fn overhang() {
    let (mut f, mut s) = (Forward::default(), SegScratch::default());
    for d in 0..=126 {
        let mut l: Vec<u8> = (0..=255).collect();
        l.resize(49152 - 127 + d, 0);
        l.resize(49152 + d, 87);
        l.resize(131072, 138);
        let c = Case::new(&l);
        for p in [49151, 49152 + d] {
            assert!(c.check(&mut f, &mut s, p));
        }
    }
    println!("overhangs 0..126 bytes, two primaries with 256 letters");
}

#[test]
fn cycles() {
    let (mut f, mut s) = (Forward::default(), SegScratch::default());
    let mut accepted = 0;
    let mut refused = 0;
    let mut walks = 0;
    for n in [
        30, 31, 32, 33, 510, 511, 512, 513, 15359, 15360, 15361, 49151, 49152, 49153, 98303, 98304,
        98305, 131072, 131073, 196609, 899981, 899999, 900000,
    ] {
        let mut v = vec![255; n];
        let mut test = |l: &[u8], must: bool| {
            let c = Case::new(l);
            if c.check(&mut f, &mut s, 1) {
                for p in [0, n / 3, n - 1] {
                    assert!(c.check(&mut f, &mut s, p));
                }
                walks += 4;
                accepted += 1;
            } else {
                assert!(!must, "required input refused, n {n}");
                refused += 1;
            }
        };
        test(&v, true);
        v[..3].copy_from_slice(&[0, 1, 0]);
        test(&v, true);
        // Ψ is one cycle, with paths crossing many adjacent buckets.
        v.fill(0);
        v[0] = 1;
        test(&v, true);
        let mut state = 981235411u64;
        for alphabet in [3, 61, 256] {
            for b in &mut v {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *b = (state % alphabet) as u8;
            }
            test(&v, alphabet < 256);
        }
    }
    println!("cycles and widths {accepted} accepted, {refused} checked refusals, {walks} walks");
}

#[test]
fn invalid_and_reuse() {
    let (mut f, mut s) = (Forward::default(), SegScratch::default());
    let c = Case::new(&vec![8; 131072]);
    assert!(c.check(&mut f, &mut s, 0));
    for n in [0, 131071, 131073, 900001, usize::MAX] {
        assert!(!f.build::<true>(&c.records, &c.counts, n, 0));
    }
    for pp in [131072, u32::MAX] {
        assert!(!f.build::<true>(&c.records, &c.counts, 131072, pp));
    }
    for width in [0, 1, 128, 255] {
        let mut records = c.records.clone();
        records[0] = (8 << 8) | width;
        assert!(!f.build::<true>(&records, &c.counts, 131072, 0));
    }
    let mut counts = c.counts;
    counts[8] -= 1;
    assert!(!f.build::<true>(&c.records, &counts, 131072, 0));
    counts[9] += 1;
    assert!(!f.build::<true>(&c.records, &counts, 131072, 0));
    assert!(!f.build::<true>(&c.records[1..], &c.counts, 131072, 0));
    let large: Vec<u8> = (0..900000).map(|i| i as u8).collect();
    let overflow = Case::new(&large);
    assert!(!overflow.check(&mut f, &mut s, 50));
    assert!(c.check(&mut f, &mut s, 131071));
    println!("invalid counts, tilings, widths, primaries, capacity and reuse");
}
