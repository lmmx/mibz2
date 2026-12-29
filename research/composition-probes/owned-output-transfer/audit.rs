//! Differential checks. Public oracle at one thread is outside direct admission.
#![forbid(unsafe_code)]
use std::io::Write;
fn encode(src: &[u8]) -> Vec<u8> {
    let mut z = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
    z.write_all(src).unwrap();
    z.finish().unwrap()
}
fn main() {
    let mut stream = Vec::new();
    let mut raw = Vec::new();
    let mut boundaries = vec![];
    let mut rng = 47u64;
    for n in [
        899981, 1, 17, 4095, 4096, 4097, 65535, 65536, 65537, 900000, 12, 900000, 257,
    ] {
        let chunk: Vec<u8> = (0..n)
            .map(|i| {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                if i % 71 < 9 {
                    b'A'
                } else {
                    b'a' + ((rng >> 58) % 13) as u8
                }
            })
            .collect();
        boundaries.push(stream.len());
        stream.extend(encode(&chunk));
        raw.extend(chunk);
    }
    for n in [1, 2, 4, 10] {
        let (mut first, _) = mibz2::forced(&stream, n).unwrap();
        let (mut second, _) = mibz2::forced(&stream, n).unwrap();
        assert!(first == raw && second == raw);
        first.fill(41);
        first.push(4);
        assert!(second == raw);
        second.clear();
        assert_eq!(first[0], 41);
    }
    let mut cases = 0;
    let mut exact = 0;
    let mut errors = 0;
    let mut check = |v: &[u8]| {
        let want = mibz2::decode_parallel(v, 1);
        let direct = mibz2::forced(v, 4);
        if let Some((bytes, _)) = direct {
            assert!(
                want.as_ref().is_ok_and(|w| *w == bytes),
                "bad accepted {cases}"
            );
            exact += 1;
        } else {
            let recovered = mibz2::decode_parallel(v, 4);
            assert!(want == recovered, "bad recovery {cases}");
        }
        errors += usize::from(want.is_err());
        cases += 1;
    };
    for i in boundaries {
        for n in [0, 1, 3, 4, 11] {
            check(&stream[..i + n]);
        }
        for off in [0, 3, 5, 10, 13, 15, 17] {
            stream[i + off] ^= 0x40;
            check(&stream);
            stream[i + off] ^= 0x40;
        }
    }
    check(&stream);
    for i in 1..=12 {
        check(&stream[..stream.len() - i]);
    }
    for i in 0..64 {
        let p = (i * 193939 + 99) % stream.len();
        stream[p] ^= 1 << (i % 8);
        check(&stream);
        stream[p] ^= 1 << (i % 8);
    }
    println!("{cases} cases, {errors} errors, {exact} direct successes");
}
