//! Random blocks as symbols, their plain meaning, and files of them bit by bit
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(s: u64) -> Self { let mut r = Rng(s.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03); for _ in 0..4 { r.next(); } r }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0..n
    pub fn to(&mut self, n: u64) -> u64 { self.next() % n.max(1) }
    pub fn us(&mut self, a: usize, b: usize) -> usize { a + self.to((b - a + 1) as u64) as usize }
    pub fn f(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn yes(&mut self, p: f64) -> bool { self.f() < p }
    pub fn pick<T: Copy>(&mut self, x: &[T]) -> T { x[self.to(x.len() as u64) as usize] }
}

#[derive(Clone)]
pub struct Block {
    /// symbols without the end: 0 and 1 run symbols, r + 1 for rank r
    pub syms: Vec<u16>,
    pub used: Vec<u8>,
}

impl Block {
    pub fn seq(&self) -> [u8; 256] { let mut s = [0; 256]; s[..self.used.len()].copy_from_slice(&self.used); s }
    pub fn eob(&self) -> u16 { self.used.len() as u16 + 1 }
    pub fn compact(&self) -> (Vec<u8>, Vec<u32>) {
        (self.syms.iter().map(|&s| s.min(255) as u8).collect(), (0..self.syms.len() as u32).filter(|&i| self.syms[i as usize] == 256).collect())
    }
    /// The runs of the column, or None where a run has more than 21 digits
    pub fn runs(&self) -> Option<Vec<(u8, u64)>> {
        let mut list = self.used.clone();
        let mut out: Vec<(u8, u64)> = vec![];
        let (mut run, mut d) = (0u64, 0u32);
        let mut long = false;
        let close = |out: &mut Vec<(u8, u64)>, list: &[u8], run: u64| if run > 0 {
            match out.last_mut() { Some(l) if l.0 == list[0] => l.1 += run, _ => out.push((list[0], run)) }
        };
        for &s in &self.syms {
            if s < 2 { if d >= 21 { long = true; } else { run += (u64::from(s) + 1) << d; } d += 1; continue; }
            close(&mut out, &list, run); (run, d) = (0, 0);
            let r = s as usize - 1;
            list[..=r].rotate_right(1);
            out.push((list[0], 1));
        }
        close(&mut out, &list, run);
        (!long).then_some(out)
    }
}

pub fn records(runs: &[(u8, u64)]) -> (Vec<u16>, Vec<u32>, usize) {
    let (mut r, mut c, mut n) = (vec![], vec![0u32; 256], 0);
    for &(b, mut w) in runs {
        c[b as usize] = c[b as usize].wrapping_add(w as u32); n += w as usize;
        while w > 0 { let t = w.min(127); r.push(u16::from(b) << 8 | t as u16); w -= t; }
    }
    (r, c, n)
}

pub fn digits(syms: &mut Vec<u16>, mut n: u64) { while n > 0 { syms.push(u16::from(n & 1 == 0)); n = (n - 1) / 2; } }

/// What a block is to be like
#[derive(Clone, Debug)]
pub struct Like { pub used: usize, pub ranks: u8, pub p: f64, pub fixed: usize, pub runs: f64, pub long: f64, pub few: u32, pub most: u32, pub m: usize, pub rows: usize, pub edge: bool, pub first: i32, pub last: i32, pub bad: bool }

pub fn like(r: &mut Rng, m: usize, rows: usize) -> Like {
    let used = if r.yes(0.6) { r.pick(&[2, 3, 4, 5, 8, 16, 31, 32, 33, 34, 63, 64, 65, 66, 95, 96, 97, 127, 128, 129, 159, 160, 161, 190, 191, 192, 193, 194, 222, 223, 224, 225, 226, 253, 254, 255, 256, 256, 256]) } else { r.us(2, 256) };
    let few = r.pick(&[1, 1, 1, 2, 3, 5, 6]);
    Like {
        used, ranks: r.to(9) as u8, p: r.pick(&[0.02, 0.05, 0.2, 0.5, 0.8, 0.97]), fixed: r.us(1, used - 1),
        runs: r.pick(&[0.05, 0.1, 0.3, 0.6, 0.9, 1.0]), long: r.pick(&[0.0, 0.0, 0.0005, 0.005, 0.02, 0.2]),
        few, most: few + r.pick(&[0, 0, 1, 2, 3]), m, rows, edge: r.yes(0.5),
        first: r.pick(&[0, 0, 1, 2, 5, 6, 7, 8, 12, 16, 17]), last: r.pick(&[0, 0, 1, 3, 6, 7, 8, 12, 16]), bad: false,
    }
}

/// A block of about `l.m` symbols and at most about `l.rows` rows
pub fn block(r: &mut Rng, l: &Like) -> Block {
    // the bytes in use, ascending, as the header gives them
    let mut used: Vec<u8> = if r.yes(0.2) { (0..l.used).map(|x| x as u8).collect() } else { let mut a: Vec<u8> = (0..=255).collect(); for i in 0..256 { let j = r.us(i, 255); a.swap(i, j); } a.truncate(l.used); a };
    used.sort();
    let top = l.used - 1;
    let mut s: Vec<u16> = Vec::with_capacity(l.m + 32);
    let mut rows = 0u64;
    let some = |r: &mut Rng, s: &mut Vec<u16>, d: u32| -> u64 { let mut n = 0; for k in 0..d { let x = r.to(2); s.push(x as u16); n += (x + 1) << k; } n };
    let cap = l.rows as u64;
    let mut d = l.first as u32; while (2u64 << d) > cap / 2 { d -= 1; }
    // (one time in twenty a first run of most of the block, and enough literals after it)
    if r.yes(0.05) && cap > 100_000 { let left = r.us(l.m.min(60_000), l.m.min(60_000) * 2) as u64; let n = if r.yes(0.3) { r.to(cap - left.min(cap - 1)) + 1 } else { cap - left.min(cap - 1) }; digits(&mut s, n); rows += n; d = 0; }
    rows += some(r, &mut s, d);
    let mut lits = 0usize;
    let mut walk = 0usize;
    let mut same = 1usize;
    while s.len() < l.m && rows < cap {
        let k = match l.ranks {
            0 => { let mut k = 1; while k < top && !r.yes(l.p) { k += 1; } k }
            1 => r.us(1, top),
            2 => top,
            3 => r.pick(&[61, 62, 63, 64, 65, 66, 126, 127, 128, 129, 190, 191, 192, 193, 254, 255, top, 1]).clamp(1, top),
            4 => if r.yes(0.9) { r.us(1, 4.min(top)) } else { r.us(1, top) },
            5 => l.fixed,
            6 => { walk = walk % top + 1; walk }
            7 => { if r.yes(0.01) { same = r.us(1, top); } same }
            _ => if r.yes(l.p) { top - r.us(0, top.min(3) - 1).min(top - 1) } else { r.us(1, top.min(70)) },
        };
        s.push(k as u16 + 1); rows += 1; lits += 1;
        if r.yes(l.runs) { let d = r.us(l.few as usize, l.most as usize) as u32; rows += some(r, &mut s, d); }
        // long ones, mostly where a window, a batch or a chunk ends
        let (w, c) = (lits % 64, s.len() % 2048);
        let edge = w < 2 || w > 62 || lits % 2048 < 2 || c < 3 || c > 2030 || s.len() % 32 < 2;
        if l.long > 0.0 && r.yes(if l.edge { if edge { l.long * 8.0 } else { l.long / 50.0 } } else { l.long }) {
            while s.last().is_some_and(|&x| x < 2) { s.pop(); }
            let left = cap.saturating_sub(rows);
            let mut d = if r.yes(0.7) { r.pick(&[5, 6, 7, 8, 9]) } else { r.us(6, 19) as u32 };
            while d > 0 && (2u64 << d) > left / 3 { d -= 1; }
            rows += some(r, &mut s, d);
        }
    }
    while s.last().is_some_and(|&x| x < 2) { s.pop(); }
    let mut d = l.last as u32; while d > 0 && (2u64 << d) > cap / 4 { d -= 1; }
    if !s.is_empty() { some(r, &mut s, d); }
    Block { syms: s, used }
}

/// The rotation order of `t` and its last column
pub fn bwt(t: &[u8]) -> (Vec<u8>, u32) {
    let n = t.len();
    let mut sa: Vec<u32> = (0..n as u32).collect();
    let mut rk: Vec<u32> = t.iter().map(|&x| u32::from(x)).collect();
    let mut tmp = vec![0u32; n];
    let mut k = 1usize;
    // (first by eight bytes)
    let key: Vec<u64> = (0..n).map(|i| (0..8).fold(0, |a, j| a << 8 | u64::from(t[(i + j) % n]))).collect();
    sa.sort_unstable_by_key(|&i| key[i as usize]);
    let mut c = 0; for i in 0..n { if i > 0 && key[sa[i] as usize] != key[sa[i - 1] as usize] { c = i as u32; } tmp[sa[i] as usize] = c; }
    std::mem::swap(&mut rk, &mut tmp); drop(key); k *= 8;
    while k < n {
        // groups of one rank sorted by the rank k on
        let mut i = 0; let mut any = false;
        let mut new = rk.clone();
        while i < n {
            let mut j = i + 1; while j < n && rk[sa[j] as usize] == rk[sa[i] as usize] { j += 1; }
            if j - i > 1 {
                any = true;
                let g = |x: &u32| rk[(*x as usize + k) % n];
                sa[i..j].sort_unstable_by_key(g);
                let mut c = i; for q in i..j { if q > i && g(&sa[q]) != g(&sa[q - 1]) { c = q; } new[sa[q] as usize] = c as u32; }
            }
            i = j;
        }
        rk = new;
        if !any { break; }
        k *= 2;
    }
    let p = sa.iter().position(|&x| x == 0).unwrap() as u32;
    (sa.iter().map(|&i| t[(i as usize + n - 1) % n]).collect(), p)
}

/// The symbols of a column
pub fn of_column(l: &[u8]) -> Block {
    let mut seen = [false; 256]; for &c in l { seen[c as usize] = true; }
    let used: Vec<u8> = (0..=255u8).filter(|&c| seen[c as usize]).collect();
    let mut list = used.clone();
    let mut s = vec![]; let mut i = 0;
    while i < l.len() {
        let c = l[i]; let mut j = i; while j < l.len() && l[j] == c { j += 1; }
        let mut n = (j - i) as u64;
        let k = list.iter().position(|&x| x == c).unwrap();
        if k > 0 { list[..=k].rotate_right(1); s.push(k as u16 + 1); n -= 1; }
        digits(&mut s, n);
        i = j;
    }
    Block { syms: s, used }
}

/// The block's bytes before RLE1
pub fn invert(runs: &[(u8, u64)], p: u32) -> Vec<u8> {
    let mut l = vec![]; for &(c, w) in runs { l.resize(l.len() + w as usize, c); }
    let mut at = [0usize; 257]; for &c in &l { at[c as usize + 1] += 1; } for c in 0..256 { at[c + 1] += at[c]; }
    let mut tt = vec![0u32; l.len()];
    for (i, &c) in l.iter().enumerate() { tt[at[c as usize]] = i as u32; at[c as usize] += 1; }
    let mut out = Vec::with_capacity(l.len());
    let mut i = tt[p as usize] as usize;
    for _ in 0..l.len() { out.push(l[i]); i = tt[i] as usize; }
    out
}

/// RLE1 undone, or None where a run has no count
pub fn unrle(t: &[u8]) -> Option<Vec<u8>> {
    let mut o = Vec::with_capacity(t.len() * 2); let mut i = 0;
    while i < t.len() {
        if i + 3 < t.len() && t[i] == t[i + 1] && t[i] == t[i + 2] && t[i] == t[i + 3] {
            let e = *t.get(i + 4)?; o.resize(o.len() + 4 + e as usize, t[i]); i += 5;
        } else { o.push(t[i]); i += 1; }
    }
    Some(o)
}

pub fn crc(d: &[u8]) -> u32 {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| std::array::from_fn(|i| { let mut c = (i as u32) << 24; for _ in 0..8 { c = if c >> 31 == 1 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 }; } c }));
    !d.iter().fold(!0u32, |c, &x| c << 8 ^ t[(c >> 24 ^ u32::from(x)) as usize])
}

#[derive(Default)]
pub struct Bits { pub b: Vec<u8>, pub n: u32, acc: u64 }
impl Bits {
    pub fn put(&mut self, v: u64, k: u32) { for i in (0..k).rev() { self.acc = self.acc << 1 | (v >> i & 1); self.n += 1; if self.n == 8 { self.b.push(self.acc as u8); self.acc = 0; self.n = 0; } } }
    pub fn end(&mut self) { while self.n != 0 { self.put(0, 1); } }
}

fn lengths(freq: &[u64], most: u32) -> Vec<u8> {
    let mut f: Vec<u64> = freq.iter().map(|&x| x.max(1)).collect();
    loop {
        let n = f.len();
        let mut h: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>> = f.iter().enumerate().map(|(i, &x)| std::cmp::Reverse((x, i))).collect();
        let mut up = vec![0usize; 2 * n]; let mut next = n;
        while h.len() > 1 { let a = h.pop().unwrap().0; let b = h.pop().unwrap().0; up[a.1] = next; up[b.1] = next; h.push(std::cmp::Reverse((a.0 + b.0, next))); next += 1; }
        let root = next - 1;
        let l: Vec<u8> = (0..n).map(|mut i| { let mut d = 0; while i != root { i = up[i]; d += 1; } d.max(1) }).collect();
        if l.iter().all(|&x| u32::from(x) <= most) { return l; }
        for x in &mut f { *x = *x / 2 + 1; }
    }
}

/// One block's bits
pub fn put_block(o: &mut Bits, r: &mut Rng, b: &Block, p: u32, crc: u32) {
    o.put(0x3141_5926_5359, 48); o.put(u64::from(crc), 32); o.put(0, 1); o.put(u64::from(p), 24);
    let mut map = [0u16; 16]; for &c in &b.used { map[c as usize / 16] |= 0x8000 >> (c % 16); }
    o.put((0..16).fold(0, |a, i| a << 1 | u64::from(map[i] != 0)), 16);
    for m in map { if m != 0 { o.put(u64::from(m), 16); } }
    let alpha = b.used.len() + 2;
    let mut all = b.syms.clone(); all.push(b.used.len() as u16 + 1);
    let groups = r.us(2, 6);
    let parts = all.len().div_ceil(50);
    // each table for a stretch of the block, or one for all of it
    let sel: Vec<usize> = match r.to(3) { 0 => (0..parts).map(|_| r.us(0, groups - 1)).collect(), 1 => (0..parts).map(|i| i * groups / parts).collect(), _ => (0..parts).map(|i| i % groups).collect() };
    let mut freq = vec![vec![0u64; alpha]; groups];
    for (i, &s) in all.iter().enumerate() { freq[sel[i / 50]][s as usize] += 1; }
    let most = r.pick(&[17, 20, 20, 11]);
    let most = if alpha > 1 << most { 17 } else { most };
    let lens: Vec<Vec<u8>> = freq.iter().map(|f| lengths(f, most)).collect();
    o.put(groups as u64, 3); o.put(parts as u64, 15);
    let mut list: Vec<usize> = (0..groups).collect();
    for &s in &sel { let k = list.iter().position(|&x| x == s).unwrap(); list[..=k].rotate_right(1); for _ in 0..k { o.put(1, 1); } o.put(0, 1); }
    let mut codes = vec![];
    for l in &lens {
        let mut cur = l[0]; o.put(u64::from(cur), 5);
        for &x in l { while cur < x { o.put(2, 2); cur += 1; } while cur > x { o.put(3, 2); cur -= 1; } o.put(0, 1); }
        let (mut c, mut code) = (0u64, vec![0u64; alpha]);
        for k in 1..=20u8 { for (s, &x) in l.iter().enumerate() { if x == k { code[s] = c; c += 1; } } c <<= 1; }
        codes.push(code);
    }
    for (i, &s) in all.iter().enumerate() { let t = sel[i / 50]; o.put(codes[t][s as usize], u32::from(lens[t][s as usize])); }
}

/// A column at the open kernel's caps, 0.27 of the rows in runs of at most 16 or 16,384 longer runs, or a row off, and its primary row, mostly in a long run
pub fn dense(r: &mut Rng, n: usize) -> (Vec<u8>, u32) {
    let c = r.us(3, 256);
    let m = ((n * 27 / 100).min(256_000) as i64 + r.pick(&[-40_000, -2, -1, 0, 0, 0, 0, 1, 2])).max(0) as usize;
    let w = r.pick(&[2usize, 3, 4, 5, 6]);
    let mut thin = vec![]; let mut left = m; while left > 0 { let x = r.us(1, 2 * w - 1).min(16).min(left); thin.push(x); left -= x; }
    let rest = n - m;
    let most = rest / 17;
    let k = if most > 16_390 && r.yes(0.6) { 16_384 + r.us(0, 4) - 2 } else { r.us(rest / 400 + 1, most.min(16_000)) };
    let mut thick = vec![17usize; k]; let mut left = rest - 17 * k;
    while left > 0 { let i = r.us(0, k - 1); let x = r.us(1, 2 * (rest / k) + 1).min(left); thick[i] += x; left -= x; }
    // woven at random
    let mut l: Vec<u8> = Vec::with_capacity(n); let (mut i, mut j, mut last) = (0, 0, 0usize); let mut inside = vec![];
    while i < thin.len() || j < k {
        let t = j >= k || i < thin.len() && r.us(0, thin.len() - i + k - j - 1) < thin.len() - i;
        let x = if t { i += 1; thin[i - 1] } else { j += 1; if r.yes(0.01) { inside.push(l.len()..l.len() + thick[j - 1]); } thick[j - 1] };
        let mut a = r.us(0, c - 1); if a == last { a = (a + 1) % c; } last = a;
        l.resize(l.len() + x, (a * 255 / (c - 1)) as u8);
    }
    let p = if inside.is_empty() || r.yes(0.3) { r.us(0, n - 1) } else { let q = inside[r.us(0, inside.len() - 1)].clone(); r.pick(&[q.start, q.start + 1, q.end - 1, q.end - 2, (q.start + q.end) / 2]) };
    (l, p as u32)
}
