#![forbid(unsafe_code)]
mod builder;
use mibz2::bwt::{InverseBwt, Plain};
fn main() {
    let mut control = Plain::default();
    let mut b = builder::Builder::default();
    let (mut accepted, mut fallback) = (0, 0);
    assert!(!b.build::<true>(&[], 0, 0));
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
                assert!(!b.build::<true>(&r, n, n));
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
                    if b.build::<true>(&r, n, p) {
                        assert_eq!(b.check(n as usize), reference, "L={l:?}, p={p}");
                        accepted += 1
                    } else {
                        fallback += 1
                    }
                }
            }
        }
    }
    println!(
        "accepted {accepted} exact, fallback {fallback}; capacity {} bytes, final {:?}",
        b.memory(),
        b.fingerprint()
    )
}
