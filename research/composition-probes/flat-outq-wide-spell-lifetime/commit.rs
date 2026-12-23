//! Worker-local 8 KiB earned OSF page settlement cursor (`#![forbid(unsafe_code)]`).
//!
//! Adapted from the grant-free port of #3473 (`osf-page-settlement`, i9 DEVELOP-PAID
//! 0.9742x [0.9667, 0.9818]) in #3489 (`osf-commit-frontier`, commit `ae2a8732`),
//! extended with `page_front` so zero-copy `split_at_mut(safe_top)` spelling settles
//! freshly written L1/L2-hot bytes directly inside `front` without copying pages out
//! of `out` or mutating `out`'s length while the live tape sits at `safe_top..`.
//!
//! Every short marked cycle, growth-bound breach, or terminal RLE1 parse error requests
//! a fresh inversion from retained `Runs` on the disabled path (`Status::Rebuild`).
#![forbid(unsafe_code)]

use crate::{
    crc,
    rle::{find_runs, Run},
    Kernels,
};

pub(super) const TARGET: usize = 8192;

#[derive(Default)]
pub(super) enum Status {
    #[default]
    Raw,
    Armed(Kernels),
    Done(u32),
    Rebuild,
}

pub(super) struct Cursor {
    pub(super) status: Status,
    pub(super) found: Vec<Run>,
    /// Raw pre-RLE1 bytes accounted for up to `dest`.
    raw: usize,
    /// Post-settlement destination offset corresponding to `raw`.
    dest: usize,
    /// Bytes below `at` have their final post-RLE1 value; `fed <= at <= dest`.
    at: usize,
    /// Bytes below `fed` have already been folded into `reg`.
    fed: usize,
    reg: u32,
}

impl Cursor {
    pub(super) fn new(status: Status, found: Vec<Run>) -> Self {
        Self {
            status,
            found,
            raw: 0,
            dest: 0,
            at: 0,
            fed: 0,
            reg: !0,
        }
    }

    #[inline(always)]
    pub(super) fn active(&self) -> bool {
        matches!(self.status, Status::Armed(_))
    }

    #[inline(always)]
    pub(super) fn ceiling(&self, n: usize) -> usize {
        self.dest + (n - self.raw)
    }

    #[cold]
    pub(super) fn retry(&mut self) -> bool {
        self.status = Status::Rebuild;
        // Return `true` so `invert_runs` does not attempt stock walk on clobbered `edges`.
        true
    }

    /// Settle directly inside the `front` half of `out.split_at_mut(safe_top)`.
    /// Postpones unchanged if any positive RLE1 excursion would cross `front.len()`.
    #[inline(always)]
    pub(super) fn page_front(
        &mut self,
        front: &mut [u8],
        d: &mut usize,
        n: usize,
    ) -> bool {
        !self.active() || *d - self.at < TARGET || self.settle_slice(front, d, n)
    }

    /// Settle inside `out: &mut Vec<u8>` (used during post-evacuation spelling and stock port).
    #[inline(always)]
    pub(super) fn page(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
    ) -> bool {
        !self.active() || *d - self.at < TARGET || self.settle(out, d, top, n, false)
    }

    pub(super) fn finish(&mut self, mut d: usize, n: usize, out: &mut Vec<u8>) -> bool {
        if !self.active() {
            return super::out_tail_tour::finish(d, n, out);
        }
        if self.raw + (d - self.dest) != n || !self.settle(out, &mut d, None, n, true) {
            return self.retry();
        }
        debug_assert_eq!(self.fed, d);
        out.truncate(d);
        self.status = Status::Done(!self.reg);
        true
    }

    #[inline(never)]
    fn settle_slice(&mut self, buf: &mut [u8], d: &mut usize, n: usize) -> bool {
        let Status::Armed(k) = self.status else {
            unreachable!()
        };
        let raw = self.raw + (*d - self.dest);
        if raw > n {
            return false;
        }
        let at = self.at;
        let runs = &mut self.found;
        let _ = find_runs(&buf[at..*d], runs, k);
        let mut carry = (*d - at).min(4);
        if let Some(&(first, _, _)) = runs.first() {
            let (mut drift, mut height) = (0isize, 0isize);
            for &(_, _, x) in runs.iter() {
                drift += x as isize - 1;
                height = height.max(drift);
            }
            let h = height as usize;
            let end = *d + h;
            if end > buf.len() {
                // Would touch the live tape at `safe_top..`: postpone whole group unchanged.
                return true;
            }
            if end + (n - raw) > 2 * n {
                return false;
            }
            let first = at + first as usize;
            if h != 0 {
                buf.copy_within(first..*d, first + h);
            }
            let (mut src, mut dst) = (first + h, first);
            for &(j, b, x) in runs.iter() {
                let next = at + h + j as usize;
                if src != dst && src < next {
                    buf.copy_within(src..next, dst);
                }
                dst += next - src;
                let len = x as usize + 4;
                buf[dst..dst + len].fill(b);
                src = next + 5;
                dst += len;
            }
            if src != dst && src < end {
                buf.copy_within(src..end, dst);
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
        }
        self.raw = raw;
        self.dest = *d;
        self.at = *d - carry;
        if self.at > self.fed {
            self.reg = crc::update_with(self.reg, &buf[self.fed..self.at], k);
            self.fed = self.at;
        }
        true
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
        let Status::Armed(k) = self.status else {
            unreachable!()
        };
        let raw = self.raw + (*d - self.dest);
        if raw > n {
            return false;
        }
        let at = self.at;
        let runs = &mut self.found;
        if find_runs(&out[at..*d], runs, k).is_err() && last {
            return false;
        }
        let mut carry = if last { 0 } else { (*d - at).min(4) };
        if let Some(&(first, _, _)) = runs.first() {
            let (mut drift, mut height) = (0isize, 0isize);
            for &(_, _, x) in runs.iter() {
                drift += x as isize - 1;
                height = height.max(drift);
            }
            let h = height as usize;
            let end = *d + h;
            if top.is_some_and(|limit| end > limit) {
                return true;
            }
            if end + (n - raw) > 2 * n {
                return false;
            }
            if out.len() < end {
                out.reserve_exact(end - out.len());
                out.resize(end, 0);
            }
            let first = at + first as usize;
            if h != 0 {
                out.copy_within(first..*d, first + h);
            }
            let (mut src, mut dst) = (first + h, first);
            for &(j, b, x) in runs.iter() {
                let next = at + h + j as usize;
                if src != dst && src < next {
                    out.copy_within(src..next, dst);
                }
                dst += next - src;
                let len = x as usize + 4;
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
        if self.at > self.fed {
            self.reg = crc::update_with(self.reg, &out[self.fed..self.at], k);
            self.fed = self.at;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;

    fn check_seams(raw: &[u8], cuts: &[usize], k: Kernels, use_front: bool) {
        let mut want = vec![];
        let result = crate::rle::unrle_scalar(raw, &mut want, 0);
        let mut c = Cursor::new(Status::Armed(k), Vec::new());
        let mut buf = Vec::new();
        let mut start = 0;
        for &cut in cuts {
            buf.extend_from_slice(&raw[start..cut]);
            let mut d = buf.len();
            if use_front {
                let cap_limit = d + 1024;
                buf.resize(cap_limit, 0);
                assert!(c.settle_slice(&mut buf[..cap_limit], &mut d, raw.len()));
                buf.truncate(d);
            } else {
                assert!(c.settle(&mut buf, &mut d, None, raw.len(), false));
                buf.truncate(d);
            }
            assert!(d - c.at <= 4);
            assert_eq!(&buf[c.at..d], &raw[cut - (d - c.at)..cut]);
            assert!(want.starts_with(&buf[..c.at]));
            assert!(c.fed <= c.at);
            assert_eq!(c.reg, !crc::crc32(&buf[..c.fed], Kernels::scalar()));
            start = cut;
        }
        buf.extend_from_slice(&raw[start..]);
        let d = buf.len();
        assert!(c.finish(d, raw.len(), &mut buf));
        match (result, c.status) {
            (Ok(()), Status::Done(sum)) => {
                assert_eq!(buf, want);
                assert_eq!(sum, crc::crc32(&want, Kernels::scalar()));
            }
            (Err(ErrorKind::RunUnfinished), Status::Rebuild) => {}
            _ => panic!("parse mismatch {raw:?} at {cuts:?}"),
        }
    }

    #[test]
    fn all_binary_seams_both_paths() {
        for k in [Kernels::scalar(), Kernels::detect()] {
            for n in 0..=13 {
                for i in 0..1usize << n {
                    let s: Vec<u8> = (0..n).map(|j| ((i >> j) & 1) as u8).collect();
                    for cut in 0..=n {
                        check_seams(&s, &[cut], k, false);
                        check_seams(&s, &[cut], k, true);
                    }
                    check_seams(&s, &(0..=n).collect::<Vec<_>>(), k, true);
                }
            }
        }
    }

    #[test]
    fn front_limit_postpones_cleanly() {
        let k = Kernels::detect();
        // Quartet + count 200 expands by +199 bytes; keep final length <= 2*n while
        // giving a tight front limit so settle_slice postpones unchanged and finish completes.
        let mut raw: Vec<u8> = (0..300).map(|i| (i % 3 + 40) as u8).collect();
        raw.extend_from_slice(&[7, 7, 7, 7, 200]);
        raw.extend_from_slice(b"tail");
        let mut buf = raw.clone();
        buf.resize(raw.len() + 10, 0); // limit too small for +199 expansion
        let mut d = raw.len();
        let mut c = Cursor::new(Status::Armed(k), Vec::new());
        assert!(c.settle_slice(&mut buf, &mut d, raw.len()));
        assert_eq!(d, raw.len());
        assert_eq!(c.at, 0);
        assert_eq!(c.fed, 0);
        buf.truncate(d);
        assert!(c.finish(d, raw.len(), &mut buf));
        let mut want = Vec::new();
        crate::rle::unrle_scalar(&raw, &mut want, 0).unwrap();
        match c.status {
            Status::Done(sum) => {
                assert_eq!(buf, want);
                assert_eq!(sum, crc::crc32(&want, Kernels::scalar()));
            }
            _ => panic!("expected Done after postponed front settlement"),
        }
    }
}
