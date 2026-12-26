#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let d = std::fs::read(&f).unwrap();
    println!("i syms lits recs n r/n m/n ns stop w>8 w>16 route");
    for (i, b) in bz::blocks(&d).iter().enumerate() {
        let runs = bz::runs(b);
        let n: u64 = runs.iter().map(|r| r.1 as u64).sum();
        let mut recs: Vec<(u8,u32)> = vec![];
        for &(c, w) in &runs { let mut l = w; while l > 0 { let x = l.min(127); recs.push((c, x)); l -= x; } }
        let r = recs.len() as u64;
        let max = b.level as u64 * 100000;
        let (mut m, mut ns) = (0u64, 0u64);
        for &(_, w) in &runs { if w <= 16 { m += w as u64 } else { ns += 1 } }
        // where within_cap stops
        let cap = 256000u64.min(n * 27 / 100);
        let (mut mm, mut nss, mut stop) = (0u64, 0u64, runs.len());
        for (k, &(_, w)) in runs.iter().enumerate() { if w <= 16 { mm += w as u64 } else { nss += 1 } if mm > cap || nss > 16384 { stop = k + 1; break; } }
        let over = stop < runs.len() || mm > cap;
        let sy = b.syms.len() as u64 + 1;
        let runsyms = b.syms.iter().filter(|&&s| s < 2).count() as u64;
        // takes_runs, on the whole and not a sample
        let share = if 2 * sy <= max { 32 } else { 8 };
        let route = if 4 * sy > 3 * max || runsyms * share < sy { "column" }
            else if r * 64 < n { "sparse" }
            else if r * 10 < n { "open" }
            else if r * 20 < n * 3 { if over { "pass1-refused" } else { "open-dense" } }
            else if r * 100 < n * 21 { if over { "cap-refused" } else { "open-cap" } }
            else { "direct" };
        println!("{i} {} {} {r} {n} {:.3} {:.3} {ns} {stop} {} {} {route} alpha {}", b.syms.len(), runs.len(), r as f64 / n as f64, m as f64 / n as f64,
            runs.iter().filter(|r| r.1 > 8).count(), runs.iter().filter(|r| r.1 > 16).count(), b.seq.len());
    }
}
