//! Favourable all-order bound. Score in units of 1 / 1,979,000 ns.
const UNIT: i64 = 1_979_000;
#[derive(Clone, Copy, Default, Debug)]
struct Cost {
    merges: i64,
    probes: i64,
}
impl Cost {
    fn value(self) -> i64 {
        self.merges * 1910 * 1979 - self.probes * 970000
    }
    fn add(self, rhs: Self) -> Self {
        Self {
            merges: self.merges + rhs.merges,
            probes: self.probes + rhs.probes,
        }
    }
}
impl super::Hist {
    pub(super) fn orders(&self) {
        assert_eq!(self.rows, 13_042_101);
        let mut hot: Vec<u8> = (0..=255).collect();
        hot.sort_by_key(|&c| std::cmp::Reverse(self.freq[c as usize]));
        let mut tried = [0; 6];
        let mut best = [i64::MIN; 6];
        let mut desc = vec![String::new(); 6];
        for n in [12, 16, 24, 32, 48, 64] {
            let mut alphabet = hot[..n].to_vec();
            alphabet.sort_unstable();
            let mut stack = vec![(vec![0usize], 1)];
            while let Some((mut cuts, size)) = stack.pop() {
                let i = *cuts.last().unwrap();
                let d = cuts.len();
                for j in i + 1..n {
                    let width = size * (1 + j - i);
                    if d < 5 && width * (1 + n - j) <= 4096 {
                        let mut next = cuts.clone();
                        next.push(j);
                        stack.push((next, width));
                    }
                }
                let size = size * (1 + n - i);
                if d < 2 || size > 4096 {
                    continue;
                }
                cuts.push(n);
                let groups: Vec<_> = cuts.windows(2).map(|x| &alphabet[x[0]..x[1]]).collect();
                tried[d] += (1..=d).product::<usize>();
                let mut arcs = [[Cost::default(); 5]; 5];
                for (a, s) in groups.iter().enumerate() {
                    for (b, t) in groups.iter().enumerate() {
                        if a == b {
                            continue;
                        }
                        for &x in *s {
                            for &y in *t {
                                arcs[a][b].merges += self.pairs[x as usize][y as usize] as i64;
                                arcs[a][b].probes += self.gathers[x as usize][y as usize] as i64;
                            }
                        }
                    }
                }
                let mut dp = [Cost::default(); 32];
                let mut last = [0; 32];
                let full = (1 << d) - 1;
                for mask in 1..=full {
                    let mut record = i64::MIN;
                    for (a, row) in arcs.iter().enumerate().take(d) {
                        if mask & (1 << a) == 0 {
                            continue;
                        }
                        let prev = mask ^ (1 << a);
                        let mut value = dp[prev];
                        for (b, &arc) in row.iter().enumerate().take(d) {
                            if prev & (1 << b) != 0 {
                                value = value.add(arc);
                            }
                        }
                        if value.value() > record {
                            record = value.value();
                            dp[mask] = value;
                            last[mask] = a;
                        }
                    }
                }
                let score =
                    dp[full].value() - (self.rows as i64 * 24 + size as i64 * 17 * 117 * 12) * 1979;
                if score > best[d] {
                    best[d] = score;
                    let mut mask = full;
                    let mut tiers = vec![];
                    while mask != 0 {
                        let a = last[mask];
                        tiers.push(groups[a]);
                        mask ^= 1 << a;
                    }
                    tiers.reverse();
                    desc[d] = format!("book {size} {:?} tiers {tiers:?}", dp[full]);
                }
            }
        }
        for d in 2..=5 {
            let rate = best[d] as f64 / UNIT as f64 / self.rows as f64;
            eprintln!("depth {d} orders {} net {rate:.8} {}", tried[d], desc[d]);
        }
    }
}
