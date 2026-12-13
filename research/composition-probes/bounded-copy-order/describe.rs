#![forbid(unsafe_code)]
//! Post-screen deterministic counts on CJ histories, no timings.
#[allow(dead_code)]
mod lengths {
    include!(concat!(env!("CJ"), "/lengths.rs"));
}
use lengths::{Book, Request, Width};

fn runs(copies: &[Request], step: usize) -> usize {
    copies
        .chunks(step)
        .map(|chunk| {
            let mask = chunk
                .iter()
                .fold(0u8, |m, r| m | (1 << Width::Hybrid.bucket(r.n)));
            mask.count_ones() as usize
        })
        .sum()
}

fn main() {
    let input = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut cur = &input[..];
    let (mut natural, mut batches, mut local, mut full) = (0, 0, 0, 0);
    let (mut internal, mut cross, mut links, mut largest) = (0, 0, 0, 0);
    for i in 0..431 {
        let b = Book::load(&mut cur, i);
        let f = b.forms();
        let copies = f.copies;
        natural += usize::from(!copies.is_empty())
            + copies
                .windows(2)
                .filter(|p| Width::Hybrid.bucket(p[0].n) != Width::Hybrid.bucket(p[1].n))
                .count();
        local += runs(&copies, 256);
        full += runs(&copies, usize::MAX);
        batches += copies.len().div_ceil(256);
        largest = largest.max(b.bytes());
        let mut writer = vec![0u32; b.size];
        for (j, r) in copies.iter().enumerate() {
            let mut last = 0;
            for &id in &writer[r.src..r.src + r.n] {
                if id > 0 {
                    links += usize::from(last != id);
                    if (id as usize - 1) / 256 == j / 256 {
                        internal += 1
                    } else {
                        cross += 1
                    }
                }
                last = id;
            }
            writer[r.dst..r.dst + r.n].fill(j as u32 + 1);
        }
    }
    assert!(cur.is_empty());
    println!("natural runs {natural}, batches {batches}, nonempty lanes local {local} full {full}");
    println!(
        "donor links {links}, internal bytes {internal}, cross {cross}, largest compact {largest}"
    );
    assert_eq!(links, 2_507_784);
    assert_eq!(internal + cross, 149_810_023);
}
