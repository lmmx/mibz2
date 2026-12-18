// Run natively, under a real process limit and under Miri.
#[path = "zero.rs"]
mod demand_zero;
use demand_zero::try_zeroed;

fn roundtrip(n: usize) {
    let bytes = try_zeroed(n).unwrap();
    assert_eq!((bytes.len(), bytes.capacity()), (n, n));
    assert!(bytes.iter().all(|&b| b == 0));
    let mut out = bytes;
    for (i, b) in out.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(157);
    }
    out.reserve(n + 3);
    assert!(out
        .iter()
        .enumerate()
        .all(|(i, &b)| b == (i as u8).wrapping_mul(157)));
    out.truncate(n / 2);
    out.shrink_to_fit();
    assert_eq!(out.len(), n / 2);
}

fn main() {
    if std::env::args().nth(1).is_some() {
        assert!(try_zeroed(1 << 30).is_none());
        roundtrip(1 << 20);
        println!("null allocation recovered");
        return;
    }
    for n in [
        0, 1, 2, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 255, 256, 257, 4095, 4096, 4097,
    ] {
        roundtrip(n);
    }
    assert!(try_zeroed(usize::MAX).is_none());
    assert!(try_zeroed(isize::MAX as usize + 1).is_none());
    let mut v = 0x921ac7dd85de7335_u64;
    for _ in 0..if cfg!(miri) { 16 } else { 8192 } {
        v ^= v << 13;
        v ^= v >> 7;
        v ^= v << 17;
        let n = (v as usize) % if cfg!(miri) { 64 } else { 65536 };
        roundtrip(n)
    }
    println!("allocation + growth + shrink + drop checks passed");
}
