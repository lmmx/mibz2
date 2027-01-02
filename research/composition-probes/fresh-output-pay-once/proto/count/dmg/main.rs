// dmg FILE WORKERS N SEED: N damaged copies through the direct route and its fallback; one line each
use std::hash::Hasher;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let data = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap(); let n: usize = a[3].parse().unwrap(); let mut s: u64 = a[4].parse().unwrap();
    let mut r = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    for i in 0..n {
        let mut d = data.clone(); let k = (r() % d.len() as u64) as usize;
        match i % 5 { 0 => d[k] ^= 1 << (r() % 8), 1 => d.truncate(k), 2 => { d.splice(k..k, [r() as u8; 3]).for_each(drop); } 3 => { for j in 0..64 { if k + j < d.len() { d[k + j] = r() as u8 } } } _ => { let q = d.len() - 1 - (r() % 40) as usize; d[q] ^= 1 << (r() % 8) } }
        match mibz2::placed::contiguous::decode_direct_within(&d, t, usize::MAX, usize::MAX) {
            Ok(v) => { let mut h = std::collections::hash_map::DefaultHasher::new(); h.write(&v.0); println!("{i} at {k} ok {} {:016x} fallback {}", v.0.len(), h.finish(), v.1) }
            Err(e) => println!("{i} at {k} err {e:?}"),
        }
    }
}
