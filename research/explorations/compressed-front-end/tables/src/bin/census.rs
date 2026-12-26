//! usage: census FILE.bz2 [INDEX...] : what a table's code lengths look like, means over the file's full blocks
use cfe::bz;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let bs = bz::blocks(&d);
    let (mut n, mut sums) = (0f64, vec![0f64; 32]);
    let mut min = [0u32; 21];
    let mut max = [0u32; 21];
    for b in bs.iter().filter(|b| b.syms.len() >= 60_000) {
        for l in &b.lens {
            let mut c = [0u32; 21];
            l.iter().for_each(|&x| c[x as usize] += 1);
            let m = c.iter().position(|&x| x > 0).unwrap();
            let x = 20 - c.iter().rev().position(|&x| x > 0).unwrap();
            min[m] += 1;
            max[x] += 1;
            n += 1.0;
            let mut add = |k: usize, v: f64| sums[k] += v;
            add(0, l.len() as f64);
            let le = |k: usize| c[..=k].iter().sum::<u32>() as f64;
            add(1, le(10));
            let mut p = 0u32;
            for l in 1..=10 {
                p += c[l] << (10 - l);
            }
            add(2, 1024.0 - p as f64);
            for k in 1..=10 {
                add(2 + k, c[k] as f64);
            }
            for k in 11..=20 {
                add(2 + k, c[k] as f64);
            }
            // cells of the second level
            let (mut pos, mut cells) = (0u64, 0u64);
            for l in 1..=20 {
                let e = pos + ((c[l] as u64) << (20 - l));
                let end = if l == x { e.div_ceil(1024) } else { e >> 10 };
                if l > 10 {
                    cells += (end - (pos >> 10)) << (l - 10);
                }
                pos = e;
            }
            add(23, cells as f64);
            add(24, (pos == 1 << 20) as u32 as f64);
        }
    }
    println!("{} blocks, {n} tables", bs.len());
    println!("alphabet {:.1}, codes to 10 bits {:.1}, root entries of longer codes {:.1}, second-level cells {:.1}, complete {:.3}", sums[0] / n, sums[1] / n, sums[2] / n, sums[23] / n, sums[24] / n);
    println!("codes of each length: {:?}", (1..=20).map(|k| format!("{k}: {:.1}", sums[2 + k] / n)).collect::<Vec<_>>());
    println!("shortest: {min:?}\nlongest: {max:?}");
    for i in &a[1..] {
        let i: usize = i.parse().unwrap();
        println!("block {i} at bit {}, data at {}, {} symbols, alphabet {}, selectors {}", bs[i].start_bit, bs[i].data_bit, bs[i].syms.len(), bs[i].alpha(), bs[i].sel.len());
        for l in &bs[i].lens {
            let mut c = [0u32; 21];
            l.iter().for_each(|&x| c[x as usize] += 1);
            println!("  {:?}", &c[1..]);
        }
    }
}
