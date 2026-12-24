//! Damaged inputs on the forced direct route: one line a case (index, output hash or error). Diff two builds.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let mut x = a[2].parse::<u64>().unwrap() | 1;
    let mut rnd = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    for i in 0..a[3].parse::<usize>().unwrap() {
        let mut v = d.clone();
        match i % 4 {
            0 => v.truncate(rnd() as usize % d.len()),
            1 => v.extend((0..rnd() % 9).map(|q| q as u8)),
            _ => for _ in 0..1 + i % 3 { let p = rnd() as usize % v.len(); v[p] ^= 1 << (rnd() % 8); },
        }
        match mibz2::placed::contiguous::decode_direct_within(&v, 3, usize::MAX, usize::MAX) {
            Ok((o, f)) => { let h = o.iter().fold(0u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3)); println!("{i} ok {} {h:x} {f}", o.len()) }
            Err(e) => println!("{i} {e:?}"),
        }
    }
}
