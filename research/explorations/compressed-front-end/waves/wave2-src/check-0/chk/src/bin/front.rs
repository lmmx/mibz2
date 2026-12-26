//! Independent check of the wave-2 fronts and fills: lanes, stores and overruns as the lists have them.
const W: usize = 64;
struct Dense { r: Vec<u8>, w8: Vec<u8>, long: Vec<(usize, u32)>, lead: u32 }
/// R1's structure pass, 32 lanes, chunks of 1,024 symbols, 8 symbols packed by a shuffle table
fn structure_r1(bytes: &[u8], pos256: &[u32]) -> Option<Dense> {
    let n = bytes.len(); let mut s = bytes.to_vec(); s.resize(n + 96, 2);
    let mut t = [[0u8; 16]; 4];
    for a in 0..3usize { for b in 0..3usize { let k = a | b << 2; let v = if a == 2 { 0 } else if b == 2 { a + 1 } else { a + 1 + 2 * (b + 1) } as u8; t[0][k] = 1 + v; t[1][k] = if a < 2 && b < 2 { 255 } else { 0 }; t[2][k] = 4 * v; t[3][k] = 16 * v; } }
    let sh = |t: &[u8; 16], i: u8| if i & 0x80 != 0 { 0 } else { t[(i & 15) as usize] };
    let mut comp = vec![[0x80u8; 8]; 256]; for m in 0..256usize { let mut k = 0; for i in 0..8 { if m >> i & 1 == 1 { comp[m][k] = i as u8; k += 1; } } }
    let (mut r, mut w8) = (vec![0u8; n + 64], vec![0u8; n + 64]); let mut fill = 0usize; let mut long = vec![]; let mut place256 = vec![];
    let lead_k = s[..n].iter().take_while(|&&x| x < 2).count(); if lead_k > 21 { return None; }
    let lead: u32 = (0..lead_k).map(|k| (1 + s[k] as u32) << k).sum();
    let mut pi = 0;
    for c0 in (0..n).step_by(1024) {
        let e = (c0 + 1024).min(n);
        let q: Vec<u8> = (0..1024 + 32).map(|j| { let g = |i: usize| s.get(i).copied().unwrap_or(2).min(2); g(c0 + j) | g(c0 + j + 1) << 2 }).collect();
        for v0 in (0..e - c0).step_by(32) {
            let mut x = [0u8; 32]; let mut lit = 0u32; let mut wide = 0u32;
            for l in 0..32 { let j = v0 + l; let (q1, q3, q5) = (q[j + 1], q[j + 3], q[j + 5]);
                x[l] = sh(&t[0], q1).wrapping_add(sh(&t[2], q3).wrapping_add(sh(&t[3], q5) & sh(&t[1], q3)) & sh(&t[1], q1));
                if c0 + j < n && s[c0 + j] >= 2 { lit |= 1 << l; } if (x[l] as i8) > 63 { wide |= 1 << l; } }
            // the rare branch
            let mut z = wide & lit; while z != 0 { let l = z.trailing_zeros() as usize; z &= z - 1; let at = c0 + v0 + l; let mut k = 0; while at + 1 + k < n && s[at + 1 + k] < 2 { k += 1; } if k > 21 { return None; } if k > 6 { let v = 1 + (0..k).map(|d| (1 + s[at + 1 + d] as u32) << d).sum::<u32>(); long.push((fill + (lit & ((1u64 << l) - 1) as u32).count_ones() as usize, v)); x[l] = 127; } else { assert_eq!(k, 6); } }
            // symbol 256 of these 32
            while pi < pos256.len() && (pos256[pi] as usize) < c0 + v0 + 32 { let l = pos256[pi] as usize - c0 - v0; place256.push(fill + (lit & ((1u64 << l) - 1) as u32).count_ones() as usize); pi += 1; }
            for g in 0..4 { let m = (lit >> (8 * g) & 255) as usize; for k in 0..8 { let i = comp[m][k]; if i < 8 { r[fill + k] = s[c0 + v0 + 8 * g + i as usize].wrapping_sub(1); w8[fill + k] = x[8 * g + i as usize]; } else { r[fill + k] = 0xEE; w8[fill + k] = 0xEE; } } fill += m.count_ones() as usize; }
        }
    }
    for p in place256 { assert_eq!(r[p], 254); r[p] = 255; }
    r.truncate(fill); w8.truncate(fill); Some(Dense { r, w8, long, lead })
}
/// W1's: digits' values, two-digit sums, four digits and the fifth
fn structure_w1(bytes: &[u8], fifth: bool) -> Vec<u8> {
    let n = bytes.len(); let g = |i: usize| bytes.get(i).copied().unwrap_or(9); let v = |i: usize| if g(i) < 2 { g(i) + 1 } else { 0 }; let u = |i: usize| if v(i) == 0 { 0 } else { v(i) + 2 * v(i + 1) };
    (0..n).filter(|&j| g(j) >= 2).map(|j| { let (a, b) = (u(j + 1), u(j + 3)); let mut x = a + if a > 2 { 4 * b } else { 0 }; if fifth && x > 14 { x += v(j + 5); } x += 1; if x > 16 { 255 } else { x } }).collect()
}
/// places of a batch: 32 windows a vector, triangles first, then rectangles nearest first (R2's order); u8/i8 lanes
fn places_r1(r: &[u8], la: usize) -> Vec<u16> {
    assert_eq!(r.len(), 2048); let two = la > 192; let mut out = vec![0u16; 2048];
    let row = |i: usize, l: usize| r[64 * l + i];
    let (mut v, mut off, mut t) = (vec![[0i8; 32]; 64], vec![[0i8; 32]; 64], vec![[0i8; 32]; 64]);
    for i in 0..64 { for l in 0..32 { let x = row(i, l); if two { off[i][l] = if x < 64 { 64 } else { 0 }; t[i][l] = (x ^ 0x80) as i8; v[i][l] = t[i][l].wrapping_sub(1).wrapping_add(off[i][l]); } else { assert!(x < 192); t[i][l] = x.wrapping_sub(64) as i8; v[i][l] = x.wrapping_sub(65) as i8; } } }
    let step = |v: &mut [i8; 32], th: &[i8; 32], off: &[i8; 32]| for l in 0..32 { let c = if two { off[l].saturating_add(th[l]) } else { th[l] }; let m = if c > v[l] { -1i8 } else { 0 }; v[l] = v[l].wrapping_add(m); };
    for tile in 0..8 { for k in 0..8 { let i = 8 * tile + k; for u in (8 * tile..i).rev() { let th = t[u]; step(&mut v[i], &th, &off[i]); } } }
    for tile in 0..8 { for s in (0..tile).rev() { for u in (0..8).rev() { let th = t[8 * s + u]; for k in 0..8 { let i = 8 * tile + k; step(&mut v[i], &th, &off[i]); } } } }
    for i in 0..64 { for l in 0..32 { out[64 * l + i] = if two { ((la as i32 - 130) as u8).wrapping_sub(v[i][l] as u8) as u16 + off[i][l] as u8 as u16 } else { ((la as i32 - 66) as u8).wrapping_sub(v[i][l] as u8) as u16 }; } }
    out
}
/// W1's, two clamped traces, place + 64 in 9 bits
fn places_w1(rw: &[u8], wide: bool) -> Vec<i32> {
    let hl: Vec<i8> = rw.iter().map(|&x| 63u8.wrapping_sub(x.min(191)) as i8).collect(); let hh: Vec<i8> = rw.iter().map(|&x| 191u8.wrapping_sub(x.max(64)) as i8).collect();
    (0..rw.len()).map(|j| { let (mut g, mut h) = (hl[j].wrapping_add(1), hh[j].wrapping_add(1)); for i in (0..j).rev() { if g > hl[i] { g = g.wrapping_add(1); } if h > hh[i] { h = h.wrapping_add(1); } }
        let (lo, hi) = (128u8.wrapping_sub(g as u8), 0u8.wrapping_sub(h as u8)); if wide && rw[j] >= 192 { hi as i32 + if hi < 64 { 256 } else { 0 } - 64 } else { lo as i32 - 64 } }).collect()
}
#[derive(Default, Debug)]
struct Tot { blocks: u64, runs: u64, rows: u64, w1_bad_rows: u64, w1_bad_blocks: u64, formula_bad: u64, lost: u64, lost_blocks: u64, long: u64, big: u64, refused: u64, slack3: usize, at_end: u64 }
fn store(t: &mut [u32], at: usize, v: [u32; 8]) { t[at..at + 8].copy_from_slice(&v); }
fn check(seq: &[u8], bytes: &[u8], pos256: &[u32], truth: &[(u8, u32)], cap: usize, tot: &mut Tot) {
    let n: usize = truth.iter().map(|x| x.1 as usize).sum(); let a = seq.len(); let la = a.div_ceil(16) * 16;
    let d = structure_r1(bytes, pos256).unwrap(); let m = d.r.len();
    // truth's table
    let mut cnt = [0u32; 256]; for x in truth { cnt[x.0 as usize] += x.1; } let mut cs = [0u32; 256]; let mut z = 0; for c in 0..256 { cs[c] = z; z += cnt[c]; }
    let mut want = Vec::with_capacity(n); let mut nx = cs; for x in truth { for _ in 0..x.1 { want.push(nx[x.0 as usize] << 8 | x.0 as u32); nx[x.0 as usize] += 1; } }
    let lits = &truth[(d.lead > 0) as usize..]; assert_eq!(lits.len(), m);
    let mut li = 0; let mut w = vec![0u32; m]; for i in 0..m { w[i] = d.w8[i] as u32; if li < d.long.len() && d.long[li].0 == i { w[i] = d.long[li].1; li += 1; } assert_eq!(w[i], lits[i].1); } assert_eq!(li, d.long.len());
    // W1's widths
    let ww = structure_w1(bytes, true); for i in 0..m { assert_eq!(ww[i] as u32, if w[i] <= 16 { w[i] } else { 255 }); }
    for (x, y) in structure_w1(bytes, false).iter().zip(&w) { if *x as u32 != if *y <= 16 { *y } else { 255 } { tot.formula_bad += 1; } }
    let mut r = d.r.clone(); r.resize(m.div_ceil(2048) * 2048, 0); let mut wp = w.clone(); wp.resize(r.len(), 0);
    // ---- R1: entries, stamps, pack; `late`: the count over 127 added after the window, as the priced list has it
    let mut ent = vec![0u32; m]; let mut fin = [0u32; 256];
    for late in [false, true] {
        let mut x = vec![[0u32; 256 + 64 + 8]; 2]; let mut mk = vec![[0u8; 256 + 64]; 2]; let mut cur = 0; let mut stamp = 0u8;
        for p in 0..a { x[0][la - 1 - p] = seq[p] as u32; } for p in a..la { x[0][la - 1 - p] = 0xAAAA_AA00; } x[0][la - 1] += d.lead << 8;
        let mut same = true;
        for (bi, b) in r.chunks(2048).enumerate() { let pl = places_r1(b, la);
            for k in 0..32 { let at = 2048 * bi + 64 * k; if at >= m { break; }
                stamp = stamp.wrapping_add(1); if stamp == 0 { mk[0] = [0; 320]; mk[1] = [0; 320]; stamp = 1; }
                let (l, h) = x.split_at_mut(1); let (xi, xo) = if cur == 0 { (&mut l[0], &mut h[0]) } else { (&mut h[0], &mut l[0]) };
                for i in 0..64 { let c = pl[64 * k + i] as usize; assert!(c < la + i && mk[cur][c] != stamp); let e = xi[c]; mk[cur][c] = stamp; let q = at + i;
                    if q < m { if late { same &= ent[q] == e; } else { ent[q] = e; } }
                    xi[la + i] = e + ((if late { wp[q].min(127) } else { wp[q] }) << 8); }
                if late { for i in 0..64 { if wp[at + i] > 127 { xi[la + i] = xi[la + i].wrapping_add((wp[at + i] - 127) << 8); tot.long += 1; if mk[cur][la + i] == stamp { tot.lost += 1; } } } }
                let mut o = 0; for g in (0..la + 64).step_by(8) { let live: Vec<u32> = (0..8).filter(|&i| mk[cur][g + i] != stamp).map(|i| xi[g + i]).collect(); let mut v = [0xEEEE_EE00u32; 8]; v[..live.len()].copy_from_slice(&live); xo[o..o + 8].copy_from_slice(&v); o += live.len(); } assert_eq!(o, la);
                cur ^= 1; } }
        if !late { for p in 0..a { let e = x[cur][la - 1 - p]; fin[(e & 255) as usize] = e >> 8; } assert_eq!(fin, cnt); } else if !same { tot.lost_blocks += 1; }
    }
    { let mut occ = [0u32; 256]; if d.lead > 0 { occ[seq[0] as usize] = d.lead; } for i in 0..m { assert_eq!(ent[i], occ[lits[i].0 as usize] << 8 | lits[i].0 as u32); occ[lits[i].0 as usize] += w[i]; } }
    // ---- R3: the fill from entries, 16 rows a run, pieces of 127
    { let (mut es, mut ws) = (vec![], vec![]); let mut put = |mut e: u32, mut v: u32| while v > 0 { let q = v.min(127); es.push(e); ws.push(q); e += q << 8; v -= q; }; put(seq[0] as u32, d.lead); for i in 0..m { put(ent[i], w[i]); }
      let mut t = vec![0u32; n + 15]; let mut p = 0usize; for (e, l) in es.iter().zip(&ws) { let y = e + (cs[(e & 255) as usize] << 8); for h in 0..2 { store(&mut t, p + 8 * h, std::array::from_fn(|j| y.wrapping_add(((8 * h + j) as u32) << 8))); } let mut k = 16; while k < *l as usize { store(&mut t, p + k, std::array::from_fn(|j| y.wrapping_add(((k + j) as u32) << 8))); k += 8; } p += *l as usize; } assert_eq!(p, n); assert!(t[..n] == want[..], "R3"); }
    // ---- W1: places, log, squeeze in place, the table written in the loop, long runs after each window (as told, and with rows 8..15 kept to runs over 16)
    for fixed in [false, true] {
        let mut t = vec![0u32; n + 40]; let mut p = 0usize; let lead = d.lead as usize; for i in 0..lead { t[i] = (i as u32) << 8 | seq[0] as u32; } p += lead;
        let mut buf = vec![0x5555_5500u32; 16 + 64 + 256 + 8]; let z = 80; for i in 0..a { buf[z + i] = seq[i] as u32; } buf[z] += d.lead << 8;
        for (rw, wv) in d.r.chunks(W).zip(w.chunks(W)) { let pl = places_w1(rw, a > 192); let mut st = vec![];
            for j in 0..rw.len() { let q = (z as i32 + pl[j]) as usize; let e = buf[q]; assert_ne!(e, u32::MAX); buf[q] = u32::MAX; store(&mut t, p, std::array::from_fn(|k| e + ((k as u32) << 8))); buf[z - 1 - j] = e + (wv[j] << 8); st.push(p); p += wv[j] as usize; }
            for j in 0..rw.len() { let v = wv[j] as usize; if v > 8 { let o = st[j]; let e = t[o]; if !fixed || v > 16 { store(&mut t, o + 8, std::array::from_fn(|k| e.wrapping_add(((8 + k) as u32) << 8))); } store(&mut t, o + v - 8, std::array::from_fn(|k| e.wrapping_add(((v - 8 + k) as u32) << 8))); if v > 24 { let mut k = 16; while v - k > 8 { store(&mut t, o + k, std::array::from_fn(|q| e.wrapping_add(((k + q) as u32) << 8))); k += 8; } } } }
            if rw.len() == W { let mut dead = 0; let mut f = z + a; while f > z - 64 { f -= 8; let v: [u32; 8] = std::array::from_fn(|i| buf[f + i]); let keep: Vec<u32> = v.iter().copied().filter(|&x| x != u32::MAX).collect(); let mut o = [0x7777_7700u32; 8]; o[8 - keep.len()..].copy_from_slice(&keep); let to = f + dead; for i in 0..8 { if to + i < buf.len() { buf[to + i] = o[i]; } } dead += 8 - keep.len(); } } }
        assert_eq!(p, n);
        let bad = (0..n).filter(|&i| t[i] + (cs[(t[i] & 255) as usize] << 8) != want[i]).count() as u64;
        if fixed { assert_eq!(bad, 0, "W1 repaired"); } else { tot.w1_bad_rows += bad; tot.w1_bad_blocks += (bad > 0) as u64; }
    }
    // ---- the handover's front and fill: marks in a tile, one bit late; values in the table's top; chunks of 1,024
    for from_entries in [false, true] {
        const F: usize = 8192; let rr = truth.len(); assert!(rr <= cap && n <= cap); let mut t = vec![0xDEAD_BEEFu32; cap + 8]; let top = cap - rr;
        let mut tile = vec![0u8; F + 64 * 127 + 32]; let mut bits = vec![0u8; cap / 8 + 9]; let (mut p, mut done) = (0usize, 0usize); let mut c4: Vec<u32> = (0..256u32).map(|c| (c << 24) + (1 << 23)).collect();
        let mut flush = |tile: &mut Vec<u8>, p: usize, done: &mut usize, all: bool| { let g = if all { (p + 1 - *done).div_ceil(32) } else { (p - 1 - *done) / 32 }; for k in 0..g { let v = (0..32).fold(0u32, |v, i| v | ((tile[32 * k + i] >> 7) as u32) << i); for i in 0..32 { tile[32 * k + i] = 0; } let o = (*done + 32 * k) / 8; for (i, b) in v.to_le_bytes().iter().enumerate() { if o + i < bits.len() { bits[o + i] = *b; } else { assert_eq!(*b, 0); } } } if !all { let rest: Vec<u8> = tile[32 * g..32 * g + 32].to_vec(); for i in 0..32 { tile[32 * g + i] = 0; } for i in 0..32 { tile[i] |= rest[i]; } *done += 32 * g; } };
        for (i, &(c, v)) in truth.iter().enumerate() { if p > 0 { tile[p - 1 - done] = 0xFF; } // heads one bit late
            let x = if from_entries { let e = if i == 0 && d.lead > 0 { seq[0] as u32 } else { ent[i - (d.lead > 0) as usize] }; e.rotate_right(8).wrapping_add(1 << 23).wrapping_sub(p as u32) } else { c4[c as usize].wrapping_sub(p as u32) }; p += v as usize; c4[c as usize] = c4[c as usize].wrapping_add(v); assert_eq!((x >> 24) as u8, c); t[top + i] = x;
            if i % 64 == 63 && p - done >= F || v > 127 { while p - 1 - done >= F { let to = p.min(done + F + 64 * 127); flush(&mut tile, to, &mut done, false); } } }
        flush(&mut tile, p, &mut done, true);
        let (mut i, mut run, mut row) = (0usize, 0usize, 0usize);
        while row < n { let to = i + 1024; while i < to && i < rr { let lo = t[top + i]; let hi = t[top + i + 1]; let v = (lo as u64 | (hi as u64) << 32).wrapping_add(cs[(lo >> 24) as usize] as u64).wrapping_add((cs[(hi >> 24) as usize] as u64) << 32); t[top + i] = v as u32; t[top + i + 1] = (v >> 32) as u32; i += 2; }
            while row < n && (i >= rr || run + 40 <= i) { for _ in 0..4 { if row >= n { break; } let mut b = 0u32; for k in 0..8 { b |= ((bits[(row + k) / 8] >> ((row + k) % 8) & 1) as u32) << k; } let win: [u32; 8] = std::array::from_fn(|k| t[top + run + k]); store(&mut t, row, std::array::from_fn(|j| win[(b & ((1 << j) - 1)).count_ones() as usize].wrapping_add((row + j) as u32).wrapping_sub(1 << 23).rotate_left(8))); run += b.count_ones() as usize; row += 8; } } }
        assert!(t[..n] == want[..], "handover {from_entries}");
        if cap == n { tot.at_end += 1; }
    }
    tot.blocks += 1; tot.runs += truth.len() as u64; tot.rows += n as u64;
}
fn list_runs(seq: &[u8], syms: &[u16]) -> Vec<(u8, u32)> { let b = cfe::bz::Block { seq: seq.to_vec(), syms: syms.to_vec(), ..Default::default() }; cfe::bz::runs(&b) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut t = Tot::default();
    let split = |s: &[u16]| -> (Vec<u8>, Vec<u32>) { (s.iter().map(|&x| x.min(255) as u8).collect(), s.iter().enumerate().filter(|x| *x.1 == 256).map(|x| x.0 as u32).collect()) };
    if a[1] == "made" {
        let mut x = 0xD1B5_4A32_D192_ED03u64 ^ a[2].parse::<u64>().unwrap(); let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 9) % n };
        let rounds: usize = a[3].parse().unwrap();
        for k in 0..rounds { let al = if k % 3 == 0 { [1, 2, 3, 16, 17, 63, 64, 65, 128, 129, 176, 177, 191, 192, 193, 207, 208, 209, 224, 240, 241, 255, 256][rnd(23) as usize] } else { 2 + rnd(255) as usize };
            let mut seq: Vec<u8> = (0..=255).collect(); for i in 0..256 { let j = i + rnd(256 - i as u64) as usize; seq.swap(i, j); } seq.truncate(al);
            let m = [0, 1, 63, 64, 65, 127, 2047, 2048, 2049, 4100, 700][rnd(11) as usize]; let style = rnd(8); let dig = rnd(5); let mut s: Vec<u16> = vec![]; let mut rows = 0u64;
            let digits = |s: &mut Vec<u16>, rnd: &mut dyn FnMut(u64) -> u64, rows: &mut u64, dig: u64| { let k = match dig { 0 => 0, 1 => (rnd(3) == 0) as u64, 2 => rnd(4), 3 => if rnd(6) == 0 { rnd(8) } else { rnd(2) }, _ => if rnd(40) == 0 { rnd(19) } else { rnd(7) } }; let mut o = vec![]; let mut v = 0; for i in 0..k { let d = rnd(2); v += (1 + d) << i; o.push(d as u16); } if *rows + v > 880_000 { return; } *rows += v; s.extend(o); };
            if al == 1 { digits(&mut s, &mut rnd, &mut rows, 4); if s.is_empty() { s.push(0); } } else { digits(&mut s, &mut rnd, &mut rows, dig); for i in 0..m { let r = match style { 0 => al as u64 - 1, 1 => 1, 2 => 1 + rnd(al as u64 - 1), 3 => (al as u64 - 1).saturating_sub(rnd(70)).max(1), 4 => [1, 2, 62, 63, 64, 65, 66, 126, 127, 128, 129, 190, 191, 192, 193, 254, 255][rnd(17) as usize].min(al as u64 - 1), 5 => if i % 64 > 60 || i % 64 < 3 { al as u64 - 1 - rnd(2).min(al as u64 - 2) } else { 1 + rnd(3).min(al as u64 - 2) }, 6 => if i % 2 == 0 { al as u64 - 1 } else { 1 }, _ => 1 + (i as u64 * 7) % (al as u64 - 1) }; s.push(r as u16 + 1); rows += 1; digits(&mut s, &mut rnd, &mut rows, dig); } }
            if s.is_empty() { continue; } let runs = list_runs(&seq, &s); if runs.is_empty() { continue; } let n: usize = runs.iter().map(|x| x.1 as usize).sum(); let (b, p) = split(&s); check(&seq, &b, &p, &runs, if rnd(2) == 0 { n } else { n + rnd(3000) as usize }, &mut t); if al == 256 { t.big += 1; } }
        // digit runs at the format's limit: 21 are read, 22 refused
        for k in [19usize, 20, 21, 22, 23, 40] { for at in [0usize, 1, 30, 31, 1000, 1023] { let mut b = vec![5u8; at]; b.extend(vec![0u8; k]); b.push(7); let o = structure_r1(&b, &[]); assert_eq!(o.is_none(), k > 21, "{k} {at}"); t.refused += o.is_none() as u64; } }
    } else { let d = std::fs::read(&a[1]).unwrap(); let (lo, hi): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap()); for b in cfe::bz::blocks(&d).iter().skip(lo).take(hi - lo) { if b.seq.len() == 256 { t.big += 1; } let runs = cfe::bz::runs(b); let (s, p) = split(&b.syms); check(&b.seq, &s, &p, &runs, 100_000 * b.level as usize, &mut t); } }
    println!("{:?}: {t:?}", &a[1..]);
}
