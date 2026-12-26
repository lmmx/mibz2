// how often do bucket bases fixed before a block still hold it?
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn caps(c: &[u64; 256], tot: u64, floor: u64) -> [u64; 256] { let s: u64 = c.iter().map(|x| x + floor).sum(); let mut w = [0; 256]; for b in 0..256 { w[b] = (c[b] + floor) * tot / s; } w }
fn main() {
    let f = std::env::args().nth(1).unwrap(); let d = std::fs::read(&f).unwrap();
    let mut cn: Vec<[u64; 256]> = vec![]; let mut lit = vec![];
    for b in bz::blocks(&d).iter() { let mut c = [0u64; 256]; let r = bz::runs(b); for &(x, w) in &r { c[x as usize] += w as u64; } cn.push(c); lit.push(r.len()); }
    let tot = (1u64 << 23) - 256 * 16;
    // direct blocks only: the ones this route takes
    let take: Vec<usize> = (0..cn.len()).filter(|&i| lit[i] as f64 > 0.16 * 900_000.0).collect();
    println!("{f}: {} blocks, {} taken", cn.len(), take.len());
    for floor in [500u64, 2000, 8000] {
        let fits = |c: &[u64; 256], w: &[u64; 256]| (0..256).all(|b| c[b] <= w[b]);
        let uni = caps(&[0; 256], tot, 1); let u = take.iter().filter(|&&i| !fits(&cn[i], &uni)).count();
        let prev = take.windows(2).filter(|p| !fits(&cn[p[1]], &caps(&cn[p[0]], tot, floor))).count();
        let far = take.windows(11).filter(|p| !fits(&cn[p[10]], &caps(&cn[p[0]], tot, floor))).count();
        // a worker's life: ten workers, bases kept until they fail, then rebuilt from the most seen of each byte
        let (mut reloc, mut worst, mut sum) = (0, 0u64, 0u64);
        for k in 0..10 { let mut w = [0u64; 256]; let mut most = [0u64; 256]; let mut touched = [0u64; 256]; let mut top = 0;
            for i in take.iter().skip(k).step_by(10) { let c = &cn[*i]; for b in 0..256 { most[b] = most[b].max(c[b]); }
                if !fits(c, &w) { reloc += 1; w = caps(&most, tot, floor); touched = [0; 256]; }
                for b in 0..256 { touched[b] = touched[b].max(c[b]); }
                top = top.max(touched.iter().map(|x| (x * 4 + 4095) / 4096 + (*x > 0) as u64).sum::<u64>()); }
            worst = worst.max(top); sum += top; }
        println!(" floor {floor}: uniform fails {u}; previous fails {prev}; ten before fails {far}; ten workers' relocations {reloc} of {}; pages touched mean {:.0} worst {worst} (dense table: 879)", take.len(), sum as f64 / 10.0);
    }
    // all blocks of a file by one worker
}
