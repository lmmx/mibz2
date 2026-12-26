//! The whole front and the entry form of the fill, byte-exact arithmetic, against the plain reader: widths by the two-digit
//! tables, places by the traced windows, rows carried in the list's entries, the list packed, the LF table from entries.
const N: usize = 64;
struct Rng(u64); impl Rng { fn n(&mut self, m: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) % m } }
fn tables() -> [[u8; 16]; 4] {
    let mut t = [[0u8; 16]; 4];
    for c2 in 0..3u8 { for c1 in 0..3u8 { let q = (c1 | c2 << 2) as usize; let v = if c1 == 2 { 0 } else if c2 == 2 { c1 + 1 } else { c1 + 1 + 2 * (c2 + 1) };
        t[0][q] = 1 + v; t[1][q] = if c1 < 2 && c2 < 2 { 0xFF } else { 0 }; t[2][q] = 4 * v; t[3][q] = 16 * v; } }
    t
}
/// (entries before each piece, piece widths, rows of each byte) or none where the shipped front refuses
fn front(seq: &[u8], syms: &[u16], max: u64) -> Option<(Vec<u32>, Vec<u8>, [u32; 256])> {
    let t = tables(); let n = syms.len(); let a = seq.len(); let la = a.div_ceil(16) * 16; let one = la <= 192;
    let s8: Vec<u8> = syms.iter().map(|&s| s.min(255) as u8).chain([2u8; 40]).collect(); // the end is a literal's byte, dropped below
    let c: Vec<u8> = s8.iter().map(|&s| s.min(2)).collect();
    let q: Vec<u8> = (0..n + 32).map(|j| c[j] | c[j + 1] << 2).collect();
    let lead = c.iter().take_while(|&&x| x < 2).count(); if lead > 21 { return None; }
    let (mut r, mut w) = (vec![], vec![]); let mut long: Vec<(usize, u64)> = vec![];
    let wide = |j: usize, k: usize| (0..k).map(|d| (1 + c[j + d] as u64) << d).sum::<u64>();
    for j in 0..n { if c[j] < 2 { continue; }
        let (q1, q3, q5) = (q[j + 1] as usize, q[j + 3] as usize, q[j + 5] as usize);
        let mut x = t[0][q1] + ((t[2][q3] + (t[3][q5] & t[1][q3])) & t[1][q1]);
        if x > 63 { let k = c[j + 1..].iter().take_while(|&&x| x < 2).count(); assert!(k >= 6); if k > 21 { return None; } let v = 1 + wide(j + 1, k); if k > 6 { long.push((r.len(), v)); x = 127; } else { assert_eq!(v, x as u64); } }
        else { assert!(c[j + 1..].iter().take_while(|&&x| x < 2).count() < 6); }
        r.push((syms[j] - 1) as u8); w.push(x); }
    let m = r.len(); r.resize(m.div_ceil(N) * N, 0); w.resize(r.len(), 0);
    let lr = wide(0, lead); let mut rows = lr; if rows > max { return None; }
    let mut x = vec![0xEEu32; la + N]; for p in 0..a { x[la - 1 - p] = seq[p] as u32; }
    let (mut e, mut ws) = (vec![], vec![]);
    let mut piece = |e: &mut Vec<u32>, ws: &mut Vec<u8>, at: u32, v: u64| { let (mut at, mut v) = (at, v); while v > 0 { let z = v.min(127); e.push(at); ws.push(z as u8); at += (z as u32) << 8; v -= z; } };
    piece(&mut e, &mut ws, x[la - 1], lr); x[la - 1] += (lr as u32) << 8;
    let mut li = 0;
    for at in (0..m).step_by(N) {
        let qq = &r[at..at + N]; rows += w[at..at + N].iter().map(|&x| x as u64).sum::<u64>();
        let mut l2 = li; while l2 < long.len() && long[l2].0 < at + N { rows += long[l2].1 - 127; l2 += 1; }
        if rows > max { return None; }
        let mut dead = vec![false; la + N];
        for i in 0..N { // every literal's place, as one lane of the vector pass has it
            let off: i8 = if one || qq[i] < 64 { 64 } else { 0 };
            let mut v = (qq[i] as i16 - 129 + off as i16) as i8;
            for u in (0..i).rev() { let th = off.saturating_add((qq[u] ^ 0x80) as i8); if th > v { v = v.checked_sub(1).unwrap(); } }
            let z = ((la as i16 - 130) as u8).wrapping_sub(v as u8).wrapping_add(if one { 64 } else { 0 }); // one byte
            let c = z as usize + if !one && qq[i] < 64 { 64 } else { 0 };
            assert!(c < la + i && !dead[c]); dead[c] = true;
            let before = x[c]; let mut v = w[at + i] as u64;
            if li < long.len() && long[li].0 == at + i { v = long[li].1; li += 1; }
            x[la + i] = before + ((v as u32) << 8);
            if at + i < m { piece(&mut e, &mut ws, before, v); }
        }
        let keep: Vec<u32> = (0..la + N).filter(|&i| !dead[i]).map(|i| x[i]).collect(); x[..la].copy_from_slice(&keep);
    }
    let mut cnt = [0u32; 256]; for p in 0..a { cnt[(x[la - 1 - p] & 255) as usize] = x[la - 1 - p] >> 8; }
    Some((e, ws, cnt))
}
fn plain(seq: &[u8], syms: &[u16], max: u64) -> Option<(Vec<(u8, u8)>, [u32; 256])> {
    let mut list = seq.to_vec(); let mut rec: Vec<(u8, u8)> = vec![]; let mut cnt = [0u32; 256]; let mut i = 0; let mut tot = 0; let mut open = 0u64;
    let n = syms.len();
    loop {
        let mut k = 0; while i < n && syms[i] < 2 { if k > 20 { return None; } open += (1 + syms[i] as u64) << k; k += 1; i += 1; }
        tot += open; if tot > max { return None; }
        if open > 0 { cnt[list[0] as usize] += open as u32; let mut v = open; while v > 0 { let z = v.min(127); rec.push((list[0], z as u8)); v -= z; } }
        if i == n { break; }
        let c = list.remove(syms[i] as usize - 1); list.insert(0, c); open = 1; i += 1;
    }
    Some((rec, cnt))
}
fn check(seq: &[u8], syms: &[u16], max: u64) -> (usize, bool) {
    let p = plain(seq, syms, max); let f = front(seq, syms, max);
    assert_eq!(p.is_some(), f.is_some(), "refusal");
    let (Some((rec, cnt)), Some((e, ws, c2))) = (p, f) else { return (0, false) };
    assert_eq!(cnt, c2); assert_eq!(rec.len(), e.len());
    let mut next = [0u32; 256]; let mut s = 0; for b in 0..256 { next[b] = s; s += cnt[b]; } let cs = next;
    let (mut p1, mut p2) = (vec![], vec![]);
    for (i, &(b, l)) in rec.iter().enumerate() { assert_eq!((e[i] as u8, ws[i]), (b, l));
        for j in 0..l as u32 { p1.push((next[b as usize] + j) << 8 | b as u32); p2.push(e[i] + (cs[(e[i] & 255) as usize] << 8) + (j << 8)); } next[b as usize] += l as u32; }
    assert_eq!(p1, p2); (rec.len(), true)
}
fn main() {
    let mut g = Rng(0x9E37_79B9_7F4A_7C15);
    // every alphabet, ranks crowded where the arithmetic turns
    let (mut ok, mut no) = (0, 0);
    for a in 1..=256usize { for k in 0..12 {
        let mut seq: Vec<u8> = (0..=255).collect(); for i in 0..256 { let j = i + g.n(256 - i as u64) as usize; seq.swap(i, j); } seq.truncate(a);
        let n = 200 + g.n(900) as usize; let mode = k % 6; let mut syms = vec![]; let mut dg = 0;
        while syms.len() < n { let d = g.n(100) < [5, 40, 30, 10, 70, 0][mode]; if (d || a == 1) && dg < 22 - (k > 6) as usize { syms.push(g.n(2) as u16); dg += 1; } else if a == 1 { break; } else { dg = 0;
            let hot = [1, 2, 62, 63, 64, 65, 126, 127, 128, 129, 190, 191, 192, 193, a as u64 - 1, a as u64 - 1, (a as u64).saturating_sub(2)]; let r = if a == 1 { 1 } else if mode < 3 { hot[g.n(17) as usize] } else if mode == 3 { 1 + g.n(a as u64 - 1) } else { (a as u64 - 1).saturating_sub(g.n(3)) };
            syms.push(1 + r.clamp(1, (a as u64 - 1).max(1)) as u16); } }
        if check(&seq, &syms, if k == 11 { 2000 } else { 900_000 }).1 { ok += 1 } else { no += 1 }
    } }
    println!("synthetic: {ok} equal, {no} refused by both");
    let mut a = std::env::args().skip(1); let f = a.next().unwrap(); let (from, to): (usize, usize) = (a.next().unwrap().parse().unwrap(), a.next().unwrap().parse().unwrap());
    let d = std::fs::read(&f).unwrap(); let (mut nb, mut nr) = (0, 0);
    for b in cfe::bz::blocks(&d).iter().skip(from).take(to - from) { let (r, o) = check(&b.seq, &b.syms, 100_000 * b.level as u64); assert!(o); nb += 1; nr += r; }
    println!("{f}: {nb} blocks, {nr} runs: bytes, widths, rows of each byte and the LF table equal");
}
