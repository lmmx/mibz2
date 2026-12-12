#![forbid(unsafe_code)]
mod schedule;
use schedule::*;
// Exhaust the lattice of candidate starts directly using reachability.
fn possible(s: usize, t: usize, w: usize, b: usize, last: bool) -> bool {
    let end = if last { t.div_ceil(w) } else { t / w };
    let mut ways = vec![s];
    if s / w >= end {
        return false;
    }
    for i in s / w + 1..end {
        ways = (i * w..(i + 1) * w)
            .filter(|&x| x < t && ways.iter().any(|&a| a < x && x <= a + b))
            .collect();
    }
    ways.iter().any(|&x| x < t && t <= x + b)
}
fn check(s: usize, t: usize, w: usize, b: usize, last: bool) {
    let mut i = s / w;
    let mut prev = None;
    positions(s, t, w, b, last, |idx, x| {
        assert_eq!(idx, i);
        i += 1;
        assert_eq!(x / w, idx);
        assert!(x >= s && x < t);
        if let Some(a) = prev {
            assert!(a < x && x <= a + b);
        } else {
            assert_eq!(s, x);
        }
        prev = Some(x);
    });
    assert_eq!(i, if last { t.div_ceil(w) } else { t / w });
    assert!(prev.unwrap() + b >= t);
}
fn main() {
    let (mut trials, mut universal, mut fragile) = (0, 0, 0);
    for w in 1..=19 {
        for b in w..=3 * w {
            let mut sums = vec![false; w * 7 + 2];
            sums[0] = true;
            for d in 1..sums.len() {
                sums[d] = (w..=d.min(b)).any(|k| sums[d - k]);
                let mut ok = true;
                for p in 0..w {
                    let s = 2 * w + p;
                    let t = s + d;
                    let exists = possible(s, t, w, b, false);
                    assert_eq!(exists, feasible(s, t, w, b));
                    assert!(possible(s, t, w, b, true));
                    if exists {
                        check(s, t, w, b, false)
                    } else {
                        ok = false;
                    }
                    if exists && !fits(d, w, b) {
                        fragile += 1;
                    }
                    check(s, t, w, b, true);
                    trials += 1;
                }
                assert_eq!(ok, sums[d]);
                assert_eq!(ok, fits(d, w, b));
                universal += usize::from(ok);
                if b > w {
                    let h = threshold(w, b);
                    if d >= h {
                        assert!(ok);
                    }
                    let pad = extend(d, w, b);
                    assert!(pad < w && fits(d + pad, w, b));
                    for i in 0..pad {
                        assert!(!fits(d + i, w, b));
                    }
                }
            }
        }
    }
    assert!(feasible(23, 56, 24, 32));
    assert!(!feasible(0, 33, 24, 32));
    println!("trials {trials} phase-independent lengths {universal} successful phase-specific plans {fragile}");
}
