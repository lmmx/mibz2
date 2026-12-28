//! The count against the scan that it stands for, and against that scan written again from its
//! description.
use super::*;
use crate::closed_pages::{closed, Rnd};
use crate::open::{within_cap, LIMIT as THIN};

/// Records of these runs, cut at 127 rows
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

/// The scan's totals: of maximal runs, the rows of those of at most 16 (and one for the primary
/// row's if it is longer), and the strips of the others
fn by_hand(runs: &[(u8, u32)], p: u32) -> (u32, usize) {
    let (mut at, mut m, mut strips) = (0, 0, 0);
    for &(_, w) in runs {
        if w <= THIN {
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

/// Runs without neighbours of one byte
fn push(runs: &mut Vec<(u8, u32)>, mut c: u8, w: usize) {
    if runs.last().is_some_and(|x| x.0 == c) {
        c = c.wrapping_add(1);
    }
    runs.push((c, w as u32));
}

/// Both caps within one of the totals, for primary rows inside, beside and at the ends of long
/// runs: how often the count leaves the answer to the scan
fn about_the_caps(g: &mut Rnd, runs: &[(u8, u32)], places: &[u32]) -> (usize, usize) {
    let r = cut(runs);
    let (mut cases, mut left) = (0, 0);
    let ask = closed(|| {
        let r = r.as_slice().to_vec();
        move |cap: Cap| {
            // SAFETY: the CPU has AVX2 (`tests`' callers ask)
            unsafe { count(&r, cap) }
        }
    });
    for &p in places {
        let (m, strips) = by_hand(runs, p);
        // SAFETY: as above
        assert!(
            r.is_empty() || unsafe { super::strips(&r, p) } == strips,
            "row {p}"
        );
        for (dm, ds) in (0..9).map(|k| (k / 3 - 1, k % 3 - 1)) {
            let cap = Cap {
                m: (i64::from(m) + dm).max(0) as u32,
                strips: (strips as i64 + ds).max(0) as usize,
            };
            let want = m <= cap.m && strips <= cap.strips;
            assert_eq!(within_cap(&r, p, THIN, cap), want, "the scan, row {p}");
            let got = ask(cap);
            assert!(got.map_or(true, |x| x == want), "row {p}, {cap:?}: {got:?}");
            cases += 1;
            left += usize::from(got.is_none());
        }
        // (the caps far off: always an answer)
        if g.below(4) == 0 {
            assert_eq!(
                ask(Cap {
                    m: m + 2,
                    strips: strips + 2
                }),
                Some(true)
            );
            if m > 1 {
                let strips = strips + 2;
                assert_eq!(ask(Cap { m: m - 2, strips }), Some(false));
            }
            if strips > 1 {
                let (m, strips) = (m + 2, strips - 2);
                assert_eq!(ask(Cap { m, strips }), Some(false));
            }
        }
    }
    (cases, left)
}

fn on() -> bool {
    crate::Kernels::detect().avx2
}

/// So many records that they end about a vector or a sum of 1,024, runs cut at 127 across every one
/// of them
#[test]
fn as_many_records_as_a_vector_or_a_sum_and_one_either_side() {
    if !on() {
        return;
    }
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15);
    let (mut cases, mut left) = (0, 0);
    for case in 0..900 {
        let want = [0, 1010, 2030][case % 3] + case / 3 % 50;
        let mut runs = Vec::new();
        while cut(&runs).len() < want {
            let c = g.below(3) as u8 * 127;
            let w = match g.below(5) {
                0 => 1 + g.below(3),
                1 => 15 + g.below(4),
                2 => 126 + g.below(4),
                3 => 253 + g.below(4),
                _ => 127 * (1 + g.below(20)) + g.below(18),
            };
            push(&mut runs, c, w);
        }
        let size: u32 = runs.iter().map(|x| x.1).sum();
        let places: Vec<u32> = if size < 300 {
            (0..size.max(1)).collect()
        } else {
            (0..20)
                .map(|_| g.below(size as usize) as u32)
                .chain([0, size - 1])
                .collect()
        };
        let (a, b) = about_the_caps(&mut g, &runs, &places);
        (cases, left) = (cases + a, left + b);
    }
    assert!(
        cases > 100_000 && (cases / 5..cases * 3 / 5).contains(&left),
        "{left} of {cases}"
    );
}

/// Runs of every kind, the primary row in and beside long ones and at both their ends
#[test]
fn rows_in_and_beside_long_runs() {
    if !on() {
        return;
    }
    let mut g = Rnd(0x79b9_9e37_7f4a_7c15);
    let edges = [
        1, 15, 16, 17, 126, 127, 128, 142, 143, 144, 254, 255, 270, 271,
    ];
    for _ in 0..800 {
        let (bytes, style) = (g.one_of(&[2, 3, 256]), g.below(5));
        let mut runs = Vec::new();
        for _ in 0..1 + g.below(3_000) {
            let w = match style {
                0 => 1 + g.below(40),
                1 => g.one_of(&edges),
                2 => 1 + g.below(4),
                3 => 17 + g.below(400),
                _ if g.below(30) == 0 => 1 + g.below(5_000),
                _ => 1 + g.below(20),
            };
            let c = g.below(bytes) as u8;
            push(&mut runs, c, w);
        }
        let (mut long, mut at) = (Vec::new(), 0);
        for &(_, w) in &runs {
            if w > THIN {
                long.push((at, w));
            }
            at += w;
        }
        let mut places = vec![0, at - 1, g.below(at as usize) as u32];
        for _ in 0..3.min(long.len()) {
            let (s, w) = g.one_of(&long);
            places.extend([
                s,
                s + 1,
                s + w / 2,
                s + w - 2,
                s + w - 1,
                s.saturating_sub(1),
                (s + w).min(at - 1),
            ]);
        }
        about_the_caps(&mut g, &runs, &places);
    }
}

/// Nothing but long runs, and nothing but the longest thin ones, for as many records as a block
/// may have that is asked about: each lane's sums at the most that they can be
#[test]
fn one_kind_of_run_throughout() {
    if !on() {
        return;
    }
    let mut g = Rnd(0x4f4a_9e37_79b9_7c15);
    for (records, w) in [(50_000, 17), (56_000, 16), (7_000, 127), (190_000, 1)] {
        let runs: Vec<_> = (0..records).map(|i| ((i % 3 * 127) as u8, w)).collect();
        let last = records as u32 * w - 1;
        about_the_caps(&mut g, &runs, &[0, last / 2, last]);
    }
}
