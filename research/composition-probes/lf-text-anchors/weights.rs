//! Oracle using a known text tour, including a relaxed minimum over all
//! monotone horizon functions. All charges are in picoseconds.
#![forbid(unsafe_code)]
mod corpus;
use std::collections::VecDeque;

const POST: i64 = 294;
const PROBE: i64 = 4450;
const STORE: i64 = 100;
const CAPS: [usize; 5] = [8, 16, 32, 64, 128];
const MAX: usize = 128;

fn dynamic(marks: &[bool], h: usize, base: i64) -> u64 {
    let n = marks.len();
    let both = base + POST;
    let mut dp = vec![0i64; n + 1];
    let mut q = VecDeque::<(usize, i64)>::with_capacity(h + 1);
    let mut past = 0; // 1 + last cut index
    for e in 1..=n {
        let lower = e.saturating_sub(h);
        while q.front().is_some_and(|&(s, _)| s < lower) {
            q.pop_front();
        }
        if marks[e - 1] {
            for (s, &v) in dp.iter().enumerate().take(e).skip(past.max(lower)) {
                let price = v - both * s as i64;
                while q.back().is_some_and(|&(_, w)| w >= price) {
                    q.pop_back();
                }
                q.push_back((s, price));
            }
            past = e;
        }
        // Empty tiles are cheapest from the earliest legal position.
        let mut best = if past < e {
            dp[past.max(lower)]
        } else {
            i64::MAX
        };
        if let Some(&(_, price)) = q.front() {
            let all = both * e as i64;
            let stopped = base * (e as i64 + 1) + POST * past as i64;
            best = best.min(price + all.min(stopped));
        }
        dp[e] = best + PROBE;
        assert!(dp[e] >= dp[e - 1]);
    }
    dp[n] as u64
}
fn visited(gaps: &[(usize, usize)], t: usize) -> usize {
    gaps.iter().map(|&(_, g)| g.min(t)).sum()
}
fn regular(n: usize, gaps: &[(usize, usize)], h: usize, a: usize, base: i64) -> u64 {
    (base * visited(gaps, 2 * a - 1) as i64
        + POST * visited(gaps, a) as i64
        + PROBE * n.div_ceil(h) as i64) as u64
}
#[derive(Clone, Copy, Default)]
struct Count {
    entries: usize,
    seeds: usize,
    forward: usize,
    queries: usize,
}
impl Count {
    fn charge(&self, base: i64) -> u64 {
        (base * (self.entries + self.forward) as i64
            + POST * self.entries as i64
            + PROBE * self.queries as i64) as u64
    }
}
fn step(sum: &[u32], x: usize, h: usize, goal: u32) -> usize {
    if goal == 0 || sum[x + h] - sum[x] < goal {
        return h;
    }
    let target = sum[x] + goal;
    1 + sum[x + 1..x + h].partition_point(|&t| t < target)
}
fn count(
    n: usize,
    offset_zero: usize,
    gaps: &[(usize, usize)],
    sum: &[u32],
    h: usize,
    goal: u32,
) -> Count {
    let mut c = Count::default();
    // Each gap starts at its preceding cut. There is a copy of the first
    // MAX rows for short cross-seam jumps. For a long cross-seam gap use
    // the actual ending index (positive reverse length is <= H).
    for &(start, g) in gaps {
        let stop = start + g;
        let end = if stop > n + MAX { stop - n } else { stop };
        let cap = g.min(h);
        let d = if goal == 0 {
            cap
        } else {
            let at = if end < cap { end + n } else { end };
            let before = &sum[at - cap..at];
            let z = sum[at];
            if z - before[0] < goal {
                cap
            } else {
                cap + 1 - before.partition_point(|&v| v <= z - goal)
            }
        };
        c.entries += d;
        if d < g {
            c.seeds += 1;
            c.forward += step(sum, start, h, goal);
        }
    }
    if c.seeds == 0 {
        c.seeds = 1;
        c.forward = step(sum, offset_zero, h, goal);
    }
    let mut i = 0;
    while i < n {
        i += step(sum, i, h, goal);
        c.queries += 1;
    }
    c
}
fn toll(rule: u32, w: u32) -> u32 {
    match rule {
        0 => 0,
        1 => u32::from(w == 1) * 16,
        2 => u32::from(w <= 4) * 16,
        3 => u32::from(w <= 16) * 16,
        4 => 16u32.div_ceil(w),
        _ => unreachable!(),
    }
}
fn gaps(marks: &[bool]) -> Vec<(usize, usize)> {
    let d: Vec<_> = marks
        .iter()
        .enumerate()
        .filter_map(|(x, &m)| m.then_some(x))
        .collect();
    (0..d.len())
        .map(|j| {
            (
                d[j],
                d.get(j + 1).copied().unwrap_or(d[0] + marks.len()) - d[j],
            )
        })
        .collect()
}
fn path(b: &corpus::Block) -> (Vec<bool>, Vec<u32>, usize) {
    let mut off = [0; 256];
    for &w in &b.rec {
        off[(w >> 8) as usize] += usize::from(w & 255);
    }
    let mut sum = 0;
    for x in &mut off {
        let old = *x;
        *x = sum;
        sum += old;
    }
    let mut map = vec![(0usize, 0u32, false); b.n];
    let mut i = 0;
    let mut y = 0;
    while i < b.rec.len() {
        let c = (b.rec[i] >> 8) as usize;
        let mut len = 0;
        while i < b.rec.len() && (b.rec[i] >> 8) as usize == c {
            len += usize::from(b.rec[i] & 255);
            i += 1;
        }
        for j in 0..len {
            map[off[c] + j] = (y + j, len as u32, j == 0);
        }
        off[c] += len;
        y += len;
    }
    let mut m = Vec::with_capacity(b.n);
    let mut widths = Vec::with_capacity(b.n);
    let mut zero = usize::MAX;
    let mut p = b.p as usize;
    for i in 0..b.n {
        assert!(
            i == 0 || p != b.p as usize,
            "oracle needs a primitive marked orbit"
        );
        if p == 0 {
            zero = i;
        }
        let (to, w, d) = map[p];
        m.push(d);
        widths.push(w);
        p = to;
    }
    assert!(p == b.p as usize && zero < b.n);
    (m, widths, zero)
}
fn main() {
    // On the two validation sets retain only the training winner, the best
    // fixed horizon and the predeclared comparison points from the file.
    let choices: Vec<[u32; 3]> = std::env::args()
        .nth(4)
        .map(|p| {
            std::fs::read_to_string(p)
                .unwrap()
                .lines()
                .map(|s| {
                    s.split_whitespace()
                        .map(|x| x.parse().unwrap())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap()
                })
                .collect()
        })
        .unwrap_or_default();
    println!("id\tn\tr\tcap\trule\tbudget\tentries\tseeds\tforward\tqueries\tfast\tserial\tany_fast\tany_serial\treg_fast\treg_serial");
    corpus::blocks(|b| {
        let (m, widths, zero) = path(&b);
        let n = m.len();
        let gaps = gaps(&m);
        let constant = (gaps.len() as i64 * POST + n as i64 * STORE) as u64;
        let mut lower = [[0; 4]; 5];
        for (j, &h) in CAPS.iter().enumerate() {
            for (k, base) in [1330, 4450].into_iter().enumerate() {
                lower[j][k] = constant + dynamic(&m, h, base);
                lower[j][k + 2] = constant + regular(n, &gaps, h, h / 2, base);
            }
        }
        let mut sum = vec![0; n + MAX + 1];
        for rule in 0..=4 {
            if !choices.is_empty() && choices.iter().all(|k| k[1] != rule) {
                continue;
            }
            for (i, &w) in widths.iter().cycle().take(n + MAX).enumerate() {
                sum[i + 1] = sum[i] + toll(rule, w);
            }
            for (j, &h) in CAPS.iter().enumerate() {
                for budget in [0, 1, 2, 4, 8] {
                    if (budget == 0) != (rule == 0) {
                        continue;
                    }
                    if !choices.is_empty() && !choices.contains(&[h as u32, rule, budget]) {
                        continue;
                    }
                    let c = count(n, zero, &gaps, &sum, h, budget * 16);
                    let fast = constant + c.charge(1330);
                    let serial = constant + c.charge(4450);
                    let l = lower[j];
                    assert!(fast >= l[0] && serial >= l[1]);
                    if rule == 0 {
                        assert!(
                            c.entries == visited(&gaps, h)
                                && c.queries == n.div_ceil(h)
                                && fast >= l[2]
                                && serial >= l[3]
                        );
                    }
                    println!(
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        b.id,
                        n,
                        gaps.len(),
                        h,
                        rule,
                        budget,
                        c.entries,
                        c.seeds,
                        c.forward,
                        c.queries,
                        fast,
                        serial,
                        l[0],
                        l[1],
                        l[2],
                        l[3]
                    );
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn naive(m: &[bool], h: usize, alpha: i64) -> u64 {
        let mut dp = vec![0i64; m.len() + 1];
        for e in 1..=m.len() {
            dp[e] = (e.saturating_sub(h)..e)
                .map(|s| {
                    let extra = if let Some(j) = m[s..e].iter().rposition(|&z| z) {
                        let len = (e - s) as i64;
                        (len * (alpha + POST)).min((len + 1) * alpha + (j as i64 + 1) * POST)
                    } else {
                        0
                    };
                    dp[s] + PROBE + extra
                })
                .min()
                .unwrap();
        }
        dp[m.len()] as u64
    }
    #[test]
    fn all_cut_patterns() {
        for n in 1..=10 {
            for code in 1..1usize << n {
                let m: Vec<_> = (0..n).map(|i| (code >> i) & 1 != 0).collect();
                let g = gaps(&m);
                let z = g[0].0;
                let mut sum = vec![0u32; n + MAX + 1];
                for i in 0..n + MAX {
                    sum[i + 1] = sum[i] + (((i % n) * 5 + (code >> ((i % n) / 2))) % 9) as u32;
                }
                for h in [1, 3, 4, 8, 16, 32] {
                    let floors = [1330, 4450].map(|a| {
                        let v = dynamic(&m, h, a);
                        assert_eq!(v, naive(&m, h, a));
                        v
                    });
                    for goal in [0, 1, 4, 9, 16, 64] {
                        let c = count(n, z, &g, &sum, h, goal);
                        let advance: Vec<_> = (0..n)
                            .map(|x| {
                                (1..=h)
                                    .find(|&k| goal > 0 && sum[x + k] - sum[x] >= goal)
                                    .unwrap_or(h)
                            })
                            .collect();
                        let cuts: Vec<_> = (0..n)
                            .map(|x| (0..advance[x]).any(|j| m[(x + j) % n]))
                            .collect();
                        assert_eq!(c.entries, cuts.iter().filter(|&&x| x).count());
                        let mut seeds: Vec<_> =
                            (0..n).filter(|&x| cuts[x] && !cuts[(x + 1) % n]).collect();
                        if seeds.is_empty() {
                            seeds.push(z);
                        }
                        assert_eq!(c.seeds, seeds.len());
                        assert_eq!(c.forward, seeds.iter().map(|&x| advance[x]).sum());
                        let mut p = 0;
                        for _ in 0..c.queries {
                            assert!(p < n);
                            p += advance[p];
                        }
                        assert!(p >= n);
                        for (j, price) in [1330, 4450].into_iter().enumerate() {
                            assert!(c.charge(price) >= floors[j]);
                            let min = *advance.iter().min().unwrap();
                            assert!(c.charge(price) >= regular(n, &g, h, min, price));
                        }
                    }
                }
            }
        }
    }
}
