//! usage: streams DIR SEED: files of made blocks, with their lists, for `decoder/same.sh` and `decoder/api.sh`. Each `made-*` file is about one
//! line that the route draws (the column is any column, so its bytes are noise); each `true-*` file has blocks that are transforms
//! of made text, with wide growth and with a last run of four that has no count.
use cfe_ordinary::craft::{file, Column};

struct Rnd(u64);
impl Rnd {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 1) as usize % n.max(1)
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// A column of `n` rows in `thin + strips` runs of `bytes` values: `thin` runs of 1 to 16 rows with `m` rows in all, and `strips` longer ones
fn column(g: &mut Rnd, bytes: usize, thin: usize, m: usize, strips: usize, n: usize) -> Column {
    assert!((thin..=16 * thin).contains(&m) && n >= m + 17 * strips);
    let mut w = vec![1u32; thin];
    let mut left = m - thin;
    while left > 0 {
        let i = g.below(thin);
        if w[i] < 16 {
            w[i] += 1;
            left -= 1;
        }
    }
    let left = n - m - 17 * strips;
    let mut long = vec![17 + (left / strips) as u32; strips];
    long[0] += (left % strips) as u32;
    for _ in 0..strips {
        let (i, j) = (g.below(strips), g.below(strips));
        let d = g.below((long[i] - 17) as usize + 1) as u32;
        long[i] -= d;
        long[j] += d;
    }
    w.extend(long);
    g.shuffle(&mut w);
    let mut set: Vec<u8> = (0..=255).collect();
    g.shuffle(&mut set);
    let mut last = None;
    w.iter()
        .enumerate()
        .map(|(i, &w)| {
            // every value once, then mostly the first of them
            let mut c = set[if i < bytes { i } else { g.below(bytes) * g.below(bytes) / bytes }];
            while last == Some(c) {
                c = set[g.below(bytes)];
            }
            last = Some(c);
            (c, w)
        })
        .collect()
}

fn records(c: &Column) -> usize {
    c.iter().map(|x| x.1.div_ceil(127) as usize).sum()
}

/// Rows at the start, in the middle and at the end of a long run, on each side of it, and at the start of a short one
fn places(c: &Column, g: &mut Rnd) -> Vec<u32> {
    let mut of = |long: bool| {
        let v: Vec<usize> = (0..c.len()).filter(|&k| (c[k].1 > 16) == long).collect();
        let k = v[g.below(v.len())];
        (c[..k].iter().map(|x| x.1).sum::<u32>(), c[k].1)
    };
    let ((s, w), (thin, _)) = (of(true), of(false));
    let last = c.iter().map(|x| x.1).sum::<u32>() - 1;
    vec![s, s + w / 2, s + w - 1, s.saturating_sub(1), (s + w).min(last), thin]
}

/// `size` rows in short runs, one in `rare` of them up to 400 rows long
fn any(g: &mut Rnd, size: u32, bytes: usize, rare: usize) -> Column {
    if bytes == 1 {
        return vec![(g.below(256) as u8, size)];
    }
    let (mut v, mut left, mut last) = (Vec::new(), size, bytes);
    while left > 0 {
        let mut c = g.below(bytes);
        if c == last {
            c = (c + 1) % bytes;
        }
        last = c;
        let most = if g.below(rare) == 0 { 400 } else { 4 };
        let w = (1 + g.below(most) as u32).min(left);
        v.push((255 - c as u8, w));
        left -= w;
    }
    v
}

/// The transform of `s` by its sorted rotations, and the row of `s` itself
fn transform(s: &[u8]) -> (Vec<u8>, u32) {
    let n = s.len();
    let mut rank: Vec<u32> = s.iter().map(|&x| u32::from(x)).collect();
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut k = 0;
    loop {
        let key = |i: u32| u64::from(rank[i as usize]) << 32 | if k == 0 { 0 } else { u64::from(rank[(i as usize + k) % n]) };
        order.sort_unstable_by_key(|&i| key(i));
        let mut new = vec![0u32; n];
        for j in 1..n {
            new[order[j] as usize] = new[order[j - 1] as usize] + u32::from(key(order[j]) != key(order[j - 1]));
        }
        rank = new;
        if rank[order[n - 1] as usize] as usize == n - 1 || k >= n {
            break;
        }
        k = (2 * k).max(1);
    }
    (order.iter().map(|&i| s[(i as usize + n - 1) % n]).collect(), order.iter().position(|&i| i == 0).unwrap() as u32)
}

/// Words drawn unevenly, `grow` in 12 of them after a run of four and its count; with `open`, a last run of four and no count
fn text(g: &mut Rnd, size: usize, words: usize, grow: usize, open: bool) -> Vec<u8> {
    let words: Vec<Vec<u8>> = (0..words).map(|_| (0..2 + g.below(29)).map(|_| b'a' + g.below(26) as u8).collect()).collect();
    let mut s: Vec<u8> = Vec::new();
    while s.len() < size {
        if g.below(12) < grow {
            s.extend([b'A' + g.below(6) as u8; 4]);
            s.push([0, 200, 251, g.below(252) as u8][g.below(4)]);
        }
        let (i, j) = (g.below(words.len()), g.below(words.len()));
        for &x in &words[i * j / words.len()] {
            // (no four equal bytes but those with a count)
            if !s.ends_with(&[x; 3]) {
                s.push(x);
            }
        }
        s.push(b' ');
    }
    s.truncate(size);
    if open {
        s[size - 5] = 1;
        s[size - 4..].fill(b'Q');
    }
    s
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut g = Rnd(a[1].parse().unwrap());
    let save = |name: &str, level: u32, blocks: &[(Column, u32)]| {
        let (bytes, list) = file(level, blocks);
        std::fs::write(format!("{}/{name}.bz2", a[0]), bytes).unwrap();
        std::fs::write(format!("{}/{name}.blocks", a[0]), list).unwrap();
        let per: Vec<f64> = blocks.iter().map(|(c, _)| records(c) as f64 / c.iter().map(|x| f64::from(x.1)).sum::<f64>()).collect();
        println!("{name}: {} blocks of {:.3} to {:.3} records a row", per.len(), per.iter().copied().fold(1.0, f64::min), per.iter().copied().fold(0.0, f64::max));
    };
    // Open's cap on the rows of runs of at most 16, one below, on it and one past it: at 0.12 records a row, where its first pass finds out, and at
    // 0.16, where the question is asked; in blocks either side of the 65,536 rows from which it is asked twice
    for (level, n) in [(9, 900_000usize), (1, 100_000), (1, 65_536), (1, 65_535)] {
        for share in [11, 15] {
            let cap = 256_000.min(n * 27 / 100);
            let mut v = Vec::new();
            for m in [cap - 1, cap, cap + 1] {
                let bytes = [3, 40, 255, 256][g.below(4)];
                let c = column(&mut g, bytes, n * share / 100, m, n / 100, n);
                v.extend(places(&c, &mut g).into_iter().map(|p| (c.clone(), p)));
            }
            save(&format!("made-rows-{n}-{share}"), level, &v);
        }
    }
    // the cap on strips, 16,384
    for (share, thin) in [(11, 90_000), (15, 130_000)] {
        let mut v = Vec::new();
        for strips in [16_383, 16_384, 16_385] {
            let c = column(&mut g, 60, thin, 200_000, strips, 900_000);
            v.extend(places(&c, &mut g).into_iter().map(|p| (c.clone(), p)));
        }
        save(&format!("made-strips-{share}"), 9, &v);
    }
    // the densities at which the route turns, to the record
    let mut v = Vec::new();
    for (num, den) in [(1, 64), (1, 12), (1, 10), (3, 20), (21, 100)] {
        for d in 0..3 {
            let (n, y) = (300_000usize, 1 + g.below(2));
            let want = n * num / den + d - 1;
            let strips = (n / 100).min(want / 2);
            let mut c = column(&mut g, 50, want - strips, (want - strips) * y, strips, n);
            // runs that are cut give more records than runs: fold short ones into long ones until the number is right, or part long ones
            while records(&c) != want {
                if records(&c) > want {
                    let k = (1..c.len() - 1).find(|&k| c[k].1 <= 16 && c[k - 1].0 != c[k + 1].0 && g.below(50) == 0);
                    let Some(k) = k else { continue };
                    let w = c.remove(k).1;
                    let j = c.iter().position(|x| x.1 > 16 && x.1 % 127 > 0 && x.1 % 127 + w <= 127).unwrap();
                    c[j].1 += w;
                } else {
                    let j = c.iter().position(|x| x.1 > 40 && x.1 % 127 > 1).unwrap();
                    let after = c.get(j + 1).map(|x| x.0);
                    let new = (0..=255).find(|&x| x != c[j].0 && Some(x) != after).unwrap();
                    c[j].1 -= 1;
                    c.insert(j + 1, (new, 1));
                }
            }
            let p = places(&c, &mut g);
            v.push((c, p[g.below(6)]));
        }
    }
    save("made-densities", 9, &v);
    // sizes about a tile, two, the fill's least block and Open's, by alphabets of 1, 2, 255 and 256
    for (name, rare) in [("made-sizes", 9), ("made-sizes-dense", 200)] {
        let mut v = Vec::new();
        for n in [1, 2, 127, 128, 2047, 2048, 2560, 4095, 4096, 4097, 5119, 5120, 5121, 6143, 6144, 65_535, 65_536, 65_537, 99_999, 100_000] {
            for bytes in [1, 2, 255, 256] {
                let c = any(&mut g, n, bytes, rare);
                v.push((c, g.below(n as usize) as u32));
            }
        }
        save(name, 1, &v);
    }
    for (name, most) in [("true-many-words", 3000), ("true-few-words", 90)] {
        let mut v = Vec::new();
        for case in 0..48 {
            let size = [66_000, 99_981, 100_000, 60_000][case % 4];
            let words = 12 + g.below(most);
            let s = text(&mut g, size, words, [0, 3, 6, 12][case / 4 % 4], case % 5 == 4);
            let (l, p) = transform(&s);
            let mut c: Column = Vec::new();
            for x in l {
                match c.last_mut() {
                    Some(y) if y.0 == x => y.1 += 1,
                    _ => c.push((x, 1)),
                }
            }
            v.push((c, p));
        }
        save(name, 1, &v);
    }
}
