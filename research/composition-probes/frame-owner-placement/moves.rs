//! Check the mover against an independent bytewise grammar with red zones.
#![forbid(unsafe_code)]
type Run = (u32, u8, u8);
include!("settle.rs");

fn check(raw: &[u8]) -> bool {
    let mut runs = vec![];
    let mut expected = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        if raw[i..].starts_with(&[b; 4]) {
            let Some(&x) = raw.get(i + 4) else {
                return false;
            };
            runs.push((i as u32, b, x));
            expected.resize(expected.len() + 4 + x as usize, b);
            i += 5;
        } else {
            expected.push(b);
            i += 1;
        }
    }
    let n = raw.len();
    let m = expected.len();
    let room = n.max(m);
    let mut a = vec![0xcd; room + 53];
    a[19..19 + n].copy_from_slice(raw);
    settle(&mut a[19..19 + room], n, m, &runs);
    assert_eq!(&a[19..19 + m], expected.as_slice());
    assert!(a[..19].iter().chain(&a[19 + room..]).all(|b| *b == 0xcd));
    true
}

fn main() {
    let mut n = 0;
    for l in 0..=17 {
        let mut r = vec![0; l];
        for k in 0..1u32 << l {
            for (j, x) in r.iter_mut().enumerate() {
                *x = ((k >> j) & 1) as u8;
            }
            n += usize::from(check(&r));
        }
    }
    println!("{n} complete binary inputs through 17");
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            let mut r = vec![2, 2, 2, 2, a];
            r.extend_from_slice(b"abc");
            r.extend([33, 33, 33, 33, b]);
            r.extend_from_slice(b"xyz");
            assert!(check(&r));
        }
    }
    println!("65536 count pairs");
    let mut x = 403927192813074u64;
    let mut rand = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for t in 0..20000 {
        let mut r = Vec::new();
        for q in 0..=rand() % 128 {
            for j in 0..rand() % 17 {
                r.push(151 + (j % 3) as u8);
            }
            let b = (q % 149) as u8;
            let x = if t % 4 == 0 {
                rand() as u8
            } else {
                ((rand() % 5) as u8).saturating_sub(2)
            };
            r.extend([b, b, b, b, x]);
        }
        assert!(check(&r));
    }
    println!("20000 mixed-sign and growth programs");
    for gap in [0, 1, 15, 16, 17, 65535, 65536, 65537, 899970] {
        for count in [0, 1, 2, 6, 255] {
            let mut r = vec![1, 1, 1, 1, 0];
            r.extend((0..gap).map(|i| 33 + (i % 7) as u8));
            r.extend([
                33, 33, 33, 33, count, 2, 2, 2, 2, 0, 3, 3, 3, 3, 0, 4, 4, 4, 4, 0,
            ]);
            assert!(check(&r));
        }
    }
    println!("45 tile seams");
}
