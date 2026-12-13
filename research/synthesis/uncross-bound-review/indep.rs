// Independent recomputation of the CR a closed-partition bound.
// Written without reference to research/inverse-floor/{payload,uncross}.hpp.
// Usage: indep FILE.bz2 OUT.tsv DECODED.out
use std::io::Write;

struct Bits<'a> { d: &'a [u8], p: usize }
impl<'a> Bits<'a> {
    fn bit(&mut self) -> u32 { let b = (self.d[self.p >> 3] >> (7 - (self.p & 7))) & 1; self.p += 1; b as u32 }
    fn get(&mut self, n: u32) -> u64 { let mut v = 0u64; for _ in 0..n { v = (v << 1) | self.bit() as u64; } v }
    fn align(&mut self) { self.p = (self.p + 7) & !7; }
    fn left(&self) -> usize { self.d.len() * 8 - self.p }
}

struct Huff { limit: Vec<i64>, base: Vec<i64>, perm: Vec<u16>, minlen: u32, maxlen: u32 }
impl Huff {
    fn new(lens: &[u8]) -> Huff {
        let minlen = *lens.iter().min().unwrap() as u32; let maxlen = *lens.iter().max().unwrap() as u32;
        let mut perm = Vec::new();
        for l in minlen..=maxlen { for (s, &x) in lens.iter().enumerate() { if x as u32 == l { perm.push(s as u16); } } }
        // canonical: code for length l starts at first[l]
        let mut limit = vec![-1i64; 25]; let mut base = vec![0i64; 25];
        let mut code: i64 = 0; let mut idx: i64 = 0;
        for l in minlen..=maxlen {
            let cnt = lens.iter().filter(|&&x| x as u32 == l).count() as i64;
            base[l as usize] = idx - code; // perm index = code + base
            code += cnt; idx += cnt;
            limit[l as usize] = code - 1;
            code <<= 1;
        }
        Huff { limit, base, perm, minlen, maxlen }
    }
    fn sym(&self, b: &mut Bits) -> u16 {
        let mut l = self.minlen; let mut c = b.get(l) as i64;
        loop {
            if c <= self.limit[l as usize] { return self.perm[(c + self.base[l as usize]) as usize]; }
            l += 1; assert!(l <= self.maxlen, "bad code"); c = (c << 1) | b.bit() as i64;
        }
    }
}

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for i in 0..256u32 { let mut c = i << 24; for _ in 0..8 { c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04c1_1db7 } else { c << 1 }; } t[i as usize] = c; }
    t
}

struct Block { l: Vec<u8>, orig: usize, crc: u32 }

fn parse(d: &[u8]) -> Vec<Block> {
    let mut b = Bits { d, p: 0 }; let mut out = Vec::new();
    while b.left() >= 32 {
        assert_eq!(b.get(24), 0x425a68, "stream magic");
        let lvl = b.get(8); assert!((0x31..=0x39).contains(&lvl));
        loop {
            let magic = b.get(48);
            if magic == 0x1772_4538_5090 { b.get(32); b.align(); break; }
            assert_eq!(magic, 0x3141_5926_5359, "block magic");
            let crc = b.get(32) as u32; assert_eq!(b.get(1), 0, "randomised");
            let orig = b.get(24) as usize;
            let used16 = b.get(16); let mut seq = Vec::new();
            for i in 0..16 { if used16 & (1 << (15 - i)) != 0 { for j in 0..16 { if b.bit() == 1 { seq.push((i * 16 + j) as u8); } } } }
            let alpha = seq.len() + 2;
            let ng = b.get(3) as usize; assert!((2..=6).contains(&ng));
            let ns = b.get(15) as usize; assert!(ns >= 1);
            let mut mtfg: Vec<u8> = (0..ng as u8).collect(); let mut sel = Vec::with_capacity(ns);
            for _ in 0..ns { let mut j = 0; while b.bit() == 1 { j += 1; assert!(j < ng); } let v = mtfg.remove(j); mtfg.insert(0, v); sel.push(v); }
            let mut tabs = Vec::new();
            for _ in 0..ng {
                let mut cur = b.get(5) as i32; let mut lens = vec![0u8; alpha];
                for s in 0..alpha { loop { assert!((1..=20).contains(&cur)); if b.bit() == 0 { break; } if b.bit() == 0 { cur += 1 } else { cur -= 1 } } lens[s] = cur as u8; }
                tabs.push(Huff::new(&lens));
            }
            let mut mtf: Vec<u8> = seq.clone(); let mut l: Vec<u8> = Vec::with_capacity(900_000);
            let (mut gi, mut left) = (0usize, 0usize); let (mut run, mut rbit) = (0usize, 0u32);
            loop {
                if left == 0 { gi += 1; left = 50; }
                let s = tabs[sel[gi - 1] as usize].sym(&mut b) as usize; left -= 1;
                if s <= 1 { run += (s + 1) << rbit; rbit += 1; continue; }
                if run > 0 { let c = mtf[0]; l.extend(std::iter::repeat(c).take(run)); run = 0; rbit = 0; }
                if s == alpha - 1 { break; }
                let k = s - 1; let v = mtf.remove(k); mtf.insert(0, v); l.push(v);
            }
            assert!(l.len() <= 900_000 && orig < l.len());
            out.push(Block { l, orig, crc });
        }
    }
    out
}

// Fenwick for suffix-max over values 0..m (indexed by reversed rank)
fn group_best(items: &mut Vec<(u32, u32, u64)>) -> u64 {
    // items: (a, c, w). Order: a ascending, c descending. Keep chains with c non-increasing.
    items.sort_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1)));
    let mut cs: Vec<u32> = items.iter().map(|t| t.1).collect(); cs.sort_unstable(); cs.dedup();
    let m = cs.len(); let mut fw = vec![0u64; m + 1]; let mut best = 0u64;
    for &(_, c, w) in items.iter() {
        // key k: larger c -> smaller k, so "c' >= c" is prefix k' <= k
        let k = m - cs.binary_search(&c).unwrap(); // 1..=m
        let mut q = 0u64; let mut i = k; while i > 0 { q = q.max(fw[i]); i -= i & i.wrapping_neg(); }
        let v = q + w; best = best.max(v);
        let mut i = k; while i <= m { fw[i] = fw[i].max(v); i += i & i.wrapping_neg(); }
    }
    best
}

fn relax(n: usize, chords: &[(u32, u32, u64)], rot: usize, unit: bool) -> u64 {
    let p = (n as u64).next_power_of_two();
    let mut groups: std::collections::HashMap<(u32, u64), Vec<(u32, u32, u64)>> = std::collections::HashMap::new();
    for &(s, t, w) in chords {
        let a0 = (s as usize + n - rot) % n; let c0 = (t as usize + n - rot) % n;
        let (a, c) = if a0 < c0 { (a0, c0) } else { (c0, a0) }; assert!(a < c);
        let x = a as u64 * p / n as u64; let y = c as u64 * p / n as u64; assert!(x < y);
        let h = 63 - (x ^ y).leading_zeros(); // highest differing bit
        groups.entry((h, x >> (h + 1))).or_default().push((a as u32, c as u32, if unit { 1 } else { w }));
    }
    groups.values_mut().map(group_best).sum()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let blocks = parse(&d);
    let tab = crc_table();
    let mut dec = std::io::BufWriter::new(std::fs::File::create(&a[3]).unwrap());
    let mut tsv = std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap());
    writeln!(tsv, "block\tn\tends\tlongest\tgood\tmass0\tcount0\tmass1\tcount1\tmass2\tcount2\tmass3\tcount3").unwrap();
    for (bi, blk) in blocks.iter().enumerate() {
        let l = &blk.l; let n = l.len();
        // LF and psi
        let mut cnt = [0usize; 256]; for &c in l { cnt[c as usize] += 1; }
        let mut start = [0usize; 256]; let mut s = 0; for c in 0..256 { start[c] = s; s += cnt[c]; }
        let mut lf = vec![0u32; n]; let mut nx = start; for i in 0..n { lf[i] = nx[l[i] as usize] as u32; nx[l[i] as usize] += 1; }
        let mut psi = vec![0u32; n]; for i in 0..n { psi[lf[i] as usize] = i as u32; }
        // forward decode: rotation order; time[r] = position at which rank r is emitted
        let mut time = vec![u32::MAX; n]; let mut rle = Vec::with_capacity(n);
        let mut r = psi[blk.orig] as usize;
        let shift: usize = std::env::var("LAP_SHIFT").map(|v| v.parse().unwrap()).unwrap_or(0);
        for k in 0..n { assert_eq!(time[r], u32::MAX, "not a single lap"); time[r] = ((k + shift) % n) as u32; rle.push(l[r]); r = psi[r] as usize; }
        assert_eq!(r, psi[blk.orig] as usize);
        // RLE1 decode + CRC
        let mut out = Vec::with_capacity(n); let (mut last, mut run) = (256u32, 0);
        let mut i = 0;
        while i < n { let c = rle[i] as u32; out.push(c as u8); if c == last { run += 1 } else { last = c; run = 1 }
            if run == 4 { i += 1; assert!(i < n); for _ in 0..rle[i] { out.push(c as u8); } run = 0; last = 256; }
            i += 1; }
        let mut crc = 0xffff_ffffu32; for &c in &out { crc = (crc << 8) ^ tab[((crc >> 24) as u8 ^ c) as usize]; }
        assert_eq!(!crc, blk.crc, "block crc {}", bi);
        dec.write_all(&out).unwrap();
        // chains: gap x (0..n-1) -> gap lf[x] when l[x]==l[x+1]; terminals where they differ
        let mut pred = vec![u32::MAX; n];
        for x in 0..n - 1 { if l[x] == l[x + 1] { let y = lf[x] as usize; assert_eq!(lf[x + 1] as usize, y + 1); assert!(y + 1 < n); assert_eq!(pred[y], u32::MAX, "not injective"); pred[y] = x as u32; } }
        let mut chords = Vec::new(); let mut covered = 0u64; let mut longest = 0u64; let mut good = 0u64;
        for x in 0..n - 1 { if l[x] != l[x + 1] {
            let mut w = 1u64; let mut z = pred[x]; while z != u32::MAX { w += 1; z = pred[z as usize]; }
            covered += w; longest = longest.max(w); if w > 1 { good += 1; }
            chords.push((time[x], time[x + 1], w)); } }
        assert_eq!(covered, (n - 1) as u64, "cycle among gaps or uncovered gap");
        write!(tsv, "{}\t{}\t{}\t{}\t{}", bi, n, chords.len(), longest, good).unwrap();
        for j in 0..4 { let rot = j * n / 4; write!(tsv, "\t{}\t{}", relax(n, &chords, rot, false), relax(n, &chords, rot, true)).unwrap(); }
        writeln!(tsv).unwrap();
    }
    eprintln!("blocks {}", blocks.len());
}
