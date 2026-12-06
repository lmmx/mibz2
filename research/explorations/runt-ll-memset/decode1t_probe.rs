// local-only probe: mibz2::decode (production 1T path); per-rep wall, minflt, utime, stime
fn stat() -> (u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = s.rsplit(')').next().unwrap().split_whitespace().collect();
    // after ')' : state=0, ppid=1,... minflt=7, majflt=9, utime=11, stime=12
    (f[7].parse().unwrap(), f[11].parse().unwrap(), f[12].parse().unwrap())
}
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let reps: usize = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let data = std::fs::read(p).unwrap();
    for _ in 0..reps {
        let (m0, u0, s0) = stat();
        let t = std::time::Instant::now();
        let out = mibz2::decode(&data).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let (m1, u1, s1) = stat();
        println!("len={} ms={ms:.2} minflt={} utick={} stick={}", out.len(), m1 - m0, u1 - u0, s1 - s0);
        drop(out);
    }
}
