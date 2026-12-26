//! usage: joint FILE [EVERY]: joint statistics of neighbouring literals, and how well a
//! history-based predictor would do on each branch a front could take, one block in EVERY
use cfe_sim::predict::Predictor;

struct Try {
    name: &'static str,
    p: Predictor,
    n: u64,
    taken: u64,
    missed: u64,
}
impl Try {
    fn new(name: &'static str) -> Try {
        Try { name, p: Predictor::default(), n: 0, taken: 0, missed: 0 }
    }
    fn go(&mut self, taken: bool) {
        self.n += 1;
        self.taken += taken as u64;
        self.missed += !self.p.branch(0x40_1000, 0x40_2000, taken) as u64;
        // a loop's own back edge
        self.p.direct(0x40_1040, 0x40_0f00);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let every: usize = a.get(1).map_or(1, |x| x.parse().unwrap());
    let d = std::fs::read(&a[0]).unwrap();
    let mut t: Vec<Try> = [
        "literal has rank >= 16", "literal has rank >= 32", "pair has rank >= 16", "pair has rank >= 32",
        "four have rank >= 16", "strip", "pair has a strip", "width != 1", "pair has width != 1", "width > 8",
        "four have width != 1", "eight have rank >= 16",
    ]
    .into_iter()
    .map(Try::new)
    .collect();
    let mut lits = 0u64;
    let mut deep = [0u64; 65];
    let mut per32 = [0u64; 33];
    let mut blocks = 0;
    let mut joint = std::collections::HashMap::<(u32, u32), u64>::new();
    let mut dist = [0u64; 17];
    for b in cfe::bz::blocks(&d).iter().filter(|b| b.syms.len() > 65_000).step_by(every) {
        blocks += 1;
        // (rank, width) of each literal's run
        let mut r: Vec<(u32, u32)> = Vec::new();
        let mut k = 0;
        for &s in &b.syms {
            if s > 1 {
                r.push((s as u32 - 1, 1));
                k = 0;
            } else if let Some(l) = r.last_mut() {
                l.1 += (1 + s as u32) << k;
                k += 1;
            }
        }
        lits += r.len() as u64;
        for w in b.syms.chunks_exact(32) {
            per32[w.iter().filter(|&&s| s > 1).count()] += 1;
        }
        for w in r.chunks_exact(64) {
            deep[w.iter().filter(|x| x.0 >= 16).count()] += 1;
        }
        for x in &r {
            t[0].go(x.0 >= 16);
            t[1].go(x.0 >= 32);
            t[5].go(x.1 > 16);
            t[7].go(x.1 != 1);
            t[9].go(x.1 > 8 && x.1 <= 16);
            if x.1 <= 16 {
                dist[x.1 as usize] += 1;
            } else {
                dist[0] += 1;
            }
        }
        for x in r.chunks_exact(2) {
            t[2].go(x.iter().any(|x| x.0 >= 16));
            t[3].go(x.iter().any(|x| x.0 >= 32));
            t[6].go(x.iter().any(|x| x.1 > 16));
            t[8].go(x.iter().any(|x| x.1 != 1));
            *joint.entry((x[0].0.min(16), x[1].0.min(16))).or_default() += 1;
        }
        for x in r.chunks_exact(4) {
            t[4].go(x.iter().any(|x| x.0 >= 16));
            t[10].go(x.iter().any(|x| x.1 != 1));
        }
        for x in r.chunks_exact(8) {
            t[11].go(x.iter().any(|x| x.0 >= 16));
        }
    }
    println!("{blocks} blocks, {} literals a block", lits / blocks);
    for x in &t {
        println!("{:24} taken {:5.1}%  mispredicted {:5.2}%  per literal {:.4}", x.name,
            100.0 * x.taken as f64 / x.n as f64, 100.0 * x.missed as f64 / x.n as f64, x.missed as f64 / lits as f64);
    }
    let show = |n: &str, h: &[u64]| {
        let s: u64 = h.iter().sum();
        println!("{n}: {}", h.iter().enumerate().filter(|x| *x.1 * 200 > s).map(|(k, x)| format!("{k}:{:.1}%", 100.0 * *x as f64 / s as f64)).collect::<Vec<_>>().join(" "));
    };
    show("literals in 32 symbols", &per32);
    show("ranks >= 16 in 64 literals", &deep);
    show("thin widths (0: strip)", &dist);
    let s: u64 = joint.values().sum();
    println!("pairs with both ranks under 16: {:.1}%", 100.0 * joint.iter().filter(|x| x.0 .0 < 16 && x.0 .1 < 16).map(|x| *x.1).sum::<u64>() as f64 / s as f64);
}
