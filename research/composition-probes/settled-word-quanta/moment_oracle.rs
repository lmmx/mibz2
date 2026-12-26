// Observer only. Polynomial long division and bytewise shifting are
// deliberately independent of the product, shuffle and power tables.
fn check_value(a: &[u8], mut h: u64) {
    for i in (0..32).rev() {
        if h & (1u64 << (32 + i)) != 0 {
            h ^= ((1u64 << 32) | u64::from(POLY)) << i;
        }
    }
    static ZERO: [u8; LIMIT + 4] = [0; LIMIT + 4];
    let got = crate::crc::update_bytewise(h as u32, &ZERO[..a.len() + 4]);
    let want = crate::crc::update_bytewise(0, a);
    assert_eq!(got, want, "word length {}", a.len());
}

fn equality_oracle(a: &[u8]) -> u8 {
    let n = a.len();
    let seen = a[..n - 1].windows(4).any(|w| w.iter().all(|&b| b == w[0]));
    let last = a
        .iter()
        .rev()
        .take(4)
        .take_while(|&&b| b == a[n - 1])
        .count() as u8;
    (u8::from(seen) << 3) | last
}

pub(super) fn check(deep: bool) {
    let mut a = [0u8; LIMIT];
    let mut x = 0x68a1_27d5u32;
    for v in &mut a {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *v = x as u8;
    }
    for n in 129..=LIMIT {
        if deep || n < 513 || n >= LIMIT - 65 || n % 257 == 0 {
            let (h, _) = compute::<true>(&a[..n]);
            let (g, _) = compute::<false>(&a[..n]);
            assert_eq!(h, g);
        }
    }
    for n in 129..=161 {
        let mut a: Vec<_> = (0..n).map(|i| i as u8).collect();
        for j in 0..=n - 4 {
            let old: [u8; 4] = a[j..j + 4].try_into().unwrap();
            a[j..j + 4].fill(0xa7);
            let (_, flags) = compute::<true>(&a);
            assert_eq!(flags >> 3, u8::from(j + 4 < n));
            a[j..j + 4].copy_from_slice(&old);
        }
        for count in 1..=9 {
            a[n - count..].fill(0xe0);
            let (_, flags) = compute::<true>(&a);
            assert_eq!(flags & 7, count.min(4) as u8);
        }
    }
}
