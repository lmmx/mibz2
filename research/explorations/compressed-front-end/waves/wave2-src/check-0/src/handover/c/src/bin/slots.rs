#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn main() { for f in std::env::args().skip(1) { let d = std::fs::read(&f).unwrap(); let cn: Vec<[u64; 256]> = bz::blocks(&d).iter().filter_map(|b| { let mut c = [0u64; 256]; let r = bz::runs(b); for &(x, w) in &r { c[x as usize] += w as u64; } (r.len() > 144_000).then_some(c) }).collect();
    let mut tot = vec![]; let mut fresh = 0u64; let mut used = 0u64;
    for k in 0..10 { let mut m = [0u64; 256]; let mut last = [0u64; 256]; for c in cn.iter().skip(k).step_by(10) { for b in 0..256 { let p = (c[b] * 4 + 4095) / 4096; m[b] = m[b].max(p); fresh += p.saturating_sub(last[b]); last[b] = p; used += p; } } tot.push(m.iter().sum::<u64>()); }
    println!("{f}: {} blocks; pages kept a worker at the end mean {} max {}; pages a block {}; faults a block if every excess page is given back {}", cn.len(), tot.iter().sum::<u64>() / 10, tot.iter().max().unwrap(), used / cn.len() as u64, fresh / cn.len() as u64); } }
