//! Exact single-epoch direct-route driver matching public decode_parallel's budget path.
//! Usage: direct_budget FILE WORKERS [REPS]
fn fnv1a_words(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
        let mut b = [0u8; 8];
        b[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
    }) ^ bytes.len() as u64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let w: usize = a[2].parse().unwrap();
    let reps: usize = a.get(3).map_or(1, |s| s.parse().unwrap());
    let mut last_len = 0;
    let mut last_h = 0;
    for _ in 0..reps {
        let (out, fallback) =
            mibz2::placed::contiguous::decode_direct_within(&data, w, 1 << 30, 1 << 30).unwrap();
        assert!(!fallback, "unexpected fallback");
        last_len = out.len();
        last_h = fnv1a_words(&out);
    }
    println!("len={last_len} fnv={last_h:016x} fallback=false");
}
