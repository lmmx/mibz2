//! Guarded, zero-TLS, zero-grant worker-local RLE1 + CRC-32 page-settlement cursor.
//!
//! Derived from `#3473` (`osf-page-settlement`) and `#3489` (`osf-commit-frontier`), hardened for
//! production transfer:
//! - Borrows `&mut Vec<Run>` directly from worker `Scratch.rle_runs` (zero per-block allocation).
//! - No `thread_local!`, no global `AtomicU8`, no corpus hints/grants.
//! - `paused` guard prevents quadratic `find_runs` rescans once a run expansion reaches `safe_top`
//!   before tape evacuation; settlement resumes cleanly once evacuation clears `top` to `None`.
//! - Bounded speculative expansion (`end + (n - raw) <= 2 * n`) mirrors `rle::unrle_in_place`
//!   (`shift <= n`), cleanly returning `false` (`Retry`) on huge expansion, clamped words,
//!   off-cycle thick strips, or malformed trailing unfinished runs (`RunUnfinished`).
#![forbid(unsafe_code)]

use crate::rle::{find_runs, Run};
use crate::{crc, Kernels};

pub(crate) const TARGET: usize = 8192;

/// Worker-local 8 KiB RLE1 + CRC-32 settlement frontier.
///
/// Invariants:
/// - `out[..at]` holds final post-RLE1 bytes already folded into `crc` (bitwise inverted at finish).
/// - `at` is both the first unsettled byte and the CRC frontier; after every intermediate `settle`,
///   `*d - at <= 4` (the 4-byte RLE1 seam carry).
/// - `raw` and `dest` are the raw-BWT and post-RLE1 coordinates of the same head at the last
///   settled boundary. Therefore, for any current write position `d`, the corresponding raw BWT
///   coordinate is `raw + (d - dest)`, and the nominal post-RLE1 ceiling for the remaining
///   `n - raw` raw bytes (assuming zero net future expansion) is `dest + (n - raw)`.
pub(crate) struct Cursor<'a> {
    k: Kernels,
    found: &'a mut Vec<Run>,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
    paused: bool,
}

impl<'a> Cursor<'a> {
    #[inline]
    pub(crate) fn new(k: Kernels, found: &'a mut Vec<Run>) -> Self {
        found.clear();
        Self {
            k,
            found,
            at: 0,
            raw: 0,
            dest: 0,
            crc: !0u32,
            paused: false,
        }
    }

    #[inline(always)]
    pub(crate) fn ceiling(&self, n: usize) -> usize {
        self.dest + (n - self.raw)
    }

    #[inline(always)]
    pub(crate) fn raw_pos(&self, d: usize) -> usize {
        self.raw + (d - self.dest)
    }

    /// Attempt to settle when at least `TARGET` bytes have accumulated since `self.at`.
    /// Returns `false` if the block must fall back to exact stock replay (`Retry`).
    #[inline]
    pub(crate) fn page(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
    ) -> bool {
        if top.is_some() {
            if self.paused {
                return true;
            }
        } else {
            self.paused = false;
        }
        *d - self.at < TARGET || self.settle(out, d, top, n, false)
    }

    /// Finalize RLE1 + CRC-32 over the remaining unsettled tail and truncate `out` to the exact
    /// post-RLE1 length. Returns `Some(crc)` on clean completion, or `None` if exact stock replay
    /// is required (off-cycle thick strip where `raw != n`, clamped word, trailing `RunUnfinished`,
    /// or `2 * n` expansion cap).
    pub(crate) fn complete(&mut self, out: &mut Vec<u8>, mut d: usize, n: usize) -> Option<u32> {
        if self.raw + (d - self.dest) != n || !self.settle(out, &mut d, None, n, true) {
            return None;
        }
        out.truncate(d);
        Some(!self.crc)
    }

    #[inline(never)]
    fn settle(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
        last: bool,
    ) -> bool {
        let raw = self.raw + (*d - self.dest);
        if raw > n {
            return false;
        }
        let at = self.at;
        let data = &out[at..*d];
        if find_runs(data, self.found, self.k).is_err() && last {
            // A trailing quartet with no count byte must reach stock `unrle_in_place` so the
            // exact `ErrorKind::RunUnfinished` error is returned.
            return false;
        }
        let mut carry = if last { 0 } else { data.len().min(4) };
        if let Some(&(first, _, _)) = self.found.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in self.found.iter() {
                excess += e as isize - 1;
                shift = shift.max(excess);
            }
            let shift = shift as usize;
            let end = *d + shift;
            // If shifting could overwrite any unread tape page, pause settlement until evacuation
            // removes the live tape from `out[safe_top..n]` (avoiding quadratic `find_runs`).
            if top.is_some_and(|limit| end > limit) {
                self.paused = true;
                return true;
            }
            // Mirror `rle::unrle_in_place` (`shift > n` -> staged fallback): bound speculative
            // growth so pathological RLE1 expansion falls back cleanly to stock staged `unrle`.
            if end + (n - raw) > 2 * n {
                return false;
            }
            let first = at + first as usize;
            if shift != 0 {
                if out.len() < end {
                    out.reserve_exact(end - out.len());
                    out.resize(end, 0);
                }
                out.copy_within(first..*d, first + shift);
            }
            let (mut src, mut dst) = (first + shift, first);
            for &(j, b, c) in self.found.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    out.copy_within(src..next, dst);
                }
                dst += next - src;
                let len = c as usize + 4;
                out[dst..dst + len].fill(b);
                src = next + 5;
                dst += len;
            }
            if src != dst && src < end {
                out.copy_within(src..end, dst);
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
        }
        self.raw = raw;
        self.dest = *d;
        self.at = *d - carry;
        self.crc = crc::update_with(self.crc, &out[at..self.at], self.k);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;

    fn check(raw: &[u8], cuts: &[usize], k: Kernels) {
        let mut want = Vec::new();
        let result = crate::rle::unrle_scalar(raw, &mut want, 0);
        let mut runs = Vec::new();
        let mut c = Cursor::new(k, &mut runs);
        let mut buf = Vec::new();
        let mut start = 0;
        for &cut in cuts {
            buf.extend_from_slice(&raw[start..cut]);
            let mut d = buf.len();
            assert!(c.settle(&mut buf, &mut d, None, raw.len(), false));
            assert!(d - c.at <= 4);
            assert_eq!(&buf[c.at..d], &raw[cut - (d - c.at)..cut]);
            assert!(want.starts_with(&buf[..c.at]));
            buf.truncate(d);
            start = cut;
        }
        buf.extend_from_slice(&raw[start..]);
        let d = buf.len();
        let got = c.complete(&mut buf, d, raw.len());
        match (&result, got) {
            (Ok(()), Some(sum)) => {
                assert_eq!(buf, want);
                assert_eq!(sum, crc::crc32(&want, Kernels::scalar()));
            }
            (Err(ErrorKind::RunUnfinished), None) => {}
            _ => panic!("parse mismatch {raw:?} at {cuts:?}: want={result:?} got={got:?}"),
        }
    }

    #[test]
    fn all_binary_seams() {
        for k in [Kernels::scalar(), Kernels::detect()] {
            for n in 0..=13 {
                for i in 0..1usize << n {
                    let s: Vec<u8> = (0..n).map(|j| ((i >> j) & 1) as u8).collect();
                    for cut in 0..=n {
                        check(&s, &[cut], k);
                    }
                    check(&s, &(0..=n).collect::<Vec<_>>(), k);
                }
            }
        }
    }

    #[test]
    fn growth_at_page_tail() {
        let k = Kernels::detect();
        let original: Vec<u8> = (0..17_000).map(|i| (i % 3 + 40) as u8).collect();
        for i in TARGET - 40..TARGET + 40 {
            for e in [0, 1, 2, 6, 193, 255] {
                let mut raw = original.clone();
                raw[i..i + 10].copy_from_slice(&[6, 6, 6, 6, e, 6, 6, 6, 6, 0]);
                check(&raw, &[TARGET, TARGET + 1, TARGET + 5, 2 * TARGET], k);
            }
        }
    }

    #[test]
    fn safe_top_pause_resume_and_retry() {
        let k = Kernels::detect();
        let mut runs = Vec::new();
        let mut c = Cursor::new(k, &mut runs);
        let mut raw = vec![1, 1, 1, 1, 5, 6, 7, 8, 9, 10];
        let mut d = 10;
        let original = raw.clone();
        // Expansion wants end = 14 > safe_top = 10 -> pauses without modifying buffer.
        assert!(c.settle(&mut raw, &mut d, Some(10), 10, false));
        assert!(c.paused);
        assert_eq!((c.at, d), (0, 10));
        assert_eq!(raw, original);
        // Subsequent `page` while `top.is_some()` skips rescanning.
        assert!(c.page(&mut raw, &mut d, Some(10), 10));
        assert_eq!((c.at, d), (0, 10));
        // Completion (`top = None`) settles cleanly.
        let sum = c.complete(&mut raw, d, 10).expect("complete after pause");
        assert_eq!(raw, [1, 1, 1, 1, 1, 1, 1, 1, 1, 6, 7, 8, 9, 10]);
        assert_eq!(sum, crc::crc32(&raw, Kernels::scalar()));

        // Expansion cap (`> 2 * n`) and length mismatch both return `None` (Retry).
        for n in [4, 5, 10] {
            let mut runs = Vec::new();
            let mut c = Cursor::new(k, &mut runs);
            assert_eq!(c.complete(&mut vec![3, 3, 3, 3, 255], 5, n), None);
        }
    }
}
