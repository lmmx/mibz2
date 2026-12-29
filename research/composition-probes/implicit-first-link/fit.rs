//! Swaps among early tiers and unconstrained switches between 0 and H.
//! No test data or timing in this training procedure.
#![forbid(unsafe_code)]
mod measures;
use measures::{Counts, Stages, Totals, H, N};
use std::io::{self, BufRead};

fn train() -> Counts {
    let mut s = Counts::empty();
    let mut blocks = 0;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut it = line.split_whitespace();
        let tag = it.next().unwrap();
        let x = it.map(|a| a.parse::<usize>().unwrap()).collect::<Vec<_>>();
        match (tag, x.as_slice()) {
            ("m", [i, _, _, _, _, _]) => {
                assert_eq!(*i, blocks);
                blocks += 1;
            }
            ("a", [i, all, lit]) => {
                s.all[*i] += *all as i64;
                s.lit[*i] += *lit as i64;
            }
            ("w", [i, j, any, pair]) => {
                s.any[N * i + j] += *any as i64;
                s.pair[N * i + j] += *pair as i64;
            }
            _ => panic!(),
        }
    }
    assert_eq!(blocks, 117);
    assert_eq!(s.all.iter().sum::<i64>(), 13_042_101);
    assert_eq!(s.any.iter().sum::<i64>(), 13_042_101 - 96 * 117);
    s
}

struct Score {
    early: i64,
    last: i64,
    pull: i64,
    side: i64,
}
impl Score {
    fn eval(&self, t: Totals) -> i64 {
        self.early * t.early + self.last * t.last - self.pull * t.pulls - self.side * t.side
    }
    fn climb(&self, s: &Counts, p: &mut Stages, active: &[usize]) -> i64 {
        let mut value = self.eval(s.predict(p));
        let h = usize::from(H);
        for _ in 0..512 {
            let mut g = [[0i64; 6]; N];
            for &a in active {
                let (mut f, mut r) = ([0; 6], [0; 6]);
                let mut on = 0;
                let mut off = 0;
                for &b in active {
                    if a == b {
                        continue;
                    }
                    let k = p[b] as usize;
                    f[k] += s.pair[N * a + b];
                    r[k] += s.pair[N * b + a];
                    if k == h {
                        off += s.any[N * b + a];
                    } else {
                        on += s.any[N * a + b];
                    }
                }
                g[a][h] = self.last * on - (self.pull + self.side) * s.all[a];
                g[a][0] = self.last * off;
                for k in 1..h {
                    let gain = f[1..k].iter().sum::<i64>() + r[k + 1..h].iter().sum::<i64>();
                    g[a][k] = self.last * off + self.early * gain
                        - if k > 1 { self.pull * s.lit[a] } else { 0 };
                }
            }
            let (mut best, mut choice) = (0, (0, 0));
            for (i, &a) in active.iter().enumerate() {
                let u = p[a] as usize;
                if u == 0 || u == h {
                    let diff = g[a][h - u] - g[a][u];
                    if diff > best {
                        best = diff;
                        choice = (a, a);
                    }
                }
                for &b in &active[i + 1..] {
                    let v = p[b] as usize;
                    if u == v {
                        continue;
                    }
                    // Both separate substitutions set this pair equal. Add
                    // back its old and final rewards (one per direction).
                    let correction = if u.max(v) == h {
                        self.last * (s.any[N * a + b] + s.any[N * b + a])
                    } else if u.min(v) > 0 {
                        self.early * (s.pair[N * a + b] + s.pair[N * b + a])
                    } else {
                        0
                    };
                    let diff = g[a][v] + g[b][u] - g[a][u] - g[b][v] + correction;
                    if diff > best {
                        best = diff;
                        choice = (a, b);
                    }
                }
            }
            if best == 0 {
                assert_eq!(value, self.eval(s.predict(p)));
                return value;
            }
            let (a, b) = choice;
            if a == b {
                p[a] = H - p[a];
            } else {
                p.swap(a, b);
            }
            value += best;
        }
        panic!("training did not converge")
    }
}

fn main() {
    let s = train();
    let mut seed = 20261224u64;
    let active = (0..N).filter(|&a| s.all[a] > 0).collect::<Vec<_>>();
    let select = Score {
        early: 32,
        last: 14,
        pull: 5,
        side: 2,
    };
    let cases: [(&str, &[usize], Score); 3] = [
        (
            "A",
            &[12, 14, 19],
            Score {
                early: 1,
                last: 1,
                pull: 0,
                side: 0,
            },
        ),
        (
            "B",
            &[6, 6, 7, 9],
            Score {
                early: 32,
                last: 14,
                pull: 4,
                side: 1,
            },
        ),
        (
            "C",
            &[5, 6, 8, 9],
            Score {
                early: 32,
                last: 14,
                pull: 6,
                side: 3,
            },
        ),
    ];
    for (name, sizes, price) in cases {
        let mut best = i64::MIN;
        let mut out = [0; N];
        for _ in 0..32 {
            let mut p = [0u8; N];
            let mut start = 0;
            for (layer, &count) in sizes.iter().enumerate() {
                for &a in &active[start..start + count] {
                    p[a] = layer as u8 + 1;
                }
                start += count;
            }
            for &a in &active[start..start + (active.len() - start) / 3] {
                p[a] = H;
            }
            for i in 1..active.len() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                p.swap(active[i], active[(seed % (i + 1) as u64) as usize]);
            }
            let score = price.climb(&s, &mut p, &active);
            if score > best {
                best = score;
                out = p;
            }
        }
        let n = s.predict(&out);
        println!(
            "{name} {} {} {} {} {} {}",
            n.early,
            n.last,
            n.pulls,
            n.side,
            select.eval(n),
            out.iter()
                .map(|&c| char::from(b'0' + c))
                .collect::<String>()
        );
    }
}
