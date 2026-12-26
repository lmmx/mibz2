//! Windows of 16 literals: labels and the list's permutation by the trace, in i8 arithmetic. Not timed.
use cfe_sim::predict::Predictor;
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let d = std::fs::read(f).unwrap();
    let mut pf = Predictor::default();
    let (mut n, mut fars, mut miss, mut blocks, mut multi) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut distinct = 0u64;
    for b in cfe::bz::blocks(&d).iter().filter(|b| b.syms.len() > 65_000) {
        blocks += 1;
        let mut l = b.seq.clone();
        l.resize(128, 0xEE);
        let mut list = b.seq.clone();
        let ranks: Vec<i8> = b.syms.iter().filter(|s| **s > 1).map(|&s| (s - 1) as i8).collect();
        for w in ranks.chunks_exact(16) {
            // hat ranks: u = 1..16
            let h: Vec<i8> = w.iter().enumerate().map(|(k, r)| r - (k as i8 + 1)).collect();
            // start positions, a repeat resolved to its first position (the sign picks the rank)
            let mut g = [0i8; 16];
            for i in 0..16 {
                let mut p = w[i];
                for u in (0..i).rev() {
                    let c = -((w[u] + 1 > p) as i8);
                    p += c;
                    if p < 0 { p = w[u]; }
                }
                assert!(p >= 0);
                g[i] = p;
            }
            let lab: Vec<u8> = g.iter().map(|&p| l[p as usize]).collect();
            for (i, &r) in w.iter().enumerate() {
                let c = list.remove(r as usize);
                assert_eq!(c, lab[i]);
                list.insert(0, c);
            }
            // the new first 32: hat form, two operations a move
            let mut top = [0u8; 32];
            for j in 0..32 {
                let mut p = j as i8 - 16;
                for u in (0..16).rev() { p -= -((p > h[u]) as i8); }
                assert!(p < 32);
                top[j] = if p >= 0 { l[p as usize] } else { lab[(!p) as usize] };
            }
            let far = g.iter().any(|&p| p >= 32);
            n += 1;
            fars += far as u64;
            miss += !pf.branch(0x40_1000, 0x40_2000, far) as u64;
            pf.direct(0x40_1040, 0x40_0f00);
            let mut x = g.to_vec(); x.sort(); x.dedup(); distinct += x.len() as u64;
            // the rest changes only when a start position is 32 or more
            if far {
                let k = { let mut x: Vec<i8> = g.iter().copied().filter(|p| *p >= 32).collect(); x.sort(); x.dedup(); x };
                multi += (k.len() > 1) as u64;
                // what leaves the first 32: final positions 32.. traced back
                let mut rest = Vec::new();
                for j in 32..128i16 {
                    let mut p = j - 16;
                    for u in (0..16).rev() { p += (p > h[u] as i16) as i16; }
                    rest.push(if p >= 0 { l[p as usize] } else { lab[(!p) as usize] });
                }
                l[32..128].copy_from_slice(&rest);
            }
            l[..32].copy_from_slice(&top);
            assert_eq!(&l[..list.len()], &list[..]);
        }
    }
    let b = blocks as f64;
    println!("windows {:.0} a block; far start {:.0} ({:.1}%), mispredicted {:.0}; two or more distinct far {:.0}; distinct bytes in 16 {:.2}", n as f64 / b, fars as f64 / b, 100.0 * fars as f64 / n as f64, miss as f64 / b, multi as f64 / b, distinct as f64 / n as f64);
}
