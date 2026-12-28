//! usage: orders DIRECTORY SEED COUNT: files of made blocks, a stream each and joined, whose levels, sizes and kinds follow each other in
//! any order, for the two programs of `../../fused/memory` and for `../../join/tests/run.py whole`.
//!
//! The kinds are every way that a block can go behind the front, on both sides of each line that the question to the open kernel draws, and
//! what makes its strips' buffer, the queues' and the runs' grow. In some files a block is refused: for a row too many, for its sum, or
//! because the file ends in it. `MADE`, or `../../src/made_blocks.rs`, makes the blocks.
#[path = "../../../src/made_blocks.rs"]
#[allow(dead_code)]
mod made_blocks;

/// What `made_blocks` asks of the crate
#[derive(Default)]
struct Kernels;
impl Kernels {
    fn detect() -> Kernels {
        Kernels
    }
}
mod crc {
    pub fn crc32(bytes: &[u8], _: super::Kernels) -> u32 {
        let table: Vec<u32> = (0..256u32)
            .map(|i| (0..8).fold(i << 24, |c, _| c << 1 ^ if c >> 31 == 1 { 0x04c1_1db7 } else { 0 }))
            .collect();
        !bytes.iter().fold(!0u32, |c, &b| c << 8 ^ table[(c >> 24 ^ u32::from(b)) as usize])
    }
}

struct Rnd(u64);
impl Rnd {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 8) % n as u64) as usize
    }
    fn one_of(&mut self, of: &[usize]) -> usize {
        of[self.below(of.len())]
    }
}

/// `total` in `parts` parts of `low` to `high`
fn parts(g: &mut Rnd, total: usize, parts: usize, low: usize, high: usize) -> Vec<usize> {
    let mut v = vec![low; parts];
    let mut left = total.saturating_sub(parts * low);
    let each = (3 * left).div_ceil(parts.max(1)).max(1);
    while left > 0 {
        let i = g.below(parts);
        let more = (1 + g.below(each)).min(high - v[i]).min(left);
        v[i] += more;
        left -= more;
    }
    v
}

/// A column of `n` rows with `m` of them in `thin` runs of at most 16, and `strips` longer runs
fn column(g: &mut Rnd, n: usize, m: usize, thin: usize, strips: usize, bytes: usize) -> Vec<(u8, u32)> {
    let mut w = parts(g, m, thin, 1, 16);
    w.extend(parts(g, n - m, strips, 17, n));
    for i in (1..w.len()).rev() {
        w.swap(i, g.below(i + 1));
    }
    let mut last = 0;
    w.iter()
        .map(|&w| {
            last = (last + 1 + g.below(bytes - 1)) % bytes;
            (last as u8, w as u32)
        })
        .collect()
}

/// The column with a few rows changed so that all its rows lie on one cycle (`asked_tests::transform`)
fn transform(runs: &[(u8, u32)]) -> Vec<(u8, u32)> {
    let mut l = Vec::new();
    runs.iter().for_each(|&(c, n)| l.resize(l.len() + n as usize, c));
    let n = l.len();
    let mut next = [0usize; 257];
    l.iter().for_each(|&c| next[usize::from(c) + 1] += 1);
    (0..256).for_each(|c| next[c + 1] += next[c]);
    let link: Vec<usize> = l
        .iter()
        .map(|&c| {
            next[usize::from(c)] += 1;
            next[usize::from(c)] - 1
        })
        .collect();
    let mut cycle = vec![usize::MAX; n];
    for i in 0..n {
        let mut j = i;
        while cycle[j] == usize::MAX {
            (cycle[j], j) = (i, link[j]);
        }
    }
    let mut one: Vec<usize> = (0..n).collect();
    fn root(one: &mut [usize], mut i: usize) -> usize {
        while one[i] != i {
            one[i] = one[one[i]];
            i = one[i];
        }
        i
    }
    for i in 1..n {
        let (a, b) = (root(&mut one, cycle[i - 1]), root(&mut one, cycle[i]));
        if a != b && l[i - 1] != l[i] {
            l.swap(i - 1, i);
            one[a] = b;
        }
    }
    let mut runs: Vec<(u8, u32)> = Vec::new();
    for c in l {
        match runs.last_mut() {
            Some(r) if r.0 == c => r.1 += 1,
            _ => runs.push((c, 1)),
        }
    }
    runs
}

fn any(g: &mut Rnd, rows: usize, kind: usize) -> Vec<(u8, u32)> {
    let bytes = if g.below(4) == 0 { 256 } else { g.one_of(&[2, 40, 90, 190, 200, 255]) };
    let (mut runs, mut n, mut last) = (Vec::new(), 0, 0);
    while n < rows {
        let w = match kind {
            0 => g.one_of(&[1, 1, 1, 2, 3]) + if g.below(60) == 0 { g.below(300) } else { 0 },
            1 => 1 + usize::from(g.below(40) == 0),
            2 => 1 + g.below(400),
            3 => g.one_of(&[1, 2, 3, 60]),
            _ => 1 + g.below(9),
        };
        last = (last + 1 + g.below(bytes - 1)) % bytes;
        runs.push((last as u8, w.min(rows - n) as u32));
        n += w;
    }
    runs
}

/// A block for the open kernel or beside it: its records' density about each line, `m` and the strips about the caps or anywhere
fn dense(g: &mut Rnd, n: usize) -> Vec<(u8, u32)> {
    let cap = (n * 27 / 100).min(256_000);
    let density = g.one_of(&[14, 17, 40, 60, 99, 101, 110, 130, 148, 151, 170, 190, 209, 211, 300]);
    let m = match g.below(6) {
        0 => cap - 2 + g.below(5),
        1 => n * (28 + g.below(20)) / 100,
        2 => n * (20 + g.below(6)) / 100,
        3 => n * 9 / 10,
        _ => n * (1 + g.below(27)) / 100,
    }
    .clamp(1, n - 17);
    let records = (n * density / 1000).max(3);
    let most = ((n - m) / 17).max(1);
    let strips = match g.below(3) {
        0 => 16_384 - 2 + g.below(5),
        1 => 8_000 + g.below(9_000),
        _ => 1 + g.below(most),
    }
    .clamp(1, most);
    let thin = records.saturating_sub(strips).clamp(m.div_ceil(16), m);
    let bytes = g.one_of(&[2, 3, 90, 255, 256]);
    let runs = column(g, n, m, thin, strips, bytes);
    if g.below(4) != 0 {
        transform(&runs)
    } else {
        runs
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (to, seed, count) = (&a[1], a[2].parse::<u64>().unwrap(), a[3].parse::<usize>().unwrap());
    std::fs::create_dir_all(to).unwrap();
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15 ^ seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
    for i in 0..count {
        let mut file = Vec::new();
        for _ in 0..1 + g.below(7) {
            let level = if g.below(2) == 0 { 9 } else { 1 + g.below(9) };
            let most = level * 100_000;
            let n = match g.below(6) {
                0 | 1 => most,
                2 => most / 2 + g.below(most / 2),
                3 => 1 + g.below(most),
                4 => 20 + g.below(most / 10),
                _ => g.one_of(&[65_535, 65_536, 65_537]),
            };
            // (one in thirty is refused at its very end)
            let n = if g.below(30) == 0 { most + 1 + g.below(9) } else { n };
            let runs = match g.below(10) {
                k @ 0..=4 => any(&mut g, n, k),
                _ => dense(&mut g, n),
            };
            let (mut block, _) = made_blocks::file(level as u32, &runs, g.below(n) as u32);
            match g.below(40) {
                0 => block[12] ^= 1,
                1 => block.truncate(block.len() / 2 + g.below(block.len() / 2)),
                2 => block.truncate(block.len() - 11),
                _ => {}
            }
            file.extend(block);
        }
        std::fs::write(format!("{to}/order-{seed}-{i}.bz2"), file).unwrap();
    }
}
