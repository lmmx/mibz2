use std::time::Instant;
fn med(v: &mut Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let budget: f64 = a[1].parse().unwrap();
    for f in &a[2..] {
        let d = std::fs::read(f).unwrap();
        for what in ["scan", "decode"] {
            let go = |c: bool| {
                let s = Instant::now();
                match (c, what) {
                    (false, "scan") => {
                        std::hint::black_box(base::scan(&d).map(|x| x.unwrap()).count());
                    }
                    (true, "scan") => {
                        std::hint::black_box(cand::scan(&d).map(|x| x.unwrap()).count());
                    }
                    (false, _) => {
                        std::hint::black_box(base::decode(&d).unwrap());
                    }
                    (true, _) => {
                        std::hint::black_box(cand::decode(&d).unwrap());
                    }
                };
                s.elapsed().as_secs_f64() * 1e3
            };
            go(false);
            go(true);
            // ABBA quads
            let mut r = vec![];
            let mut b = vec![];
            let t0 = Instant::now();
            while t0.elapsed().as_secs_f64() < budget {
                let (x, y, z, w) = (go(false), go(true), go(true), go(false));
                r.push((y + z) / (x + w));
                b.push((x + w) / 2.0);
            }
            let n = r.len();
            let wins = r.iter().filter(|x| **x < 1.0).count();
            let m = med(&mut r);
            let k = (0.98 * (n as f64).sqrt()) as usize;
            println!(
                "{f} {what:6} base {:.3} ms cand/base {m:.4} CI95 [{:.4}, {:.4}] {wins}/{n}",
                med(&mut b),
                r[(n / 2).saturating_sub(k)],
                r[(n / 2 + k).min(n - 1)]
            );
        }
    }
}
