#![forbid(unsafe_code)]
mod forestqueue;
mod peel;
mod trie;
use mibz2::bwt::{InverseBwt, Plain};
#[derive(Default)]
struct Check {
    oracle: peel::Peel,
    t: trie::Forest,
    cheap: trie::Forest,
    control: Plain,
    src: Vec<u8>,
    out: Vec<u8>,
    cases: [u32; 3],
}
impl Check {
    fn test(&mut self, l: &[u8], p: u32) {
        let mut r = Vec::new();
        let mut counts = [0; 256];
        for (i, &c) in l.iter().enumerate() {
            if i != 0 && c == l[i - 1] && *r.last().unwrap() & 255 < 127 {
                *r.last_mut().unwrap() += 1
            } else {
                r.push((c as u16) << 8 | 1)
            }
            counts[c as usize] += 1
        }
        let n = l.len() as u32;
        self.src.clear();
        self.control.invert(l, &counts, p, &mut self.src);
        let a = self.oracle.build(11, &r, n, p);
        let full = self.oracle.check(&mut self.out);
        assert_eq!(self.src, self.out);
        let k = self.t.trace::<true, true>(&r, n, p);
        assert_eq!(self.t.costs(), a, "n {n} p {p}");
        assert_eq!(k, self.cheap.trace::<false, false>(&r, n, p));
        self.t.same(&self.cheap);
        if k {
            self.t.publish();
            assert_eq!(self.t.spell_test(), full.then(|| self.src.clone()))
        } else {
            assert!(!full)
        }
        self.cases[usize::from(k) + usize::from(full)] += 1
    }
}
fn main() {
    let mut t = Check::default();
    for (q, lim) in [(2usize, 9), (3, 7)] {
        for n in 1..=lim {
            for mut z in 0..q.pow(n) {
                let l: Vec<_> = (0..n)
                    .map(|_| {
                        let c = (z % q) as u8;
                        z /= q;
                        c
                    })
                    .collect();
                for p in 0..n {
                    t.test(&l, p)
                }
            }
        }
    }
    let mut seed = 0x92813818be14322u64;
    let mut rng = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize
    };
    for i in 0..2500 {
        let mut l = Vec::new();
        for _ in 0..1 + rng() % 256 {
            let w = if i % 3 == 0 {
                1
            } else {
                [1, 2, 3, 32, 127, 128, 255][rng() % 7]
            };
            let c = (rng() % [2, 6, 12, 20, 40, 256][i % 6]) as u8;
            l.extend(std::iter::repeat_n(c, w));
        }
        for p in [0, l.len() - 1, rng() % l.len()] {
            t.test(&l, p as u32)
        }
    }
    for d in [1, 64, 256, 3000, 65536, 899999] {
        let mut l = vec![255];
        l.extend(std::iter::repeat_n(0, d));
        for p in [0, d / 2, d] {
            t.test(&l, p as u32)
        }
    }
    println!(
        "N2 uncovered, disconnected, exact {:?}, N1 statistics, output and geometry",
        t.cases
    );
}
