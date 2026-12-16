//! Read-only OSF settlement for a consumer which already owns a placement
//! engine. A raw block has at most 900,000 rows. Payload bytes and the live
//! page tape never move here, including on positive length excursions.
#![forbid(unsafe_code)]

use super::{crc, find_runs, Cursor, Kernels, Status};

impl Cursor {
    /// At entry [0, at) is consumed, found holds exactly its edits, logical
    /// counts their expanded prefix including literals, and reg is its CRC
    /// state. raw and dest stay zero, so the original raw ceiling stays n.
    #[inline(never)]
    pub(super) fn project(&mut self, buf: &[u8], d: usize, k: Kernels, last: bool) -> bool {
        let base = self.at;
        if find_runs(&buf[base..d], &mut self.page_runs, k).is_err() && last {
            return false;
        }
        let mut src = base;
        for &(off, byte, extra) in &self.page_runs {
            let i = base + off as usize;
            self.reg = crc::update_with(self.reg, &buf[src..i], k);
            let count = 4 + extra as usize;
            self.reg = crc::update_with(self.reg, &[byte; 259][..count], k);
            self.logical += i - src + count;
            self.found.push((i as u32, byte, extra));
            src = i + 5;
        }
        // A start strictly before d-4 has all five bytes available. If
        // d-4 lies inside a consumed record, restart just after that record.
        let end = if last {
            d
        } else {
            src.max(d.saturating_sub(4))
        };
        self.reg = crc::update_with(self.reg, &buf[src..end], k);
        self.logical += end - src;
        self.at = end;
        true
    }

    pub(super) fn finish_project(
        &mut self,
        d: usize,
        n: usize,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        self.status = if d == n && self.project(out, d, k, true) {
            Status::Ready(self.logical, !self.reg)
        } else {
            // The raw prefix is intact. Restore the ordinary repeat and
            // let the ordinary complete-block parser decide every error.
            Status::Raw
        };
        crate::open::out_tail_tour::finish(d, n, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rle;

    fn check(raw: &[u8], cuts: &[usize], k: Kernels) {
        let mut want = Vec::new();
        let oracle = rle::unrle_scalar(raw, &mut want, 0);
        let mut records = Vec::new();
        let expected = rle::plan(raw, &mut records, k);
        let mut got = raw.to_vec();
        let mut cursor = Cursor::new(Status::Project(k), vec![]);
        for &d in cuts {
            assert!(cursor.project(raw, d, k, false));
            assert!(d - cursor.at <= 4);
            assert!(cursor.logical <= want.len());
            assert_eq!(
                !cursor.reg,
                crc::crc32(&want[..cursor.logical], Kernels::scalar())
            );
            assert!(records.starts_with(&cursor.found));
        }
        // No block with n == 0 can have orig_ptr < n. Test the parser's
        // empty identity without invoking the non-empty orbit repeater.
        if raw.is_empty() {
            assert!(cursor.project(raw, 0, k, true));
            assert_eq!((cursor.logical, !cursor.reg), (0, 0));
            assert!(cursor.found.is_empty() && want.is_empty());
            return;
        }
        assert!(cursor.finish(raw.len(), raw.len(), &mut got));
        assert_eq!(got, raw);
        match (oracle, expected, cursor.status) {
            (Ok(()), Ok(n), Status::Ready(len, crc)) => {
                assert_eq!(len, n);
                assert_eq!(len, want.len());
                assert_eq!(crc, crc::crc32(&want, Kernels::scalar()));
                assert_eq!(records, cursor.found);
            }
            (
                Err(crate::ErrorKind::RunUnfinished),
                Err(crate::ErrorKind::RunUnfinished),
                Status::Raw,
            ) => {}
            _ => panic!("incorrect projection {raw:?} at {cuts:?}"),
        }
    }

    #[test]
    fn binary_seams() {
        for k in [Kernels::scalar(), Kernels::detect()] {
            for n in 0..=13 {
                for i in 0..1usize << n {
                    let raw = (0..n).map(|j| ((i >> j) & 1) as u8).collect::<Vec<_>>();
                    for cut in 0..=n {
                        check(&raw, &[cut], k);
                    }
                    check(&raw, &(0..=n).collect::<Vec<_>>(), k);
                }
            }
        }
    }

    #[test]
    fn page_front_seam_full_range_and_repeat() {
        for k in [Kernels::scalar(), Kernels::detect()] {
            let mut raw: Vec<u8> = (0..8190).map(|i| (i % 249) as u8).collect();
            for x in 0..=255 {
                raw.extend([x, x, x, x, x]);
            }
            for d in 8188..=8196 {
                check(&raw, &[d, d + 1, d + 5, d + 255], k);
            }
            check(&[255; 50], &[3, 9, 21, 44, 44], k);
            let mut cursor = Cursor::new(Status::Project(k), vec![]);
            let copy = raw.clone();
            let mut d = 8192;
            assert!(cursor.page_front(&mut raw[..d], &mut d, copy.len()));
            assert_eq!(raw, copy);
            assert_eq!(d, 8192);
            let n = d * 2;
            assert!(cursor.finish(d, n, &mut raw));
            assert!(matches!(cursor.status, Status::Raw));
            assert_eq!(raw.len(), n);
            assert_eq!(&raw[..d], &raw[d..]);
        }
    }
}
