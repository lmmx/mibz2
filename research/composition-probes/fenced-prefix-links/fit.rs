//! Deterministic local search on training counts only, no timing feedback.
//! Layer 0 means unclassified, layer 1 writes singletons without lookups.
//! A byte swap has a linear score plus the correction for its two mutual
//! directed arcs (otherwise their old weight would be subtracted twice).
#![forbid(unsafe_code)]
use std::io::{self, BufRead};

const N: usize = 256;
type Paint = [u8; N];
const CASES: &[(&str, &[usize], i64)] = &[
    ("A", &[96, 96], 0),
    ("B", &[18, 19, 29], 0),
    ("C", &[8, 8, 10, 12], 1),
];

#[derive(Default)]
struct Stats {
    blocks: usize,
    total: i64,
    pop: Vec<i64>,
    w: Vec<i64>,
}
fn training() -> Stats {
    let mut s = Stats {
        pop: vec![0; N],
        w: vec![0; N * N],
        ..Default::default()
    };
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut it = line.split_whitespace();
        let tag = it.next().unwrap();
        let args = it.map(|s| s.parse::<usize>().unwrap()).collect::<Vec<_>>();
        match (tag, args.as_slice()) {
            ("m", [i, m, _bands, _dict, _bits, _mark]) => {
                assert_eq!(*i, s.blocks);
                s.blocks += 1;
                s.total += *m as i64;
            }
            ("a", [i, y]) => s.pop[*i] += *y as i64,
            ("w", [i, j, y]) => s.w[i * N + j] += *y as i64,
            _ => panic!(),
        };
    }
    assert_eq!((s.blocks, s.total), (117, 13_042_101));
    s
}
impl Stats {
    fn score(&self, p: &Paint) -> (i64, i64) {
        let mut d = 0;
        let mut q = 0;
        for i in 0..N {
            if p[i] > 1 {
                q += self.pop[i];
                for j in 0..N {
                    if p[j] != 0 && p[i] > p[j] {
                        d += self.w[i * N + j];
                    }
                }
            }
        }
        (d, q)
    }
    fn gradient(&self, p: &Paint, n: u8, price: i64) -> [[i64; 5]; N] {
        let mut out = [[0; 5]; N];
        for i in 0..N {
            let mut forward = [0; 5];
            let mut backward = [0; 5];
            for (j, &t) in p.iter().enumerate() {
                if i != j {
                    forward[t as usize] += self.w[i * N + j];
                    backward[t as usize] += self.w[j * N + i];
                }
            }
            for c in 1..=n as usize {
                let d = forward[1..c].iter().sum::<i64>() + backward[c + 1..].iter().sum::<i64>();
                out[i][c] = 8 * d - if c > 1 { price * self.pop[i] } else { 0 };
            }
        }
        out
    }
    fn ascend(&self, p: &mut Paint, n: u8, price: i64) -> i64 {
        let objective = |p: &Paint| {
            let (d, q) = self.score(p);
            8 * d - price * q
        };
        let mut value = objective(p);
        for _ in 0..1024 {
            let f = self.gradient(p, n, price);
            let (mut gain, mut swap) = (0, (0, 0));
            for i in 0..N {
                let a = p[i] as usize;
                for j in i + 1..N {
                    let b = p[j] as usize;
                    if a == b {
                        continue;
                    }
                    let cross = if a.min(b) > 0 {
                        8 * (self.w[i * N + j] + self.w[j * N + i])
                    } else {
                        0
                    };
                    let delta = f[i][b] + f[j][a] + cross - f[i][a] - f[j][b];
                    if delta > gain {
                        gain = delta;
                        swap = (i, j);
                    }
                }
            }
            if gain == 0 {
                assert_eq!(value, objective(p));
                return value;
            }
            p.swap(swap.0, swap.1);
            value += gain;
        }
        panic!("search exhausted");
    }
}
fn main() {
    let s = training();
    let mut seed: u64 = 20261224;
    for &(tag, sizes, price) in CASES {
        let mut best = i64::MIN;
        let mut p = [0; N];
        for _ in 0..24 {
            let mut c = [0; N];
            let mut a = 0;
            for (t, &size) in sizes.iter().enumerate() {
                c[a..a + size].fill(t as u8 + 1);
                a += size;
            }
            for i in 1..N {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                c.swap(i, (seed % (i + 1) as u64) as usize);
            }
            let value = s.ascend(&mut c, sizes.len() as u8, price);
            if value > best {
                best = value;
                p = c;
            }
        }
        let (d, q) = s.score(&p);
        println!(
            "{tag} {d} {q} {}",
            p.iter().map(|&t| char::from(b'0' + t)).collect::<String>()
        );
    }
}
