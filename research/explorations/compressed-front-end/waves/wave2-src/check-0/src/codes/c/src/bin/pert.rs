use cfe::bz::{blocks, Canon};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let bs = blocks(&d);
    let v: Vec<_> = bs.iter().filter(|b| b.syms.len() >= 100000).collect();
    let show: usize = a[2].parse().unwrap();
    let nb = v.len() as f64;
    // totals for policies
    let mut tot = vec![[0f64; 4]; 40];
    let mut names = vec![String::new(); 40];
    for (bi, b) in v.iter().enumerate() {
        let mut u = [0usize; 6]; for &s in &b.sel { u[s as usize] += 50; }
        let mut st = [[(0usize, 0usize); 6]; 6]; // [t][r-8]
        for (t, l) in b.lens.iter().enumerate() {
            let cd = Canon::new(l).codes(b.alpha());
            for r in 8..=13u32 {
                let mut lens = vec![0u32; 1 << r];
                for &(c, l) in &cd { if l as u32 > r { lens[(c >> (l as u32 - r)) as usize] |= 1 << l; } }
                let cls: Vec<u8> = cd.iter().map(|&(c, l)| if l as u32 <= r { 0u8 } else if lens[(c >> (l as u32 - r)) as usize].count_ones() == 1 { 1 } else { 2 }).collect();
                for (i, &s) in b.syms.iter().enumerate() { if b.sel[i / 50] as usize == t { match cls[s as usize] { 1 => st[t][r as usize - 8].0 += 1, 2 => st[t][r as usize - 8].1 += 1, _ => {} } } }
            }
        }
        if bi < show {
            println!("block {bi}: symbols {}", b.syms.len());
            for t in 0..b.lens.len() { println!("  table {t}: use {:6} max len {} (flagged, mixed) at 8..13: {:?}", u[t], b.lens[t].iter().max().unwrap(), st[t]); }
        }
        // policies: greedy: start all at 9 (or 10); raise the table with the best gain while bytes allow
        let mut k = 0;
        for (cost_flag, cost_mix) in [(6f64, 100f64)] { for budget in [6usize, 9, 12, 14, 16, 18, 20, 24, 32] { // KiB of u16 roots a lane
            let mut r = [9usize; 6]; let nt = b.lens.len();
            let bytes = |r: &[usize; 6]| (0..nt).map(|t| 2usize << r[t]).sum::<usize>();
            let cost = |t: usize, r: usize| st[t][r - 8].0 as f64 * cost_flag + st[t][r - 8].1 as f64 * cost_mix;
            loop {
                let mut best = (0f64, 0usize, 0usize);
                for t in 0..nt { for up in 1..=2 { if r[t] + up <= 13 { let mut q = r; q[t] += up; if bytes(&q) <= budget * 1024 { let g = (cost(t, r[t]) - cost(t, q[t])) / (bytes(&q) - bytes(&r)) as f64; if g > best.0 { best = (g, t, up); } } } } }
                if best.0 == 0. { break; } r[best.1] += best.2;
            }
            names[k] = format!("greedy, {budget} KiB a lane");
            for t in 0..nt { tot[k][0] += st[t][r[t] - 8].0 as f64; tot[k][1] += st[t][r[t] - 8].1 as f64; } tot[k][2] += bytes(&r) as f64;
            k += 1;
        } }
        for all in 9..=12usize { names[k] = format!("all at {all}"); for t in 0..b.lens.len() { tot[k][0] += st[t][all - 8].0 as f64; tot[k][1] += st[t][all - 8].1 as f64; tot[k][2] += (2 << all) as f64; } k += 1; }
    }
    let n: f64 = v.iter().map(|b| b.syms.len() as f64).sum::<f64>() / nb;
    for (t, m) in tot.iter().zip(&names) { if !m.is_empty() { println!("{m:28} flagged {:7.0} ({:.2}%)  mixed {:6.0} ({:.3}%)  bytes {:.0}", t[0] / nb, 100. * t[0] / nb / n, t[1] / nb, 100. * t[1] / nb / n, t[2] / nb); } }
}
