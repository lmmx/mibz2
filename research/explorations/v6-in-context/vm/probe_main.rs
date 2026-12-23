// examples/probe.rs: decode a file at 1T R times; print per-rep wall and TSC brackets
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let _ = mibz2::probe::take();
    for r in 0..reps {
        let t0 = mibz2::probe::now();
        let t = std::time::Instant::now();
        let out = mibz2::decode(&data).unwrap();
        let wall = t.elapsed().as_secs_f64();
        let tot = mibz2::probe::now() - t0;
        let p = mibz2::probe::take();
        println!("{{\"rep\":{r},\"wall\":{wall:.6},\"tsc\":{tot},\"construct\":{},\"elim\":{},\"steps\":{},\"func\":{},\"n_calls\":{},\"out\":{}}}", p[0], p[1], p[2], p[3], p[4], out.len());
    }
}
