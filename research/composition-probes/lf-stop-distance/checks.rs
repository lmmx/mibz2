use super::*;
use crate::Kernels;

fn check(tt: &mut TVector, p: u32, s: &mut SegScratch) {
    let keep = tt.0.clone();
    let mut plain = Vec::new();
    walk_back(tt, p, &mut plain);
    let mut got = vec![0x82; tt.len() + 7];
    walk(tt, p, &mut got, s);
    assert_eq!(got, plain);
    assert_eq!(tt.0, keep);
    assert_eq!(s.bufs.len(), 1);
    assert!(s.bufs[0].len() >= tt.len() + S * Q);
    assert!(s.next.iter().all(|&j| j < S));
}

// Construct an arbitrary ordered sequence of inter-anchor distances.
// This covers more permutations than can occur in production.
fn prescribed(payload: &[usize; S], primary: usize) -> TVector {
    let n = payload.iter().sum::<usize>() + S;
    let anchors: [usize; S] = std::array::from_fn(|i| (primary + i * n / S) % n);
    let mut free = vec![true; n];
    for &a in &anchors {
        free[a] = false;
    }
    let mut unused = (0..n).filter(|&i| free[i]);
    let mut table = vec![0; n];
    for (i, &count) in payload.iter().enumerate() {
        let mut r = anchors[i];
        for _ in 0..count {
            let to = unused.next().unwrap();
            table[r] = (to as u32) << 8 | ((r * 13 + i) & 255) as u32;
            r = to;
        }
        table[r] = (anchors[(i + 1) % S] as u32) << 8 | ((r * 97 + i) & 255) as u32;
    }
    assert_eq!(unused.next(), None);
    TVector(table)
}

#[test]
fn small() {
    let mut sizes = [0; S];
    sizes[S - 1] = Q * 2 + 5;
    sizes[S - 2] = Q;
    sizes[S - 3] = Q - 1;
    let mut tt = prescribed(&sizes, 13);
    check(&mut tt, 13, &mut SegScratch::default());
}

#[test]
fn final_offsets() {
    let mut s = SegScratch::default();
    for shift in 0..Q {
        let sizes = std::array::from_fn(|i| (i + shift) % Q + Q * ((i / 23 + shift) % 4));
        let mut tt = prescribed(&sizes, shift);
        check(&mut tt, shift as u32, &mut s);
    }
}

#[test]
fn draining() {
    let mut s = SegScratch::default();
    for floor in [0, 1, Q - 1, Q, Q + 1] {
        let mut sizes = [floor; S];
        for i in 0..L {
            sizes[S - L + i] = i * Q + i;
        }
        let mut tt = prescribed(&sizes, 1);
        check(&mut tt, 1, &mut s);
    }
    for stalled in [0, 1, 31, 127, S - L, S - 2, S - 1] {
        let mut sizes = [0; S];
        sizes[stalled] = 900_000 - S;
        let mut tt = prescribed(&sizes, 899_999);
        check(&mut tt, 899_999, &mut s);
        assert_eq!(s.bufs[0].len(), 900_000 + S * Q);
    }
}

#[test]
fn unrelated_cycles() {
    let mut s = SegScratch::default();
    for n in [S, S + 1, 65_535, 65_536, 65_537, 99_981, 899_981, 900_000] {
        for stride in [0, 1, 3, 29, 128, 1024, n - 1] {
            let mut tt = TVector(
                (0..n)
                    .map(|r| (((r + stride) % n) as u32) << 8 | (r * 17 % 256) as u32)
                    .collect(),
            );
            check(&mut tt, (n - 1) as u32, &mut s);
            if stride == 29 {
                let mut plain = Vec::new();
                walk_back(&tt, (n / 3) as u32, &mut plain);
                for k in [Kernels::scalar(), Kernels::detect()] {
                    let mut out = Vec::new();
                    ramp_walk(&mut tt, (n / 3) as u32, &mut out, &mut s, k);
                    assert_eq!(out, plain);
                }
            }
        }
    }
}

#[test]
fn permutations() {
    let mut seed = 0xf552_9dfb_a931_832au64;
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    let mut s = SegScratch::default();
    for i in 0..4096 {
        let n = S + draw() % if i % 193 == 0 { 899_489 } else { 3400 };
        let mut tt = TVector(
            (0..n)
                .map(|r| (r as u32) << 8 | (draw() & 255) as u32)
                .collect(),
        );
        for j in 1..n {
            tt.0.swap(j, draw() % (j + 1));
        }
        check(&mut tt, (draw() % n) as u32, &mut s);
    }
}
