use cen::bz;
// band widths, per-byte thin counts from block to block, runs in the L-order column
fn main() {
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let blocks = bz::blocks(&d); let limit = 16u32;
    let mut prev: Option<[u32;256]> = None; let mut prev2: Option<[u32;256]> = None;
    let caps = [(125u32, 256u32), (150, 512), (200, 1024), (200, 2048), (300, 2048), (400, 1024)];
    let mut fail = vec![0usize; caps.len()]; let mut sum = vec![0u64; caps.len()]; let mut worst = vec![0u64; caps.len()]; let mut tried = 0;
    let mut hist = [0usize; 12]; let mut rowsin = [0usize; 12]; let mut nb = 0; let mut lines = 0usize; let (mut maxthin, mut maxm) = (0, 0);
    for (bi, b) in blocks.iter().enumerate() {
        if b.syms.len() < 60_000 { continue; }
        let runs = bz::runs(b); let n: usize = runs.iter().map(|r| r.1 as usize).sum(); if n < 880_000 || runs.len() > 100_000 { continue; }
        let mut thin = [0u32;256]; for &(c,w) in &runs { if w <= limit { thin[c as usize] += w; } }
        maxthin = maxthin.max(*thin.iter().max().unwrap()); maxm = maxm.max(thin.iter().sum::<u32>());
        if let Some(p) = prev { tried += 1; for (i,&(pc, add)) in caps.iter().enumerate() {
            let cap: Vec<u32> = (0..256).map(|a| { let q = p[a].max(prev2.map_or(0, |q| q[a])); let used = b.seq.contains(&(a as u8)); if used { (q as u64 * pc as u64 / 100) as u32 + add } else { 0 } }).collect();
            let s: u64 = cap.iter().map(|&c| c as u64).sum(); sum[i] += s; worst[i] = worst[i].max(s);
            if (0..256).any(|a| thin[a] > cap[a]) { fail[i] += 1; }
        } }
        prev2 = prev; prev = Some(thin);
        if bi % 12 == 0 { nb += 1;
            // bands by brute force
            let mut l = Vec::with_capacity(n); let mut keep = Vec::with_capacity(n); let mut rid = Vec::with_capacity(n);
            for (i,&(c,w)) in runs.iter().enumerate() { for _ in 0..w { l.push(c); keep.push(w <= limit); rid.push(i as u32); } }
            keep[b.orig_ptr as usize] = true;
            let mut cnt = [0usize;257]; for &c in &l { cnt[c as usize+1] += 1; } for a in 0..256 { cnt[a+1] += cnt[a]; }
            let mut tt = vec![0u32; n]; for (i,&c) in l.iter().enumerate() { tt[cnt[c as usize]] = i as u32; cnt[c as usize] += 1; }
            let mut pr = (0u64, 0u32, 0u32, 0u8); let mut w = 0usize; let mut x = 0usize; let mut x0 = 0usize;
            let mut close = |w: usize, x0: usize| if w > 0 { let k = match w { 1 => 0, 2 => 1, 3..=4 => 2, 5..=8 => 3, 9..=16 => 4, 17..=32 => 5, 33..=64 => 6, 65..=128 => 7, 129..=256 => 8, 257..=1024 => 9, _ => 10 }; hist[k] += 1; rowsin[k] += w; lines += (x0 + w - 1) / 16 - x0 / 16 + 1; };
            for y0 in 0..n { if !keep[y0] { continue; } let mut y = y0 as u32; let mut h = 7u64; let q = loop { let q = tt[y as usize]; if keep[q as usize] { break q; } h = (h ^ rid[q as usize] as u64).wrapping_mul(0x100000001b3).rotate_left(23); y = q; };
                let c = l[q as usize]; let same = w > 0 && pr.0 == h && pr.1 + 1 == y && pr.2 + 1 == y0 as u32 && pr.3 == c;
                if !same { close(w, x0); w = 0; x0 = x; } w += 1; x += 1; pr = (h, y, y0 as u32, c); }
            close(w, x0);
        }
    }
    println!("tried {tried}; largest thin count of a byte {maxthin}, largest m {maxm}");
    for (i,c) in caps.iter().enumerate() { println!("cap {}% + {}: fails {} ({:.2}%), mean sum {}, worst {}", c.0, c.1, fail[i], 100.0*fail[i] as f64 / tried as f64, sum[i] / tried as u64, worst[i]); }
    let names = ["1","2","3-4","5-8","9-16","17-32","33-64","65-128","129-256","257-1024",">1024"];
    let tb: usize = hist.iter().sum(); let tr: usize = rowsin.iter().sum();
    println!("{nb} blocks: bands {} rows {} lines touched {}", tb/nb, tr/nb, lines/nb);
    for i in 0..11 { println!("  width {:>8}: bands {:5.1}% rows {:5.1}%", names[i], 100.0*hist[i] as f64/tb as f64, 100.0*rowsin[i] as f64/tr as f64); }
}
