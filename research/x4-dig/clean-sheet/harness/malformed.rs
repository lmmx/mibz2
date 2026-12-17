//! x4-dig: malformed-input parity. For truncations and bit flips of Wikidata x4, print what the
//! direct attempt returns (None, or Some + FNV hash) and what mibz2::decode returns, and assert
//! that an accepted attempt equals decode's Ok output. Run on base and arm builds and diff.
fn fnv(b: &[u8]) -> u64 { b.iter().fold(0xcbf29ce484222325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3)) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let one = std::fs::read(&a[1]).unwrap();
    let data: Vec<u8> = (0..4).flat_map(|_| one.iter().copied()).collect();
    let n = data.len();
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    for cut in [1usize, 1000, n / 3, n / 2 + 7] { cases.push((format!("trunc-{cut}"), data[..n - cut].to_vec())); }
    for (i, pos) in [n / 5, n / 2, 3 * n / 4, n - 3].into_iter().enumerate() {
        let mut b = data.clone(); b[pos] ^= 1 << (i % 8); cases.push((format!("flip-{pos}"), b));
    }
    for (name, b) in cases {
        let att = mibz2::dig_attempt(&b, 4);
        let dec = mibz2::decode(&b);
        if let (Some((o, _)), Ok(d)) = (&att, &dec) { assert!(o == d, "{name}: attempt differs from decode"); }
        assert!(!(att.is_some() && dec.is_err()), "{name}: attempt accepted a stream decode rejects");
        println!("{name} attempt {} decode {}", att.map(|(o, _)| format!("{} {:x}", o.len(), fnv(&o))).unwrap_or("None".into()),
            match dec { Ok(d) => format!("ok {} {:x}", d.len(), fnv(&d)), Err(e) => format!("err {e:?}") });
    }
}
