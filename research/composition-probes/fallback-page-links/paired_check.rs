// Standalone differential test. Use a plain forward PSI walk as reference.
// The decoder build also exercises the real assembly and SIMD prefetch.
#[path = "paired.rs"]
mod paired;
struct Kernels;
const PREFETCH: u8 = 1;
fn prefetch<const P: u8>(_: *const u32, _: u32) {}
fn random_rows(n: usize, m: usize, rows: &mut Vec<u32>) {
    rows.clear();
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    rows.extend((0..m).map(|_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as u32
    }));
}
#[derive(Default)]
struct SegScratch {
    n: usize,
    first: usize,
    starts: Vec<u32>,
    bufs: Vec<Vec<u8>>,
    next: Vec<usize>,
}
impl SegScratch {
    fn assemble_reversed_with(&self, out: &mut Vec<u8>, _: Kernels) {
        let mut j = self.first;
        out.clear();
        loop {
            out.extend_from_slice(&self.bufs[j]);
            assert!(out.len() <= self.n);
            j = self.next[j];
            if j == self.first {
                break;
            }
        }
        out.reverse();
        let m = out.len();
        for i in m..self.n {
            out.push(out[i % m]);
        }
    }
}

fn check(l: &[u8], p: usize, s: &mut SegScratch) {
    let mut counts = [0_u32; 256];
    let mut rec = Vec::<u16>::new();
    for &c in l {
        counts[c as usize] += 1;
        if let Some(x) = rec
            .last_mut()
            .filter(|x| **x >> 8 == u16::from(c) && **x & 255 < 127)
        {
            *x += 1;
        } else {
            rec.push(u16::from(c) * 256 + 1)
        }
    }
    let mut next = counts;
    let mut total = 0;
    for f in &mut next {
        let n = *f;
        *f = total;
        total += n;
    }
    let mut psi = vec![0; l.len()];
    for (i, &c) in l.iter().enumerate() {
        let v = &mut next[c as usize];
        psi[*v as usize] = i;
        *v += 1;
    }
    let mut got = vec![0xab; 8];
    paired::invert(&rec, &counts, l.len(), p as u32, s, &mut got, Kernels);
    let mut row = p;
    assert_eq!(l.len(), got.len());
    for &c in &got {
        row = psi[row];
        assert_eq!(c, l[row], "p {p} len {}", l.len());
    }
}

#[test]
fn every_origin() {
    let mut s = SegScratch::default();
    for n in 1..=7 {
        for mut code in 0..3_usize.pow(n) {
            let l: Vec<_> = (0..n)
                .map(|_| {
                    let c = (code % 3) as u8;
                    code /= 3;
                    c
                })
                .collect();
            for p in 0..l.len() {
                check(&l, p, &mut s)
            }
        }
    }
}
#[test]
fn edges() {
    let mut s = SegScratch::default();
    let mut x = 123456789_u64;
    let mut roll = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as usize
    };
    for n in [
        1, 31, 32, 33, 126, 127, 128, 256, 257, 512, 4095, 65535, 65536, 65537, 899981, 900000,
    ] {
        for alphabet in [1, 2, 7, 64, 255, 256] {
            let l: Vec<_> = (0..n).map(|_| (roll() % alphabet) as u8).collect();
            for p in [0, roll() % n, n - 1] {
                check(&l, p, &mut s)
            }
        }
    }
}
