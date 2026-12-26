use cen::bz;
// distribution of dates (literals since the byte was last a literal), a small gshare-ish predictor on date>=W
fn main() {
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let blocks = bz::blocks(&d);
    let bs: Vec<_> = blocks.iter().filter(|b| b.syms.len() > 60_000).step_by(10).collect();
    let (mut n, mut nb) = (0usize, 0);
    let ws = [16usize, 32, 48, 56, 60, 64, 96, 128, 192, 256];
    let mut over = [0usize; 10]; let mut miss = [0usize; 10];
    let mut pages = vec![0usize; 8]; // reused
    for b in &bs {
        let runs = bz::runs(b); if runs.len() > 100_000 { continue; } nb += 1;
        let mut last = [usize::MAX / 2; 256];
        for (i,&c) in b.seq.iter().enumerate() { last[c as usize] = usize::MAX/2 - i; }
        let mut last = [i64::MIN / 2; 256]; for (i,&c) in b.seq.iter().enumerate() { last[c as usize] = -(i as i64) - 1; }
        let mut pht = vec![vec![1u8; 1 << 14]; 10]; let mut hist = [0usize; 10];
        for (t,&(c,_)) in runs.iter().enumerate() {
            let date = (t as i64 - last[c as usize]) as usize; last[c as usize] = t as i64; n += 1;
            for (k,&w) in ws.iter().enumerate() {
                let o = date > w; over[k] += o as usize;
                let p = &mut pht[k][hist[k] & 0x3fff]; if (*p >= 2) != o { miss[k] += 1; }
                if o { *p = (*p + 1).min(3) } else { *p = p.saturating_sub(1) } hist[k] = hist[k] << 1 | o as usize;
            }
            let _ = &mut pages;
        }
    }
    println!("{nb} blocks {} literals a block", n / nb);
    for (k,&w) in ws.iter().enumerate() { println!("date > {w:>3}: {:.2}%  predicted wrong {:.2}%", 100.0 * over[k] as f64 / n as f64, 100.0 * miss[k] as f64 / n as f64); }
}
