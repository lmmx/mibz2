//! The log front's lane arithmetic, 9-bit places and right-aligned squeeze in place, on random ranks and every alphabet size
fn main() {
    let mut x = 0x1234_5678_9abc_def1u64;
    let mut rnd = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) % n };
    let mut runs = 0u64;
    // right-aligned packing: which entries of 8 stay, at the high end
    let perm: Vec<[usize; 8]> = (0..256usize).map(|dead| { let keep: Vec<usize> = (0..8).filter(|i| dead >> i & 1 == 0).collect(); let mut p = [0; 8]; for (k, &i) in keep.iter().enumerate() { p[8 - keep.len() + k] = i; } p }).collect();
    for a in 2..=256usize { for style in 0..6 {
        let n = 64 * 5 + rnd(64) as usize;
        let r: Vec<u16> = (0..n).map(|k| (match style { 0 => 1 + rnd(a as u64 - 1), 1 => a as u64 - 1, 2 => 1, 3 => 1 + rnd((a as u64 - 1).min(8)), 4 => if k % 3 == 0 { a as u64 - 1 } else { 1 + rnd(a as u64 - 1) }, _ => a as u64 - 1 - rnd((a as u64 - 1).min(70)) }) as u16).collect();
        let w: Vec<u32> = (0..n).map(|_| 1 + rnd(9) as u32).collect();
        let mut list: Vec<u8> = (0..a).map(|i| (i * 7 + 3) as u8).collect(); // (7 is odd: all different)
        let mut occ = [0u32; 256];
        let mut buf = vec![0xdead_be00u32; 128 + 256 + 8]; // the list from 128
        for i in 0..a { buf[128 + i] = list[i] as u32; }
        for (rw, ww) in r.chunks(64).zip(w.chunks(64)) {
            let m = rw.len();
            for j in 0..m {
                let hl = |i: usize| (63i32 - rw[i].min(191) as i32) as i8;
                let hh = |i: usize| (191i32 - rw[i].max(64) as i32) as i8;
                let (mut g, mut h) = (hl(j).wrapping_add(1), hh(j).wrapping_add(1));
                for i in (0..j).rev() { g = g.wrapping_add((g > hl(i)) as i8); h = h.wrapping_add((h > hh(i)) as i8); }
                // bytes, then 9 bits: place + 64
                let (lo, hi) = ((128i32 - g as i32) as u8, (256i32 - h as i32) as u8); // 64 - g + 64, 192 - h + 64, mod 256
                let high = rw[j] >= 192;
                let b = if high { hi } else { lo };
                let top = high && b < 64; // 256 and up
                let place = b as i64 + if top { 256 } else { 0 } - 64;
                let at = (128 + place) as usize;
                let e = buf[at]; assert_ne!(e, u32::MAX);
                let c = list.remove(rw[j] as usize); list.insert(0, c);
                assert_eq!(e, occ[c as usize] << 8 | c as u32, "alphabet {a} style {style} run {j} place {place}");
                occ[c as usize] += ww[j]; buf[128 - 1 - j] = e + (ww[j] << 8); buf[at] = u32::MAX; runs += 1;
            }
            if m < 64 { // the last window: the totals are the live entries
                let mut t = [0u32; 256]; for k in 128 - m..128 + a { if buf[k] != u32::MAX { t[(buf[k] & 255) as usize] = buf[k] >> 8; } } assert_eq!(t, occ); break
            }
            let top = 128 + a; let mut killed = 0; let mut f = top as i64;
            while f > 64 { for _ in 0..4 { f -= 8; if f < 0 { break }
                let v: [u32; 8] = std::array::from_fn(|i| buf[f as usize + i]);
                let d = (0..8).fold(0, |d, i| d | ((v[i] == u32::MAX) as usize) << i);
                for i in 0..8 { buf[f as usize + killed + i] = v[perm[d][i]]; }
                killed += d.count_ones() as usize; } }
            for i in 0..a { assert_eq!(buf[128 + i] & 255, list[i] as u32); }
        }
    } }
    println!("{runs} random runs, alphabets of 2 to 256: entries, order and totals agree");
}
