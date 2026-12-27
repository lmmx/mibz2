//! usage: check fill FILE BLOCKS EVERY | fill made CASES SEED | fill edges | fill seams CASES SEED | fill most
//!        check admit FILE BLOCKS EVERY | admit made CASES SEED | admit seams CASES SEED
//!        check fours FILE BLOCKS EVERY | fours made CASES SEED
//!
//! `fill`: this fill against the shipped one, bit for bit; `seams` and `most` against a table written one entry at a time. `admit`: the count
//! and the bound against the shipped scan, for `seams` against one written again here too. `fours`: the list against the shipped scan
//! and its scalar loop.
use cfe_ordinary::{admit, fours, rows};
use mibz2::cfe::{cap, find_runs, find_runs_from, scans, within_cap, Records, Syms};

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

/// The table one entry at a time, with nothing of the decoder's
fn plain_table(r: &[u16]) -> (Vec<u32>, [u32; 256]) {
    let mut next = [0u32; 256];
    for &x in r {
        next[usize::from(x >> 8)] += u32::from(x & 255);
    }
    let mut sum = 0;
    for x in &mut next {
        (*x, sum) = (sum, sum + *x);
    }
    let first = next;
    let mut t = Vec::with_capacity(sum as usize);
    for &x in r {
        let c = usize::from(x >> 8);
        for _ in 0..x & 255 {
            t.push(next[c] << 8 | c as u32);
            next[c] += 1;
        }
    }
    (t, first)
}

fn against_plain(r: &[u16], what: &str) {
    let (t, next) = plain_table(r);
    // (what the vector held before must not matter)
    let mut out = vec![7; 3];
    // SAFETY: records of 1 to 127 rows with their own sums; the CPU has AVX2
    unsafe { rows::fill(r, t.len() as u32, next, &mut out) };
    assert!(out == t, "{what} differs");
}

/// Records that steer where the turns of a tile end: `tiles` full tiles, each flushed at a row chosen here, with the record over the middle
/// starting at a distance chosen here, then a last tile of any size
fn seams(g: &mut Rnd) -> Vec<u16> {
    let full = rows::ROWS as u64;
    let bytes = [1, 2, 3, 256][g.below(4) as usize];
    let mut r: Vec<u16> = Vec::new();
    let mut at = 0;
    for _ in 0..1 + g.below(3) {
        // the last turn starts below `full` and takes `over` rows
        let start = if g.below(3) == 0 { full - 1 } else { full - 1 - g.below(128) };
        let over = [8, 8 * 127, 8 + g.below(8 * 127 - 7), 8 * 127 - 1][g.below(4) as usize].max(full - start);
        let half = ((start + over) & !31) / 2;
        let middle = half - [1, 127, 126, 8, 7, 9, 1 + g.below(127)][g.below(7) as usize];
        let mut w: Vec<u64> = Vec::new();
        let mut left = middle - at;
        while left > 0 {
            let most = [127, 4, 40][g.below(3) as usize];
            w.push((1 + g.below(most)).min(left));
            left -= w[w.len() - 1];
        }
        w.push((start - middle).min(127));
        let mut left = start - middle - w[w.len() - 1];
        // so many records that the turn ends at `start`
        let mut more = left.div_ceil(100);
        while more < left && !(r.len() + w.len() + more as usize).is_multiple_of(8) {
            more += 1;
        }
        for k in (0..more).rev() {
            w.push(if k == 0 { left } else { (left - k).min(100) });
            left -= w[w.len() - 1];
        }
        let mut left = over;
        for k in (0..8).rev() {
            let least = left.saturating_sub(k * 127).max(1);
            w.push(least + g.below((left - k).min(127) - least + 1));
            left -= w[w.len() - 1];
        }
        for w in w {
            r.push((255 - g.below(bytes) as u16) << 8 | w as u16);
            at += w;
            if at >= full && r.len().is_multiple_of(8) {
                at &= 31;
            }
        }
    }
    for _ in 0..g.below(24) {
        r.push((255 - g.below(bytes) as u16) << 8 | (1 + g.below(127)) as u16);
    }
    r
}

/// Open's scan written again from its description: maximal runs, then their sums. The totals of rows and strips.
fn totals(r: &[u16], p: u32) -> (u32, usize) {
    let mut runs: Vec<(u16, u32)> = Vec::new();
    for &x in r {
        match runs.last_mut() {
            Some(y) if y.0 == x >> 8 => y.1 += u32::from(x & 255),
            _ => runs.push((x >> 8, u32::from(x & 255))),
        }
    }
    let (mut at, mut m, mut strips) = (0, 0, 0);
    for (_, w) in runs {
        if w <= 16 {
            m += w;
        } else if (at..at + w).contains(&p) {
            m += 1;
            strips += usize::from(p > at) + usize::from(p + 1 < at + w);
        } else {
            strips += 1;
        }
        at += w;
    }
    (m, strips)
}

/// RLE1's runs three ways
#[derive(Default)]
struct Fours {
    list: Vec<(u32, u8, u8)>,
    blocks: usize,
    runs: usize,
    bad: usize,
}

impl Fours {
    fn one(&mut self, v: &[u8], what: &str) {
        let (mut shipped, mut scalar) = (Vec::new(), Vec::new());
        let ends = (find_runs(v, &mut shipped), find_runs_from(v, &mut scalar, 0));
        self.list.clear();
        // SAFETY: the CPU has AVX2, BMI1 and POPCNT
        let from = unsafe { fours::find(v, &mut self.list) };
        assert!(from + 70 > v.len(), "{what}: left too much");
        let end = find_runs_from(v, &mut self.list, from);
        // (what was found before an unfinished run is read too)
        assert!((end, end) == ends && self.list == shipped && shipped == scalar, "{what} differs");
        self.blocks += 1;
        self.runs += scalar.len();
        self.bad += usize::from(!end);
    }
}

/// The inverted block, by the table and one step at a time
fn inverted(r: &mut Records, p: u32) -> Vec<u8> {
    let mut v = vec![0; r.n];
    let t = r.fill();
    let mut at = p as usize;
    for x in v.iter_mut().rev() {
        *x = t[at] as u8;
        at = (t[at] >> 8) as usize;
    }
    v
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
        ("fill", "seams") => {
            let mut g = seed(3);
            for case in 0..n(2) {
                against_plain(&seams(&mut g), &format!("case {case}"));
            }
            #[cfg(feature = "checked")]
            rows::SEEN.with_borrow(|s| {
                let of = |f: fn(&(usize, usize, usize)) -> usize| {
                    let v: std::collections::BTreeSet<usize> = s.iter().map(f).collect();
                    format!("{} values from {} to {}", v.len(), v.first().unwrap(), v.last().unwrap())
                };
                println!("rows of a full tile: {}; left over: {}; middle to the record before it: {}", of(|x| x.0), of(|x| x.1), of(|x| x.2));
            });
            println!("{} cases the same", n(2));
            return;
        }
        ("fill", "most") => {
            for size in [900_000, 900_001, (1 << 20) - 1] {
                for (bytes, w) in [(1, 127), (2, 127), (256, 127), (256, 1), (3, 5), (256, 12)] {
                    let mut left: usize = size;
                    let mut r: Vec<u16> = Vec::new();
                    while left > 0 {
                        r.push((255 - (r.len() % bytes) as u16) << 8 | left.min(w) as u16);
                        left -= left.min(w);
                    }
                    against_plain(&r, &format!("{size} rows, {bytes} bytes, width {w}"));
                }
            }
            println!("the largest blocks: the same");
            return;
        }
        ("admit", "seams") => {
            // so many records that they end about a vector or a sum of 1,024, runs cut at 127 across every one of them, and both caps within one of
            // the totals
            let mut g = seed(3);
            let (mut cases, mut edge) = (0, 0);
            for case in 0..n(2) {
                let want = [case / 3 % 50, 1010 + case / 3 % 50, 2030 + case / 3 % 50][case % 3];
                let mut runs: Vec<(u8, u32)> = Vec::new();
                while cut(&runs).len() < want {
                    let mut c = g.below(3) as u8 * 127;
                    if runs.last().is_some_and(|x| x.0 == c) {
                        c = c.wrapping_add(1);
                    }
                    let w = [1 + g.below(3), 15 + g.below(4), 126 + g.below(4), 253 + g.below(4), 127 * (1 + g.below(20)) + g.below(18)];
                    runs.push((c, w[g.below(5) as usize].max(1) as u32));
                }
                let r = cut(&runs);
                let size: u32 = runs.iter().map(|x| x.1).sum();
                let places: Vec<u32> = if size < 700 { (0..size.max(1)).collect() } else { (0..60).map(|_| g.below(u64::from(size)) as u32).chain([0, size - 1]).collect() };
                for p in places {
                    let (m, strips) = totals(&r, p);
                    for (dm, ds) in (0..9).map(|k| (k / 3 - 1, k % 3 - 1)) {
                        let (cm, cs) = ((i64::from(m) + dm).max(0) as u32, (strips as i64 + ds).max(0) as usize);
                        let want = m <= cm && strips <= cs;
                        assert_eq!(want, within_cap(&r, p, cm, cs), "the two scans");
                        // SAFETY: the CPU has AVX2
                        let (count, over) = unsafe { (admit::count(&r, cm, cs), admit::surely_over(&r, cm)) };
                        assert!(count.is_none_or(|x| x == want) && !(over && want), "case {case}, row {p}, caps {cm} and {cs}");
                        cases += 1;
                        edge += usize::from(count.is_none());
                    }
                }
            }
            println!("{cases} cases, none wrong; {edge} left to the scan");
            return;
        }
        ("fours", kind) => {
            let mut f = Fours::default();
            if kind == "made" {
                let mut g = seed(3);
                for case in 0..n(2) {
                    // about nothing, one window, a few, one part of 64 windows and two; and longer ones whose runs come and go, so that the
                    // scan changes its form
                    let (few, many) = (g.below(8000), 8000 + g.below(24_000));
                    let size = [g.below(70), 60 + g.below(80), g.below(400), 3900 + g.below(200), 7900 + g.below(300), few, many][case % 7] as usize;
                    let (mut bytes, mut style) = (1 + g.below(4), g.below(3));
                    let mut v: Vec<u8> = Vec::new();
                    let mut change = if case % 7 < 5 { usize::MAX } else { g.below(6000) as usize };
                    while v.len() < size {
                        if v.len() >= change {
                            (bytes, style) = (1 + g.below(4), g.below(4));
                            change = v.len() + 1 + g.below(6000) as usize;
                        }
                        // hardly any run, for as long as this lasts: stretches that the shipped form of the scan is for, some of them just up to
                        // a place where a part of 64 windows may end, with runs after it
                        if style == 3 {
                            v.push(v.len() as u8 | 128);
                            if g.below(600) == 0 {
                                v.extend(std::iter::repeat_n(g.below(4) as u8, 4 + g.below(12) as usize));
                            }
                            let part = v.len() % (64 * 62);
                            if part > 64 * 62 - 40 && g.below(12) == 0 {
                                change = 0;
                            }
                            continue;
                        }
                        let c = g.below(bytes) as u8;
                        let k = match style {
                            0 => [1, 3, 4, 5, 9, 1 + g.below(12)][g.below(6) as usize],
                            1 => 1 + g.below(200),
                            _ => 1,
                        };
                        v.extend(std::iter::repeat_n(c, k as usize));
                    }
                    v.truncate(size);
                    // in a third of them the block ends in four equal bytes and no count
                    if case % 3 == 0 && size > 4 {
                        v[size - 4..].fill(9);
                        v[size - 5] = 8;
                    }
                    f.one(&v.into_boxed_slice(), &format!("case {case}"));
                }
            } else {
                let mut r = Records::default();
                blocks(kind, &a[2], n(3), |i, s| {
                    r.front(&s).unwrap();
                    f.one(&inverted(&mut r, s.orig_ptr()), &format!("block {i}"));
                });
            }
            println!("{:?}: {} the same, {} runs, {} of them ending in an unfinished one", &a[1..], f.blocks, f.runs, f.bad);
            return;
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
