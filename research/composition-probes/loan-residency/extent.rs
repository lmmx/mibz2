// Reserve growth from cyclic right extensions, independently of the primary row.
#![forbid(unsafe_code)]
#[path = "../island-loans-i9/lap.rs"]
#[allow(dead_code)]
mod lap;
#[path = "../island-loans-i9/tape.rs"]
#[allow(dead_code)]
mod tape;
use mibz2::Kernels;

struct Run {
    start: u32,
    length: u32,
    before: u32,
}

fn rank(runs: &[Run], y: u32) -> u32 {
    let i = runs.partition_point(|r| r.start < y);
    if i == 0 {
        return 0;
    }
    let r = &runs[i - 1];
    r.before + r.length.min(y - r.start)
}

// Return the multiplicity histogram of y after cyclic aaaa, summed over a.
fn predict(last: &[u8], primary: u32) -> ([usize; 256], usize, usize, Option<usize>, usize) {
    let mut counts = [0u32; 256];
    let mut runs: [Vec<Run>; 256] = std::array::from_fn(|_| vec![]);
    let mut i = 0;
    while i < last.len() {
        let a = last[i] as usize;
        let mut j = i + 1;
        while j < last.len() && last[i] == last[j] {
            j += 1;
        }
        let length = (j - i) as u32;
        runs[a].push(Run {
            start: i as u32,
            length,
            before: counts[a],
        });
        counts[a] += length;
        i = j;
    }
    let mut col = [0u32; 257];
    for a in 0..256 {
        col[a + 1] = col[a] + counts[a];
    }
    let mut probes = 0;
    let mut histogram = [0usize; 256];
    let mut fours = [(0u32, 0u32); 256];
    let mut followers = vec![];
    for a in 0..256 {
        if runs[a].is_empty() {
            continue;
        }
        let mut extend = |mut y, depth| {
            for _ in 0..depth {
                y = col[a] + rank(&runs[a], y);
                probes += 1;
            }
            y
        };
        // f_a^4(0) and f_a^4(n) require just three rank calls each.
        let lo = extend(col[a], 3);
        let hi = extend(col[a + 1], 3);
        fours[a] = (lo, hi);
        if lo == hi {
            continue;
        }
        let mut stack = vec![(0usize, 256usize, lo, hi)];
        while let Some((l, r, x, y)) = stack.pop() {
            if r == l + 1 {
                histogram[l] += (y - x) as usize;
                followers.push((a, l));
                continue;
            }
            let mid = (l + r) / 2;
            let z = extend(col[mid], 4);
            assert!(x <= z && z <= y);
            if x < z {
                stack.push((l, mid, x, z));
            }
            if z < y {
                stack.push((mid, r, z, y));
            }
        }
    }
    let mut extra = 0;
    let n = last.len();
    let exact = if n < 4 || followers.is_empty() {
        Some(n)
    } else {
        let mut safe = true;
        for (a, b) in followers {
            if a == b {
                safe = false;
                break;
            } // aaaaa gives an overlap
            let (mut lo, mut hi) = fours[b];
            for _ in 0..4 {
                if lo == hi {
                    break;
                }
                lo = col[a] + rank(&runs[a], lo);
                hi = col[a] + rank(&runs[a], hi);
                extra += 2;
            }
            if lo < hi {
                safe = false;
                break;
            } // aaaabbbb
        }
        // Only this four-step seam check consults the primary row.
        let mut p = primary;
        for _ in 0..4 {
            let a = last[p as usize] as usize;
            p = col[a] + rank(&runs[a], p);
            extra += 1;
            let (lo, hi) = fours[a];
            if lo <= p && p < hi {
                safe = false;
                break;
            }
        }
        safe.then(|| {
            n - histogram[0]
                + histogram
                    .iter()
                    .enumerate()
                    .map(|(b, &f)| b.saturating_sub(1) * f)
                    .sum::<usize>()
        })
    };
    (
        histogram,
        probes,
        runs.iter().map(Vec::len).sum(),
        exact,
        extra,
    )
}

fn direct(x: &[u8]) -> [usize; 256] {
    let mut result = [0; 256];
    let n = x.len();
    for i in 0..n {
        if (1..4).all(|j| x[(i + j) % n] == x[i]) {
            result[x[(i + 4) % n] as usize] += 1;
        }
    }
    result
}

fn main() {
    let file = std::env::args().nth(1).unwrap();
    let data = std::fs::read(file).unwrap();
    let mut block = 0;
    println!("block\tencoded\tpool\tbefore_ops\truns\tqueries\tcandidates\tzeros\tpositive\texact\textra_queries");
    lap::scan(
        &data,
        |b| {
            let mut last = vec![];
            let mut count = [0u32; 256];
            mibz2::mtf::mtf(b, &mut last, &mut count, Kernels::detect()).unwrap();
            let (freq, queries, runs, exact, extra) = predict(&last, b.orig_ptr);
            let q: usize = freq.iter().sum();
            let growth: usize = freq
                .iter()
                .enumerate()
                .map(|(y, &n)| y.saturating_sub(1) * n)
                .sum();

            // Only the checker and size tariff below use the full ordered lap.
            let ordered = lap::Lap::column(&last, count, b.orig_ptr as usize);
            assert_eq!(freq, direct(&ordered.bytes));
            let t = tape::Tape::from(&ordered, 2, b.crc);
            println!(
                "{block}\t{}\t{}\t{}\t{runs}\t{queries}\t{q}\t{}\t{growth}\t{}\t{extra}",
                t.n,
                t.pool.len(),
                t.ops.len(),
                freq[0],
                exact.map_or(-1, |n| n as i64)
            );
            block += 1;
        },
        |_| {},
    );
    assert_eq!(block, 431);
}

#[cfg(test)]
fn scan_size(x: &[u8]) -> Option<usize> {
    let mut i = 0;
    let mut len = 0;
    while i < x.len() {
        if i + 4 <= x.len() && x[i..i + 4].iter().all(|&b| b == x[i]) {
            len += 4 + *x.get(i + 4)? as usize;
            i += 5;
        } else {
            len += 1;
            i += 1;
        }
    }
    Some(len)
}

#[test]
fn check_all_short_words() {
    let mut bad = 0;
    let mut passed = 0;
    let mut expansions = 0;
    for (alphabet, limit) in [(&[0u8, 1, 4, 255][..], 8usize), (&[0u8, 255][..], 12usize)] {
        for n in 1..=limit {
            for mut code in 0..alphabet.len().pow(n as u32) {
                let x: Vec<_> = (0..n)
                    .map(|_| {
                        let b = alphabet[code % alphabet.len()];
                        code /= alphabet.len();
                        b
                    })
                    .collect();
                let mut rotations: Vec<_> = (0..n).collect();
                rotations.sort_by_key(|i| [&x[*i..], &x[..*i]].concat());
                let l: Vec<_> = rotations.iter().map(|&i| x[(i + n - 1) % n]).collect();
                let primary = rotations.iter().position(|&r| r == 0).unwrap();
                let (freq, _, _, claim, _) = predict(&l, primary as u32);
                assert_eq!(freq, direct(&x));
                let actual = scan_size(&x);
                if actual.is_none() {
                    bad += 1;
                }
                if let Some(size) = claim {
                    passed += 1;
                    assert_eq!(Some(size), actual);
                    if size != n {
                        expansions += 1;
                    }
                }
            }
        }
    }
    assert!(bad > 0 && expansions > 0);
    println!("malformed tails {bad}, certificates {passed}, changed sizes {expansions}");
}
