// H3's count and W3's bound against a copy of within_cap
#[derive(Clone, Copy)] struct Cap { m: u32, strips: usize }
fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> (bool, usize) {
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize); let mut i = 0;
    while i < records.len() { let rec = records[i]; let c = rec >> 8; let mut width = u32::from(rec & 0xFF); i += 1;
        while i < records.len() && (records[i] >> 8) == c { width += u32::from(records[i] & 0xFF); i += 1; }
        if width <= limit { m += width; } else if p.wrapping_sub(pos) >= width { ns += 1; } else { m += 1; ns += usize::from(pos < p) + usize::from(p + 1 < pos + width); }
        if m > cap.m || ns > cap.strips { return (false, i); } pos += width; } (true, i) }
// 16 records a step; long = width over 16; tail = the byte of the record before
fn h3(r: &[u16], cap: Cap) -> (Option<bool>, usize) { let (mut m, mut ns) = (0u32, 0usize); let mut prev = None; let mut at = 0;
    for ch in r.chunks(1024) { for g in ch.chunks(16) { for &x in g { let w = (x & 255) as u32; let tail = prev == Some(x >> 8); let long = w > 16; if !long && !tail { m += w } if long && !tail { ns += 1 } prev = Some(x >> 8); } } at += ch.len();
        if m > cap.m || ns > cap.strips { /* stop early: one row and two strips of slack are not needed for a refusal? kept as told */ return (Some(false), at); } }
    if m.saturating_add(1) <= cap.m && ns + 1 <= cap.strips { (Some(true), at) } else { (None, at) } }
fn w3(r: &[u16], cap: Cap) -> (bool, usize) { let (mut s, mut k) = (0i64, 0i64); let mut at = 0; for ch in r.chunks(1024) { for &x in ch { let w = (x & 255) as i64; if w <= 16 { s += w } if w == 127 { k += 1 } } at += ch.len(); if s - 16 * k - 16 > cap.m as i64 { return (true, at); } } (false, at) }
fn recs(runs: &[(u8, u32)]) -> Vec<u16> { let mut o = vec![]; for &(c, mut w) in runs { while w > 0 { let l = w.min(127); o.push((c as u16) << 8 | l as u16); w -= l; } } o }
#[derive(Default, Debug)] struct T { cases: u64, h3_wrong: u64, h3_wrong_accept: u64, h3_edge: u64, w3_wrong: u64, w3_settles: u64, refused: u64, taken: u64 }
fn one(r: &[u16], p: u32, cap: Cap, t: &mut T) { let (o, _) = within_cap(r, p, 16, cap); t.cases += 1; if o { t.taken += 1 } else { t.refused += 1 }
    match h3(r, cap).0 { None => t.h3_edge += 1, Some(x) => if x != o { t.h3_wrong += 1; if x { t.h3_wrong_accept += 1 } } } let w = w3(r, cap).0; if w { t.w3_settles += 1; if o { t.w3_wrong += 1 } } }
fn main() { let a: Vec<String> = std::env::args().collect(); let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ a[2].parse::<u64>().unwrap(); let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 9) % n.max(1) };
    let mut t = T::default(); let mut inband = T::default(); let (mut b0, mut b1, mut b2) = (0u64, 0u64, 0u64);
    let edges = |r: &[u16], runs: &[(u8, u32)], n: u32, p0: u32, rnd: &mut dyn FnMut(u64) -> u64, t: &mut T| { for k in 0..12 { let p = if k == 0 { p0 } else if k % 2 == 0 { rnd(n as u64) as u32 } else { // inside or at the ends of a long run
                let j = rnd(runs.len() as u64) as usize; let at: u32 = runs[..j].iter().map(|x| x.1).sum(); let lim = runs[j].1; at + [0, lim / 2, lim - 1][rnd(3) as usize] };
            let (mut m, mut ns, mut pos) = (0u32, 0usize, 0u32); for &(_, w) in runs { if w <= 16 { m += w } else if p.wrapping_sub(pos) >= w { ns += 1 } else { m += 1; ns += usize::from(pos < p) + usize::from(p + 1 < pos + w); } pos += w; }
            for dm in -2i64..=2 { for ds in -2i64..=2 { one(r, p, Cap { m: (m as i64 + dm).max(0) as u32, strips: (ns as i64 + ds).max(0) as usize }, t); } one(r, p, Cap { m: (m as i64 + dm).max(0) as u32, strips: 16384 }, t); } } };
    if a[1] == "made" { for _ in 0..a[3].parse::<usize>().unwrap() { let mut runs: Vec<(u8, u32)> = vec![]; let sty = rnd(4); for _ in 0..1 + rnd(3000) { let q = rnd(3) as usize; let mut c = rnd([2, 5, 256][q]) as u8; if runs.last().is_some_and(|l| l.0 == c) { c = c.wrapping_add(1) } let w = match sty { 0 => 1 + rnd(40), 1 => { let q = rnd(14) as usize; [1u64, 15, 16, 17, 126, 127, 128, 142, 143, 144, 254, 255, 270, 271][q] }, 2 => 1 + rnd(4), _ => if rnd(30) == 0 { 1 + rnd(5000) } else { 1 + rnd(20) } }; runs.push((c, w as u32)); }
            let n: u32 = runs.iter().map(|x| x.1).sum(); let r = recs(&runs); edges(&r, &runs, n, 0, &mut rnd, &mut t); } }
    else { let d = std::fs::read(&a[1]).unwrap(); for b in cfe::bz::blocks(&d) { let runs = cfe::bz::runs(&b); let n: u32 = runs.iter().map(|x| x.1).sum(); let r = recs(&runs); let p = b.orig_ptr; let q = r.len() as u64; let cap = Cap { m: 256_000.min((n as u64 * 27 / 100) as u32), strips: 16_384 };
            one(&r, p, cap, &mut t); if q * 64 >= n as u64 && q * 100 < n as u64 * 21 && q * 10 >= n as u64 { one(&r, p, cap, &mut inband); let o = within_cap(&r, p, 16, cap); if !o.0 { b0 += o.1 as u64; b1 += h3(&r, cap).1 as u64; b2 += w3(&r, cap).1 as u64; } } if rnd(6) == 0 { edges(&r, &runs, n, p, &mut rnd, &mut t); } } }
    println!("{:?}\n  all  {t:?}\n  band {inband:?}\n  records read on refusals, scan/H3/W3: {b0} {b1} {b2}", &a[1..]); }
