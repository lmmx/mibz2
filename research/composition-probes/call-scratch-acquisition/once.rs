//! One forced direct-route call in this process: ms, minor faults past the output's pages, hash
extern "C" {
    fn prctl(o: i32, a: u64, b: u64, c: u64, d: u64) -> i32;
}
fn faults() -> i64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    s.rsplit(") ").next().unwrap().split(' ').nth(7).unwrap().parse().unwrap()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    // SAFETY: PR_SET_THP_DISABLE takes integers only
    unsafe { prctl(41, 1, 0, 0, 0) };
    let d = std::fs::read(&a[1]).unwrap();
    let t = a[2].parse().unwrap();
    let (b, t0) = (faults(), std::time::Instant::now());
    let r = mibz2::placed::contiguous::decode_direct_within(&d, t, usize::MAX, usize::MAX);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let extra = faults() - b;
    match r {
        Ok((o, fell)) => {
            let mut h = 0u64;
            for c in o.chunks(8) {
                let mut w = [0; 8];
                w[..c.len()].copy_from_slice(c);
                h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
            }
            println!("{ms:.3} {} {h:016x} {} {}", extra - (o.len() / 4096) as i64, o.len(), fell as u8);
        }
        Err(e) => println!("{ms:.3} {extra} err:{e} 0 1"),
    }
}
