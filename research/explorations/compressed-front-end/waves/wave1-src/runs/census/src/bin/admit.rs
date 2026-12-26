#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
use bz::*;
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let bs = blocks(&d);
    let (mut a, mut lit_fail, mut open, mut worst, mut below) = (0, 0, 0, 0f64, 0);
    // table build work: codes of each length, spans; strips per 64 symbols
    let (mut tabs, mut syms, mut le10, mut lgt, mut distinct, mut cls, mut minl) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, [0u64; 11]);
    let (mut loops_now, mut spans8) = (0u64, 0u64);
    for b in &bs {
        let max = 100_000 * b.level as usize;
        let lit = b.syms.iter().filter(|&&s| s > 1).count();
        // the header's estimate of the literals: 50 symbols a selector, digits at 2^-len
        let est: f64 = b.sel.iter().map(|&t| { let l = &b.lens[t as usize]; 50.0 * (1.0 - 0.5f64.powi(l[0] as i32) - 0.5f64.powi(l[1] as i32)) }).sum();
        if b.syms.len() * 25 >= max {
            a += 1;
            if lit * 100 > max * 16 { lit_fail += 1; } else { open += 1; worst = worst.max((est / lit as f64 - 1.0).abs()); }
            if est * 100.0 > max as f64 * 16.0 && lit * 100 <= max * 16 { below += 1; }
            if lit * 100 <= max * 16 {
                for l in &b.lens {
                    tabs += 1; syms += l.len() as u64;
                    let mut h = [0u64; 21]; for &x in l { h[x as usize] += 1; }
                    le10 += h[1..=10].iter().sum::<u64>(); lgt += h[11..].iter().sum::<u64>();
                    distinct += h[1..=10].iter().filter(|&&x| x > 0).count() as u64; cls += h[11..].iter().filter(|&&x| x > 0).count() as u64;
                    let m = (1..=20).find(|&i| h[i] > 0).unwrap(); minl[m.min(10)] += 1;
                    for i in 1..=7 { spans8 += h[i] * (1 << (10 - i)) / 8; }
                    for i in 8..=10 { spans8 += h[i]; }
                    loops_now += h[1..=10].iter().sum::<u64>() * 2;
                }
            }
        }
    }
    println!("share test passes {a}, literals refuse {lit_fail}, taken {open}; header estimate of literals off by at most {:.1}% on taken; refused by estimate alone {below}", worst * 100.0);
    let t = tabs as f64;
    println!("a table: symbols {:.1}, codes to 10 bits {:.1}, longer {:.1}, lengths in use to 10 {:.1}, longer {:.1}; min length {:?}; 8-entry stores a pass {:.0}", syms as f64 / t, le10 as f64 / t, lgt as f64 / t, distinct as f64 / t, cls as f64 / t, minl, spans8 as f64 / t);
}
