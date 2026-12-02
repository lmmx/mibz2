#![forbid(unsafe_code)]
//! Streaming cross-slice RLE1 + incremental L1d-hot CRC32 consumer for `decoder-composition`.
//!
//! Eliminates materialising the contiguous `900 KiB` BWT output buffer (`ws.buf`) on
//! `Segmented` blocks and eliminates `open/lanes.rs`'s in-place `4 KiB` chunk permutation,
//! backward segment tail-shift, and cold L2/L3 CRC32 read on `Open` blocks.
//!
//! Exactness rests on the 3-step synchronizing suffix theorem for bzip2 RLE1:
//! if a slice `rem` starts at `run == 0` and has `p >= 3` with
//! `rem[p - 3] != rem[p - 2] && rem[p - 2] != rem[p - 1]`, then regardless of whether
//! `rem[p - 3]` had `run` in `{0 (count), 1, 2, 3, 4}`, after `rem[p - 1]` the exact RLE1
//! state is unconditionally `(prev = rem[p - 1], run = 1)` and `rem[..p]` cannot end with
//! an unfinished 4-byte run. Thus `mibz2::rle::unrle(&rem[..p], out, k)` runs at full AVX2
//! speed and CRC32 is updated immediately while `&out[start..]` is hot in L1d.

use mibz2::{crc, rle, ErrorKind, Kernels};

pub struct RleCrcStream {
    prev: u8,
    run: u8,
    crc_reg: u32,
    k: Kernels,
}

impl RleCrcStream {
    #[inline(always)]
    pub fn new(k: Kernels) -> Self {
        Self {
            prev: 0,
            run: 0,
            crc_reg: !0u32,
            k,
        }
    }

    #[inline(always)]
    fn feed_scalar(&mut self, bytes: &[u8], out: &mut Vec<u8>) {
        out.reserve(bytes.len());
        let mut prev = self.prev;
        let mut run = self.run;
        let mut i = 0usize;
        let len = bytes.len();
        while i < len {
            let b = bytes[i];
            i += 1;
            if run == 4 {
                if b > 0 {
                    out.resize(out.len() + usize::from(b), prev);
                }
                run = 0;
            } else if run == 0 {
                out.push(b);
                prev = b;
                run = 1;
            } else if b == prev {
                out.push(b);
                run += 1;
            } else {
                out.push(b);
                prev = b;
                run = 1;
            }
        }
        self.prev = prev;
        self.run = run;
    }

    /// Feed a contiguous slice of BWT-inverted bytes, appending RLE1-expanded bytes to `out`
    /// and updating CRC32 immediately while the appended bytes are L1d-hot.
    #[inline]
    pub fn push(&mut self, chunk: &[u8], out: &mut Vec<u8>) -> Result<(), ErrorKind> {
        if chunk.is_empty() {
            return Ok(());
        }
        let out_start = out.len();
        let mut i = 0usize;

        // 1. Drain any carried run state at the boundary until `self.run == 0` or chunk ends.
        while i < chunk.len() && self.run > 0 {
            let b = chunk[i];
            if self.run == 4 {
                if b > 0 {
                    out.resize(out.len() + usize::from(b), self.prev);
                }
                self.run = 0;
                i += 1;
                break;
            } else if b == self.prev {
                out.push(b);
                self.run += 1;
                i += 1;
            } else {
                // `b != self.prev` breaks the carried run before `b`, so `chunk[i..]` begins cleanly at `run == 0`.
                self.run = 0;
                break;
            }
        }

        // 2. Fast AVX2 path for `rem = &chunk[i..]` when `self.run == 0`.
        let rem = &chunk[i..];
        if !rem.is_empty() {
            debug_assert_eq!(self.run, 0);
            if rem.len() >= 16 {
                let lo = rem.len().saturating_sub(32).max(3);
                let mut split = 0usize;
                let mut p = rem.len();
                while p >= lo {
                    if rem[p - 3] != rem[p - 2] && rem[p - 2] != rem[p - 1] {
                        split = p;
                        break;
                    }
                    p -= 1;
                }
                if split >= 3 {
                    rle::unrle(&rem[..split], out, self.k)?;
                    self.prev = rem[split - 1];
                    self.run = 1;
                    if split < rem.len() {
                        self.feed_scalar(&rem[split..], out);
                    }
                } else {
                    self.feed_scalar(rem, out);
                }
            } else {
                self.feed_scalar(rem, out);
            }
        }

        if out.len() > out_start {
            self.crc_reg = crc::update_with(self.crc_reg, &out[out_start..], self.k);
        }
        Ok(())
    }

    #[inline(always)]
    pub fn finish(self) -> Result<u32, ErrorKind> {
        if self.run == 4 {
            return Err(ErrorKind::RunUnfinished);
        }
        Ok(!self.crc_reg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_all_splits(data: &[u8]) {
        let k = Kernels::detect();
        let mut want_out = Vec::new();
        let want_res = rle::unrle(data, &mut want_out, k).map(|()| crc::crc32(&want_out, k));

        for step in [1usize, 2, 3, 4, 5, 7, 15, 16, 17, 31, 32, 33, 64, 128, 4096] {
            let mut got_out = Vec::new();
            let mut st = RleCrcStream::new(k);
            let mut err = None;
            for c in data.chunks(step) {
                if let Err(e) = st.push(c, &mut got_out) {
                    err = Some(e);
                    break;
                }
            }
            let got_res = match err {
                Some(e) => Err(e),
                None => st.finish(),
            };
            assert_eq!(got_res, want_res, "status mismatch step={step} len={}", data.len());
            if want_res.is_ok() {
                assert_eq!(got_out, want_out, "bytes mismatch step={step} len={}", data.len());
            }
        }
    }

    #[test]
    fn rle_crc_stream_adversarial_and_random() {
        let cases: &[&[u8]] = &[
            b"",
            b"a",
            b"aa",
            b"aaa",
            b"aaaa",
            b"aaaa\x00",
            b"aaaa\x05",
            b"aaaaa",
            b"aaaaaa",
            b"aaaaaaa",
            b"aaaaaaaa",
            b"aaaaaaaaa",
            b"baaaa",
            b"baaaa\x00",
            b"baaaaa",
            b"baaaaaa\x03xyz",
            b"abcdefghijklmnoaaaa",
            b"abcdefghijklmnoaaaa\x00pqrstuvwxyz",
            b"abcdefghijklmnoaaaaaaaaa\x02bcdefg",
            &[b'A'; 100],
            &[b'A'; 101],
            &[b'A'; 104],
            &[b'A'; 105],
        ];
        for c in cases {
            verify_all_splits(c);
        }

        // Deterministic pseudo-random fuzz with dense runs
        let mut x = 0x1234_5678_9abc_def0u64;
        for case_idx in 0..200 {
            let len = (case_idx * 37) % 500 + 1;
            let alpha = match case_idx % 4 {
                0 => 2u8,
                1 => 4,
                2 => 16,
                _ => 255,
            };
            let mut buf = Vec::with_capacity(len);
            for _ in 0..len {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                buf.push((x as u8) % alpha);
            }
            verify_all_splits(&buf);
        }
    }
}
