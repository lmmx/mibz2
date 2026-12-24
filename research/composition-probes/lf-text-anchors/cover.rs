//! Fractional lower envelope for shareable labelled prefix extensions.
//! Units = 10^-6 ns. Round charges down before summing.
#![forbid(unsafe_code)]
mod corpus;
const H: usize = 128;
const CHEAP: u64 = 294_000;
const STORE: u64 = 100_000;
const COST: [u64; 3] = [1_330_000, 4_450_000, 8_000_000];
type Width = (u32, u32);

fn solve(path: &[Width]) -> [u64; 6] {
    let n = path.len();
    let mut dp = [[u64::MAX; 6]; H + 1];
    dp[0] = [0; 6];
    let prices: Vec<_> = (1..=n as u64)
        .map(|w| [CHEAP / w, COST[0] / w, COST[1] / w, COST[2] / w])
        .collect();
    for i in 0..n {
        let prev = dp[i % (H + 1)];
        dp[i % (H + 1)] = [u64::MAX; 6];
        let (mut l, mut r) = path[i];
        let root = prices[(l + r) as usize][0];
        let mut sum = [0; 3];
        for j in 0..3 {
            sum[j] = root + COST[j];
        }
        let mut idx = i % (H + 1);
        for (d, &(a, b)) in path[i..n.min(i + H)].iter().enumerate() {
            idx += 1;
            if idx > H {
                idx = 0;
            }
            l = l.min(a);
            r = r.min(b);
            let p = prices[(l + r) as usize];
            for j in 0..3 {
                if d > 0 {
                    sum[j] += p[j + 1];
                }
                let cost = sum[j] + p[0];
                if d < 32 {
                    dp[idx][j] = dp[idx][j].min(prev[j] + cost);
                }
                dp[idx][3 + j] = dp[idx][3 + j].min(prev[3 + j] + cost);
            }
        }
    }
    dp[n % (H + 1)].map(|x| x + STORE * n as u64)
}

fn main() {
    println!("id\tn\tback\t32_fast\t32_serial\t32_high\t128_fast\t128_serial\t128_high");
    corpus::blocks(|b| {
        let mut count = [0u32; 256];
        for &rec in &b.rec {
            count[(rec >> 8) as usize] += (rec & 255) as u32;
        }
        let mut acc = 0;
        for c in &mut count {
            let f = *c;
            *c = acc;
            acc += f;
        }
        let mut psi = vec![(0, 0, 0); b.n];
        let mut y = 0;
        let mut i = 0;
        while i < b.rec.len() {
            let c = (b.rec[i] >> 8) as usize;
            let mut len = 0;
            while i < b.rec.len() && (b.rec[i] >> 8) as usize == c {
                len += u32::from(b.rec[i] & 255);
                i += 1;
            }
            for j in 0..len {
                psi[(count[c] + j) as usize] = (y + j, j, len - j - 1);
            }
            count[c] += len;
            y += len;
        }
        let mut p = b.p;
        let mut path = Vec::with_capacity(b.n);
        for j in 0..b.n {
            if j != 0 && p == b.p {
                return;
            } // out of scope for this bound only
            let (next, l, r) = psi[p as usize];
            path.push((l, r));
            p = next;
        }
        if p != b.p {
            return;
        }
        for back in 0..=1 {
            let row = solve(&path);
            print!("{}\t{}\t{}", b.id, b.n, back);
            for x in row {
                print!("\t{x}");
            }
            println!();
            path.reverse();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn brute(w: &[Width], price: u64) -> u64 {
        if w.is_empty() {
            return 0;
        }
        (1..=w.len())
            .map(|i| {
                let mut cost = price + STORE * i as u64;
                for j in 1..=i {
                    let width = 1
                        + w[..j].iter().map(|x| x.0).min().unwrap() as u64
                        + w[..j].iter().map(|x| x.1).min().unwrap() as u64;
                    cost += (if j == 1 { CHEAP } else { price }) / width;
                    if j == i {
                        cost += CHEAP / width;
                    }
                }
                cost + brute(&w[i..], price)
            })
            .min()
            .unwrap()
    }
    #[test]
    fn exact_relaxation() {
        for n in 1..=12 {
            let w: Vec<_> = (0..n)
                .map(|i| ((3 * i + 1) % n, (i * 7 + 3) % (n - i.min(n - 1)).max(1)))
                .map(|(l, r)| (l, r.min(n - 1 - l)))
                .collect();
            let ans = solve(&w);
            for j in 0..6 {
                assert_eq!(ans[j], brute(&w, COST[j % 3]));
            }
        }
        for n in [31, 32, 33, 127, 128, 129, 255, 256, 257] {
            let w = vec![(0, n as u32 - 1); n];
            let ans = solve(&w);
            for j in 0..6 {
                let q = n.div_ceil(if j < 3 { 32 } else { 128 }) as u64;
                assert_eq!(
                    ans[j],
                    q * (COST[j % 3] + 2 * (CHEAP / n as u64))
                        + (n as u64 - q) * (COST[j % 3] / n as u64)
                        + n as u64 * STORE
                );
            }
        }
    }
}
