//! The list's scan against the shipped one and its scalar loop: the same runs, the same error, and
//! a buffer for the runs that grows to the same size.
use super::*;
use crate::closed_pages::{closed, Rnd};
use crate::rle::{find_runs, find_runs_avx2, find_runs_scalar};
use crate::Kernels;

fn on() -> Option<Kernels> {
    let k = Kernels::detect();
    (k.avx2 && std::is_x86_feature_detected!("popcnt")).then_some(k)
}

struct Both {
    k: Kernels,
    listed: Vec<Run>,
    shipped: Vec<Run>,
    runs: usize,
    bad: usize,
}

impl Both {
    fn new(k: Kernels) -> Both {
        Both {
            k,
            listed: Vec::new(),
            shipped: Vec::new(),
            runs: 0,
            bad: 0,
        }
    }

    /// One block, its bytes right before a closed page. (Both workers' buffers have held the blocks
    /// before.)
    fn check(&mut self, v: &[u8], what: &dyn Fn() -> String) {
        let v = closed(|| v.to_vec());
        let mut scalar = Vec::new();
        let want = find_runs_scalar(&v, &mut scalar, 0);
        self.shipped.clear();
        // SAFETY: the CPU has AVX2 and BMI1 (`on`)
        assert_eq!(
            unsafe { find_runs_avx2(&v, &mut self.shipped) },
            want,
            "{}",
            what()
        );
        assert_eq!(find_runs(&v, &mut self.listed, self.k), want, "{}", what());
        // (what was found before an unfinished run is read too)
        assert!(
            self.listed == scalar && self.shipped == scalar,
            "{}",
            what()
        );
        assert_eq!(
            self.listed.capacity(),
            self.shipped.capacity(),
            "{}",
            what()
        );
        // and with the runs right before a closed page as well, in as much room as there are runs,
        // and from none
        let from = closed(|| {
            let (mut exact, mut none) = (Vec::with_capacity(scalar.len()), Vec::new());
            // SAFETY: the CPU has AVX2, BMI1 and POPCNT (`on`), and the bytes are few
            let from = unsafe { (find(&v, &mut exact), find(&v, &mut none)) };
            assert!(
                exact == none && exact[..] == scalar[..exact.len()],
                "{}",
                what()
            );
            assert_eq!(exact.capacity(), scalar.len(), "{}", what());
            from
        });
        assert!(
            from.0 == from.1 && from.0 + 70 > v.len(),
            "{}: {from:?}",
            what()
        );
        self.runs += scalar.len();
        self.bad += usize::from(want.is_err());
    }
}

/// Bytes whose runs come and go, so that the scan changes its form, about the sizes of a window, a
/// part and two, some ending in four equal bytes and no count
#[test]
fn runs_that_come_and_go() {
    let Some(k) = on() else { return };
    let mut x = Both::new(k);
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15);
    for case in 0..12_000 {
        if case % 1_000 == 0 {
            (x.listed, x.shipped) = (Vec::new(), Vec::new());
        }
        let size = match case % 7 {
            0 => g.below(70),
            1 => 60 + g.below(80),
            2 => g.below(400),
            3 => PART * WINDOW - 70 + g.below(200),
            4 => 2 * PART * WINDOW - 40 + g.below(300),
            5 => g.below(8_000),
            _ => 8_000 + g.below(24_000),
        };
        let (mut bytes, mut style) = (1 + g.below(4), g.below(3));
        let mut change = if case % 7 < 5 {
            usize::MAX
        } else {
            g.below(6_000)
        };
        let mut v: Vec<u8> = Vec::new();
        while v.len() < size {
            if v.len() >= change {
                (bytes, style) = (1 + g.below(4), g.below(5));
                change = v.len() + 1 + g.below(6_000);
            }
            match style {
                // hardly any run: stretches for the shipped form of the scan, some up to a place
                // where a part may end, with runs after it
                3 => {
                    v.push(v.len() as u8 | 128);
                    if g.below(600) == 0 {
                        v.resize(v.len() + 4 + g.below(12), g.below(4) as u8);
                    }
                    if v.len() % (PART * WINDOW) > PART * WINDOW - 40 && g.below(12) == 0 {
                        change = 0;
                    }
                }
                // runs of just four with a count and a byte of their own after them: every place is
                // a run's
                4 => v.extend([1, 1, 1, 1, 2, 3]),
                _ => {
                    let n = match style {
                        0 => [1, 3, 4, 5, 9, 1 + g.below(12)][g.below(6)],
                        1 => 1 + g.below(200),
                        _ => 1,
                    };
                    v.resize(v.len() + n, g.below(bytes) as u8);
                }
            }
        }
        v.truncate(size);
        if case % 3 == 0 && size > 4 {
            v[size - 4..].fill(9);
            v[size - 5] = 8;
        }
        x.check(&v, &|| format!("case {case}, {size} bytes"));
    }
    assert!(
        x.runs > 1_000_000 && (3_000..6_000).contains(&x.bad),
        "{} {}",
        x.runs,
        x.bad
    );
}

/// A run, or two that touch, at every place about the borders of windows and parts, behind a part
/// with many runs (the list) and behind one with none (the shipped form)
#[test]
fn a_run_at_every_border() {
    let Some(k) = on() else { return };
    let mut x = Both::new(k);
    let part = PART * WINDOW;
    for many in [true, false] {
        for at in (part - 12..part + 12)
            .chain(part + WINDOW - 8..part + WINDOW + 8)
            .chain(2 * part - 9..2 * part + 6)
        {
            for (count, two) in [(0, false), (7, false), (7, true), (1, true)] {
                let mut v: Vec<u8> = (0..part * 3 + 40).map(|i| (i % 7) as u8 | 128).collect();
                if many {
                    (0..part - 12).step_by(12).for_each(|i| v[i..i + 4].fill(1));
                }
                v[at..at + 4].fill(7);
                v[at + 4] = count;
                if two {
                    v[at + 5..at + 9].fill(7);
                    v[at + 9] = 7;
                }
                x.check(&v, &|| {
                    format!("many {many}, a run at {at}, count {count}, two {two}")
                });
            }
        }
    }
}

/// One byte, over and over, for more than two parts: every place of the second is the first of four
/// equal bytes, so the list is as long as it can be, and the last stores lie past its places
#[test]
fn a_part_with_a_run_at_every_place() {
    let Some(k) = on() else { return };
    let mut t = Both::new(k);
    for more in [4, 70, PART * WINDOW, PART * WINDOW + 200] {
        let n = 2 * PART * WINDOW + more;
        t.check(&vec![0; n], &|| format!("{n} zeros"));
        t.check(&vec![200; n], &|| format!("{n} bytes 200"));
    }
    // (no run's last byte is missing where the length is a multiple of five, or one to three more)
    assert!(t.runs > 0 && t.bad > 0, "{} {}", t.runs, t.bad);
}
