//! exact FILE.. : the direct route's bytes against `bzip2 -dc`, and seeded one-bit damage against `decode`
fn main() {
    for f in std::env::args().skip(1) {
        let z = std::fs::read(&f).unwrap();
        let want = std::process::Command::new("bzip2").args(["-dc", &f]).output().unwrap().stdout;
        let mut dst = vec![0xadu8; want.len() + 64];
        let n = mibz2::placed::contiguous::try_decode_into(&z, &mut dst, 4).expect("accepted");
        assert!(n == want.len() && dst[..n] == want[..], "{f}: bytes differ");
        let (mut x, mut refused, mut same) = (0x9e3779b97f4a7c15u64, 0, 0);
        let muts = if z.len() < 4_000_000 { 24 } else { 0 };
        for _ in 0..muts {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            let mut bad = z.clone();
            let bit = (x % (bad.len() as u64 * 8)) as usize;
            bad[bit / 8] ^= 1 << (bit % 8);
            match mibz2::placed::contiguous::try_decode_into(&bad, &mut dst, 4) {
                None => refused += 1,
                Some(n) => { assert!(mibz2::decode(&bad).is_ok_and(|o| o == dst[..n]), "{f}: damage differs"); same += 1; }
            }
        }
        println!("{f}\t{n}\texact\trefused {refused}\tsame {same}");
    }
}
