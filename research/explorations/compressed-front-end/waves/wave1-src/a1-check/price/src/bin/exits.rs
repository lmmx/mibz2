// how often the exit of the S loop is missed when it runs once a window (until W literals are there)
use cfe_sim::predict::Predictor;
const D: &str = "/tmp/cfe/wave1/a1-check";
fn main() {
    let idx = std::fs::read_to_string(format!("{D}/data/index.txt")).unwrap();
    let raw = std::fs::read(format!("{D}/data/syms.bin")).unwrap();
    for w in [64usize, 128, 224] {
        let (mut p, mut p2, mut p3) = (Predictor::default(), Predictor::default(), Predictor::default());
        let (mut win, mut miss, mut lits, mut d1, mut t1, mut blocks) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        for l in idx.lines() {
            let c: Vec<&str> = l.split(' ').collect();
            let (at, n): (usize, usize) = (c[1].parse().unwrap(), c[2].parse().unwrap());
            if n < 65000 { continue; }
            blocks += 1;
            let s = &raw[at..at + n];
            let mut have = 0usize;
            for x in s.chunks(32) {
                have += x.iter().filter(|&&y| y > 1).count();
                let more = have < w;
                miss += !p.branch(0x401000, 0x400f00, more) as u64;
                if !more { p.direct(0x401040, 0x402000); have -= w; win += 1; }
            }
            // loops over the deep literals and over the strips of a window
            let lit: Vec<usize> = (0..n).filter(|&i| s[i] > 1).collect();
            lits += lit.len() as u64;
            for x in lit.chunks_exact(w) {
                let deep = x.iter().filter(|&&i| s[i] > 16).count();
                for (q, k, m) in [(&mut p2, deep, &mut d1), (&mut p3, x.iter().filter(|&&i| s[i + 1..].iter().take(5).take_while(|&&y| y < 2).count() >= 4).count(), &mut t1)] {
                    *m += !q.branch(0x501000, 0x501800, k == 0) as u64;
                    for i in 0..k { *m += !q.branch(0x501200, 0x501100, i + 1 < k) as u64; }
                    q.direct(0x501900, 0x500000);
                }
            }
        }
        println!("W {w}: windows a block {:.0}; missed a window: S loop {:.2}, deep loop {:.2}, strip loop {:.2}; cycles a block at 18 each {:.0}", win as f64 / blocks as f64, miss as f64 / win as f64, d1 as f64 / win as f64, t1 as f64 / win as f64, 18.0 * (miss + d1 + t1) as f64 / blocks as f64);
        let _ = lits;
    }
}
