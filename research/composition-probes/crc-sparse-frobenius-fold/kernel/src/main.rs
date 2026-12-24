mod fold;
use fold::Fold;
use mibz2::{crc, Kernels};
use std::hint::black_box;
use std::time::Instant;

const TILE: usize = 32 << 10;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The register after `data`, taken in tiles that end wherever `cut` says.
fn whole<const R: usize, const T: usize>(
    f: &mut Fold<R, T>,
    s: u32,
    data: &[u8],
    k: Kernels,
    mut cut: impl FnMut() -> usize,
) -> u32 {
    f.start(s);
    let (mut at, mut have) = (0, 0);
    while have < data.len() {
        have = (have + cut()).min(data.len());
        at += f.take(&data[at..have]);
    }
    f.finish(&data[at..], k)
}

fn exact(k: Kernels) -> usize {
    let mut g = Rng(0x9e37_79b9_7f4a_7c15);
    let bytes: Vec<u8> = (0..70_000).map(|_| g.next() as u8).collect();
    let (mut a, mut b) = (fold::five(), fold::six());
    let mut cases = 0;
    let mut check = |g: &mut Rng, len: usize, s: u32, max: usize| {
        let o = g.below(64);
        let d = &bytes[o..o + len];
        let want = crc::update_bytewise(s, d);
        let mut h = Rng(g.next() | 1);
        assert_eq!(
            whole(&mut a, s, d, k, || 1 + h.below(max)),
            want,
            "five {len} {s:x} {max}"
        );
        assert_eq!(
            whole(&mut b, s, d, k, || 1 + h.below(max)),
            want,
            "six {len} {s:x} {max}"
        );
        cases += 2;
    };
    for len in 0..2_000 {
        for s in [0, !0, 0x1234_5678] {
            check(&mut g, len, s, 1 + len);
        }
    }
    for _ in 0..6_000 {
        let (len, s, m) = (g.below(40_001), g.next() as u32, 1 + g.below(9_000));
        check(&mut g, len, s, m);
    }
    cases
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("hot") {
        return hot();
    }
    let k = Kernels::detect();
    println!("exact {}", exact(k));
    let mut g = Rng(1);
    let n = 900_000usize;
    let blocks = 24usize;
    let source: Vec<u8> = (0..n + 64).map(|_| g.next() as u8).collect();
    let mut dst = vec![0u8; blocks * n];
    let (mut five, mut six) = (fold::five(), fold::six());
    // arms: 0 write only, 1 shipped, 2 five, 3 six, 4 shipped again (A/A)
    let names = ["write", "shipped", "five", "six", "shipped2"];
    let rounds: usize = std::env::args().nth(1).map_or(41, |v| v.parse().unwrap());
    let mut t = vec![Vec::new(); names.len()];
    let mut sums = [0u32; 5];
    for _ in 0..rounds {
        // A fresh random order each round, so that no arm always follows the same one.
        let mut order: [usize; 5] = std::array::from_fn(|q| q);
        for q in (1..5).rev() {
            order.swap(q, g.below(q + 1));
        }
        for arm in order {
            let start = Instant::now();
            for b in 0..blocks {
                let out = &mut dst[b * n..(b + 1) * n];
                let mut s = !0u32;
                five.start(!0);
                six.start(!0);
                let (mut at, mut have) = (0, 0);
                while have < n {
                    let to = (have + TILE + 77).min(n);
                    out[have..to].copy_from_slice(&source[have..to]);
                    have = to;
                    match arm {
                        0 => {}
                        2 => at += five.take(&out[at..have]),
                        3 => at += six.take(&out[at..have]),
                        _ => {
                            s = crc::update_with(s, &out[at..have], k);
                            at = have;
                        }
                    }
                }
                sums[arm] = match arm {
                    2 => five.finish(&out[at..], k),
                    3 => six.finish(&out[at..], k),
                    _ => s,
                };
                black_box(&out);
            }
            t[arm].push(start.elapsed().as_secs_f64() * 1e9 / (blocks * n) as f64);
        }
    }
    assert!(sums[1..]
        .iter()
        .all(|&s| s == crc::update_bytewise(!0, &source[..n])));
    // paired: subtract the same round's write
    let med = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 10], v[v.len() / 2], v[v.len() * 9 / 10])
    };
    let net = |a: usize| (0..rounds).map(|r| t[a][r] - t[0][r]).collect::<Vec<_>>();
    println!("write ns/B {:?}", med(t[0].clone()));
    for a in 1..names.len() {
        let (x, y) = (net(a), net(1));
        println!(
            "{:9} net ns/B {:.4?}  over shipped {:.3?}",
            names[a],
            med(x.clone()),
            med(x.iter().zip(&y).map(|(p, q)| p / q).collect())
        );
    }
}

/// The fold alone on `size` bytes already in cache, over and over, at a chosen alignment.
fn hot() {
    let k = Kernels::detect();
    let buf = vec![0x5au8; 80 << 10];
    let base = buf.as_ptr().align_offset(64);
    println!("size align | shipped five six (ns/B, best of 200)");
    for size in [4 << 10, 16 << 10, 32 << 10, 64 << 10] {
        for off in [0, 1] {
            let d = &buf[base + off..base + off + size];
            let (mut f, mut x) = (fold::five(), fold::six());
            f.start(!0);
            x.start(!0);
            let mut best = [f64::MAX; 3];
            for _ in 0..200 {
                for (a, b) in best.iter_mut().enumerate() {
                    let t = Instant::now();
                    for _ in 0..8 {
                        match a {
                            0 => {
                                black_box(crc::update_with(1, black_box(d), k));
                            }
                            1 => {
                                black_box(f.take(black_box(d)));
                            }
                            _ => {
                                black_box(x.take(black_box(d)));
                            }
                        }
                    }
                    *b = b.min(t.elapsed().as_secs_f64() * 1e9 / (8 * size) as f64);
                }
            }
            println!(
                "{size:6} {off} | {:.4} {:.4} {:.4}",
                best[0], best[1], best[2]
            );
        }
    }
}
