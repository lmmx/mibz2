use mibz2::pooled::decode_pooled_with;
use std::{env, fs, time::Instant};
fn sum(b: &[u8]) -> u64 {
    let mut x = 0u64;
    let mut parts = b.chunks_exact(8);
    for w in &mut parts {
        x = x.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    let mut end = [0; 8];
    let r = parts.remainder();
    end[..r.len()].copy_from_slice(r);
    x.wrapping_add(u64::from_le_bytes(end))
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let data = fs::read(&a[1]).unwrap();
    if a[2] == "verify" {
        let mut z = vec![];
        let result = decode_pooled_with(&data, 4, 3, |b| z.extend_from_slice(b));
        if let Err(e) = result {
            println!("{e:?}");
            std::process::exit(3)
        }
        fs::write(&a[3], z).unwrap();
        return;
    }
    let w: usize = a[2].parse().unwrap();
    let d = data.repeat(4);
    for _ in 0..a[3].parse::<usize>().unwrap() {
        let (mut bytes, mut hash) = (0usize, 0u64);
        let t = Instant::now();
        decode_pooled_with(&d, 4.max(w + 1), w, |b| {
            bytes += b.len();
            hash = hash.wrapping_add(sum(b));
        })
        .unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.;
        assert_eq!(bytes, 838800784);
        println!("{w},{ms:.4},{bytes},{hash:016x}");
    }
}
