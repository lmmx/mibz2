//! Whole words never leave this unit. Addresses are artificial, prevalidated and hot.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod fixture;
use std::hint::black_box as keep;
use std::time::Instant;

const MAX: usize = 1 << 19;
struct Shape {
    n: usize,
    src: usize,
    dst: usize,
}

#[inline(always)]
fn one<const W: usize>(d: &mut [u8], s: &[u8], i: usize) {
    d[i..i + W].copy_from_slice(&s[i..i + W]);
}

#[inline(never)]
fn transfer<const ROUND: bool>(src: &[u8], dst: &mut [u8], shapes: &[Shape]) {
    for shape in shapes {
        let n = shape.n;
        let s = &src[shape.src..shape.src + MAX];
        let d = &mut dst[shape.dst..shape.dst + MAX];
        assert!((17..=MAX).contains(&n));
        if ROUND {
            let mut i = 0;
            while i < n {
                one::<32>(d, s, i);
                i += 32;
            }
        } else if n <= 64 {
            let a = (n - 16).min(16);
            one::<16>(d, s, 0);
            one::<16>(d, s, a);
            one::<16>(d, s, n - 16 - a);
            one::<16>(d, s, n - 16);
        } else {
            let mut i = 0;
            while i + 64 <= n {
                one::<64>(d, s, i);
                i += 64;
            }
            one::<64>(d, s, n - 64);
        }
    }
    keep(dst);
}

fn main() {
    assert!(is_x86_feature_detected!("avx2"));
    let mut words = 0;
    let mut old = 0;
    let mut new = 0;
    let mut bytes = 0;
    let layouts = fixture::read()
        .into_iter()
        .map(|x| {
            words += x.longs.len();
            old += x.moves;
            let mut cursor = 0;
            x.longs
                .iter()
                .enumerate()
                .map(|(i, &n)| {
                    new += n.div_ceil(32);
                    bytes += n;
                    let s = Shape {
                        n,
                        src: (i.wrapping_mul(7919)) & 32767,
                        dst: cursor,
                    };
                    cursor = (cursor + n) & 32767;
                    s
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let data: Vec<u8> = (0..32768 + MAX).map(|i| (19 * i) as u8).collect();
    let mut a = vec![0u8; data.len()];
    let mut b = a.clone();
    let mut sizes = std::collections::BTreeSet::from([MAX]);
    sizes.extend(17..=8192);
    for s in layouts.iter().flatten() {
        sizes.insert(s.n);
    }
    eprintln!(
        "real length range {:?}",
        (
            layouts.iter().flatten().map(|s| s.n).min(),
            layouts.iter().flatten().map(|s| s.n).max()
        )
    );
    for n in sizes {
        let s = [Shape {
            n,
            src: n % 61,
            dst: n % 45,
        }];
        transfer::<false>(&data, &mut a, &s);
        transfer::<true>(&data, &mut b, &s);
        let expected = &data[n % 61..n % 61 + n];
        assert_eq!(&a[n % 45..n % 45 + n], expected);
        assert_eq!(&b[n % 45..n % 45 + n], expected);
        assert_eq!(
            &b[n % 45..n % 45 + n.next_multiple_of(32)],
            &data[n % 61..n % 61 + n.next_multiple_of(32)]
        );
    }
    eprintln!("PB6 size population {words} words, {bytes} bytes, {old} overlapping moves, {new} rounded moves");
    println!("round\tunit\tcount\tns");
    for round in 0..=11 {
        let mut sums = [0; 2];
        for (j, shapes) in layouts.iter().enumerate() {
            for k in 0..2 {
                let q = (round + j + k) % 2;
                let tm = Instant::now();
                if q == 0 {
                    transfer::<false>(keep(&data), &mut a, keep(shapes))
                } else {
                    transfer::<true>(keep(&data), &mut b, keep(shapes))
                }
                sums[q] += tm.elapsed().as_nanos();
            }
        }
        if round == 0 {
            continue;
        }
        println!("{round}\toverlap\t{words}\t{}", sums[0]);
        println!("{round}\trounded\t{words}\t{}", sums[1]);
    }
}
