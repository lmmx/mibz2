use cfe::bz::{blocks, Canon};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let min: usize = a[2].parse().unwrap();
    let bs = blocks(&d);
    let v: Vec<_> = bs.iter().filter(|b| b.syms.len() >= min).collect();
    let nb = v.len() as f64;
    let nsym: usize = v.iter().map(|b| b.bits.len()).sum();
    println!("{} blocks of {}, {:.0} symbols a block, {:.0} groups", v.len(), bs.len(), nsym as f64 / nb, v.iter().map(|b| b.sel.len()).sum::<usize>() as f64 / nb);
    let c = |f: &dyn Fn(u16) -> bool| v.iter().map(|b| b.syms.iter().filter(|&&s| f(s)).count()).sum::<usize>() as f64 / nb;
    println!("symbol 256: {:.0}, 255: {:.0}, 254 {:.0} a block; >=33: {:.0}", c(&|s| s == 256), c(&|s| s == 255), c(&|s| s == 254), c(&|s| s >= 33));
    let bits: usize = v.iter().map(|b| b.bits.iter().map(|&x| x as usize).sum::<usize>()).sum();
    println!("bits a symbol {:.3}", bits as f64 / nsym as f64);
    for r in 8..=12u32 {
        let (mut uni, mut mix, mut mixroots, mut longroots, mut lim) = (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut hist = [0usize; 21];
        for b in &v {
            let codes: Vec<_> = b.lens.iter().map(|l| Canon::new(l).codes(b.alpha())).collect();
            // class of each symbol a table: 0 short, 1 unique, 2 mixed
            let mut cls = vec![];
            for cd in &codes {
                let mut lens = vec![0u32; 1 << r];
                for &(c, l) in cd { if l as u32 > r { lens[(c >> (l as u32 - r)) as usize] |= 1 << l; } }
                mixroots += lens.iter().filter(|x| x.count_ones() > 1).count();
                longroots += lens.iter().filter(|x| **x != 0).count();
                cls.push(cd.iter().map(|&(c, l)| if l as u32 <= r { 0u8 } else if lens[(c >> (l as u32 - r)) as usize].count_ones() == 1 { 1 } else { 2 }).collect::<Vec<_>>());
            }
            for (i, &s) in b.syms.iter().enumerate() {
                let t = b.sel[i / 50] as usize;
                match cls[t][s as usize] { 0 => {} 1 => { uni += 1; if b.bits[i] > 15 { lim += 1 } } _ => { mix += 1; hist[b.bits[i] as usize] += 1; } }
            }
        }
        println!("root {r}: long of one length {:.0} ({:.2}%), of mixed roots {:.0} ({:.2}%) a block; long roots {:.1} mixed {:.2} a table; >15 bits among one-length {:.1}; mixed by len {:?}", uni as f64 / nb, 100. * uni as f64 / nsym as f64, mix as f64 / nb, 100. * mix as f64 / nsym as f64, longroots as f64 / nb / 6., mixroots as f64 / nb / 6., lim as f64 / nb, hist.iter().map(|&x| x as f64 / nb).map(|x| x.round()).collect::<Vec<_>>());
    }
    // batches of n symbols from each group's start: how often over 57 (56, 54, 47) bits
    for sched in [vec![4usize; 12], vec![5; 10], vec![6, 6, 6, 7, 6, 6, 6, 7], vec![7, 7, 7, 7, 7, 7, 8], vec![8, 8, 8, 8, 9, 9]] {
        let mut over = [0usize; 6]; let mut n = 0usize;
        for b in &v {
            for g in b.bits.chunks(50) {
                let mut i = 0;
                for &k in &sched {
                    if i >= g.len() { break; }
                    let e = (i + k).min(g.len());
                    let s: u32 = g[i..e].iter().map(|&x| x as u32).sum();
                    n += 1;
                    for (o, lim) in over.iter_mut().zip([57, 56, 55, 54, 52, 47]) { if s > lim { *o += 1; } }
                    i = e;
                }
            }
        }
        println!("batches {sched:?}: {:.0} a block, over 57/56/55/54/52/47 bits: {:?} a block", n as f64 / nb, over.map(|x| (x as f64 / nb).round()));
    }
}
