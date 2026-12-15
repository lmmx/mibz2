//! One worker, one owned block. All uncommitted bytes remain private.
//! Every short or clamped cycle requests a fresh inversion from the records.
#![forbid(unsafe_code)]
use crate::{
    crc,
    rle::{find_runs, Run},
    Kernels,
};

const TARGET: usize = 8192;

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
    // Two coordinates for the last spelling boundary. The next raw
    // position at d is raw + (d - dest), even after a net deletion.
    raw: usize,
    dest: usize,
    // Bytes below at have their final value, bytes below fed have also
    // contributed to the CRC. fed <= at <= dest.
    at: usize,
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

    #[inline]
    pub(super) fn active(&self) -> bool {
        matches!(self.status, Status::Armed(_))
    }

    pub(super) fn ceiling(&self, n: usize) -> usize {
        self.dest + (n - self.raw)
    }

    #[cold]
    pub(super) fn retry(&mut self) -> bool {
        self.status = Status::Rebuild;
        // Do not ask the caller to retry the stock walk. Its links can
        // already contain evacuated codes.
        true
    }

    #[inline]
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
        // All complete tokens preceding a dangling quartet have been
        // recorded, including a token whose count looks like a letter.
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
                // Leave the whole region raw until the remaining tape has
                // evacuated. No coordinate, byte or register changed.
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
        // The CRC is linear in consumed order. Leave a partial cache line
        // (and several complete ones) for the next call. Never feed a
        // possible token start into the register.
        let end = if last { self.at } else { self.at & !16383 };
        if end > self.fed {
            self.reg = crc::update_with(self.reg, &out[self.fed..end], k);
            self.fed = end;
        }
        true
    }
}
