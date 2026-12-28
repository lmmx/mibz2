use super::closed::{closed, FILL, START};
use super::quick::Quick;
use super::tree::{Build, Canon, Tree};
use crate::placed::contiguous::rev_tests::{env, tree, Rng};
use std::sync::atomic::Ordering::Relaxed;

/// Tables of every shape between closed pages, over junk, held to what `tree::Build` promises the assembly and to the plain arrays
#[test]
fn review_builder() {
    let (seed, cases) = (env("SEED", 1), env("CASES", 20_000));
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut most = 0usize;
    for start in 0..2 {
        START.store(start, Relaxed);
        let mut quick = closed(Quick::default);
        for case in 0..cases {
            FILL.store(rng.below(256), Relaxed);
            let alpha = [3, 4, 257, 258, 256, 3 + rng.below(256)][rng.below(6)];
            let l: Vec<u8> = match rng.below(9) {
                0 => vec![1 + rng.below(20) as u8; alpha],
                1 => (0..alpha).map(|_| 1 + rng.below(20) as u8).collect(),
                2 => (0..alpha).map(|_| 11 + rng.below(10) as u8).collect(),
                3 => (0..alpha).map(|_| 19 + rng.below(2) as u8).collect(),
                4 => (0..alpha).map(|i| (1 + i * 20 / alpha).min(20) as u8).collect(),
                5 => (0..alpha).map(|i| (i + 1).min(20) as u8).collect(),
                6 => {
                    let a = 8 + rng.below(5);
                    (0..alpha).map(|_| if rng.one(12) { 13 + rng.below(8) } else { a } as u8).collect()
                }
                // one to a few of each length from 10 on, so that every border has its widest level
                7 => {
                    let mut l = Vec::new();
                    let first = 1 + rng.below(11);
                    for x in first..=20 {
                        (0..1 + rng.below(40)).for_each(|_| l.push(x as u8));
                    }
                    l.truncate(alpha);
                    while l.len() < alpha { l.push(20) }
                    for i in (1..alpha).rev() { l.swap(i, rng.below(i + 1)) }
                    l
                }
                _ => tree(&mut rng, alpha),
            };
            let mut t: Box<Tree> = closed(|| {
                let p = unsafe { std::alloc::alloc(std::alloc::Layout::new::<Tree>()) }.cast::<Tree>();
                unsafe { Box::from_raw(p) }
            });
            let used = t.used;
            quick.build(&l, &mut t);
            assert_eq!(t.used, used);
            assert_eq!(t.alpha as usize, alpha);
            for (i, &e) in t.root.iter().enumerate() {
                if e & 255 != 0 {
                    let (bits, n) = (e & 63, (e >> 6) & 3);
                    assert!((1..=10).contains(&bits) && (1..=3).contains(&n), "{case} root {i}: {e:x}");
                    let k: u32 = (0..n).map(|k| u32::from(t.len[(e >> (8 + 8 * k) & 255) as usize])).sum();
                    assert_eq!(k, bits, "{case} root {i}: {e:x} of {l:?}");
                } else {
                    let (d, at) = (64 - (e >> 8 & 255), (e >> 16) as usize);
                    assert!((1..=10).contains(&d) && at + (1 << d) <= t.sub.len(), "{case} root {i}: {e:x}");
                    most = most.max(at + (1 << d));
                    for &c in &t.sub[at..at + (1 << d)] {
                        assert!(matches!((c & 63, c >> 6 & 3), (0, 0)) && c >> 8 <= 20 || (11..=20).contains(&(c & 63)) && c >> 6 & 3 == 1, "{case} root {i} cell {c:x}");
                    }
                }
            }
            let (plain, _) = Canon::new(&l);
            for k in 0..3000 {
                let bits = if k < 1500 { rng.below(1 << 20) as u32 } else { (rng.below(1024) as u32) << 10 | [0, 1, 1023, 512, rng.below(1024) as u32][rng.below(5)] };
                assert_eq!(t.walk(bits), plain.walk(bits), "{case}: {bits:020b} of {l:?}");
            }
        }
    }
    eprintln!("seed {seed}: {} tables, cells up to {most} of {}", 2 * cases, Tree::default().sub.len());
}
