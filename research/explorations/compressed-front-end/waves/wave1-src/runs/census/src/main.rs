#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
use bz::*;

fn take(b: &Block, i: usize, root: u32, k: usize) -> usize {
    let (mut used, mut c) = (0u32, 0usize);
    while c < k && i + c < b.syms.len() && b.syms[i + c] < 256 && used + b.bits[i + c] as u32 <= root {
        used += b.bits[i + c] as u32;
        c += 1;
    }
    c
}
fn lefts(b: &Block) -> Vec<usize> { // per group: symbol index where its table run ends
    let ng = b.sel.len();
    let mut e = vec![0; ng];
    let mut end = usize::MAX / 2;
    for g in (0..ng).rev() {
        if g + 1 < ng && b.sel[g + 1] != b.sel[g] { end = (g + 1) * 50; }
        e[g] = end;
    }
    e
}

fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let bs = blocks(&d);
    let all = std::env::args().nth(2).is_some();
    let open: Vec<&Block> = bs.iter().filter(|b| {
        let max = 100_000 * b.level as usize;
        let lit = b.syms.iter().filter(|&&s| s > 1).count();
        all || (b.syms.len() * 25 >= max && lit * 100 <= max * 16)
    }).collect();
    let nb = open.len() as f64;
    println!("blocks {}", open.len());
    // greedy with exact stops (today, ideal), and the shipped shape: batches of 4 while 12 remain, then the two tails
    {
        let (mut ideal, mut ship, mut tail) = (0u64, 0u64, 0u64);
        for b in &open {
            let n = b.syms.len();
            let e = lefts(b);
            let mut o = 0;
            while o < n {
                let stop = e[o / 50].min(n);
                while o < stop {
                    let c = take(b, o, 10, 3.min(stop - o)).max(1);
                    o += c; ideal += 1;
                }
            }
            let mut o = 0;
            while o < n {
                let stop = e[o / 50];
                while o < n && stop - o >= 12 {
                    for _ in 0..4 { if o < n { o += take(b, o, 10, 3).max(1); ship += 1; } }
                }
                while o < n && stop - o >= 3 { o += take(b, o, 10, 3).max(1); ship += 1; tail += 1; }
                while o < n && stop - o > 0 { o += 1; ship += 1; tail += 1; }
            }
        }
        println!("ideal {:.0} shipped shape {:.0} of them in tails {:.0}", ideal as f64 / nb, ship as f64 / nb, tail as f64 / nb);
    }
    for root in [10u32, 11] {
        for t1 in [6u32, 7, 8, 9, 10] {
            let (mut look, mut single, mut t1slow, mut t3slow, mut bad) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for b in &open {
                let n = b.syms.len();
                let e = lefts(b);
                let (mut o, mut cur) = (0usize, 3u8);
                while o < n {
                    let l = e[o / 50] - o;
                    let next = if (2..=6).contains(&l) { 1 } else { 3 };
                    let mut c = if cur == 3 { take(b, o, root, 3) } else { single += 1; take(b, o, t1, 1) };
                    if c == 0 { if cur == 3 { t3slow += 1 } else { t1slow += 1 } c = 1; }
                    if c > l { bad += 1; }
                    o += c;
                    look += 1;
                    cur = next;
                }
            }
            println!("root {root} t1 {t1}: lookups {:.0} single {:.0} t1slow {:.1} t3slow {:.1} crossed {bad}", look as f64 / nb, single as f64 / nb, t1slow as f64 / nb, t3slow as f64 / nb);
        }
    }
    // per-table root allocation: lookups of each table's own symbols at each root width, best under a byte budget
    {
        let mut out = vec![(0f64, 0f64); 5];
        let budgets = [24usize, 20, 28, 32, 16];
        let mut hist = [0u64; 5];
        for b in &open {
            let n = b.syms.len();
            let e = lefts(b);
            let ng = b.lens.len();
            // lookups[t][w], w = 8..=12
            let mut lk = vec![[0u64; 5]; ng];
            for w in 0..5 {
                let mut o = 0;
                while o < n {
                    let t = b.sel[o / 50] as usize;
                    let stop = e[o / 50].min(n);
                    while o < stop { o += take(b, o, 8 + w as u32, 3.min(stop - o)).max(1); lk[t][w] += 1; }
                }
            }
            for (bi, &kb) in budgets.iter().enumerate() {
                // exhaustive
                let mut best = u64::MAX; let mut bestc = 0;
                for code in 0..5usize.pow(ng as u32) {
                    let (mut c, mut bytes, mut s) = (code, 0, 0);
                    for t in 0..ng { let w = c % 5; c /= 5; bytes += 4usize << (8 + w); s += lk[t][w]; }
                    if bytes <= kb * 1024 && s < best { best = s; bestc = code; }
                }
                out[bi].0 += best as f64;
                if bi == 0 { let mut c = bestc; for _ in 0..ng { hist[c % 5] += 1; c /= 5; } }
            }
        }
        for (bi, kb) in budgets.iter().enumerate() { println!("budget {kb} KiB: best root per table {:.0} lookups", out[bi].0 / nb); }
        println!("roots chosen at 24 KiB (8..12): {:?}", hist);
    }
}
