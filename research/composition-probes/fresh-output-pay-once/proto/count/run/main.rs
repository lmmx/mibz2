use std::hash::{BuildHasher, Hasher};
#[repr(C)] struct Ru { ut:[i64;2], st:[i64;2], maxrss:i64, ix:i64, id:i64, is:i64, minflt:i64, rest:[i64;9] }
extern "C" { fn getrusage(w:i32, r:*mut Ru)->i32; }
fn flt() -> i64 { unsafe { let mut r: Ru = std::mem::zeroed(); getrusage(0, &mut r); r.minflt } }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let data = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap(); let n: usize = a.get(3).map_or(1, |s| s.parse().unwrap());
    for _ in 0..n {
        let f = flt(); let v = mibz2::placed::contiguous::decode_direct_within(&data, t, usize::MAX, usize::MAX).unwrap(); let g = flt();
        let mut h = std::hash::BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default().build_hasher(); h.write(&v.0);
        let c: Vec<usize> = mibz2::placed::contiguous::CT.iter().map(|x| x.swap(0, std::sync::atomic::Ordering::Relaxed)).collect();
        println!("sh {} w {t} out {} hash {:016x} fallback {} beyond-output {} lent y/q/s/l {:?} found none {:?} most on the shelf {:?} read twice {}", 0, v.0.len(), h.finish(), v.1, g-f-(v.0.len() as i64+4095)/4096, &c[..4], &c[4..8], &c[8..12], c[12]);
    }
}
