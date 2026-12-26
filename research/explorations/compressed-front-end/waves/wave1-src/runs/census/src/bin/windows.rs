#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/sim/src/predict.rs"]
#[allow(dead_code)]
mod predict;
use bz::*;
use predict::Predictor;
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let bs = blocks(&d);
    let open: Vec<&Block> = bs.iter().filter(|b| {
        let max = 100_000 * b.level as usize;
        let lit = b.syms.iter().filter(|&&s| s > 1).count();
        b.syms.len() * 25 >= max && lit * 100 <= max * 16
    }).collect();
    let nb = open.len() as f64;
    // today's word walk: is the word exhausted after this literal
    {
        let mut p = Predictor::default(); let (mut ends, mut miss, mut lits) = (0u64, 0u64, 0u64);
        for b in &open {
            for w in b.syms.chunks(64) {
                let n = w.iter().filter(|&&s| s > 1).count();
                for i in 0..n { lits += 1; let end = i + 1 == n; ends += end as u64; miss += !p.branch(0x401000, 0x402000, end) as u64; p.direct(0x401040, 0x400f00); }
            }
        }
        println!("word walk: literals {:.0} ends {:.0} missed {:.0}", lits as f64 / nb, ends as f64 / nb, miss as f64 / nb);
    }
    // windows of K literals: q at a literal, bits q&7.. of an unaligned 64-bit load: 64-(q&7) symbols seen
    for k in [4usize, 6, 8, 10, 12, 16] {
        for two in [false, true] {
            let mut p = Predictor::default();
            let (mut wins, mut short, mut miss, mut slowlits) = (0u64, 0u64, 0u64, 0u64);
            for b in &open {
                let pos: Vec<usize> = (0..b.syms.len()).filter(|&i| b.syms[i] > 1).collect();
                let mut i = 0;
                while i + 1 < pos.len() {
                    let q = pos[i];
                    let see = q - (q & 7) + 64; // first symbol not seen
                    let ok = i + k < pos.len() && pos[i + k] < see;
                    wins += 1; short += !ok as u64;
                    miss += !p.branch(0x401000, 0x402000, !ok) as u64; p.direct(0x401040, 0x400f00);
                    if ok { i += k; } else {
                        // take what the window holds (at least one if it can), one at a time
                        let half = if two { k / 2 } else { 0 };
                        if two && i + half < pos.len() && pos[i + half] < see { i += half; continue; }
                        let mut c = 0; while i + 1 < pos.len() && pos[i + 1] < see && c < k { i += 1; c += 1; }
                        if c == 0 { i += 1; c = 1; }
                        slowlits += c as u64;
                    }
                }
            }
            println!("K {k} half {two}: windows {:.0} short {:.0} missed {:.0} literals taken singly {:.0}", wins as f64 / nb, short as f64 / nb, miss as f64 / nb, slowlits as f64 / nb);
        }
    }
}
