#![forbid(unsafe_code)]
mod fringebuild;
use mibz2::bwt::{InverseBwt, Plain};
fn test() {
    const T: u32 = 16;
    let mut direct = fringebuild::Book::<T>::default();
    let mut control = Plain::default();
    let mut b = fringebuild::Book::<T>::default();
    let (mut accepted, mut fallback) = (0, 0);
    assert!(!b.starts(&[], 0, 0));
    for (q, lim) in [(2usize, 9), (3, 7)] {
        for n in 1..=lim {
            for mut z in 0..q.pow(n) {
                let mut l = Vec::new();
                let mut r = Vec::new();
                for _ in 0..n {
                    let c = (z % q) as u8;
                    z /= q;
                    if l.last() == Some(&c) {
                        *r.last_mut().unwrap() += 1
                    } else {
                        r.push((c as u16) << 8 | 1)
                    }
                    l.push(c)
                }
                let mut order: Vec<_> = (0..l.len()).collect();
                order.sort_by_key(|&i| l[i]);
                let mut counts = [0; 256];
                for &c in &l {
                    counts[c as usize] += 1
                }
                assert!(!b.starts(&r, n, n));
                for p in 0..n {
                    let mut u = p as usize;
                    let mut reference = Vec::new();
                    for _ in 0..n {
                        u = order[u];
                        reference.push(l[u]);
                    }
                    let mut plain = vec![];
                    control.invert(&l, &counts, p, &mut plain);
                    assert_eq!(plain, reference);
                    if b.index(&r, n, p) {
                        assert_eq!(b.sparse_test(), reference);
                    }
                    if b.starts(&r, n, p) {
                        assert!(direct.build(&r, n, p));
                        b.verify(&direct);
                        assert_eq!(b.test_starts().0, reference, "L={l:?}, p={p}");
                        accepted += 1
                    } else {
                        fallback += 1
                    }
                }
            }
        }
    }
    let mut full = 0;
    let mut seed = 143952588121u64;
    let mut rng = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as u32
    };
    for z in 0..4000 {
        let mut l = vec![];
        let mut r = vec![];
        let mut counts = [0; 256];
        let k = 1 + z % 47;
        for j in 0..k {
            let c = if z % 3 == 0 {
                (j % 2) as u8
            } else {
                (rng() % 7) as u8
            };
            let mut w = match z % 5 {
                0 => [1, 31, 32, 33, 63, 64, 65, 126, 127, 128, 129, 254][rng() as usize % 12],
                1 => 32 * (1 + rng() % 4),
                _ => 1 + rng() % 221,
            };
            counts[c as usize] += w;
            l.extend(std::iter::repeat_n(c, w as usize));
            while w > 0 {
                let take = w.min(127);
                r.push((c as u16) << 8 | take as u16);
                w -= take
            }
        }
        for p in [0, l.len() as u32 - 1, rng() % l.len() as u32] {
            let mut expected = Vec::new();
            control.invert(&l, &counts, p, &mut expected);
            if b.index(&r, l.len() as u32, p) {
                assert_eq!(b.sparse_test(), expected);
            }
            if !b.starts(&r, l.len() as u32, p) {
                fallback += 1;
                continue;
            }
            assert!(direct.build(&r, l.len() as u32, p));
            b.verify(&direct);
            assert_eq!(b.test_starts().0, expected);
            full += 1;
        }
    }
    println!("T={T} 12000 wide/capped checks, {full} accepted");
    println!(
        "accepted {accepted} exact, fallback {fallback}; capacity {} bytes, final counts {:?}",
        b.space()[1] + b.indexed_space() - b.space()[0],
        b.counts()
    )
}
fn main() {
    test()
}
