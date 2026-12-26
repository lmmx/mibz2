//! Train on the exact second-order lower bound P1-P2. The online
//! constructor has no frequency table, offline data, or search.
#![forbid(unsafe_code)]
mod grammar;
use grammar::{charge, direct, encode, Class, Profile, Types, CAP, DEPTH, N};
use std::io::Read;
const PROFILES: &[(&[usize], &[usize])] = &[
    (&[8, 8, 10, 10, 10, 10], &[6, 4]),
    (&[8, 8, 8, 8, 8, 8, 8], &[5, 4]),
    (&[8, 8, 8, 8, 8, 8, 8, 8], &[4, 4]),
    (&[10, 9, 10, 10, 10, 10, 10], &[4, 3]),
    (&[10, 10, 10, 10, 10, 10, 10], &[6, 2]),
    (&[12, 12, 12, 11, 11, 11, 11], &[6, 1]),
    (&[10, 10, 10, 10, 10, 10, 10, 10], &[5, 1]),
    (&[14, 14, 14, 14, 14, 14], &[7]),
    (&[15, 15, 15, 15, 15, 15, 15], &[4]),
    (&[8, 8, 8, 8, 10], &[8, 6]),
    (&[9, 9, 10, 11, 11], &[8, 4]),
    (&[12, 12, 14, 14, 14], &[7, 2]),
    (&[12, 12, 14, 13], &[8, 5]),
    (&[9, 9, 10, 10], &[9, 8]),
    (&[6, 6, 6, 8, 8, 6], &[6, 5, 1]),
    (&[7, 7, 8, 8, 8, 7], &[6, 4, 1]),
    (&[11, 9, 7, 8, 8, 8], &[6, 4]),
    (&[12, 8, 8, 8, 10, 11], &[4, 2, 1]),
    (&[13, 11, 10, 10, 10, 10, 7], &[5, 2]),
    (&[16, 12, 10, 10, 10, 10, 10], &[5, 1]),
    (&[18, 10, 10, 10, 10, 10, 10], &[4, 1]),
    (&[18, 14, 10, 10, 10, 10, 10, 10], &[3]),
    (&[20, 14, 12, 12, 12, 12, 12], &[3]),
    (&[24, 12, 15, 15, 15, 15], &[4]),
];

struct Samples {
    labels: Vec<usize>,
    singles: [i32; N],
    pairs: Vec<(usize, usize, i32)>,
    tri: Vec<(u8, u8, u8, i32)>,
}
impl Samples {
    fn read(stream: &[u16]) -> Self {
        let mut singles = [0i32; N];
        let mut p = vec![0i32; N * N];
        let mut t = vec![0i32; N * N * N];
        let (mut a, mut b) = (N, N);
        for &c in stream {
            let c = c as usize;
            if c < N {
                singles[c] += 1;
                if b < N && b != c {
                    p[b * N + c] += 1;
                    if a < N && a != b && a != c {
                        t[(a * N + b) * N + c] += 1;
                    }
                }
            }
            (a, b) = (b, c);
        }
        let mut labels = (0..N).filter(|&a| singles[a] > 0).collect::<Vec<_>>();
        labels.sort_by_key(|&a| (-singles[a], a));
        let pairs = p
            .into_iter()
            .enumerate()
            .filter(|x| x.1 != 0)
            .map(|(i, n)| (i / N, i % N, n))
            .collect::<Vec<_>>();
        let tri = t
            .into_iter()
            .enumerate()
            .filter(|x| x.1 != 0)
            .map(|(i, n)| ((i >> 16) as u8, (i >> 8) as u8, i as u8, n))
            .collect::<Vec<_>>();
        eprintln!(
            "alphabet {} pairs {} triples {}",
            labels.len(),
            pairs.len(),
            tri.len()
        );
        Self {
            labels,
            singles,
            pairs,
            tri,
        }
    }
    fn lower(&self, t: &Types, pull: i32) -> i32 {
        let q: i32 = self
            .labels
            .iter()
            .filter(|&&a| t[a].level > 1)
            .map(|&a| self.singles[a])
            .sum();
        let p: i32 = self
            .pairs
            .iter()
            .filter(|&&(a, b, _)| t[a].above(t[b]))
            .map(|x| x.2)
            .sum();
        let tr: i32 = self
            .tri
            .iter()
            .filter(|&&(a, b, c, _)| eligible(t[a as usize], t[b as usize], t[c as usize]))
            .map(|x| x.3)
            .sum();
        8 * (p - tr) - pull * q
    }
    /// All one-letter gains from range updates. Every scoring term
    /// containing two swapped labels becomes zero under *either* solo
    /// substitution, by strict decrease. Add back old + exchanged.
    fn climb(&self, t: &mut Types, pull: i32) -> i32 {
        let mut cross = vec![0i32; N * N];
        let mut total = self.lower(t, pull);
        for _ in 0..512 {
            let mut delta = [[[0i32; DEPTH + 2]; 2]; N];
            cross.fill(0);
            for &a in &self.labels {
                delta[a][0][2] -= self.singles[a] * pull;
            }
            for &(a, b, n) in &self.pairs {
                let k = t[a].level as usize;
                let l = t[b].level as usize;
                if l > 0 {
                    delta[a][0][l + 1] += 8 * n;
                }
                if k > 1 {
                    delta[b][0][1] += 8 * n;
                    delta[b][0][k] -= 8 * n;
                }
                if k > 0 && l > 0 && k != l {
                    cross[a * N + b] += 8 * n;
                }
            }
            for &(a, b, c, n) in &self.tri {
                let (a, b, c) = (a as usize, b as usize, c as usize);
                let (x, y, z) = (t[a], t[b], t[c]);
                let (k, l, r) = (x.level as usize, y.level as usize, z.level as usize);
                let v = 8 * n;
                if !y.publish {
                    if y.above(z) {
                        delta[a][0][l + 1] -= v;
                    }
                    if x.above(y) && l > 1 {
                        delta[c][0][1] -= v;
                        delta[c][0][l] += v;
                    }
                }
                if r > 0 && k > r + 1 {
                    delta[b][1][r + 1] -= v;
                    delta[b][1][k] += v;
                }
                if eligible(x, y, z) {
                    cross[a * N + b] -= v;
                    cross[b * N + c] -= v;
                    cross[a * N + c] -= v;
                } else if eligible(y, x, z) {
                    cross[a * N + b] -= v;
                } else if eligible(x, z, y) {
                    cross[b * N + c] -= v;
                } else if eligible(z, y, x) {
                    cross[a * N + c] -= v;
                }
            }
            for &a in &self.labels {
                for j in 1..=DEPTH {
                    for row in &mut delta[a] {
                        row[j] += row[j - 1];
                    }
                }
            }
            let gain = |a: usize, c: Class| {
                let i = c.level as usize;
                delta[a][0][i] + if c.publish { 0 } else { delta[a][1][i] }
            };
            let (mut best, mut pair) = (0, (0, 0));
            for (i, &a) in self.labels.iter().enumerate() {
                for &b in &self.labels[i + 1..] {
                    if t[a] == t[b] {
                        continue;
                    }
                    let v = gain(a, t[b]) + gain(b, t[a]) - gain(a, t[a]) - gain(b, t[b])
                        + cross[a * N + b]
                        + cross[b * N + a];
                    if v > best {
                        best = v;
                        pair = (a, b);
                    }
                }
            }
            if best == 0 {
                assert_eq!(total, self.lower(t, pull));
                return total;
            }
            total += best;
            t.swap(pair.0, pair.1);
        }
        panic!("no local maximum");
    }
}
fn eligible(x: Class, y: Class, z: Class) -> bool {
    x.above(y) && y.above(z) && !y.publish
}

fn main() {
    let mut bytes = vec![];
    std::io::stdin().read_to_end(&mut bytes).unwrap();
    let stream = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect::<Vec<_>>();
    assert_eq!(stream.len(), 13_042_101 + 96 * 117);
    assert_eq!(stream.iter().filter(|&&a| a == 257).count(), 96 * 117);
    let sample = Samples::read(&stream);
    let mut seed = 20261224u64;
    let mut ranked = Vec::new();
    for (idx, &(sizes, hot)) in PROFILES.iter().enumerate() {
        let mut base = [Class::default(); N];
        let mut n = 0;
        for (k, &s) in sizes.iter().enumerate() {
            for j in 0..s {
                base[sample.labels[n]] = Class {
                    level: (k + 1) as u8,
                    publish: k > 0 && j < hot.get(k - 1).copied().unwrap_or(0),
                };
                n += 1;
            }
        }
        let g = Profile::of(&base);
        let slots = g.costs().2;
        if slots > CAP {
            eprintln!("infeasible {idx} {slots}");
            continue;
        }
        let mut best = (i32::MIN, base);
        for restart in 0..4 {
            let mut t = base;
            if restart > 0 {
                for i in (1..n).rev() {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    t.swap(sample.labels[i], sample.labels[seed as usize % (i + 1)]);
                }
            }
            let pull = [2, 2, 1, 3][restart];
            sample.climb(&mut t, pull);
            let value = sample.climb(&mut t, 2);
            if value > best.0 {
                best = (value, t);
            }
        }
        assert_eq!(Profile::of(&best.1), g);
        eprintln!("profile {idx} {slots} {}", best.0);
        ranked.push((best.0, idx, best.1));
    }
    ranked.sort_by_key(|v| (-v.0, v.1));
    let mut finalists = Vec::new();
    for &(score, idx, t) in ranked.iter().take(4) {
        let result = charge(&t, &stream);
        assert_eq!(direct(&t, &stream), (result.cut, result.q));
        assert_eq!(
            score as usize + 2 * result.q,
            8 * (result.p[0] - result.p[1])
        );
        let exact = 8 * result.cut - 2 * result.q;
        finalists.push((exact, idx, t, result));
    }
    finalists.sort_by_key(|(v, i, ..)| (std::cmp::Reverse(*v), *i));
    for (score, i, t, b) in finalists {
        println!(
            "{i} {score} {} {} {} {}",
            b.cut,
            b.q,
            Profile::of(&t).costs().2,
            encode(&t)
        );
    }
}
