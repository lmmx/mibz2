// Standalone semantic oracle; the slow builder is independent of Fast.
// Every ten-bit prefix and every reachable subtable cell is compared.
// Reuse both allocations across alphabets, including bad and incomplete trees.
#![allow(dead_code)]
mod fast;
mod layout;
mod quick;
mod tree;
use quick::Quick;
use tree::{Build, Plain, Tree, NO_END};
fn check(a: &Tree, b: &Tree) {
    assert_eq!(a.alpha, b.alpha);
    assert_eq!(a.len, b.len);
    assert_eq!(a.end, b.end);
    if a.end != NO_END {
        assert_eq!(a.end_len, b.end_len);
    }
    for (&x, &y) in a.root.iter().zip(&b.root) {
        assert_eq!(x as u8, y as u8);
        if x as u8 != 0 {
            let mask = (1u64 << (8 * (x >> 6 & 3))) - 1;
            assert_eq!(u64::from((x ^ y) >> 8) & mask, 0);
        } else {
            let depth = |e: u32| 64 - ((e >> 8) & 255);
            let d = depth(x).max(depth(y));
            assert!((1..=10).contains(&d));
            for suffix in 0..1usize << d {
                let get = |t: &Tree, e: u32| t.sub[(e >> 16) as usize + (suffix >> (d - depth(e)))];
                assert_eq!(get(a, x), get(b, y));
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let audit = args[1] == "audit";
    let mut cases = Vec::new();
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let mut f = line.split_whitespace();
        let rows: usize = f.nth(1).unwrap().parse().unwrap();
        let hex = f.nth(1).unwrap();
        let lens: Vec<_> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        if audit || rows >= 65536 {
            cases.push(lens);
        }
    }
    let real = cases.len();
    if audit {
        let mut state = 73450192u64;
        let mut draw = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as usize % n
        };
        for a in 3..=258 {
            for l in 1..=20 {
                cases.push(vec![l; a]);
            }
            for _ in 0..64 {
                let min = 1 + draw(15);
                cases.push((0..a).map(|_| (min + draw(21 - min)) as u8).collect());
            }
        }
    }
    let mut builder = Quick::default();
    let mut a = Tree::default();
    let mut b = Tree::default();
    for lens in &cases {
        builder.build(lens, &mut a);
        std::hint::black_box(&a);
        if audit {
            Plain.build(lens, &mut b);
            check(&a, &b);
        }
    }
    println!("real {real} generated {} audit {audit}", cases.len() - real);
}
