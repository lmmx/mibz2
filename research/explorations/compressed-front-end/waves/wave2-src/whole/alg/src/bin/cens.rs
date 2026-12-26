//! ranks by class, deepest start position in windows, widths; the log front checked against the list
use cfe::bz::{blocks, runs, Block};
fn lits(b: &Block) -> (Vec<u16>, Vec<u32>, u32) {
    let (mut r, mut w) = (Vec::new(), Vec::new());
    let (mut place, mut acc, mut lead) = (1u32, 0u32, 0u32);
    for &s in &b.syms {
        if s < 2 { acc += place << s; place <<= 1; } else {
            if let Some(x) = w.last_mut() { *x += acc } else { lead = acc }
            (place, acc) = (1, 0);
            r.push(s - 1); w.push(1);
        }
    }
    if let Some(x) = w.last_mut() { *x += acc } else { lead = acc }
    (r, w, lead)
}
const N: usize = 64;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let every: usize = a[2].parse().unwrap();
    let (mut nb, mut nl, mut ge) = (0usize, 0u64, [0u64; 9]);
    let lim = [32u16, 64, 96, 128, 160, 192, 208, 224, 240];
    let (mut wover8, mut wover16, mut wover24, mut wover255) = (0u64, 0u64, 0u64, 0u64);
    let (mut named, mut deep) = (0u64, vec![0u64; 9]);
    let mut lo_from_hi = 0u64;
    let mut nwin = 0u64;
    let mut stores8 = 0u64;
    for (k, b) in blocks(&d).iter().enumerate() {
        if k % every != 0 { continue }
        let (r, w, lead) = lits(b);
        if r.len() * 100 < 16 * 899_981 { continue }
        nb += 1; nl += r.len() as u64;
        for &x in &r { for i in 0..9 { ge[i] += (x >= lim[i]) as u64; } }
        for &x in &w { wover8 += (x > 8) as u64; wover16 += (x > 16) as u64; wover24 += (x > 24) as u64; wover255 += (x > 255) as u64; stores8 += x.div_ceil(8) as u64; }
        // the log front, in the 8-bit arithmetic of the vector lanes
        let asz = b.seq.len();
        let mut list: Vec<(u32, u8)> = b.seq.iter().map(|&c| (0, c)).collect();
        list[0].0 = lead;
        let mut out: Vec<(u8, u32, u32)> = Vec::with_capacity(r.len()); // byte, occ before, width
        for (rw, ww) in r.chunks(N).zip(w.chunks(N)) {
            nwin += 1;
            let m = rw.len();
            let hl: Vec<i8> = rw.iter().map(|&x| (63 - x.min(191) as i32).try_into().unwrap()).collect();
            let hh: Vec<i8> = rw.iter().map(|&x| (191 - x.max(64) as i32).try_into().unwrap()).collect();
            let mut p = [0i32; N];
            for j in 0..m {
                let (mut g, mut h): (i8, i8) = ((64 - rw[j].min(191) as i32) as i8, (192 - rw[j].max(129) as i32) as i8);
                for i in (0..j).rev() {
                    g = g.wrapping_add((g > hl[i]) as i8);
                    h = h.wrapping_add((h > hh[i]) as i8);
                }
                p[j] = if rw[j] >= 192 { 192 - h as i32 } else { 64 - g as i32 };
                if rw[j] >= 192 && p[j] < 192 { lo_from_hi += 1 }
                if p[j] < 0 { named += 1 }
            }
            let mx = p[..m].iter().copied().max().unwrap();
            for i in 0..9 { deep[i] += (mx >= lim[i] as i32) as u64; }
            // the log: new entries grow down from the list
            let mut log = vec![(u32::MAX, 0u8); N];
            log.extend_from_slice(&list);
            for j in 0..m {
                let at = (N as i32 + p[j]) as usize;
                let (o, c) = log[at];
                assert!(o != u32::MAX, "a dead entry read");
                out.push((c, o, ww[j]));
                log[N - 1 - j] = (o + ww[j], c);
                log[at].0 = u32::MAX;
            }
            list = log.into_iter().filter(|x| x.0 != u32::MAX).collect();
            assert_eq!(list.len(), asz);
        }
        // the truth
        let mut occ = [0u32; 256];
        let rr = runs(b);
        let mut it = rr.iter();
        if lead > 0 { let x = it.next().unwrap(); assert_eq!((x.0, x.1), (b.seq[0], lead)); occ[x.0 as usize] = lead; }
        let mut n = 0;
        for (x, y) in it.zip(&out) { assert_eq!((x.0, occ[x.0 as usize], x.1), *y); occ[x.0 as usize] += x.1; n += 1; }
        assert_eq!(n, out.len()); assert_eq!(rr.len() - (lead > 0) as usize, n);
    }
    let f = |x: u64| 100.0 * x as f64 / nl as f64;
    println!("{}: {nb} blocks, {} literals a block: the log front agrees on every run", a[1].rsplit('/').next().unwrap(), nl / nb as u64);
    println!("  rank at least 32 64 96 128 160 192 208 224 240: {:.2?} %", ge.iter().map(|&x| f(x)).collect::<Vec<_>>());
    println!("  width over 8 {:.2}% over 16 {:.2}% over 24 {:.2}% over 255 {:.3}%; 8-row stores a literal {:.3}", f(wover8), f(wover16), f(wover24), f(wover255), stores8 as f64 / nl as f64);
    println!("  named in window {:.1}%; windows whose deepest start is at least ..: {:.1?} %; high starts that end under 192: {lo_from_hi}", f(named), deep.iter().map(|&x| 100.0 * x as f64 / nwin as f64).collect::<Vec<_>>());
}
