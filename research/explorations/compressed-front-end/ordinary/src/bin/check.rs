//! usage: check fill FILE BLOCKS EVERY | fill made CASES SEED | fill edges | admit FILE BLOCKS EVERY | admit made CASES SEED
//!
//! `fill`: this fill against the shipped one, bit for bit. `admit`: the count and the bound against the shipped scan.
use cfe_ordinary::{admit, rows};
use mibz2::cfe::{cap, scans, within_cap, Records, Syms};

struct Rnd(u64);
impl Rnd {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 9) % n.max(1)
    }
}

#[derive(Default)]
struct Fill {
    r: Records,
    out: Vec<u32>,
    same: usize,
    rows: usize,
    other: usize,
}

impl Fill {
    fn one(&mut self, what: &str) {
        let (n, next) = (self.r.n, self.r.next());
        // SAFETY: records of the shipped front, or made as it leaves them; the CPU has AVX2
        unsafe { rows::fill(self.r.records(), n as u32, next, &mut self.out) };
        self.rows += n;
        if self.r.fill() == &self.out[..] {
            self.same += 1;
        } else {
            self.other += 1;
            println!("{what} differs");
        }
    }
}

fn blocks(file: &str, list: &str, every: usize, mut f: impl FnMut(u64, Syms)) {
    let d = std::fs::read(file).unwrap();
    for l in std::fs::read_to_string(list).unwrap().lines().step_by(every) {
        let x: Vec<u64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
        f(x[0], Syms::read(&d, x[2], x[1] as u32).unwrap());
    }
}

/// Records of runs of the widths and bytes given
fn cut(runs: &[(u8, u32)]) -> Vec<u16> {
    let mut v = Vec::new();
    for &(c, mut w) in runs {
        while w > 0 {
            v.push(u16::from(c) << 8 | w.min(127) as u16);
            w -= w.min(127);
        }
    }
    v
}

#[derive(Default, Debug)]
struct Asked {
    cases: usize,
    refused: usize,
    /// left to the scan by the count
    edge: usize,
    /// refusals that the bound settles
    bound: usize,
    wrong: usize,
}

impl Asked {
    fn one(&mut self, r: &[u16], p: u32, m: u32, strips: usize) {
        let scan = within_cap(r, p, m, strips);
        // SAFETY: the CPU has AVX2
        let (count, over) = unsafe { (admit::count(r, m, strips), admit::surely_over(r, m)) };
        self.cases += 1;
        self.refused += usize::from(!scan);
        self.edge += usize::from(count.is_none());
        self.bound += usize::from(over);
        self.wrong += usize::from(count.is_some_and(|x| x != scan) || over && scan);
    }

    /// Both caps within two of the block's own totals, with the primary row inside, beside and at the ends of long runs
    fn edges(&mut self, r: &[u16], g: &mut Rnd) {
        // maximal runs
        let mut runs: Vec<(u32, u32)> = Vec::new();
        let (mut at, mut last) = (0u32, None);
        for &x in r {
            if last == Some(x >> 8) {
                runs.last_mut().unwrap().1 += u32::from(x & 255);
            } else {
                runs.push((at, u32::from(x & 255)));
            }
            last = Some(x >> 8);
            at += u32::from(x & 255);
        }
        let long: Vec<(u32, u32)> = runs.iter().copied().filter(|x| x.1 > 16).collect();
        let mut rows = vec![0, at - 1, g.below(u64::from(at)) as u32];
        for _ in 0..3 {
            if let Some(&(s, w)) = long.get(g.below(long.len() as u64) as usize) {
                rows.extend([s, s + w / 2, s + w - 1, s.saturating_sub(1), s + w, s + 1, s + w - 2]);
            }
        }
        for p in rows {
            let (mut m, mut strips) = (0i64, 0i64);
            for &(s, w) in &runs {
                if w <= 16 {
                    m += i64::from(w);
                } else if p < s || p >= s + w {
                    strips += 1;
                } else {
                    m += 1;
                    strips += i64::from(p > s) + i64::from(p + 1 < s + w);
                }
            }
            for dm in -2..=2 {
                for ds in -2..=2 {
                    self.one(r, p, (m + dm).max(0) as u32, (strips + ds).max(0) as usize);
                }
                self.one(r, p, (m + dm).max(0) as u32, 16_384);
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |k: usize| a[k].parse::<usize>().unwrap();
    let seed = |k: usize| Rnd(0x9E37_79B9_7F4A_7C15 ^ n(k) as u64);
    let mut f = Fill::default();
    match (a[0].as_str(), a[1].as_str()) {
        ("fill", "made") => {
            let mut g = seed(3);
            for case in 0..n(2) {
                let bytes = 1 + if g.below(4) == 0 { [0, 1, 2, 254, 255][g.below(5) as usize] } else { g.below(256) };
                let style = g.below(7);
                let want = [40, 700, 2048, 5000, 30_000][g.below(5) as usize] + g.below(70);
                let want = if case % 200 == 0 { 900_000 } else { want } as usize;
                let (mut v, mut rows) = (Vec::new(), 0);
                let fixed = 1 + g.below(127);
                while rows < want {
                    let w = match style {
                        0 => 1,
                        1 => 127,
                        2 => 1 + g.below(127),
                        3 => 1 + g.below(4),
                        4 => 1 + g.below(12),
                        5 => fixed,
                        _ => {
                            if g.below(20) == 0 {
                                1 + g.below(127)
                            } else {
                                1 + g.below(3)
                            }
                        }
                    };
                    let w = (w as usize).min(want - rows);
                    v.push((255 - g.below(bytes) as u16) << 8 | w as u16);
                    rows += w;
                }
                f.r.made(&v);
                f.one(&format!("case {case}"));
            }
        }
        ("fill", "edges") => {
            // every number of rows up to three tiles and a bit, in runs of one width, of one byte and of three
            for w in [1usize, 2, 7, 8, 9, 16, 31, 64, 126, 127] {
                for bytes in [1usize, 3] {
                    let mut v: Vec<u16> = Vec::new();
                    for rows in (1..2300).chain(4000..4200).chain(6100..6200) {
                        v.clear();
                        let mut left = rows;
                        while left > 0 {
                            v.push(((v.len() % bytes) as u16 * 100 + 55) << 8 | w.min(left) as u16);
                            left -= w.min(left);
                        }
                        f.r.made(&v);
                        f.one(&format!("{rows} rows of width {w}, {bytes} bytes"));
                    }
                }
            }
        }
        ("fill", file) => blocks(file, &a[2], n(3), |i, s| {
            f.r.front(&s).unwrap();
            f.one(&format!("block {i}"));
        }),
        ("admit", kind) => {
            let (mut real, mut band, mut made) = (Asked::default(), Asked::default(), Asked::default());
            let mut g = Rnd(0x9E37_79B9_7F4A_7C15);
            if kind == "made" {
                g = seed(3);
                for _ in 0..n(2) {
                    let bytes = [2u64, 3, 256][g.below(3) as usize];
                    let style = g.below(5);
                    let mut runs: Vec<(u8, u32)> = Vec::new();
                    for _ in 0..1 + g.below(3000) {
                        let mut c = g.below(bytes) as u8;
                        if runs.last().is_some_and(|x| x.0 == c) {
                            c = c.wrapping_add(1);
                        }
                        let w = match style {
                            0 => 1 + g.below(40),
                            // about the cut at 127 and its multiples, and about 16
                            1 => [1, 15, 16, 17, 126, 127, 128, 142, 143, 144, 254, 255, 270, 271][g.below(14) as usize],
                            2 => 1 + g.below(4),
                            3 => 17 + g.below(400),
                            _ if g.below(30) == 0 => 1 + g.below(5000),
                            _ => 1 + g.below(20),
                        };
                        runs.push((c, w as u32));
                    }
                    made.edges(&cut(&runs), &mut g);
                }
            } else {
                let mut r = Records::default();
                blocks(kind, &a[2], n(3), |_, s| {
                    r.front(&s).unwrap();
                    let (v, p) = (r.records(), s.orig_ptr());
                    // (both caps as they are for a block in the band, whatever its density)
                    let (m, strips) = cap(v.len(), r.n, p).filter(|c| c.0 != u32::MAX).unwrap_or((256_000.min((r.n as u64 * 27 / 100) as u32), 16_384));
                    real.one(v, p, m, strips);
                    if Records::takes(&s) && scans(v.len(), r.n, p) {
                        band.one(v, p, m, strips);
                    }
                    made.edges(v, &mut g);
                });
            }
            println!("{:?}\n blocks {real:?}\n of them scanned today {band:?}\n at the edges {made:?}", &a[1..]);
            assert_eq!(real.wrong + band.wrong + made.wrong, 0);
            return;
        }
        _ => panic!(),
    }
    println!("{:?} same {} rows {} other {}", &a[1..], f.same, f.rows, f.other);
    assert_eq!(f.other, 0);
}
