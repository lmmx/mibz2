//! Blocks for any column given as runs, joined to streams of any level
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub level: u8,
    pub rows: u32,
    pub alpha: u16,
    /// records a thousand rows, thin rows a thousand rows, runs over 16
    pub rec: u32,
    pub thin: u32,
    pub strips: u32,
    /// 0 any byte, 1 near ones, 2 a mixture
    pub near: u8,
    pub p: u32,
    /// 0 sound, 1 sum wrong, 2 cut in the middle, 3 end lost, 4 rows as they are though over the level's, 5 row p past the end
    pub hurt: u8,
    pub cycle: bool,
    pub seed: u32,
    /// selectors more than needed; steps up and down before the first code length
    pub sel: u16,
    pub pad: u32,
    /// joined to the stream before (same level) rather than a stream of its own
    pub join: bool,
}
pub struct Rnd(pub u64);
impl Rnd {
    pub fn u(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
    pub fn below(&mut self, n: usize) -> usize { (self.u() % n.max(1) as u64) as usize }
    pub fn of<T: Copy>(&mut self, v: &[T]) -> T { v[self.below(v.len())] }
}
#[derive(Default, Clone)]
pub struct Bits { pub b: Vec<u8>, acc: u64, n: u32 }
impl Bits {
    pub fn put(&mut self, v: u64, k: u32) {
        if k > 32 { self.put(v >> 32, k - 32); self.put(v & 0xffff_ffff, 32); return }
        self.acc = self.acc << k | (v & ((1u64 << k) - 1));
        self.n += k;
        while self.n >= 8 { self.n -= 8; self.b.push((self.acc >> self.n) as u8); }
    }
    pub fn align(&mut self) { if self.n > 0 { let k = 8 - self.n; self.put(0, k) } }
    pub fn append(&mut self, o: &Bits) {
        for &x in &o.b { self.put(x.into(), 8) }
        if o.n > 0 { self.put(o.acc & ((1 << o.n) - 1), o.n) }
    }
}
fn parts(g: &mut Rnd, total: usize, parts: usize, low: usize, high: usize) -> Vec<usize> {
    let mut v = vec![low; parts];
    let mut left = total.saturating_sub(parts * low).min(parts * (high - low));
    let each = (3 * left).div_ceil(parts.max(1)).max(1);
    while left > 0 {
        let i = g.below(parts);
        let more = (1 + g.below(each)).min(high - v[i]).min(left);
        v[i] += more;
        left -= more;
    }
    v
}
pub fn runs(s: &Spec) -> Vec<(u8, u32)> {
    let g = &mut Rnd(0x9e37_79b9_7f4a_7c15 ^ (u64::from(s.seed) + 1).wrapping_mul(0x1234_5678_9abc_def1));
    (0..4).for_each(|_| { g.u(); });
    let n = s.rows.max(1) as usize;
    let records = (n as u64 * u64::from(s.rec) / 1000).max(1) as usize;
    let m = (n as u64 * u64::from(s.thin.min(1000)) / 1000) as usize;
    let most = (n - m) / 17;
    let strips = (s.strips as usize).min(most);
    let strips = if m < n && strips == 0 { usize::from(most > 0) } else { strips };
    let m = if strips == 0 { n } else { m };
    let thin = records.saturating_sub(strips).clamp(m.div_ceil(16), m);
    let mut w = parts(g, m, thin, 1, 16);
    if strips > 0 { w.extend(parts(g, n - m, strips, 17, n)); }
    for i in (1..w.len()).rev() { w.swap(i, g.below(i + 1)); }
    let a = usize::from(s.alpha.clamp(2, 256));
    let mut last = 0;
    let mut v: Vec<(u8, u32)> = w.iter().map(|&w| {
        let near = match s.near { 0 => false, 1 => true, _ => g.below(4) != 0 };
        let step = if near { g.below(3.min(a - 1)) } else { g.below(a - 1) };
        last = (last + 1 + step) % a;
        (last as u8, w as u32)
    }).collect();
    if s.cycle { v = transform(&v) }
    v
}
/// rows changed so that all lie on one cycle
fn transform(runs: &[(u8, u32)]) -> Vec<(u8, u32)> {
    let mut l = Vec::new();
    runs.iter().for_each(|&(c, n)| l.resize(l.len() + n as usize, c));
    let n = l.len();
    let mut next = [0usize; 257];
    l.iter().for_each(|&c| next[usize::from(c) + 1] += 1);
    (0..256).for_each(|c| next[c + 1] += next[c]);
    let link: Vec<u32> = l.iter().map(|&c| { next[usize::from(c)] += 1; next[usize::from(c)] as u32 - 1 }).collect();
    let mut cycle = vec![u32::MAX; n];
    for i in 0..n { let mut j = i; while cycle[j] == u32::MAX { cycle[j] = i as u32; j = link[j] as usize; } }
    let mut one: Vec<u32> = (0..n as u32).collect();
    fn root(one: &mut [u32], mut i: usize) -> usize { while one[i] as usize != i { one[i] = one[one[i] as usize]; i = one[i] as usize; } i }
    for i in 1..n {
        let (a, b) = (root(&mut one, cycle[i - 1] as usize), root(&mut one, cycle[i] as usize));
        if a != b && l[i - 1] != l[i] { l.swap(i - 1, i); one[a] = b as u32; }
    }
    let mut runs: Vec<(u8, u32)> = Vec::new();
    for c in l { match runs.last_mut() { Some(r) if r.0 == c => r.1 += 1, _ => runs.push((c, 1)) } }
    runs
}
fn plain(runs: &[(u8, u32)], p: usize) -> Vec<u8> {
    let mut column = Vec::new();
    for &(c, n) in runs { column.resize(column.len() + n as usize, c); }
    let mut first = [0usize; 257];
    for &c in &column { first[usize::from(c) + 1] += 1; }
    for c in 0..256 { first[c + 1] += first[c]; }
    let mut from = vec![0u32; column.len()];
    for (row, &c) in column.iter().enumerate() { from[first[usize::from(c)]] = row as u32; first[usize::from(c)] += 1; }
    let mut out = Vec::with_capacity(column.len());
    let mut row = from[p] as usize;
    let (mut same, mut last) = (0, None);
    for _ in 0..column.len() {
        let c = column[row];
        row = from[row] as usize;
        if same == 4 { out.resize(out.len() + usize::from(c), last.unwrap()); (same, last) = (0, None); continue }
        same = if last == Some(c) { same + 1 } else { 1 };
        last = Some(c);
        out.push(c);
    }
    out
}
fn lengths(counts: &[u64]) -> Vec<u32> {
    use std::cmp::Reverse;
    let mut up = vec![0; 2 * counts.len()];
    let mut heap: std::collections::BinaryHeap<_> = counts.iter().enumerate().map(|(i, &x)| Reverse((x.max(1), i))).collect();
    let mut node = counts.len();
    while heap.len() > 1 {
        let (Reverse(a), Reverse(b)) = (heap.pop().unwrap(), heap.pop().unwrap());
        (up[a.1], up[b.1]) = (node, node);
        heap.push(Reverse((a.0 + b.0, node)));
        node += 1;
    }
    (0..counts.len()).map(|mut i| { let mut n = 0; while i != node - 1 { i = up[i]; n += 1 } n }).collect()
}
fn crc(bytes: &[u8]) -> u32 {
    static T: std::sync::OnceLock<Vec<[u32; 256]>> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = vec![[0u32; 256]; 8];
        for i in 0..256u32 { t[0][i as usize] = (0..8).fold(i << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }); }
        for k in 1..8 { for i in 0..256 { let x = t[k - 1][i]; t[k][i] = x << 8 ^ t[0][(x >> 24) as usize]; } }
        t
    });
    let mut c = !0u32;
    let mut it = bytes.chunks_exact(8);
    for x in &mut it {
        let a = c ^ u32::from_be_bytes(x[..4].try_into().unwrap());
        c = t[7][(a >> 24) as usize] ^ t[6][(a >> 16 & 255) as usize] ^ t[5][(a >> 8 & 255) as usize] ^ t[4][(a & 255) as usize]
            ^ t[3][x[4] as usize] ^ t[2][x[5] as usize] ^ t[1][x[6] as usize] ^ t[0][x[7] as usize];
    }
    for &b in it.remainder() { c = c << 8 ^ t[0][(c >> 24 ^ u32::from(b)) as usize]; }
    !c
}
/// the block from its magic to its last symbol, its sum
pub fn block(s: &Spec) -> (Bits, u32) {
    let runs = runs(s);
    let n: usize = runs.iter().map(|r| r.1 as usize).sum();
    let p = s.p as usize % n;
    let raw = plain(&runs, p);
    let sum = crc(&raw) ^ u32::from(s.hurt == 1);
    let used: Vec<u8> = { let mut h = [false; 256]; runs.iter().for_each(|r| h[r.0 as usize] = true); (0..=255).filter(|&c| h[c as usize]).collect() };
    let (mut list, mut sy) = (used.clone(), Vec::with_capacity(n));
    for (i, &(c, mut n)) in runs.iter().enumerate() {
        let k = list.iter().position(|&x| x == c).unwrap();
        assert!(k > 0 || i == 0);
        if k > 0 { list[..=k].rotate_right(1); sy.push(k as u16 + 1); n -= 1; }
        while n > 0 { sy.push(u16::from(n & 1 == 0)); n = (n - 1) / 2; }
    }
    let mut w = Bits::default();
    w.put(0x3141_5926_5359, 48);
    w.put(sum.into(), 32);
    w.put(0, 1);
    w.put(if s.hurt == 5 { n as u64 } else { p as u64 }, 24);
    let has = |c: usize| used.contains(&(c as u8));
    for part in 0..16 { w.put((0..16).any(|i| has(part * 16 + i)).into(), 1); }
    for part in (0..16).filter(|part| (0..16).any(|i| has(part * 16 + i))) { (0..16).for_each(|i| w.put(has(part * 16 + i).into(), 1)); }
    if std::env::var_os("INFO").is_some() { let r: usize = runs.iter().map(|r| (r.1 as usize).div_ceil(127)).sum(); eprintln!("rows {n} symbols {} literals {} records {r} raw {}", sy.len(), sy.iter().filter(|&&s| s > 1).count(), raw.len()); }
    let alphabet = used.len() + 2;
    sy.push(alphabet as u16 - 1);
    let mut counts = vec![0u64; alphabet];
    sy.iter().for_each(|&s| counts[usize::from(s)] += 1);
    let lens = loop {
        let v = lengths(&counts);
        if v.iter().all(|&x| x <= 17) { break v }
        counts.iter_mut().for_each(|x| *x = *x / 2 + 1);
    };
    let (mut code, mut next) = (vec![0u64; alphabet], 0);
    for n in 1..=17 { for s in (0..alphabet).filter(|&s| lens[s] == n) { code[s] = next; next += 1; } next <<= 1; }
    let groups = (sy.len().div_ceil(50) + s.sel as usize).min(18_002);
    w.put(2, 3);
    w.put(groups as u64, 15);
    (0..groups).for_each(|_| w.put(0, 1));
    for t in 0..2 {
        let mut n = lens[0];
        w.put(n.into(), 5);
        if t == 0 { for _ in 0..s.pad { w.put(if n < 18 { 0b1011 } else { 0b1110 }, 4); } }
        for &x in &lens { while n != x { w.put(if n < x { 2 } else { 3 }, 2); n = if n < x { n + 1 } else { n - 1 }; } w.put(0, 1); }
    }
    for s in sy { w.put(code[usize::from(s)], lens[usize::from(s)]); }
    (w, sum)
}
pub fn file(specs: &[Spec], cache: &mut std::collections::HashMap<String, (Bits, u32)>) -> Vec<u8> {
    let mut w = Bits::default();
    let mut open: Option<(u8, u32)> = None;
    if cache.values().map(|x| x.0.b.len()).sum::<usize>() > 400 << 20 { cache.clear() }
    let shut = |w: &mut Bits, c: u32| { w.put(0x1772_4538_5090, 48); w.put(c.into(), 32); w.align() };
    for s in specs {
        let key = format!("{:?}", (s.rows, s.alpha, s.rec, s.thin, s.strips, s.near, s.p, s.hurt, s.cycle, s.seed, s.sel, s.pad));
        let (b, sum) = &*cache.entry(key).or_insert_with(|| block(s));
        if let Some((l, c)) = open { if !(s.join && l == s.level) { shut(&mut w, c); open = None } }
        if open.is_none() { w.put(0x425a_6830 + u64::from(s.level), 32); open = Some((s.level, 0)) }
        let c = open.unwrap().1;
        open = Some((s.level, c.rotate_left(1) ^ sum));
        let from = w.b.len();
        w.append(b);
        if s.hurt == 2 { let k = from + (w.b.len() - from) * (20 + s.seed as usize % 75) / 100; w = Bits { b: w.b[..k].to_vec(), ..Bits::default() }; open = None }
        if s.hurt == 3 { w.align(); open = None }
    }
    if let Some((_, c)) = open { shut(&mut w, c) }
    w.b
}
