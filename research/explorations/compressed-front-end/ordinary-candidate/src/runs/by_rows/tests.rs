//! The fill by rows against the shipped fill, and against a table written an entry at a time.
use super::*;
use crate::bwt::TVector;
use crate::closed_pages::{closed, Rnd};
use crate::runs::Runs;
use crate::Kernels;

fn on() -> bool {
    Kernels::detect().avx2
}

/// The table one entry at a time, and where each byte's rows begin
fn plain(r: &[u16]) -> (Vec<u32>, [u32; 256]) {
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

/// `fill` of these records, they and the table each right before a closed page; and after it in a
/// table that has held another block
fn check(r: &[u16], what: &dyn Fn() -> String) {
    let (t, next) = plain(r);
    let n = t.len() as u32;
    let (mut out, cap) = closed(|| {
        let r = r.to_vec();
        let mut out = Vec::new();
        // SAFETY: records of 1 to 127 rows with their own sums, fewer than `MOST`; the CPU has AVX2
        // (`on`)
        unsafe { fill(&r, n, next, &mut out) };
        let cap = out.capacity();
        (out, cap)
    });
    assert!(out == t, "{}", what());
    assert_eq!(cap, t.len() + 8, "{}", what());
    let last = out.as_ptr();
    // SAFETY: as above
    unsafe { fill(r, n, next, &mut out) };
    assert!(out == t && out.as_ptr() == last, "{}", what());
}

/// Every number of rows up to a tile and more, and about the next ones, in runs of one width
#[test]
fn every_number_of_rows() {
    if !on() {
        return;
    }
    for w in [1, 2, 7, 8, 9, 16, 31, 64, 126, 127] {
        for bytes in [1usize, 3] {
            for rows in (1..2_700)
                .step_by(if w == 7 { 1 } else { 13 })
                .chain(4_090..4_110)
                .chain(5_100..5_140)
                .chain(6_100..6_110)
            {
                let mut v: Vec<u16> = Vec::new();
                let mut left = rows;
                while left > 0 {
                    v.push(((v.len() % bytes) as u16 * 100 + 55) << 8 | w.min(left));
                    left -= w.min(left);
                }
                check(&v, &|| format!("{rows} rows of width {w}, {bytes} bytes"));
            }
        }
    }
}

/// Records that steer where the turns of a tile end: full tiles, each passed over at a row chosen
/// here, with the record over the middle starting at a distance chosen here, then a last tile of
/// any size
fn seams(g: &mut Rnd) -> Vec<u16> {
    let bytes = g.one_of(&[1, 2, 3, 256]);
    let mut r: Vec<u16> = Vec::new();
    let mut at = 0;
    for _ in 0..1 + g.below(3) {
        // the last turn starts below `ROWS` and takes `over` rows
        let start = ROWS - 1 - if g.below(3) == 0 { 0 } else { g.below(128) };
        let any = TURN + g.below(TURN * CAP - 7);
        let over = g
            .one_of(&[TURN, TURN * CAP, any, TURN * CAP - 1])
            .max(ROWS - start);
        let half = ((start + over) / STEP * STEP) / 2;
        let any = 1 + g.below(CAP);
        let middle = half - g.one_of(&[1, 127, 126, 8, 7, 9, any]);
        let mut w: Vec<usize> = Vec::new();
        let mut left = middle - at;
        while left > 0 {
            let most = g.one_of(&[127, 4, 40]);
            w.push((1 + g.below(most)).min(left));
            left -= w[w.len() - 1];
        }
        w.push((start - middle).min(CAP));
        let mut left = start - middle - w[w.len() - 1];
        // so many records that the turn ends at `start`
        let mut more = left.div_ceil(100);
        while more < left && (r.len() + w.len() + more) % TURN != 0 {
            more += 1;
        }
        for k in (0..more).rev() {
            w.push(if k == 0 { left } else { (left - k).min(100) });
            left -= w[w.len() - 1];
        }
        let mut left = over;
        for k in (0..TURN).rev() {
            let least = left.saturating_sub(k * CAP).max(1);
            w.push(least + g.below((left - k).min(CAP) - least + 1));
            left -= w[w.len() - 1];
        }
        for w in w {
            r.push((255 - g.below(bytes) as u16) << 8 | w as u16);
            at += w;
            if at >= ROWS && r.len() % TURN == 0 {
                at %= STEP;
            }
        }
    }
    for _ in 0..g.below(24) {
        r.push((255 - g.below(bytes) as u16) << 8 | (1 + g.below(CAP)) as u16);
    }
    r
}

#[test]
fn every_way_that_a_tile_ends() {
    if !on() {
        return;
    }
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15);
    for case in 0..6_000 {
        check(&seams(&mut g), &|| format!("case {case}"));
    }
}

/// Any alphabet and any widths, as `runs::fill` calls it, on both sides of each line that `takes`
/// draws: the table is the shipped fill's
#[test]
fn any_block_through_the_fills_choice() {
    let k = Kernels::detect();
    if !on() {
        return;
    }
    let mut g = Rnd(0x7f4a_9e37_79b9_7c15);
    let (mut tt, mut taken) = (TVector::default(), 0);
    let mut shipped = Vec::new();
    for case in 0..2_400 {
        let bytes = if g.below(4) == 0 {
            g.one_of(&[1, 2, 3, 255, 256])
        } else {
            1 + g.below(256)
        };
        let style = g.below(7);
        let any = g.below(30_000);
        let want = g.one_of(&[40, 700, SHORT - 1, SHORT, SHORT + 1, 5_120, any]) + 1;
        // (none of the format's has a million rows, and `fill` takes them)
        let want = match case % 200 {
            0 => 900_000,
            100 => g.one_of(&[MOST - 1, MOST, MOST + 70_000, 2 * MOST + 3]),
            _ => want,
        };
        let fixed = 1 + g.below(CAP);
        let (mut v, mut rows) = (Vec::new(), 0);
        while rows < want {
            let w = match style {
                0 => 1,
                1 => CAP,
                2 => 1 + g.below(CAP),
                3 => 1 + g.below(4),
                // about the density where `takes` turns
                4 => 1 + g.below(23),
                5 => fixed,
                _ if g.below(20) == 0 => 1 + g.below(CAP),
                _ => 1 + g.below(3),
            };
            let w = w.min(want - rows);
            v.push((255 - g.below(bytes) as u16) << 8 | w as u16);
            rows += w;
        }
        // (`fill` needs no more of a front's records than their counts; neighbours may have one
        // byte)
        let mut r = Runs {
            runs: v,
            trusted: true,
            len: rows,
            ..Runs::default()
        };
        let (t, next) = plain(&r.runs);
        r.runs
            .iter()
            .for_each(|&x| r.counts[usize::from(x >> 8)] += u32::from(x & 255));
        shipped.clear();
        // SAFETY: records of 1 to 127 rows with their own sums; the CPU has AVX2 (`on`)
        unsafe { crate::runs::fill_avx2_trusted(&r.runs, rows as u32, next, &mut shipped) };
        assert!(crate::runs::fill(&r, rows, &mut tt, k), "case {case}");
        assert!(
            tt.0 == t && shipped == t,
            "case {case}: {rows} rows of {bytes} bytes"
        );
        taken += usize::from(takes(r.runs.len(), rows));
        assert_eq!(
            takes(r.runs.len(), rows),
            (4096..1 << 20).contains(&rows) && 12 * r.runs.len() >= rows,
            "case {case}"
        );
    }
    assert!((600..2_000).contains(&taken), "{taken}");
    assert!(!takes(MOST, MOST) && takes(MOST - 1, MOST - 1));
}

/// The largest blocks there are, and the largest that `takes` lets through: entries of 28 bits
#[test]
fn the_largest_blocks() {
    if !on() {
        return;
    }
    for size in [900_000, MOST - 1] {
        for (bytes, w) in [(1, 127), (256, 127), (256, 1), (3, 5), (256, 12)] {
            let mut left = size;
            let mut r: Vec<u16> = Vec::new();
            while left > 0 {
                r.push((255 - (r.len() % bytes) as u16) << 8 | left.min(w) as u16);
                left -= left.min(w);
            }
            check(&r, &|| format!("{size} rows, {bytes} bytes, width {w}"));
        }
    }
}
