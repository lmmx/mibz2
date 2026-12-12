// For the current x86 path in src/crc.rs, bytes processed through
// the tables, including the 64-byte lane reduction in clmul_update.
pub fn table(n: usize) -> usize {
    if n < 64 {
        n
    } else {
        64 + n % 64
    }
}

// Maximise q * early output bytes - p * table lookups, choosing any
// subset of early pieces. A skipped stretch becomes one late piece.
pub fn best(parts: &[(usize, bool)], p: i64, q: i64) -> i64 {
    let mut scores = vec![(0usize, 0i64)];
    let mut old = [i64::MIN / 2; 64];
    let mut first = 0;
    let mut a = 0;
    for (n, keep) in parts.iter().copied().chain([(0, true)]) {
        if keep {
            while first < scores.len() && scores[first].0 + 64 <= a {
                let (b, v) = scores[first];
                old[b % 64] = old[b % 64].max(v);
                first += 1;
            }
            // An old gap costs 64 + (a-b) mod 64. Only the end residue
            // matters once this gap has reached 64. Evaluate recent ends
            // exactly. Include the fictitious empty piece at the block end.
            let mut v = old
                .iter()
                .enumerate()
                .map(|(i, &s)| s - p * (64 + (a + 64 - i) % 64) as i64)
                .max()
                .unwrap();
            for &(b, s) in &scores[first..] {
                v = v.max(s - p * (a - b) as i64);
            }
            scores.push((a + n, v + q * n as i64 - p * table(n) as i64));
        }
        a += n;
    }
    scores.last().unwrap().1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exhaust(parts: &[(usize, bool)], p: i64, q: i64) -> i64 {
        let count = parts.iter().filter(|x| x.1).count();
        (0..1u32 << count)
            .map(|mut mask| {
                let (mut late, mut value) = (0, 0);
                for &(n, yes) in parts {
                    let keep = yes && mask & 1 != 0;
                    if yes {
                        mask >>= 1;
                    }
                    if keep {
                        value += q * n as i64 - p * (table(n) + table(late)) as i64;
                        late = 0;
                    } else {
                        late += n;
                    }
                }
                value - p * table(late) as i64
            })
            .max()
            .unwrap()
    }
    #[test]
    fn gap_cost_and_all_subsets() {
        for n in 0..4096usize {
            assert_eq!(table(n), n - 64 * (n / 64).saturating_sub(1));
            for m in 0..256 {
                assert!(table(m + n) <= table(m) + table(n));
            }
        }
        let mut state = 1781u32;
        let mut draw = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state >> 16
        };
        for _ in 0..5000 {
            let x: Vec<_> = (0..draw() % 13)
                .map(|_| ((draw() % 257) as usize, draw() % 3 != 0))
                .collect();
            let p = (draw() % 16) as i64;
            let q = (draw() % 16) as i64;
            assert_eq!(best(&x, p, q), exhaust(&x, p, q));
        }
    }
}
