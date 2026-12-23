#![forbid(unsafe_code)]
//! Census and parity certificate, not a timed implementation of the solve.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};

const D: usize = 128;

// Rank of [b, Ab, ..., A^128 b] over F2. A is applied without materializing
// its entries. The first dependent column ends the Krylov sequence.
fn independent(ids: &[u32], rows: &[(usize, usize)]) -> usize {
    let k = rows.len();
    let mut v = vec![1u8; k];
    let mut prefix = vec![0u8; ids.len() + 1];
    let mut basis = vec![None::<Vec<u64>>; k];
    for step in 0..=D {
        let mut bits = vec![0u64; k.div_ceil(64)];
        for (i, &x) in v.iter().enumerate() {
            bits[i / 64] |= (x as u64) << (i % 64);
        }
        let mut next = 0;
        loop {
            while next < bits.len() && bits[next] == 0 {
                next += 1;
            }
            if next == bits.len() {
                return step;
            }
            let j = 64 * next + bits[next].trailing_zeros() as usize;
            if let Some(b) = &basis[j] {
                for (x, y) in bits[next..].iter_mut().zip(&b[next..]) {
                    *x ^= y;
                }
            } else {
                basis[j] = Some(bits);
                break;
            }
        }
        if step < D {
            let mut x = 0;
            for (dst, &id) in prefix[1..].iter_mut().zip(ids) {
                x ^= v[id as usize];
                *dst = x;
            }
            for (vi, &(a, b)) in v.iter_mut().zip(rows) {
                *vi = prefix[a] ^ prefix[b];
            }
        }
    }
    D + 1
}

// Check the compressor's marked cycle and supply *witnesses* for all x.
// No witness value is used to construct A, its bounds or the parity test.
fn witness(t: &[usize], l: &[u8], p: usize) -> (Vec<usize>, Vec<u8>, usize) {
    let n = t.len();
    let mut at = p;
    let mut x = vec![usize::MAX; n];
    let mut raw = vec![0; n];
    let mut period = 0;
    for j in (0..n).rev() {
        raw[j] = l[at];
        at = t[at];
        x[at] = j;
        if at == p && period == 0 {
            period = n - j;
        }
    }
    assert!(period > 0 && n.is_multiple_of(period));
    (x, raw, period)
}

fn census(t: &[usize], l: &[u8], p: usize, x: &[usize]) -> (usize, u64, u64, usize) {
    let n = l.len();
    let joined = |i: usize| i != p && i + 1 != p && l[i] == l[i + 1];
    let mut rows = Vec::new();
    let mut ids = vec![u32::MAX; n - 1];
    let mut predecessor = vec![None; n - 1];
    let mut terminals = vec![0u32; n];
    for i in 0..n {
        if i != p && (i == 0 || !joined(i - 1)) {
            rows.push((i, t[i]));
        }
        if i + 1 < n {
            terminals[i + 1] = terminals[i];
            if joined(i) {
                assert_eq!(t[i] + 1, t[i + 1]);
                assert!(predecessor[t[i]].replace(i).is_none());
            } else {
                terminals[i + 1] += 1;
            }
        }
    }
    let k = rows.len();
    assert_eq!(terminals[n - 1] as usize, k);
    let mut g = Vec::new();
    for end in 0..n - 1 {
        if !joined(end) {
            let mut j = end;
            loop {
                assert_eq!(ids[j], u32::MAX);
                ids[j] = g.len() as u32;
                match predecessor[j] {
                    Some(i) => j = i,
                    None => break,
                }
            }
            g.push(x[end + 1] as i64 - x[end] as i64);
        }
    }
    let mut prefix = vec![0i64; n];
    for i in 0..n - 1 {
        prefix[i + 1] = prefix[i] + g[ids[i] as usize];
    }
    let mut scatter = vec![0u8; n];
    let (mut lower, mut upper) = (0u64, 0u64);
    for &(i, j) in &rows {
        assert_eq!(prefix[i] - prefix[j], 1);
        lower += terminals[i].abs_diff(terminals[j]) as u64;
        upper += i.abs_diff(j).min(k) as u64;
    }
    for i in 0..n {
        let slot = usize::try_from(prefix[t[i]] - prefix[p]).unwrap();
        assert_eq!(slot, x[t[i]]);
        scatter[slot] = l[i];
    }
    assert!(lower <= upper);
    // Reconstruct independently from the witness coordinates.
    for i in 0..n {
        assert_eq!(scatter[x[t[i]]], l[i]);
    }
    (k, lower, upper, independent(&ids, &rows))
}

fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let costs = include_str!("../../../cost-map/results/block-costs.tsv");
    let mut routing = costs.lines().skip(1);
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let kern = Kernels::detect();
    let mut out = Vec::new();
    println!("block\topen\tn\tperiod\tk\tlower\tupper\trank");
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, kern).unwrap();
        let n = l.len();
        let row: Vec<usize> = routing
            .next()
            .unwrap()
            .split('\t')
            .take(4)
            .map(|v| v.parse().unwrap())
            .collect();
        assert_eq!((idx, n), (row[0], row[2]));
        let mut next = [0usize; 256];
        for j in 1..256 {
            next[j] = next[j - 1] + counts[j - 1] as usize;
        }
        let t: Vec<_> = l
            .iter()
            .map(|&c| {
                let a = &mut next[c as usize];
                *a += 1;
                *a - 1
            })
            .collect();
        let p = b.orig_ptr as usize;
        let (x, raw, period) = witness(&t, &l, p);
        let off = out.len();
        rle::unrle(&raw, &mut out, kern).unwrap();
        assert_eq!(crc::crc32(&out[off..], kern), b.crc);
        assert_eq!(out.len() - off, row[3]);
        let (k, lower, upper, rank) = if row[1] == 1 {
            assert_eq!(period, n);
            census(&t, &l, p, &x)
        } else {
            (0, 0, 0, 0)
        };
        println!(
            "{idx}\t{}\t{n}\t{period}\t{k}\t{lower}\t{upper}\t{rank}",
            row[1]
        );
        syms = b.syms;
        idx += 1;
    }
    assert_eq!(idx, 431);
    assert!(routing.next().is_none());
    assert!(mibz2::decode(&data).unwrap() == out);
}

#[cfg(test)]
mod tests {
    use super::independent;

    #[test]
    fn krylov_stops_at_first_dependence() {
        // Identity with two rows and b=(1,1).
        assert_eq!(independent(&[0, 1], &[(1, 0), (2, 1)]), 1);
        // Triangular rows [1,1] and [0,1] give Ab=(0,1), A^2 b=b.
        assert_eq!(independent(&[0, 1], &[(2, 0), (2, 1)]), 2);
        // Class 0 occurs twice in the first interval and cancels mod 2.
        assert_eq!(independent(&[0, 1, 0], &[(3, 0), (0, 1)]), 1);
        // A shift through three u64 limbs, then truncated at the rank cap.
        let ids: Vec<u32> = (0..145).collect();
        let rows: Vec<_> = (0usize..145).map(|i| (i, i.saturating_sub(1))).collect();
        assert_eq!(independent(&ids, &rows), 129);
    }
}
