//! The answer handed on: a block goes the way that it goes when each step asks for itself and makes
//! its own first pass, as the decoder did before, with the same bytes; and the worker's memory goes
//! that way too.
use super::*;
use crate::bwt::RunsInvertResult;
use crate::closed_pages::{counted, Rnd};
use crate::rle::{self, Run};

/// The answer as it was found before, without the count: a scan of the records, or none where the
/// kernel's first pass was to find out
fn alone(runs: &Runs, n: usize, p: u32) -> Asked<'_, false> {
    let records = runs.records();
    let answer = match OpenCells::cap(records.len(), n, p) {
        None => Answer::No,
        Some(cap)
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(records.len(), n)
                && !within_cap(records, p, LIMIT, cap) =>
        {
            Answer::Over
        }
        Some(cap) => Answer::Perhaps(cap),
    };
    Asked { runs, n, p, answer }
}

/// What a worker keeps of the open kernel, and what the calls write
#[derive(Default)]
struct Worker {
    cells: OpenCells,
    rle: Vec<u8>,
    pre: Vec<u8>,
    runs: Vec<Run>,
    program: Option<Box<Program>>,
    /// bytes held now, and the most ever
    held: isize,
    peak: isize,
}

#[derive(PartialEq, Debug, Clone, Copy)]
enum Way {
    Program,
    Settled,
    Inverted,
    Again,
}

impl Worker {
    /// `Decoder::plan` from the front on. `once`: with one answer for all, as there; or each step
    /// asks
    fn block(&mut self, r: &Runs, n: usize, p: u32, k: Kernels, once: bool) -> (Way, Vec<u8>) {
        let ((way, len), held, peak) = counted(|| self.steps(r, n, p, k, once));
        self.peak = self.peak.max(self.held + peak);
        self.held += held;
        let mut out = vec![0; len];
        if way == Way::Program {
            let program = self.program.as_ref().unwrap();
            program.finish(&self.pre, &mut out, k).unwrap();
        } else if way == Way::Settled {
            out.copy_from_slice(&self.pre);
        } else {
            assert!(rle::Expand::new(&self.pre, &self.runs).fill_next(&mut out));
        }
        (way, out)
    }

    fn steps(&mut self, r: &Runs, n: usize, p: u32, k: Kernels, once: bool) -> (Way, usize) {
        let ask = || {
            if once {
                OpenCells::ask(r, n, p, k)
            } else {
                alone(r, n, p)
            }
        };
        let mut asked = ask();
        if let Some(program) = &mut self.program {
            program.reset();
        }
        if n >= 65_536 {
            let program = self.program.get_or_insert_with(Box::default);
            let (work, scratch) = (&mut self.rle, &mut self.pre);
            if let Some(len) = self
                .cells
                .try_program(&mut asked, work, scratch, program, k)
            {
                return (Way::Program, len);
            }
        }
        self.pre.reserve(n.saturating_sub(self.pre.len()));
        if !once {
            asked = ask();
        }
        let (pre, runs) = (&mut self.pre, &mut self.runs);
        match self.cells.invert_and_unrle_asked(&asked, pre, runs, k) {
            RunsInvertResult::FinishedCrc(_) => return (Way::Settled, self.pre.len()),
            RunsInvertResult::Inverted => {
                let len = rle::plan(&self.pre, &mut self.runs, k);
                return (Way::Inverted, len.unwrap_or(0));
            }
            RunsInvertResult::NotHandled => {}
        }
        if !once {
            asked = ask();
        }
        assert!(self.cells.invert_asked(&asked, &mut self.pre, k));
        assert_eq!(self.pre.len(), n);
        let len = rle::plan(&self.pre, &mut self.runs, k);
        (Way::Again, len.unwrap_or(0))
    }
}

/// `total` in `parts` parts of `low` to `high`
fn parts(g: &mut Rnd, total: usize, parts: usize, low: usize, high: usize) -> Vec<usize> {
    assert!((parts * low..=parts * high).contains(&total));
    let mut v = vec![low; parts];
    let mut left = total - parts * low;
    let each = (3 * left).div_ceil(parts.max(1)).max(1);
    while left > 0 {
        let i = g.below(parts);
        let more = (1 + g.below(each)).min(high - v[i]).min(left);
        v[i] += more;
        left -= more;
    }
    v
}

/// The records of a block of `n` rows that keeps `m` of them in `thin` runs, and has `strips`
/// longer runs
fn block(g: &mut Rnd, n: usize, m: usize, thin: usize, strips: usize, bytes: usize) -> Runs {
    let mut w = parts(g, m, thin, 1, LIMIT as usize);
    w.extend(parts(g, n - m, strips, LIMIT as usize + 1, n));
    for i in (1..w.len()).rev() {
        w.swap(i, g.below(i + 1));
    }
    let high = g.below(2) == 0;
    let (mut last, mut v) = (0, Vec::new());
    for mut w in w {
        last = (last + 1 + g.below(bytes - 1)) % bytes;
        let c = if high { 255 - last } else { last } as u16;
        while w > 0 {
            v.push(c << 8 | w.min(127) as u16);
            w -= w.min(127);
        }
    }
    Runs::of_front(v)
}

/// `r` with a few rows changed so that it is a transform: that every row lies on one cycle, which
/// hardly any made column's do. (Two neighbouring rows of two bytes, changed over, change their
/// links over; where they were on two cycles, that makes one of them.)
fn transform(r: &Runs) -> Runs {
    let mut l: Vec<u8> = Vec::new();
    for &x in r.records() {
        l.resize(l.len() + usize::from(x & 255), (x >> 8) as u8);
    }
    let n = l.len();
    let mut next = [0usize; 257];
    l.iter().for_each(|&c| next[usize::from(c) + 1] += 1);
    (0..256).for_each(|c| next[c + 1] += next[c]);
    let mut cycle = vec![usize::MAX; n];
    let link: Vec<usize> = l
        .iter()
        .map(|&c| {
            next[usize::from(c)] += 1;
            next[usize::from(c)] - 1
        })
        .collect();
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
            // (the rows' links went over with their bytes, and the two are on one cycle now)
        }
    }
    Runs::of_front(records_of(&l))
}

/// The transform of a dump's pages, whose records are few, and the row of its first byte
fn pages(g: &mut Rnd, n: usize) -> (Runs, u32) {
    let mut text = Vec::new();
    while text.len() < n {
        let (id, by) = (g.below(1_000_000), g.below(9_000));
        let page =
            format!("  <page>\n    <ns>0</ns>\n    <id>{id}</id>\n    <by>{by}</by>\n  </page>\n");
        // (RLE1: a run of four has its count after it)
        text.extend(page.replace("    ", "    \0").into_bytes());
    }
    text.truncate(n);
    text[n - 1] = 1;
    // the rotations' order by their first bytes, then by twice as many each time
    let mut rank: Vec<usize> = text.iter().map(|&c| usize::from(c)).collect();
    let mut rows: Vec<usize> = (0..n).collect();
    let mut by = 1;
    while by < n {
        let key = |i: usize| (rank[i], rank[(i + by) % n]);
        rows.sort_unstable_by_key(|&i| key(i));
        let mut next = vec![0; n];
        for k in 1..n {
            let more = key(rows[k]) != key(rows[k - 1]);
            next[rows[k]] = next[rows[k - 1]] + usize::from(more);
        }
        rank = next;
        by *= 2;
        if rank[rows[n - 1]] == n - 1 {
            break;
        }
    }
    let l: Vec<u8> = rows.iter().map(|&i| text[(i + n - 1) % n]).collect();
    (Runs::of_front(records_of(&l)), rank[0] as u32)
}

/// Blocks about every line that the question draws, of sizes and kinds in any order, one worker
/// with one answer a block and one that asks each time: the same way, the same bytes, and never
/// more memory
#[test]
fn one_answer_does_what_asking_each_time_does() {
    let k = Kernels::detect();
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15);
    let (mut ways, mut answers) = ([0; 4], [0; 4]);
    for order in 0..45 {
        let (mut one, mut each) = (Worker::default(), Worker::default());
        for turn in 0..8 {
            let any = 3_000 + g.below(120_000);
            let n = g.one_of(&[65_535, 65_536, any, any, any / 8, 65_537 + any]);
            let mut n = if (order + turn) % 60 == 0 { 900_000 } else { n };
            // records a row, in thousandths, about 1/64, 0.10, 0.15 and 0.21
            let density = g.one_of(&[
                14, 17, 60, 99, 101, 110, 130, 148, 151, 170, 190, 209, 211, 300,
            ]);
            let cap = Cap::dense(n);
            let m = match g.below(6) {
                0 => cap.m as usize - 2 + g.below(5),
                1 => n * (28 + g.below(20)) / 100,
                2 => n * (20 + g.below(6)) / 100,
                3 => n * 9 / 10,
                _ => n * (1 + g.below(27)) / 100,
            }
            .max(1);
            // (as many strips as leave the density to the thin runs, or as there may be)
            let records = (n * density / 1000).max(3);
            let most = ((n - m) / (LIMIT as usize + 1)).max(1);
            let mut strips = (1 + g.below(most)).min(records / 2);
            if n > 400_000 && g.below(2) == 0 {
                strips = cap.strips - 1 + g.below(3);
            }
            let thin = (records - strips).clamp(m.div_ceil(LIMIT as usize), m);
            let bytes = g.one_of(&[2, 3, 90, 256]);
            let mut r = block(&mut g, n, m, thin, strips, bytes);
            if g.below(4) != 0 {
                r = transform(&r);
            }
            let mut p = g.below(n) as u32;
            if g.below(10) == 0 {
                n = 66_000 + g.below(50_000);
                (r, p) = pages(&mut g, n);
            }
            let what = format!("order {order}, block {turn}: {n} rows, {m} kept, {strips} strips");
            let refused = !OpenCells::ask(&r, n, p, k).perhaps();
            let work = one.rle.capacity();
            let (got, want) = (one.block(&r, n, p, k, true), each.block(&r, n, p, k, false));
            assert_eq!(got.0, want.0, "{what}");
            assert!(got.1 == want.1, "{what}: the bytes");
            assert_eq!(
                (one.cells.took, one.cells.opened, one.cells.capped > 0),
                (each.cells.took, each.cells.opened, each.cells.capped > 0),
                "{what}"
            );
            assert!(one.held <= each.held, "{what}: {} {}", one.held, each.held);
            assert!(one.peak <= each.peak, "{what}: {} {}", one.peak, each.peak);
            let edges = |w: &Worker| (w.cells.open.edges.len(), w.cells.open.edges.capacity());
            assert_eq!(edges(&one), edges(&each), "{what}");
            // (what the pass that is spared would write to is not made)
            assert!(one.rle.capacity() <= each.rle.capacity(), "{what}");
            assert!(!refused || one.rle.capacity() == work, "{what}");
            assert_eq!(one.pre.capacity(), each.pre.capacity(), "{what}");
            ways[got.0 as usize] += 1;
            answers[match OpenCells::ask(&r, n, p, k).answer {
                Answer::Perhaps(_) => 0,
                Answer::No => 1,
                Answer::Over => 2,
                Answer::Stops(_) => 3,
            }] += 1;
        }
    }
    assert!(ways.iter().all(|&x| x > 5), "{ways:?}");
    assert!(answers.iter().all(|&x| x > 20), "{answers:?}");
}

/// The answer itself against the scan, on both sides of the cap, for the primary row in a long run
/// and out of it; and an answer that the first pass gave is handed on
#[test]
fn the_answer_is_the_scans() {
    let k = Kernels::detect();
    let mut g = Rnd(0x7f4a_7c15_9e37_79b9);
    let (mut yes, mut no, mut late) = (0, 0, 0);
    for case in 0..160 {
        let n = 66_000 + g.below(30_000);
        let cap = Cap::dense(n);
        let m = cap.m as usize - 2 + case % 5;
        let strips = 1 + g.below((n - m) / 17);
        for density in [120, 170] {
            let thin = (n * density / 1000 - strips.min(n / 20)).clamp(m.div_ceil(16), m);
            let r = block(&mut g, n, m, thin, strips.min(n / 20), 90);
            let records = r.records().len();
            let long = r.records().iter().position(|x| x & 255 > 16).unwrap();
            let row = |i: usize| {
                r.records()[..i]
                    .iter()
                    .map(|x| u32::from(x & 255))
                    .sum::<u32>()
            };
            for p in [row(long), row(long) + 3, g.below(n) as u32] {
                let within = within_cap(r.records(), p, LIMIT, cap);
                let mut asked = OpenCells::ask(&r, n, p, k);
                let what = format!("case {case}, row {p}, {records} records of {n}");
                match asked.answer {
                    Answer::Perhaps(_) if within => yes += 1,
                    Answer::Perhaps(_) => {
                        // the count could not say: the first pass does, and once
                        assert!(crate::cells::lazy_counts_admit(records, n), "{what}");
                        let mut w = Worker::default();
                        let mut program = Program::default();
                        let len = w.cells.try_program(
                            &mut asked,
                            &mut w.rle,
                            &mut w.pre,
                            &mut program,
                            k,
                        );
                        assert_eq!(len, None, "{what}");
                        assert!(matches!(asked.answer, Answer::Stops(0)), "{what}");
                        late += 1;
                    }
                    Answer::Over | Answer::Stops(_) => {
                        assert!(!within, "{what}");
                        no += 1;
                    }
                    Answer::No => {}
                }
            }
        }
    }
    assert!(yes > 100 && no > 100 && late > 10, "{yes} {no} {late}");
}

/// Records that nobody vouches for, a byte's runs side by side: the count, which reads such a
/// neighbour as the rest of a run that was cut, is not asked
#[test]
fn records_of_two_symbols_for_one_byte_are_scanned() {
    let k = Kernels::detect();
    let mut g = Rnd(0x9e37_79b9_7c15_7f4a);
    let (mut yes, mut no) = (0, 0);
    for case in 0..60 {
        let n = 66_000 + g.below(30_000);
        let cap = Cap::dense(n);
        let m = cap.m as usize - 4 + case % 9;
        let mut r = block(&mut g, n, m, n * 11 / 100, n / 100, 90);
        let parted = |&x: &u16| {
            let (c, w) = (x & 0xff00, x & 0xff);
            let first = if w == 127 { w } else { w / 2 };
            [c | first, c | (w - first)]
                .into_iter()
                .filter(|x| x & 0xff > 0)
        };
        let v: Vec<u16> = r.records().iter().flat_map(parted).collect();
        *r.records_mut() = v;
        let p = g.below(n) as u32;
        let within = within_cap(r.records(), p, LIMIT, cap);
        match OpenCells::ask(&r, n, p, k).answer {
            Answer::Perhaps(_) => assert!(within, "case {case}"),
            _ => assert!(!within, "case {case}"),
        }
        (yes, no) = (yes + usize::from(within), no + usize::from(!within));
    }
    assert!(yes > 10 && no > 10, "{yes} {no}");
}
