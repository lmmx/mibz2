//! Alternate consumers of a *refused* run block in the recycled worker.
//! Only the normal count and dense-cap refusals enter here. A failed Open
//! construction or settlement keeps its own clean-rebuild path.
#![forbid(unsafe_code)]

use crate::bwt::{InverseBwt, RunsInvertResult, Segmented, MIN_SEGMENTED};
use crate::runs::Runs;
use crate::{crc, rle, Kernels};

const MAX_BANDS: usize = 64;
const MAX_WORD: usize = 32;
const MAX_LITERAL: usize = 1024;

#[derive(Clone, Copy, Default)]
struct Band {
    byte: u8,
    // A maximal L run begins at dest. After stable sorting, its rows
    // occupy [start,end) in F and Ψ maps start+i to dest+i.
    dest: usize,
    start: usize,
    end: usize,
}

fn bands<'a>(recs: &[u16], n: usize, buf: &'a mut [Band; MAX_BANDS]) -> Option<&'a [Band]> {
    let (mut nr, mut rows) = (0, 0);
    for &rec in recs {
        let width = usize::from(rec & 255);
        if !(1..=127).contains(&width) || width > n - rows {
            return None;
        }
        let byte = (rec >> 8) as u8;
        if nr == 0 || buf[nr - 1].byte != byte {
            *buf.get_mut(nr)? = Band {
                byte,
                dest: rows,
                start: 0,
                end: 0,
            };
            nr += 1;
        }
        buf[nr - 1].end += width;
        rows += width;
    }
    if rows != n || nr == 0 {
        return None;
    }
    let live = &mut buf[..nr];
    live.sort_unstable_by_key(|b| (b.byte, b.dest));
    let mut start = 0;
    for b in &mut *live {
        b.start = start;
        b.end += start;
        start = b.end;
    }
    Some(live)
}

/// Emit in forward order from the primary row. At each step the byte
/// and displacement are constant throughout that step's band. The minimum
/// left/right slack of a word is therefore a certificate for *all* starts
/// shifted by any amount in [-left,right]. If the word's displacement is d,
/// copies starting at shifts d, 2d, ... are valid up to the same boundary.
/// A zero displacement closes a cycle, even for an arbitrary last column.
/// Clip to whole words and walk the suffix so the cycle need not divide n.
///
/// Bound both the search and its storage. On refusal the ordinary inversion
/// clears out and starts again from the unchanged records and primary row.
#[inline(never)]
fn try_sparse(recs: &[u16], n: usize, mut row: usize, out: &mut Vec<u8>) -> bool {
    if row >= n || n > 900_000 {
        return false;
    }
    let mut buf = [Band::default(); MAX_BANDS];
    let Some(table) = bands(recs, n, &mut buf) else {
        return false;
    };
    out.clear();
    out.reserve(n);
    let mut literals = 0;
    while out.len() < n {
        if literals == MAX_LITERAL {
            return false;
        }
        let from = out.len();
        let remaining = n - from;
        let mut letters = [0; MAX_WORD];
        let limit = MAX_WORD.min(remaining).min(MAX_LITERAL - literals);
        let (mut left, mut right) = (n, n);
        let mut x = row;
        let mut first = row;
        for (j, letter) in letters[..limit].iter_mut().enumerate() {
            let band = table[table_index(table, x)];
            *letter = band.byte;
            left = left.min(x - band.start);
            right = right.min(band.end - 1 - x);
            x = band.dest + (x - band.start);
            if j == 0 {
                first = x;
            }
            let width = j + 1;
            let d = x.abs_diff(row);
            let slack = if x > row { right } else { left };
            let extra = slack.checked_div(d).unwrap_or(n).min(remaining / width - 1);
            if extra == 0 {
                continue;
            }
            // The certificate includes the last step too, so the new
            // row lies in its L run. extra*d <= slack (or d == 0).
            row = if x > row {
                x + extra * d
            } else {
                x - extra * d
            };
            literals += width;
            out.extend_from_slice(&letters[..width]);
            let total = (1 + extra) * width;
            while out.len() - from < total {
                let done = out.len() - from;
                out.extend_from_within(from..from + done.min(total - done));
            }
            break;
        }
        if out.len() == from {
            out.push(letters[0]);
            row = first;
            literals += 1;
        }
    }
    true
}

#[inline]
fn table_index(table: &[Band], x: usize) -> usize {
    table.partition_point(|band| band.end <= x)
}

#[derive(Default)]
pub(super) struct Routing {
    pub(super) raw: Vec<u8>,
}

impl super::OpenCells {
    /// Only the recycled worker opts in. Fresh scratch, including the
    /// streaming recovery decoder's, always starts on the ordinary route.
    pub(crate) fn enable_post_mtf(&mut self) {
        self.routing.get_or_insert_with(Routing::default);
    }
}

impl Routing {
    /// Admission has already rejected these records, without starting
    /// induction. Keep sub-page blocks on the short ordinary path.
    #[inline(never)]
    pub(super) fn refused(
        &mut self,
        fallback: &mut Segmented,
        records: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<RunsInvertResult> {
        if !(4096..=900_000).contains(&n) || p as usize >= n {
            return None;
        }
        let recs = records.records();
        if 64 * recs.len() < n {
            return try_sparse(recs, n, p as usize, out).then_some(RunsInvertResult::Inverted);
        }

        // Dense refusal. Invert into reusable scratch to expand directly
        // into the borrowed output. Abandoning either operation replays the
        // original path, which also owns the block's exact error.
        if !fallback.invert_runs(records, n, p, &mut self.raw, k) {
            return None;
        }
        out.clear();
        if n < MIN_SEGMENTED
            && self.raw[..n.min(256)]
                .windows(5)
                .any(|w| w[4] >= 128 && w[0] == w[1] && w[0] == w[2] && w[0] == w[3])
        {
            // A hint only. Every five RLE1 bytes produce at most 259
            // bytes. Below MIN_SEGMENTED this plus SIMD headroom fits in
            // 4 MiB. The normal checked decoder still finds the true runs.
            out.reserve_exact(n / 5 * 259 + n % 5 + 384);
        }
        rle::unrle(&self.raw, out, k).ok()?;
        Some(RunsInvertResult::FinishedCrc(crc::crc32(out, k)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bwt::{self, TVector};
    use crate::open::{records_of, OpenCells};

    fn reference(last: &[u8], p: usize) -> Vec<u8> {
        let mut counts = [0; 256];
        for &b in last {
            counts[b as usize] += 1;
        }
        let mut tt = TVector::default();
        bwt::build(last, &counts, &mut tt);
        let mut want = Vec::new();
        bwt::walk(&tt, p as u32, &mut want);
        want
    }

    #[test]
    fn every_primary_row_in_arbitrary_columns() {
        // No validity or full-cycle assumption, including cycles that do
        // not divide the number of rows.
        let mut out = vec![17; 202];
        for (alphabet, max_n) in [(2usize, 9), (3, 6)] {
            for n in 1..=max_n {
                for mut word in 0..alphabet.pow(n as u32) {
                    let mut last = vec![0; n];
                    for b in &mut last {
                        *b = (word % alphabet) as u8;
                        word /= alphabet;
                    }
                    let recs = records_of(&last);
                    for row in 0..n {
                        assert!(try_sparse(&recs, n, row, &mut out));
                        assert_eq!(out, reference(&last, row), "{last:?} row={row}");
                    }
                }
            }
        }
    }

    #[test]
    fn translated_in_both_directions_and_capped_runs() {
        for n in [126, 127, 128, 4096, 65_535, 65_536, 899_981, 900_000] {
            let mut out = vec![7; n + 16];
            for reverse in [false, true] {
                let mut last = vec![u8::from(reverse); n];
                last[if reverse { 0 } else { n - 1 }] ^= 1;
                let recs = records_of(&last);
                for p in [0, n / 3, n - 1] {
                    assert!(try_sparse(&recs, n, p, &mut out));
                    assert_eq!(out, reference(&last, p));
                }
            }
        }
    }

    #[test]
    fn bad_shapes_refuse_and_reuse_is_clean() {
        let mut out = vec![2; 60];
        for (recs, n, p) in [
            (vec![], 1, 0),
            (vec![0], 1, 0),
            (vec![128], 128, 0),
            (vec![7], 6, 0),
            (vec![7], 8, 0),
            (vec![7], 7, 7),
            (vec![7], 900_001, 7),
        ] {
            assert!(!try_sparse(&recs, n, p, &mut out));
        }
        let last: Vec<_> = (0..65).flat_map(|i| [i; 127]).collect();
        let runs = Runs::of_column(&last);
        let mut ordinary = OpenCells::default();
        ordinary.enable_post_mtf();
        assert!(!try_sparse(runs.records(), last.len(), 0, &mut out));
        let mut found = Vec::new();
        let result = ordinary.invert_and_unrle_runs(
            &runs,
            last.len(),
            0,
            &mut out,
            &mut found,
            Kernels::detect(),
        );
        assert!(matches!(result, RunsInvertResult::Inverted));
        assert_eq!(out, reference(&last, 0));
        assert!(try_sparse(&[0x0204], 4, 0, &mut out));
        assert_eq!(out, [2; 4]);
    }

    #[test]
    fn arbitrary_long_columns_certify_or_fall_back() {
        let mut state = 61u32;
        let mut draw = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as usize
        };
        let mut out = Vec::new();
        let mut failed_after_writes = false;
        for nr in [3, 9, 17, 37, 64] {
            for _ in 0..10 {
                let mut last = Vec::new();
                for _ in 0..nr {
                    let byte = (draw() >> 20) as u8;
                    let len = 256 + draw() % 1600;
                    last.resize(last.len() + len, byte);
                }
                let row = draw() % last.len();
                let runs = Runs::of_column(&last);
                let want = reference(&last, row);
                if !try_sparse(runs.records(), last.len(), row, &mut out) {
                    failed_after_writes |= !out.is_empty();
                    let mut worker = OpenCells::default();
                    worker.enable_post_mtf();
                    let rc = worker.invert_and_unrle_runs(
                        &runs,
                        last.len(),
                        row as u32,
                        &mut out,
                        &mut Vec::new(),
                        Kernels::detect(),
                    );
                    assert!(matches!(rc, RunsInvertResult::Inverted));
                }
                assert_eq!(out, want);
            }
        }
        assert!(failed_after_writes);
    }
}
