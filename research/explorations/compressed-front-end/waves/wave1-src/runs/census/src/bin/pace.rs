// The interleaved loop's pacing on the real symbols: an iteration is `n` scheduled lookups and one window of K literals.
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/sim/src/predict.rs"]
#[allow(dead_code)]
mod predict;
use bz::*;
use predict::Predictor;
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let bs = blocks(&d);
    let open: Vec<&Block> = bs.iter().filter(|b| {
        let max = 100_000 * b.level as usize;
        let lit = b.syms.iter().filter(|&&s| s > 1).count();
        b.syms.len() * 25 >= max && lit * 100 <= max * 16
    }).collect();
    let nb = open.len() as f64;
    for (k, fast, slow) in [(8usize, 8usize, 4usize), (8, 12, 4), (6, 8, 4), (12, 12, 8), (5, 8, 4), (10, 12, 8)] {
        for (low, high) in [(192usize, 1024usize), (192, 2048), (256, 4096)] {
            let mut p = Predictor::default();
            let (mut fi, mut si, mut only, mut sw, mut miss, mut after, mut short) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
            for b in &open {
                // output position after each scheduled lookup
                let ng = b.sel.len();
                let mut e = vec![0usize; ng];
                let mut end = usize::MAX / 2;
                for g in (0..ng).rev() { if g + 1 < ng && b.sel[g + 1] != b.sel[g] { end = (g + 1) * 50; } e[g] = end; }
                let n = b.syms.len();
                let mut at = vec![0usize];
                let (mut o, mut cur) = (0usize, 3u8);
                while o < n {
                    let l = e[o / 50] - o;
                    let next = if (2..=6).contains(&l) { 1 } else { 3 };
                    let (root, kk) = if cur == 3 { (10, 3) } else { (8, 1) };
                    let (mut used, mut c) = (0u32, 0usize);
                    while c < kk && o + c < n && used + b.bits[o + c] as u32 <= root { used += b.bits[o + c] as u32; c += 1; }
                    o += c.max(1); at.push(o); cur = next;
                }
                let pos: Vec<usize> = (0..n).filter(|&i| b.syms[i] > 1).collect();
                let (mut j, mut i) = (0usize, 0usize);
                let mut mode = 0; // 0 fast, 1 slow
                let mut br = |t: bool, pc: u64| { let m = !p.branch(pc, pc + 0x100, t); p.direct(pc + 0x40, pc - 0x100); m as u64 };
                while j + 1 < at.len() && i + k < pos.len() {
                    // enough decoded for a window?
                    if at[j] < pos[i] + low && at[j] < n {
                        miss += br(true, 0x401000);
                        while at[j.min(at.len() - 1)] < pos[i] + high / 2 && j + 1 < at.len() { j = (j + 4).min(at.len() - 1); only += 1; }
                        miss += br(false, 0x405000);
                        mode = 0;
                    } else { miss += br(false, 0x401000); }
                    let back = at[j] - pos[i].min(at[j]);
                    let was = mode;
                    if mode == 0 && back > high { mode = 1; } else if mode == 1 && back < (low + high) / 2 { mode = 0; }
                    if was != mode { sw += 1; }
                    miss += br(was != mode, 0x402000 + 0x1000 * was as u64);
                    j = (j + if mode == 0 { fast } else { slow }).min(at.len() - 1);
                    if mode == 0 { fi += 1 } else { si += 1 }
                    if pos[i + k] < pos[i] + 57 { i += k; } else { short += 1; i += k; }
                }
                after += (pos.len() - i) as u64;
            }
            println!("K {k} lookups {fast}/{slow} low {low} high {high}: iterations {:.0}+{:.0}, batches of 4 alone {:.0}, mode changes {:.0}, mispredicts {:.0}, short windows {:.0}, literals after Huffman ends {:.0}",
                fi as f64 / nb, si as f64 / nb, only as f64 / nb, sw as f64 / nb, miss as f64 / nb, short as f64 / nb, after as f64 / nb);
        }
    }
}
