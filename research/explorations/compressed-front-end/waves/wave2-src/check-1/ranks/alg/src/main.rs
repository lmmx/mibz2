//! The traced-window algebra in exact i8/u8 arithmetic against a plain move-to-front, on every block.
const N: usize = 64; const LANES: usize = 32;
fn main() {
    for f in std::env::args().skip(1) {
        let d = std::fs::read(&f).unwrap();
        let bl = cfe::bz::blocks(&d);
        let (mut nb, mut lits, mut syms) = (0u64, 0u64, 0u64);
        let mut hi = [0u64; 8]; let mut w255 = 0u64; let mut wins = 0u64; let mut rep = 0u64; let mut long = 0u64; let mut d6 = 0u64; let mut wl = 0u64;
        let mut two = 0u64; let mut minidx = [0u64; 41]; let mut maxgap = [0u64; 4]; let mut alph = vec![];
        let mut hopmax = 0u32; let mut hopsum = 0u64;
        for b in &bl {
            let a = b.seq.len(); let n = b.syms.len();
            let i0 = b.syms.iter().take_while(|&&s| s < 2).count();
            // the dense arrays
            let (mut r, mut w) = (Vec::<u8>::new(), Vec::<u64>::new());
            let mut i = i0;
            while i < n { r.push((b.syms[i] - 1) as u8); let mut x = 1u64; let mut j = 0; while i + 1 + j < n && b.syms[i + 1 + j] < 2 { x += (1 + b.syms[i + 1 + j] as u64) << j; j += 1; }
                // six digits or fewer: at most 127 rows; seven or more: at least 128
                assert_eq!(j <= 6, x <= 127); if j >= 6 { d6 += 1; } if x > 127 { long += 1; }
                w.push(x); i += 1 + j; }
            let m = r.len(); if m == 0 { continue; }
            nb += 1; lits += m as u64; syms += n as u64; alph.push(a);
            for &x in &r { hi[(x >> 5) as usize] += 1; }
            // truth
            let mut list: Vec<u8> = b.seq.clone(); let mut truth = Vec::with_capacity(m);
            for &x in &r { let c = list.remove(x as usize); list.insert(0, c); truth.push(c); }
            let mut cnt = [0u64; 256]; let mut cn2 = [0u64; 256];
            for i in 0..m { cnt[truth[i] as usize] += w[i]; }
            let la = a.div_ceil(8) * 8; let one = la <= 192; if !one { two += 1; }
            let mut x = vec![0u8; la + N]; for p in 0..a { x[la - 1 - p] = b.seq[p]; }
            let mut out: Vec<u8> = vec![];
            r.resize(m.div_ceil(N * LANES) * N * LANES, 0); w.resize(r.len(), 0);
            for (bi, batch) in r.chunks(N * LANES).enumerate() {
                // each lane one window; rows are places in the window
                let mut code = vec![[0u16; N]; LANES];
                for l in 0..LANES {
                    let q = &batch[N * l..N * l + N];
                    for i in 0..N {
                        let off: i8 = if one || q[i] < 64 { 64 } else { 0 };
                        let mut v: i8 = (q[i] as i16 - 129 + off as i16).try_into().unwrap();
                        for u in (0..i).rev() { let t = off.saturating_add((q[u] ^ 0x80) as i8); if t > v { v = v.checked_sub(1).unwrap(); } }
                        let p = v as i16 + 129 - off as i16;
                        let c = la as i16 - 1 - p; if one { assert!((0..256).contains(&c)); }
                        code[l][i] = c as u16;
                    }
                }
                for l in 0..LANES {
                    let at = (bi * LANES + l) * N; if at >= m { break; }
                    wins += 1;
                    let q = &batch[N * l..N * l + N];
                    if q.contains(&255) { w255 += 1; }
                    let mut dead = vec![false; la + N];
                    let mut hop = [0u32; N];
                    for i in 0..N { let c = code[l][i] as usize; assert!(c < la + i); assert!(!dead[c]); dead[c] = true; let y = x[c]; x[la + i] = y; out.push(y); cn2[y as usize] += w[at + i]; if c >= la { rep += 1; hop[i] = hop[c - la] + 1; hopmax = hopmax.max(hop[i]); } hopsum += hop[i] as u64; }
                    if (at..(at + N).min(m)).any(|i| w[i] > 127) { wl += 1; }
                    let first = dead.iter().position(|d| *d).unwrap(); minidx[first / 8] += 1;
                    let mut g = 0; let mut mg = 0; for i in first..la { if dead[i] { mg = mg.max(g); g = 0 } else { g += 1 } }
                    maxgap[if mg <= 8 { 0 } else if mg <= 16 { 1 } else if mg <= 32 { 2 } else { 3 }] += 1;
                    let keep: Vec<u8> = (0..la + N).filter(|&i| !dead[i]).map(|i| x[i]).collect(); assert_eq!(keep.len(), la);
                    x[..la].copy_from_slice(&keep);
                }
            }
            assert_eq!(&out[..m], &truth[..]); assert_eq!(cnt, cn2);
        }
        alph.sort();
        println!("{f}: blocks {nb} symbols {syms} literals {lits} all labels and row counts equal; two-class blocks {two}; alphabets {}..{} median {}", alph[0], alph[alph.len() - 1], alph[alph.len() / 2]);
        println!("  rank by 32s % {:?}", hi.iter().map(|x| (1e4 * *x as f64 / lits as f64).round() / 100.0).collect::<Vec<_>>());
        println!("  windows {wins}, with rank 255 {w255}; repeats inside the window {:.1}%; chain most {hopmax} mean {:.2}; runs over 127 rows {:.3}% in {:.1}% of windows; six digits or more {:.3}%", 100.0 * rep as f64 / lits as f64, hopsum as f64 / lits as f64, 100.0 * long as f64 / lits as f64, 100.0 * wl as f64 / wins as f64, 100.0 * d6 as f64 / lits as f64);
        println!("  first group with a dead entry {:?}", minidx.iter().map(|x| (1000.0 * *x as f64 / wins as f64).round() / 10.0).collect::<Vec<_>>());
        println!("  longest live stretch after it: <=8, <=16, <=32, more: {:?}", maxgap.iter().map(|x| (1000.0 * *x as f64 / wins as f64).round() / 10.0).collect::<Vec<_>>());
    }
}
