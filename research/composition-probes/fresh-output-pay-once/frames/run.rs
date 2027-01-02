// run FILE WORKERS CALLS [WARM]: decode_direct_within, one line a call: hash, fallback, faults beyond the output, peak RSS in KiB
use std::hash::Hasher;
#[repr(C)] struct Ru { ut:[i64;2], st:[i64;2], maxrss:i64, ix:i64, id:i64, is:i64, minflt:i64, rest:[i64;9] }
extern "C" { fn getrusage(w:i32, r:*mut Ru)->i32; }
fn ru() -> (i64, i64) { unsafe { let mut r: Ru = std::mem::zeroed(); getrusage(0, &mut r); (r.minflt, r.maxrss) } }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let data = std::fs::read(&a[1]).unwrap();
    let t: usize = a[2].parse().unwrap(); let n: usize = a[3].parse().unwrap(); let quiet = a.get(4).is_some();
    for i in 0..n {
        let f = ru().0; let v = mibz2::placed::contiguous::decode_direct_within(&data, t, usize::MAX, usize::MAX).unwrap(); let g = ru();
        let h = if quiet { 0 } else { let mut h = std::collections::hash_map::DefaultHasher::new(); h.write(&v.0); h.finish() };
        println!("call {} w {t} out {} hash {h:016x} fallback {} beyond {} rss {}", i + 1, v.0.len(), v.1, g.0 - f - (v.0.len() as i64 + 4095) / 4096, g.1);
    }
}
