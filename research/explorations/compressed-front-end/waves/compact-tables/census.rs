//! cen FILE: over full blocks: how many have no root entry (10 bits) with two symbols, how many symbols lie in tables without one,
//! symbols a lookup, and the symbols of neighbouring full blocks (what two or four lanes in step would waste)
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let (mut n, mut single, mut sy, mut sy1, mut tb, mut tb1) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut lens = vec![];
    for b in cfe::bz::blocks(&d).iter() {
        if b.sel.len() < 1024 { continue; }
        let a = b.alpha();
        // two literals or run symbols (not the end, not 256) in ten bits; the end is the last symbol
        let one: Vec<bool> = b.lens.iter().map(|l| { let m = l.iter().enumerate().filter(|&(s, _)| s != a - 1 && s != 256).map(|x| *x.1).min().unwrap(); 2 * m as u32 > 10 }).collect();
        n += 1; tb += one.len() as u64; tb1 += one.iter().filter(|&&x| x).count() as u64;
        single += one.iter().all(|&x| x) as u64;
        for (g, &s) in b.sel.iter().enumerate() { let k = b.syms.len().saturating_sub(g * 50).min(50) as u64; sy += k; if one[s as usize] { sy1 += k; } }
        lens.push(b.syms.len());
    }
    let waste = |k: usize| { let (mut m, mut t) = (0, 0); for c in lens.chunks_exact(k) { m += c.iter().max().unwrap() * k; t += c.iter().sum::<usize>(); } if t == 0 { 0. } else { m as f64 / t as f64 } };
    println!("full blocks {n}; without any two-symbol entry {single}; tables {tb1}/{tb}; symbols in such tables {:.2}%; longest/mean of 2: {:.3}, of 4: {:.3}", 100. * sy1 as f64 / sy as f64, waste(2), waste(4));
}
