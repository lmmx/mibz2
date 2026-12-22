use std::sync::atomic::Ordering::Relaxed;
fn faults() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    s.rsplit(')').next().unwrap().split_whitespace().nth(7).unwrap().parse().unwrap()
}
// one process, one arm: label mode file; prints decode and drop, median of 5 after one warm-up
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[3]).unwrap();
    mibz2::FUSED_1T.store(std::env::var("FUSED").is_ok(), Relaxed);
    mibz2::PROVISION.store(a[2].parse().unwrap(), Relaxed);
    let mut v = vec![];
    for _ in 0..6 {
        let f = faults();
        for d in &mibz2::DIAG { d.store(0, Relaxed); }
        let t = std::time::Instant::now();
        let out = std::hint::black_box(mibz2::decode(&data).unwrap());
        let d = t.elapsed().as_secs_f64() * 1e3;
        let t = std::time::Instant::now();
        drop(out);
        v.push((d, (mibz2::DIAG[11].load(Relaxed) + mibz2::DIAG[3].load(Relaxed)) as f64 / 1e6, t.elapsed().as_secs_f64() * 1e3, (faults() - f) as f64));
    }
    v.remove(0);
    v.sort_by(|x, y| x.0.total_cmp(&y.0));
    let m = v[2];
    println!("{}\t{:.1}\t{:.1}\t{:.1}\t{}", a[1], m.0, m.1, m.2, m.3);
}
