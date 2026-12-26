//! The algebra of the candidates, lane by lane on arrays, against the table built from the runs. Nothing here is timed.
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
fn reference(r: &[(u8, u32)]) -> Vec<u32> {
    let mut c = [0u32; 256]; for &(b, w) in r { c[b as usize] += w; } let mut x = 0; for y in c.iter_mut() { let z = *y; *y = x; x += z; }
    let mut t = Vec::with_capacity(x as usize); for &(b, w) in r { for _ in 0..w { t.push(c[b as usize] << 8 | b as u32); c[b as usize] += 1; } } t
}
/// the front keeps occurrence minus row; the fill relocates two values an add and expands eight rows a step,
/// the values lying in the top of the table's own storage. `cap` = the bound on rows
fn offsets(r: &[(u8, u32)], cap: usize) -> Vec<u32> {
    let n: usize = r.iter().map(|x| x.1 as usize).sum(); assert!(n <= cap);
    let mut t = vec![0xDEAD_BEEFu32; cap + 16]; let top = cap - r.len();
    let mut cnt: Vec<u32> = (0..256u32).map(|c| (c << 24) + (1 << 23)).collect(); let mut p = 0u32;
    let mut bits = vec![0u8; cap / 8 + 9];
    // the front, with today's registers: value = count - p; p += w; count = value + p
    for (i, &(c, w)) in r.iter().enumerate() { let c = c as usize; bits[p as usize / 8] |= 1 << (p % 8); let d = cnt[c].wrapping_sub(p); p += w; cnt[c] = d.wrapping_add(p); t[top + i] = d; }
    let mut lo = [0u64; 256]; let mut x = 0u64; for c in 0..256 { lo[c] = x; x += (cnt[c] - ((c as u32) << 24) - (1 << 23)) as u64; }
    assert_eq!(x as usize, n);
    let mut i = 0; while i < r.len() { // pairs; the odd one's partner is slack
        let (a, b) = (t[top + i], t[top + i + 1]); let v = (a as u64 | (b as u64) << 32).wrapping_add(lo[(a >> 24) as usize]).wrapping_add(lo[(b >> 24) as usize] << 32);
        if i + 1 < r.len() { assert_eq!((a >> 24) as u8, r[i].0); assert_eq!((b >> 24) as u8, r[i + 1].0); assert!((a as u64 + lo[(a >> 24) as usize]) >> 32 == 0); }
        t[top + i] = v as u32; t[top + i + 1] = (v >> 32) as u32; i += 2; }
    let (mut run, mut row) = (top, 0usize);
    while row < n {
        // heads of rows row+1 ..= row+8
        let m = (0..8).map(|x| ((bits[(row + 1 + x) / 8] >> ((row + 1 + x) % 8)) as u32 & 1) << x).sum::<u32>();
        let win: Vec<u32> = (0..8).map(|k| t[run + k]).collect();
        for j in 0..8 { let k = (m & ((1 << j) - 1)).count_ones() as usize; let v = win[k].wrapping_add((row + j) as u32).wrapping_sub(1 << 23); t[row + j] = v.rotate_left(8); }
        run += m.count_ones() as usize; row += 8;
    }
    t.truncate(n); t
}
/// today's records, a tile of rows with an unreachable filler, two halves side by side
fn tiles(r: &[(u8, u32)]) -> Vec<u32> {
    const F: u32 = 0xFF80_0000; const R: usize = 2048;
    let mut rec = vec![]; for &(c, w) in r { let mut l = w; while l > 0 { let x = l.min(127); rec.push((c, x)); l -= x; } }
    let n: usize = r.iter().map(|x| x.1 as usize).sum(); let mut t = vec![0u32; n + 4096];
    let mut nx = [0u32; 256]; for &(b, w) in r { nx[b as usize] += w; } let mut x = 0; for (c, y) in nx.iter_mut().enumerate() { let z = *y; *y = x + ((c as u32) << 24); x += z; }
    let mut tile = vec![F; R + 4 * 127 + 32]; let (mut i, mut p, mut done, mut carry) = (0, 0usize, 0usize, F);
    while i < rec.len() || done < n {
        while p < done + R && i < rec.len() { let (c, w) = rec[i]; let c = c as usize; let v = nx[c].wrapping_sub(p as u32); assert_ne!(v, F); tile[p - done] = v; nx[c] += w; p += w as usize; i += 1; }
        let last = i == rec.len(); let rows = if last { (p - done + 15) / 16 * 16 } else { (p - done) / 16 * 16 }; let half = rows / 2;
        // the second half's carry: the last head of the first half (or the first half's own carry)
        let mut c1 = carry; for g in (0..half).rev() { if tile[g] != F { c1 = tile[g]; break; } }
        for (h, mut cy) in [(0, carry), (half, c1)] { for g in (0..half).step_by(8) { let at = h + g;
            let w: Vec<u32> = tile[at..at + 8].to_vec(); let head: Vec<bool> = w.iter().map(|&v| v != F).collect();
            let o: Vec<u32> = (0..8).map(|j| (0..=j).rev().find(|&k| head[k]).map_or(cy, |k| w[k])).collect(); cy = o[7];
            for j in 0..8 { t[done + at + j] = o[j].wrapping_add((done + at + j) as u32).rotate_left(8); tile[at + j] = F; } } if h > 0 || half == 0 { carry = cy; } }
        let rest: Vec<u32> = tile[rows..rows + 32].to_vec(); for k in 0..32 { tile[rows + k] = F; } if rows > 0 { for k in 0..32 { tile[k] = rest[k]; } }
        done += rows; if last { break; }
    }
    t.truncate(n); t
}
fn main() {
    let (mut blocks, mut rows) = (0, 0u64);
    for f in std::env::args().skip(1) { let d = std::fs::read(&f).unwrap(); for b in bz::blocks(&d).iter() { let r = bz::runs(b); let cap = b.level as usize * 100_000; let a = reference(&r); assert!(a == offsets(&r, cap)); assert!(a == tiles(&r)); blocks += 1; rows += a.len() as u64; } }
    println!("{blocks} blocks, {rows} rows equal");
    let mut s = 88172645463325252u64; let mut rnd = |k: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s % k };
    let mut cases = 0;
    for t in 0..40_000u32 { let alpha = [1, 2, 3, 17, 255, 256][rnd(6) as usize]; let m = 1 + rnd(if t % 50 == 0 { 6000 } else { 60 }) as usize; let lens = [1, 2, 9, 40, 300, 5000][rnd(6) as usize]; let mut r: Vec<(u8, u32)> = vec![]; let mut tot = 0u64;
        for _ in 0..m { let c = if alpha == 1 { 255 } else { rnd(alpha) as u8 }; let w = 1 + rnd(lens) as u32; if let Some(l) = r.last_mut() { if l.0 == c { l.1 += w; tot += w as u64; continue; } } r.push((c, w)); tot += w as u64; }
        if tot > 900_000 { continue; }
        // the tightest bound (cap = rows) and a loose one
        let a = reference(&r); assert!(a == offsets(&r, tot as usize), "tight {t}"); assert!(a == offsets(&r, (tot + rnd(500)) as usize)); assert!(a == tiles(&r), "tiles {t}"); cases += 1; }
    for r in [vec![(0u8, 900_000u32)], vec![(255, 900_000)], (0..900_000u32).map(|i| ((i % 256) as u8, 1)).collect::<Vec<_>>(), (0..900_000u32).map(|i| ((255 - i % 256) as u8, 1)).collect()] { let a = reference(&r); assert!(a == offsets(&r, 900_000)); assert!(a == tiles(&r)); cases += 1; }
    println!("{cases} made cases equal");
}
