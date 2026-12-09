//! Streaming RLE1 + CRC32 consumer for forward-emitting inverse-BWT kernels.
//!
//! Calls `mibz2::rle::unrle` and `mibz2::crc::update_with` on L1d-hot chunks,
//! preserving exact cross-chunk bzip2 RLE1 run state (including 4-byte identical
//! runs crossing arbitrary chunk boundaries and truncated trailing runs).

#![forbid(unsafe_code)]

use mibz2::{crc, rle, Kernels};

/// Incremental bzip2 RLE1 expander + CRC32 accumulator consuming forward chunks.
pub struct RleCrcStream {
    prev: u8,
    run: u8,
    expect_count: bool,
    crc: u32,
    tmp: Vec<u8>,
    kernels: Kernels,
}

impl RleCrcStream {
    pub fn new(kernels: Kernels) -> Self {
        Self {
            prev: 0,
            run: 0,
            expect_count: false,
            crc: !0,
            tmp: Vec::with_capacity(16 * 1024),
            kernels,
        }
    }

    pub fn reset(&mut self, kernels: Kernels) {
        self.prev = 0;
        self.run = 0;
        self.expect_count = false;
        self.crc = !0;
        self.tmp.clear();
        self.kernels = kernels;
    }

    /// Feed a forward chunk of RLE1-coded BWT output bytes, expanding into `out`
    /// and updating the block CRC32 while the expanded bytes are L1d-hot.
    #[inline]
    pub fn push(&mut self, mut chunk: &[u8], out: &mut Vec<u8>) {
        if chunk.is_empty() {
            return;
        }
        // Fast path: when we are in neutral state (`run == 0`) or synced at `run == 1`
        // with no pending count byte, check if we can feed a large prefix directly to
        // `mibz2::rle::unrle` (which uses AVX2) by finding a synchronizing 3-byte suffix.
        if self.run == 0 && !self.expect_count && chunk.len() >= 64 {
            if let Some(split) = find_sync_split(chunk) {
                let prefix = &chunk[..split];
                self.tmp.clear();
                rle::unrle(prefix, &mut self.tmp, self.kernels).expect("unrle prefix");
                self.crc = crc::update_with(self.crc, &self.tmp, self.kernels);
                out.extend_from_slice(&self.tmp);
                // Proven synchronizing invariant: `prefix[split-3] != prefix[split-2]`
                // and `prefix[split-2] != prefix[split-1]` guarantees after `prefix`
                // we cannot be inside a 4-byte run or expecting a count byte, and the
                // exact RLE1 state is `(prev = prefix[split - 1], run = 1, expect_count = false)`.
                self.prev = prefix[split - 1];
                self.run = 1;
                self.expect_count = false;
                chunk = &chunk[split..];
                if chunk.is_empty() {
                    return;
                }
            }
        } else if !self.expect_count && self.run == 1 && chunk.len() >= 64 {
            // If `chunk[0] != self.prev`, the RLE1 state resets cleanly at `chunk[0]`,
            // so `chunk` itself starts in the identical state as `unrle(chunk)`!
            if chunk[0] != self.prev {
                if let Some(split) = find_sync_split(chunk) {
                    let prefix = &chunk[..split];
                    self.tmp.clear();
                    rle::unrle(prefix, &mut self.tmp, self.kernels).expect("unrle prefix");
                    self.crc = crc::update_with(self.crc, &self.tmp, self.kernels);
                    out.extend_from_slice(&self.tmp);
                    self.prev = prefix[split - 1];
                    self.run = 1;
                    self.expect_count = false;
                    chunk = &chunk[split..];
                    if chunk.is_empty() {
                        return;
                    }
                }
            }
        }

        // Exact scalar state machine for short chunks / boundary tails.
        let start = out.len();
        self.push_scalar(chunk, out);
        self.crc = crc::update_with(self.crc, &out[start..], self.kernels);
    }

    #[inline]
    fn push_scalar(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        out.reserve(chunk.len());
        let mut i = 0;
        let len = chunk.len();
        while i < len {
            let b = chunk[i];
            i += 1;
            if self.expect_count {
                self.expect_count = false;
                if b > 0 {
                    let new_len = out.len() + usize::from(b);
                    out.resize(new_len, self.prev);
                }
                self.run = 0;
                continue;
            }
            out.push(b);
            if self.run > 0 && b == self.prev {
                self.run += 1;
                if self.run == 4 {
                    self.expect_count = true;
                }
            } else {
                self.prev = b;
                self.run = 1;
            }
        }
    }

    #[inline]
    pub fn finish_crc(&self) -> Result<u32, mibz2::ErrorKind> {
        if self.expect_count {
            return Err(mibz2::ErrorKind::RunUnfinished);
        }
        Ok(!self.crc)
    }
}

/// Find the largest `split <= chunk.len()` such that `chunk[split-3] != chunk[split-2]`
/// and `chunk[split-2] != chunk[split-1]` AND neither of those positions can be a count byte
/// (guaranteed if 5 consecutive trailing bytes have no 4-identical run, so checking a 6-byte
/// window with `b[p-6] != b[p-5]` etc., or more simply: scan backward for 3 distinct adjacent
/// pairs preceded by 2 non-equal bytes so `p-1` is guaranteed literal and `run == 1`).
///
/// Proof: Suppose at indices `p-5, p-4, p-3, p-2, p-1`, we have:
///   `b[p-4] != b[p-3]`, `b[p-3] != b[p-2]`, `b[p-2] != b[p-1]`.
/// Could `p-1` be a count byte? Only if `p-5, p-4, p-3, p-2` were 4 identical literals,
/// which contradicts `b[p-4] != b[p-3]`.
/// Could `p-2` be a count byte? Even if `p-2` WERE a count byte, after consuming `p-2`
/// the state is `(run = 0, expect_count = false)`, so `p-1` is a fresh literal leaving
/// `(prev = b[p-1], run = 1, expect_count = false)`!
/// Could `p-2` be a literal? Since `b[p-2] != b[p-1]`, `p-1` starts a fresh run of length 1,
/// leaving `(prev = b[p-1], run = 1, expect_count = false)`!
/// Therefore, in ALL cases, `b[p-4] != b[p-3] && b[p-3] != b[p-2] && b[p-2] != b[p-1]`
/// unconditionally synchronizes RLE1 state to `(prev = b[p-1], run = 1, expect_count = false)`!
#[inline]
fn find_sync_split(chunk: &[u8]) -> Option<usize> {
    let mut p = chunk.len();
    while p >= 4 {
        if chunk[p - 4] != chunk[p - 3]
            && chunk[p - 3] != chunk[p - 2]
            && chunk[p - 2] != chunk[p - 1]
        {
            return Some(p);
        }
        p -= 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_crc_stream_exact_across_splits_and_adversarial() {
        let kernels = Kernels::detect();
        let mut cases: Vec<Vec<u8>> = vec![
            vec![],
            vec![0],
            vec![7, 7, 7, 7],
            vec![7, 7, 7, 7, 0],
            vec![7, 7, 7, 7, 1],
            vec![7, 7, 7, 7, 255],
            vec![7, 7, 7, 7, 5, 7, 7, 7, 7, 3],
            vec![1, 2, 3, 4, 4, 4, 4, 0, 4, 4, 4, 4, 4, 5],
        ];
        // Synthetic mixed run + random streams
        let mut state = 0x1234_5678_9abc_def0u64;
        for len in [15, 64, 65, 128, 257, 1024, 4099] {
            let mut v = Vec::with_capacity(len);
            while v.len() < len {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let b = (state >> 56) as u8;
                if b & 7 == 0 && v.len() + 5 <= len {
                    let sym = (state >> 48) as u8;
                    let rep = ((state >> 40) & 7) as u8;
                    v.extend_from_slice(&[sym, sym, sym, sym, rep]);
                } else {
                    v.push(b & 15);
                }
            }
            cases.push(v);
        }

        let mut expected = Vec::new();
        let mut got = Vec::new();
        let mut stream = RleCrcStream::new(kernels);
        for case in &cases {
            expected.clear();
            let exp_res = rle::unrle(case, &mut expected, kernels);
            let exp_crc = exp_res.map(|()| crc::crc32(&expected, kernels));
            for &split in &[1usize, 2, 3, 4, 5, 7, 16, 63, 64, 65, 127, 512, 4096] {
                got.clear();
                stream.reset(kernels);
                for ch in case.chunks(split) {
                    stream.push(ch, &mut got);
                }
                let got_crc = stream.finish_crc();
                assert_eq!(
                    got_crc,
                    exp_crc,
                    "crc/err mismatch len={} split={}",
                    case.len(),
                    split
                );
                if exp_crc.is_ok() {
                    assert_eq!(got, expected, "mismatch len={} split={}", case.len(), split);
                }
            }
        }
    }
}
