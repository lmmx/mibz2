//! Files made bit by bit, with what they decode to by a decoder of my own (no table, no vectors)
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self { let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x0bad_cafe_1234_5677); if r.0 == 0 { r.0 = 1; } for _ in 0..9 { r.next(); } r }
    pub fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11 }
    pub fn below(&mut self, n: u64) -> u64 { self.next() % n }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T { v[self.below(v.len() as u64) as usize] }
    pub fn range(&mut self, a: usize, b: usize) -> usize { a + self.below((b - a + 1) as u64) as usize }
    pub fn one_in(&mut self, n: u64) -> bool { self.below(n) == 0 }
}

#[derive(Default)]
pub struct Bits { pub bytes: Vec<u8>, acc: u64, n: u32 }
impl Bits {
    pub fn put(&mut self, v: u64, bits: u32) {
        if bits > 24 { self.put(v >> 24, bits - 24); return self.put(v & 0xff_ffff, 24); }
        self.acc = self.acc << bits | v & ((1 << bits) - 1);
        self.n += bits;
        while self.n >= 8 { self.n -= 8; self.bytes.push((self.acc >> self.n) as u8); }
    }
    pub fn pad(&mut self) { if self.n > 0 { let k = 8 - self.n; self.put(0, k); } }
}

pub fn crc(d: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| std::array::from_fn(|i| { let mut c = (i as u32) << 24; for _ in 0..8 { c = if c >> 31 == 1 { c << 1 ^ 0x04c1_1db7 } else { c << 1 }; } c }));
    !d.iter().fold(!0u32, |c, &x| c << 8 ^ t[(c >> 24) as usize ^ x as usize])
}

#[derive(Clone)]
pub struct Block { pub level: u8, pub used: Vec<u8>, pub syms: Vec<u16>, pub ptr: u32, pub crc: Option<u32> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Want { Bytes(Vec<u8>), Error(&'static str) }

/// the column of a block: literals and runs as they come, no limit but 40 digits
pub fn column(b: &Block) -> Result<Vec<u8>, &'static str> {
    let max = b.level as usize * 100_000;
    let mut list = b.used.clone();
    let mut l: Vec<u8> = Vec::new();
    let (mut run, mut k) = (0usize, 0);
    for &s in &b.syms {
        if s < 2 { if k >= 21 { return Err("RunTooLong"); } run += (s as usize + 1) << k; k += 1; continue; }
        if run > 0 { if l.len() + run > max { return Err("BlockTooLong"); } l.resize(l.len() + run, list[0]); (run, k) = (0, 0); }
        if l.len() >= max { return Err("BlockTooLong"); }
        list[..s as usize].rotate_right(1);
        l.push(list[0]);
    }
    if run > 0 { if l.len() + run > max { return Err("BlockTooLong"); } l.resize(l.len() + run, list[0]); }
    Ok(l)
}

/// undone from the row `p`: the bytes before the last step
pub fn rows(l: &[u8], p: usize) -> Vec<u8> {
    let mut c = [0usize; 257];
    for &x in l { c[x as usize + 1] += 1; }
    for i in 0..256 { c[i + 1] += c[i]; }
    // (forward, from the row after `p`: a column of no text has short cycles, and then the two ways round differ)
    let mut psi = vec![0u32; l.len()];
    for (i, &x) in l.iter().enumerate() { psi[c[x as usize]] = i as u32; c[x as usize] += 1; }
    let mut out = vec![0u8; l.len()];
    let mut row = psi[p] as usize;
    for o in out.iter_mut() { *o = l[row]; row = psi[row] as usize; }
    out
}

pub fn unrle(d: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(d.len());
    let mut i = 0;
    while i < d.len() {
        if i + 3 < d.len() && d[i] == d[i + 1] && d[i] == d[i + 2] && d[i] == d[i + 3] {
            let Some(&n) = d.get(i + 4) else { return Err("RunUnfinished") };
            out.resize(out.len() + 4 + n as usize, d[i]);
            i += 5;
        } else { out.push(d[i]); i += 1; }
    }
    Ok(out)
}

pub fn decode(b: &Block) -> Want {
    if b.ptr as usize >= b.level as usize * 100_000 { return Want::Error("BadOrigPtr"); }
    let l = match column(b) { Ok(l) => l, Err(e) => return Want::Error(e) };
    if b.ptr as usize >= l.len() { return Want::Error("BadOrigPtr"); }
    match unrle(&rows(&l, b.ptr as usize)) { Ok(v) => Want::Bytes(v), Err(e) => Want::Error(e) }
}

fn digits(out: &mut Vec<u16>, mut n: u32) { while n > 0 { out.push(u16::from(n & 1 == 0)); n = (n - 1) / 2; } }

/// symbols of a column
pub fn encode(l: &[u8]) -> (Vec<u8>, Vec<u16>) {
    let mut has = [false; 256];
    for &x in l { has[x as usize] = true; }
    let used: Vec<u8> = (0..=255).filter(|&c| has[c as usize]).collect();
    let mut list = used.clone();
    let (mut out, mut run) = (Vec::new(), 0u32);
    for &x in l {
        let k = list.iter().position(|&y| y == x).unwrap();
        if k == 0 { run += 1; continue; }
        digits(&mut out, run);
        run = 0;
        list[..=k].rotate_right(1);
        out.push(k as u16 + 1);
    }
    digits(&mut out, run);
    (used, out)
}

/// the transform of `d` by doubling (all rotations), and its row
pub fn forward(d: &[u8]) -> (Vec<u8>, usize) {
    let n = d.len();
    let mut rank: Vec<u32> = d.iter().map(|&x| x as u32).collect();
    let mut sa: Vec<u32> = (0..n as u32).collect();
    sa.sort_unstable_by_key(|&i| (rank[i as usize], i));
    let mut h = 1;
    let mut tmp = vec![0u32; n];
    loop {
        let key = |i: u32| (rank[i as usize], rank[(i as usize + h) % n]);
        sa.sort_unstable_by_key(|&i| (key(i), i));
        let mut r = 0;
        for j in 0..n { if j > 0 && key(sa[j]) != key(sa[j - 1]) { r = j as u32; } tmp[sa[j] as usize] = r; }
        std::mem::swap(&mut rank, &mut tmp);
        h *= 2;
        if h >= n || (1..n).all(|j| rank[sa[j] as usize] != rank[sa[j - 1] as usize]) { break; }
    }
    let p = sa.iter().position(|&i| i == 0).unwrap();
    (sa.iter().map(|&i| d[(i as usize + n - 1) % n]).collect(), p)
}

fn lengths(counts: &[u64]) -> Vec<u32> {
    let mut c: Vec<u64> = counts.iter().map(|&x| x.max(1)).collect();
    loop {
        use std::cmp::Reverse;
        let mut up = vec![0usize; 2 * c.len()];
        let mut heap: std::collections::BinaryHeap<_> = c.iter().enumerate().map(|(i, &x)| Reverse((x, i))).collect();
        let mut node = c.len();
        while heap.len() > 1 {
            let (Reverse(a), Reverse(b)) = (heap.pop().unwrap(), heap.pop().unwrap());
            up[a.1] = node; up[b.1] = node;
            heap.push(Reverse((a.0 + b.0, node)));
            node += 1;
        }
        let v: Vec<u32> = (0..c.len()).map(|mut i| { let mut d = 0; while i != node - 1 { i = up[i]; d += 1; } d }).collect();
        if v.iter().all(|&x| x <= 17) { return v; }
        for x in &mut c { *x = *x / 2 + 1; }
    }
}

fn codes(len: &[u32]) -> Vec<u32> {
    let mut code = 0;
    let mut out = vec![0; len.len()];
    for w in 1..=20 { for (i, &l) in len.iter().enumerate() { if l == w { out[i] = code; code += 1; } } code <<= 1; }
    out
}

pub fn put_block(o: &mut Bits, b: &Block, crc: u32) {
    o.put(0x3141_5926_5359, 48);
    o.put(crc as u64, 32);
    o.put(0, 1);
    o.put(b.ptr as u64, 24);
    let has = |c: usize| b.used.iter().any(|&x| x as usize == c);
    let big: u64 = (0..16).fold(0, |v, i| v << 1 | u64::from((0..16).any(|j| has(16 * i + j))));
    o.put(big, 16);
    for i in 0..16 { if big >> (15 - i) & 1 == 1 { o.put((0..16).fold(0, |v, j| v << 1 | u64::from(has(16 * i + j))), 16); } }
    let eob = b.used.len() + 1;
    let mut s = b.syms.clone();
    s.push(eob as u16);
    let groups = s.len().div_ceil(50);
    assert!(groups <= 18002);
    // two tables of codes, by the parts of the block
    let mut count = [vec![0u64; eob + 1], vec![0u64; eob + 1]];
    for (g, c) in s.chunks(50).enumerate() { for &x in c { count[usize::from(g * 2 >= groups)][x as usize] += 1; } }
    let len = [lengths(&count[0]), lengths(&count[1])];
    let code = [codes(&len[0]), codes(&len[1])];
    o.put(2, 3);
    o.put(groups as u64, 15);
    let mut last = 0;
    for g in 0..groups { let t = usize::from(g * 2 >= groups); if t == last { o.put(0, 1); } else { o.put(2, 2); last = t; } }
    for l in &len {
        let mut at = l[0];
        o.put(at as u64, 5);
        for &x in l { while at < x { o.put(2, 2); at += 1; } while at > x { o.put(3, 2); at -= 1; } o.put(0, 1); }
    }
    for (g, c) in s.chunks(50).enumerate() { let t = usize::from(g * 2 >= groups); for &x in c { o.put(code[t][x as usize] as u64, len[t][x as usize]); } }
}


/// a column whose thin rows, or whose strips, are on the open kernel's cap or one beside it
pub fn exact(r: &mut Rng, n: usize) -> Vec<u8> {
    let m = n * 27 / 100;
    let by_strips = n >= 420_000 && r.below(2) == 0;
    let (thin_rows, strips) = if by_strips { (r.range(n / 10, n / 5), r.range(16_382, 16_386)) } else { (m + r.range(0, 4) - 2, 0) };
    // records a row: below 0.15, where the pass decides, or above, where the scan does
    let rho = r.range(105, 200);
    let wt = if by_strips { r.range(2, 9) } else { r.range(m * 1000 / (n * rho) + 1, 14) };
    let mut w: Vec<usize> = Vec::new();
    let mut left = thin_rows;
    while left > 0 { let x = r.range(1.max(wt - 1), (wt + 1).min(16)).min(left); w.push(x); left -= x; }
    let mut left = n - thin_rows;
    let mut thick = if by_strips { strips } else { (n * rho / 1000).saturating_sub(w.len()).clamp(left / 120 + 1, left / 18) };
    while thick > 0 { let x = if thick == 1 { left } else { let mean = left / thick; r.range(17.max(mean.saturating_sub(9)), (mean + 9).min(left - 17 * (thick - 1))) }; w.push(x); left -= x; thick -= 1; }
    for i in (1..w.len()).rev() { w.swap(i, r.below(i as u64 + 1) as usize); }
    let k = r.pick(&[3u64, 5, 20, 60, 100, 192, 193, 250, 256]);
    let mut l = Vec::with_capacity(n);
    let mut last = 256;
    for x in w { let mut c = r.below(k); while c == last { c = r.below(k); } last = c; l.resize(l.len() + x, c as u8); }
    assert_eq!(l.len(), n);
    l
}

/// How a block was made, for the notes
pub fn block(r: &mut Rng, level: u8, note: &mut String) -> Block {
    let max = level as usize * 100_000;
    let kind = r.below(13);
    let mut b = match kind {
        // plain bytes with runs of 4 to 259 about, transformed
        0 | 1 => {
            let n = match r.below(4) { 0 => r.range(1, 700), 1 => r.range(3000, 6000), 2 => r.range(20_000, 40_000), _ => r.range(40_000, 90_000) };
            let words: Vec<Vec<u8>> = (0..r.range(3, 800)).map(|_| (0..r.range(1, 9)).map(|_| b"etaoinshrdlu mfgcpw"[r.below(19) as usize]).collect()).collect();
            let often = r.pick(&[3, 20, 100, 1000u64]);
            let mut d: Vec<u8> = Vec::new();
            while d.len() < n {
                if r.one_in(often) {
                    let left = 62 - d.len() % 62;
                    if r.one_in(2) && left > 5 { for _ in 0..left - r.range(0, 5) { d.push(b'a' + (d.len() % 7) as u8); } }
                    let w = r.pick(&[4, 5, 6, 7, 8, 9, 63, 64, 254, 255, 256, 257, 258, 259]);
                    let c = r.below(256) as u8;
                    // (as RLE1 leaves it)
                    d.extend([c; 4]);
                    d.push((w - 4) as u8);
                } else { let w = r.below(words.len() as u64) as usize; d.extend(&words[w]); d.push(b' '); }
            }
            d.truncate(n.min(max));
            *note += &format!(" text({n},{often})");
            let (l, p) = forward(&d);
            let (used, syms) = encode(&l);
            Block { level, used, syms, ptr: p as u32, crc: None }
        }
        5 => {
            let n = if r.one_in(2) { max } else { r.range(65_536, max.max(65_536)) };
            let l = exact(r, n);
            let (used, syms) = encode(&l);
            let mut p = r.below(n as u64) as usize;
            if !r.one_in(4) { for _ in 0..n { if p > 17 && l[p - 17..=p].iter().all(|&x| x == l[p]) { break; } p = (p + 1) % n; } }
            *note += &format!(" exact({n}, {})", used.len());
            Block { level, used, syms, ptr: p as u32, crc: None }
        }
        // records and thin rows about the lines that the open kernel draws
        2 | 3 | 4 => {
            let n = match r.below(4) { 0 => max, 1 => r.range(65_530, 65_542).min(max), _ => r.range(65_536, max.max(65_536)).min(max) };
            let f = |r: &mut Rng, a: usize, b: usize| r.range(a, b) as f64 / 100_000.0;
            let (mut wt, mut thin, mut thick);
            let mut tries = 0;
            loop {
                let rho = match r.below(6) { 0 => f(r, 9_900, 10_100), 1 => f(r, 14_900, 15_100), 2 => f(r, 20_800, 21_100), 3 => f(r, 1_500, 1_620), _ => f(r, 2_000, 22_000) };
                let mu = if r.one_in(2) { f(r, 26_800, 27_200) } else { f(r, 2_000, 90_000) };
                wt = r.range(1, 14);
                thin = (mu * n as f64 / wt as f64) as usize;
                let all = (rho * n as f64) as usize;
                // (a strip over 127 rows is more records than one)
                thick = all.saturating_sub(thin);
                tries += 1;
                if tries > 500 { thick = 100; break; }
                if thick == 0 { continue; }
                let mean = (n as f64 * (1.0 - mu)) / thick as f64;
                if mean >= 17.0 && mean <= 100.0 { break; }
            }
            let k = r.pick(&[2usize, 3, 5, 20, 60, 100, 192, 193, 250, 256]);
            let thin_rows = thin * wt;
            let mean = (n.saturating_sub(thin_rows) / thick).max(17);
            let mut l: Vec<u8> = Vec::with_capacity(n);
            let mut last = 256u64;
            let vary = r.one_in(2);
            while l.len() < n {
                let mut c = r.below(k as u64);
                while c == last { c = r.below(k as u64); }
                last = c;
                let w = if r.below((thin + thick) as u64) < thin as u64 { if vary { r.range(1, 2 * wt - 1).min(16) } else { wt } } else if vary { r.range(17, 2 * mean - 17) } else { mean };
                l.resize(l.len() + w.min(n - l.len()), if k <= 100 { b' ' + c as u8 } else { c as u8 });
            }
            let (used, syms) = encode(&l);
            *note += &format!(" band({n} rows, {thin} thin of {wt}, {thick} thick of {mean}, {k})");
            Block { level, used, syms, ptr: r.below(n as u64) as u32, crc: None }
        }
        // a column by ranks and runs
        _ => {
            let k = match r.below(3) { 0 => r.pick(&[1, 2, 3, 31, 32, 33, 34, 63, 64, 65, 66, 97, 127, 128, 129, 130, 160, 161, 191, 192, 193, 194, 224, 225, 254, 255, 256]), 1 => 256, _ => r.range(2, 256) };
            let mut all: Vec<u8> = (0..=255).collect();
            for i in (1..256).rev() { all.swap(i, r.below(i as u64 + 1) as usize); }
            let mut used = all[..k].to_vec();
            used.sort_unstable();
            let top = k as u64 - 1;
            let full = r.one_in(3);
            let m = if full { usize::MAX } else { match r.below(5) { 0 => r.range(10, 3000), 1 => r.range(26_700, 27_200), 2 => r.range(4000, 26_000), _ => r.range(26_000, 74_000) }.min(max * 3 / 4 - 2) };
            let rows_wanted = if full { max } else { r.range(m.min(max), max) };
            let ranks = r.below(6);
            let every = r.pick(&[1u64, 2, 2, 3, 4, 6, 7, 12]);
            let far = r.pick(&[0u64, 0, 3000, 200, 30]);
            let small = r.pick(&[1usize, 2, 3, 6, 12, 30]);
            let mut s: Vec<u16> = Vec::new();
            let mut n = 0usize;
            let first = r.pick(&[0usize, 0, 1, 2, 126, 127, 128, 254, 255, 700]);
            digits(&mut s, first as u32);
            n += first;
            while s.len() < m && n < rows_wanted {
                if k > 1 {
                    let rank = match ranks { 0 => 1 + r.below(top), 1 => 1 + r.below(top + 1) * r.below(top + 1) * r.below(top + 1) / (top + 1) / (top + 1), 2 => (r.next().trailing_zeros() as u64 + 1).min(top), 3 => if r.one_in(9) { top } else { 1 + r.below(top.min(5)) }, 4 => r.pick(&[1, 2, 31, 32, 33, 63, 64, 65, 127, 128, 129, 191, 192, 193, 254, 255]).min(top), _ => 1 + r.below(top.min(20)) }.clamp(1, top);
                    s.push(rank as u16 + 1);
                    n += 1;
                }
                let rows = if k == 1 { rows_wanted - n.min(rows_wanted) } else if far > 0 && r.one_in(far) { r.pick(&[63, 64, 65, 126, 127, 128, 129, 254, 255, 256, 381, 382, 1000, 5000]) + r.range(0, 1) } else if r.one_in(every) { r.range(1, small) } else { 0 };
                let rows = rows.min(rows_wanted.saturating_sub(n));
                digits(&mut s, rows as u32);
                n += rows;
            }
            // (at the block's bound, or one or more past it)
            if full && r.one_in(12) && k > 1 { s.push(2); n += 1; *note += " +1"; }
            *note += &format!(" ranks({k},{ranks},{every},{far},{small}: {} symbols, {n} rows)", s.len());
            let ptr = r.below(n.max(1) as u64) as u32;
            Block { level, used, syms: s, ptr, crc: None }
        }
    };
    b.syms.truncate(900_000);
    if r.one_in(36) {
        let at = r.below(b.syms.len() as u64 + 1) as usize;
        let d = r.pick(&[18, 19, 20, 21, 22, 23, 31, 32, 33, 64, 65, 200]);
        let at = if r.one_in(3) { 0 } else { at };
        let v: Vec<u16> = (0..d).map(|_| r.below(2) as u16).collect();
        b.syms.splice(at..at, v);
        *note += &format!(" digits({d} at {at})");
    }
    if r.one_in(50) { b.ptr += r.pick(&[1u32, 1000, 1 << 20]); *note += " ptr"; }
    b
}

/// A block whose bytes end in four of a kind: the row is looked for
pub fn unfinished(b: &mut Block, r: &mut Rng) -> bool {
    let Ok(l) = column(b) else { return false };
    if l.len() < 5 { return false; }
    let mut c = [0usize; 257];
    for &x in &l { c[x as usize + 1] += 1; }
    for i in 0..256 { c[i + 1] += c[i]; }
    let lf: Vec<u32> = l.iter().map(|&x| { let v = c[x as usize]; c[x as usize] += 1; v as u32 }).collect();
    let from = r.below(l.len() as u64) as usize;
    for i in 0..l.len() {
        let p = (from + i) % l.len();
        let mut row = p;
        if (0..4).all(|_| { let same = l[row] == l[p]; row = lf[row] as usize; same }) {
            b.ptr = p as u32;
            if decode(b) == Want::Error("RunUnfinished") { return true; }
        }
    }
    false
}

pub struct File { pub bytes: Vec<u8>, pub want: Want, pub at: Option<u64>, pub note: String }

pub fn file(seed: u64) -> File {
    let mut r = Rng::new(seed);
    let mut o = Bits::default();
    let mut note = String::new();
    let (mut out, mut wrong): (Vec<u8>, Option<(&'static str, Option<u64>)>) = (Vec::new(), None);
    let mut index = 0;
    for _ in 0..r.pick(&[1, 1, 1, 2, 3]) {
        o.pad();
        let level = r.pick(&[1u8, 1, 1, 1, 2, 2, 3, 9]);
        o.bytes.extend([b'B', b'Z', b'h', b'0' + level]);
        note += &format!("[{level}");
        let mut all = 0u32;
        for _ in 0..r.pick(&[1, 2, 2, 3, 4, 5]) {
            let mut b = block(&mut r, level, &mut note);
            if r.one_in(18) && unfinished(&mut b, &mut r) { note += " unfinished"; }
            let got = decode(&b);
            let mut c = match &got { Want::Bytes(v) => crc(v), _ => 7 };
            if r.one_in(30) { c ^= 1 << r.below(32); note += " crc"; }
            if wrong.is_none() {
                match got {
                    Want::Bytes(v) => if c == crc(&v) { out.extend(v) } else { wrong = Some(("BlockCrc", Some(index))) },
                    Want::Error(e) => wrong = Some((e, Some(index))),
                }
            }
            all = all.rotate_left(1) ^ c;
            put_block(&mut o, &b, c);
            index += 1;
        }
        if r.one_in(40) { all ^= 1; note += " stream crc"; if wrong.is_none() { wrong = Some(("StreamCrc", None)); } }
        o.put(0x1772_4538_5090, 48);
        o.put(all as u64, 32);
        note += "]";
    }
    o.pad();
    let (want, at) = match wrong { None => (Want::Bytes(out), None), Some((e, i)) => (Want::Error(e), i) };
    File { bytes: o.bytes, want, at, note }
}

/// 0: a first run of 21 digits, then letters; 1: letters with 100 runs of 21 digits; 2: a run of 32 digits, the rows else within the bound;
/// 3: a first run and another, each of nearly the block's bound
pub fn hostile(kind: u64, level: u8) -> Vec<u8> {
    let mut s: Vec<u16> = Vec::new();
    match kind {
        0 => { s.extend([1u16; 21]); for i in 0..26_700u32 { s.push(2 + (i % 9) as u16); if i % 28 == 0 { s.push(0); } } }
        1 => for i in 0..27_000u32 { s.push(2 + (i % 9) as u16); if i % 270 == 5 { s.extend([1u16; 21]); } else if i % 7 == 0 { s.push(0); } },
        2 => for i in 0..27_000u32 { s.push(2 + (i % 9) as u16); if i == 13_000 { s.extend([0u16; 32]); } else if i % 6 == 0 { s.push(0); } },
        _ => { digits(&mut s, 868_000); for i in 0..27_000u32 { s.push(2 + (i % 9) as u16); if i == 26_900 { digits(&mut s, 899_999); } else if i % 30 == 0 { s.push(0); } } }
    }
    let b = Block { level, used: (b'a'..=b'j').collect(), syms: s, ptr: 5, crc: None };
    println!("{:?}", match decode(&b) { Want::Bytes(v) => format!("{} bytes", v.len()), Want::Error(e) => e.to_string() });
    let mut o = Bits::default();
    o.bytes.extend([b'B', b'Z', b'h', b'0' + level]);
    put_block(&mut o, &b, 7);
    o.put(0x1772_4538_5090, 48);
    o.put(7, 32);
    o.pad();
    o.bytes
}
