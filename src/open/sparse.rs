// Admission below one record in 64 rows (`OpenCells::cap`, `Cap::SPARSE`): a block whose column
// is a few long runs, as repeated text leaves it. The open kernel's table is then a few words
// where `Segmented` writes four bytes a row. Most such blocks are eliminated in a handful of
// steps, but two nodes can take turns to shave a narrow width off each other, which costs a step
// and a rule each time and so can cost about a step a row (the `r/n < 1/64` pathology,
// `docs/notebook/2026-11-30-explore-post-lanes-crossover`). The steps depend on the strips'
// widths and places alone, so this module takes them on the widths, without words, rules or
// allocation, and refuses a block past a budget before the kernel has touched it.

use super::{each_run, starts, LIMIT};

/// The most strips, and retained rows, of a block admitted below one record in 64 rows
pub(super) const MOST: usize = 64;
/// The fewest rows of such a block: below it `Segmented`'s table is within a core's own cache, and
/// the open kernel's fixed cost of a microsecond or two is not repaid
pub(super) const LEAST: usize = 65_536;
/// One step for this many rows is the most a block may take: an eliminated step costs the kernel
/// about ten of `Segmented`'s rows, so a block of `LEAST` rows at the budget pays a few percent
const ROWS_PER_STEP: u32 = 256;
/// The sentinel, the strips, and the gaps beside them on the two sides
const NODES: usize = 1 + MOST + 2 * (MOST + 1);

/// The two circular lists of `endpoint.rs`'s elimination, through node 0
struct Widths {
    prev: [[u8; NODES]; 2],
    next: [[u8; NODES]; 2],
    width: [u32; NODES],
    nodes: usize,
}

impl Widths {
    fn node(&mut self, width: u32) -> usize {
        let id = self.nodes;
        self.width[id] = width;
        self.nodes += 1;
        id
    }

    fn insert(&mut self, at: usize, id: usize, side: usize) {
        let next = self.next[side][at];
        self.prev[side][id] = at as u8;
        self.next[side][id] = next;
        self.next[side][at] = id as u8;
        self.prev[side][usize::from(next)] = id as u8;
    }

    fn cut(&mut self, id: usize, side: usize) {
        let (p, n) = (self.prev[side][id], self.next[side][id]);
        self.next[side][usize::from(p)] = n;
        self.prev[side][usize::from(n)] = p;
    }

    fn tail(&self, side: usize) -> usize {
        usize::from(self.prev[side][0])
    }
}

/// Whether the block's strips and retained rows are within `MOST`, and its elimination within
/// one step for `ROWS_PER_STEP` rows. `records` tile the `n` rows; `p` is the walk's row.
pub(super) fn admits(records: &[u16], n: u32, p: u32) -> bool {
    steps(records, n, p, n / ROWS_PER_STEP).is_some()
}

/// The elimination's steps as the kernel takes them, or `None` past `budget` or `MOST`. Where the
/// kernel contracts a spiral of `q` steps, it counts as the rules of a power by squaring and the
/// join after it, two a bit of `q` and one.
fn steps(records: &[u16], n: u32, p: u32, budget: u32) -> Option<u32> {
    // strips in column order: (from, rows of the byte before it, width, byte)
    let mut strips = [(0u32, 0u32, 0u32, 0u8); MOST];
    let (mut ns, mut m, mut fits) = (0usize, 0u32, true);
    let mut rows = [0u32; 256];
    each_run(records, p, LIMIT, |byte, from, width, thin| {
        let before = rows[usize::from(byte)];
        rows[usize::from(byte)] += width;
        if thin {
            m += width;
        } else if ns < MOST {
            strips[ns] = (from, before, width, byte);
            ns += 1;
        } else {
            fits = false;
        }
    });
    if !fits || m as usize > MOST || rows.iter().sum::<u32>() != n {
        return None;
    }
    let first = starts(rows);
    let mut image = [(0u32, 0usize); MOST];
    let mut w = Widths {
        prev: [[0; NODES]; 2],
        next: [[0; NODES]; 2],
        width: [0; NODES],
        nodes: 1,
    };
    for (i, &(_, before, width, byte)) in strips[..ns].iter().enumerate() {
        image[i] = (first[usize::from(byte)] + before, w.node(width));
    }
    // each side: the other side's gaps, then this side's strips and gaps in order
    let mut gaps = [[0usize; MOST + 1]; 2];
    let mut count = [0usize; 2];
    let mut order = [[0usize; 2 * MOST + 1]; 2];
    let mut len = [0usize; 2];
    for side in 0..2 {
        if side == 1 {
            image[..ns].sort_unstable();
        }
        let mut x = 0;
        for i in 0..=ns {
            let (at, id) = match i {
                i if i == ns => (n, 0),
                i if side == 0 => (strips[i].0, i + 1),
                i => image[i],
            };
            if x < at {
                let gap = w.node(at - x);
                gaps[side][count[side]] = gap;
                count[side] += 1;
                order[side][len[side]] = gap;
                len[side] += 1;
            }
            if i < ns {
                order[side][len[side]] = id;
                len[side] += 1;
                x = at + w.width[id];
            }
        }
    }
    for side in 0..2 {
        let other = 1 - side;
        for &id in gaps[other][..count[other]]
            .iter()
            .chain(&order[side][..len[side]])
        {
            w.insert(w.tail(side), id, side);
        }
    }
    let widest = w.width[1..w.nodes].iter().copied().max().unwrap_or(0);
    let contracts = widest > super::endpoint::CERTIFIED_WIDTH;
    let (mut left, mut taken) = (n, 0u32);
    while left != 0 {
        if taken > budget {
            return None;
        }
        let (x, y) = (w.tail(0), w.tail(1));
        let (a, b) = (w.width[x], w.width[y]);
        let least = a.min(b);
        assert!(least > 0 && least <= left);
        if x == y {
            w.cut(x, 0);
            w.cut(x, 1);
            left -= least;
            taken += 1;
            continue;
        }
        // a spiral: the lists stay as they are while the wider of the two stays the wider
        let spiral = if a > b && usize::from(w.prev[1][y]) == x {
            (a - 1) / b
        } else if a < b && usize::from(w.prev[0][x]) == y {
            (b - 1) / a
        } else {
            0
        };
        if spiral >= 2 {
            w.width[if a > b { x } else { y }] -= spiral * least;
            left -= spiral * least;
            taken = taken.saturating_add(if contracts {
                2 * spiral.ilog2() + 3
            } else {
                spiral
            });
            continue;
        }
        left -= least;
        taken += 1;
        if a <= b {
            w.cut(x, 0);
            w.insert(y, x, 0);
            if a == b {
                w.cut(y, 0);
                w.cut(y, 1);
            } else {
                w.width[y] = b - a;
            }
        } else {
            w.cut(y, 1);
            w.insert(x, y, 1);
            w.width[x] = a - b;
        }
    }
    Some(taken)
}

#[cfg(test)]
mod tests {
    use super::super::b5::{plain, Lcg};
    use super::super::*;
    use super::*;
    use crate::bwt::{InverseBwt, Segmented};

    trait Pick {
        fn pick(&mut self, n: usize) -> usize;
    }
    impl Pick for Lcg {
        fn pick(&mut self, n: usize) -> usize {
            self.below(n as u32) as usize
        }
    }

    /// The column and primary row of a text's rotations, sorted
    fn bwt(text: &[u8]) -> (Vec<u8>, u32) {
        let n = text.len();
        let mut rank: Vec<u32> = text.iter().map(|&b| u32::from(b)).collect();
        let mut rows: Vec<u32> = (0..n as u32).collect();
        let mut step = 1;
        // (prefix doubling; equal rotations keep their order of place)
        rows.sort_by_key(|&i| rank[i as usize]);
        while step < n {
            let key = |i: u32| (rank[i as usize], rank[(i as usize + step) % n]);
            rows.sort_by_key(|&i| key(i));
            let mut next = vec![0; n];
            for w in 1..n {
                next[rows[w] as usize] =
                    next[rows[w - 1] as usize] + u32::from(key(rows[w]) != key(rows[w - 1]));
            }
            rank = next;
            step *= 2;
        }
        let p = rows.iter().position(|&i| i == 0).unwrap();
        let l = rows
            .iter()
            .map(|&i| text[(i as usize + n - 1) % n])
            .collect();
        (l, p as u32)
    }

    /// Repeated words, alternations, near-repeats and Fibonacci words
    fn shape(r: &mut Lcg, n: usize) -> Vec<u8> {
        let word = |r: &mut Lcg| -> Vec<u8> {
            let len = [1, 1, 2, 2, 3, 4, 5, 7, 8, 16, 31][r.pick(11)];
            let letters = [1, 2, 2, 3, 26][r.pick(5)];
            (0..len).map(|_| b'a' + r.pick(letters) as u8).collect()
        };
        let (a, b) = (word(r), word(r));
        let mut s = Vec::new();
        match r.pick(5) {
            0 => s = a,
            1 => {
                for _ in 0..1 + r.pick(4) {
                    s.extend(a.repeat(1 + r.pick(n / 4)));
                    s.extend(b.repeat(1 + r.pick(n / 4)));
                }
            }
            2 => {
                let (mut x, mut y) = (a, b);
                while y.len() < n {
                    let z = [&y[..], &x].concat();
                    (x, y) = (y, z);
                }
                s = y;
            }
            3 => {
                s = a.repeat(1 + r.pick(n / 8));
                s.extend(b);
            }
            _ => {
                let from = r.pick(200);
                for i in 0..1 + r.pick(20) {
                    s.extend(a.repeat(from + i + 1));
                    s.extend(&b);
                }
            }
        }
        s.iter().copied().cycle().take(n).collect()
    }

    /// Where no spiral is contracted the count is the kernel's own, step for step, on sorted
    /// rotations and on columns that are no text's; and the block decodes as the plain inverse
    #[test]
    fn steps_are_the_kernels() {
        let mut r = Lcg(20270101);
        let mut k = Kernel::default();
        let (mut out, mut counted, mut most) = (Vec::new(), 0, 0);
        for round in 0..if cfg!(miri) { 4 } else { 600 } {
            let n = 65 + r.pick(if cfg!(miri) { 200 } else { 6000 });
            let (l, p) = if round % 3 != 0 {
                bwt(&shape(&mut r, n))
            } else {
                let mut l = Vec::new();
                while l.len() < n {
                    let c = b'a' + r.pick(3) as u8;
                    l.resize((l.len() + 17 + r.pick(n)).min(n), c);
                }
                let p = r.pick(n) as u32;
                (l, p)
            };
            let runs = crate::runs::Runs::of_column(&l);
            let Some(steps) = steps(runs.records(), n as u32, p, u32::MAX) else {
                continue;
            };
            let got = k.run::<true, true>(runs.records(), n, p, LIMIT, &mut out);
            assert_eq!(out, plain(&l, p), "n {n}, row {p}");
            assert_eq!(steps as usize, got.steps, "n {n}, row {p}");
            (counted, most) = (counted + 1, most.max(steps));
        }
        assert!(
            cfg!(miri) || counted > 300 && most > 1000,
            "{counted}, {most}"
        );
    }

    /// Above the certified width, where the kernel contracts: no more rules than counted, and the
    /// route takes a repeated word and leaves one that alternates for too long to `Segmented`
    #[test]
    #[cfg_attr(miri, ignore = "large blocks")]
    fn wide_blocks_keep_to_the_budget() {
        let mut r = Lcg(7);
        let mut k = Kernel::default();
        let (mut out, mut taken, mut left) = (Vec::new(), 0, 0);
        for _ in 0..60 {
            let n = 70_000 + r.pick(60_000);
            let (l, p) = bwt(&shape(&mut r, n));
            let runs = crate::runs::Runs::of_column(&l);
            let recs = runs.records();
            if recs.len() * 64 >= n {
                continue;
            }
            let want = plain(&l, p);
            if let Some(steps) = steps(recs, n as u32, p, u32::MAX) {
                let got = k.run::<true, true>(recs, n, p, LIMIT, &mut out);
                assert_eq!(out, want);
                // (the redesigned elimination may write out both short operands of a join)
                let most = if cfg!(feature = "a6b-endpoint-redesign") {
                    3
                } else {
                    1
                };
                assert!(
                    got.rules <= most * steps as usize,
                    "{} rules, {steps} steps",
                    got.rules
                );
            }
            let mut open = OpenCells::default();
            let mut fallback = Segmented::default();
            let k = Kernels::detect();
            let mut a = Vec::new();
            assert!(open.invert_runs(&runs, n, p, &mut a, k));
            assert_eq!(a, want);
            assert!(fallback.invert_runs(&runs, n, p, &mut a, k));
            assert_eq!(a, want);
            assert_eq!(open.opened == 1, admits(recs, n as u32, p));
            (taken, left) = (taken + open.opened, left + open.capped);
        }
        assert!(taken > 10 && left > 0, "{taken} taken, {left} left");
    }
}
