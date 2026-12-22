use std::sync::atomic::Ordering::Relaxed;
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let names = ["fused invert+settle", "append of fused", "fused declined: invert", "finish after that", "shipped invert", "shipped finish"];
    let mut best = [[(0u64, f64::MAX); 6]; 2];
    let mut wall = [f64::MAX; 2];
    for r in 0..14 {
        let on = r % 2;
        mibz2::FUSED_1T.store(on == 1, Relaxed);
        for d in &mibz2::DIAG { d.store(0, Relaxed); }
        let t = std::time::Instant::now();
        std::hint::black_box(mibz2::decode(&data).unwrap());
        wall[on] = wall[on].min(t.elapsed().as_secs_f64() * 1e3);
        for i in 0..6 {
            let ms = mibz2::DIAG[2 * i + 1].load(Relaxed) as f64 / 1e6;
            best[on][i] = (mibz2::DIAG[2 * i].load(Relaxed), best[on][i].1.min(ms));
        }
    }
    for on in 0..2 {
        println!("fused={on} wall {:.1} ms (minimum of 7)", wall[on]);
        for i in 0..6 { if best[on][i].0 > 0 { println!("  {:24} blocks {:4}  {:.1} ms", names[i], best[on][i].0, best[on][i].1); } }
    }
}
