//! Exact 8-lane Z/2^64Z phase-rotated monoid for `#3102`'s `Fold` (little-endian 8-byte word sum
//! across fragmented pieces).
//!
//! Theorem:
//!   Let a block B[0..N) have N_aligned = N & !7. The reference Fold computes:
//!     Fold(B) = (sum_{k=0}^{N_aligned/8 - 1} u64::from_le_bytes(B[8k..8k+8])
//!                + sum_{t=N_aligned}^{N-1} B[t]) mod 2^64.
//!   Because multiplication by 2^(8*r) distributes over addition modulo 2^64:
//!     for any slice S placed at logical offset `pos` with phase p = pos & 7,
//!     and wholly inside [0, N_aligned), its exact contribution to Fold(B) is:
//!       sum_{r=0..7} (lanes[r] as u64).wrapping_shl(8 * ((r + p) & 7))  (mod 2^64),
//!     where lanes[r] = sum_{j == r (mod 8)} S[j].
//!   For any bytes landing in the final N % 8 <= 7 tail bytes of the block [N_aligned, N),
//!   they contribute unshifted (<< 0) instead of shifted by 8*((r+p)&7).
//!
//!   This monoid is:
//!   - Pre-placement & phase-invariant: compute `PhaseFold` ONCE per piece (or once per reused
//!     dictionary word in `Tape::pool`) BEFORE logical order is known!
//!   - Composable in O(1): `append(a, b)` rotates `b.lanes` by `a.len & 7`.
//!   - O(1) on RLE1 runs: `from_run(byte, count)` computes all 8 lanes in closed form!
//!   - Immune to `#3102`'s 163,436,346 phase-shifted bytes with ZERO seam-carry buffers and
//!     ZERO second-order output reads!

/// 36-byte pre-placement summary of a byte slice for exact phase-independent `Fold`.
/// Each lane stores the exact sum of bytes at index `j % 8 == r`.
/// Since max bzip2 block length is ~2 MiB, max lane sum <= 262_144 * 255 = 66_846_720 < 2^32.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PhaseFold {
    pub lanes: [u32; 8],
    pub len: u32,
}

impl PhaseFold {
    pub const ZERO: Self = Self {
        lanes: [0; 8],
        len: 0,
    };

    /// Compute `PhaseFold` for a byte slice (dispatches AVX2 when available and len >= 32).
    #[inline]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            if bytes.len() >= 32 && std::arch::is_x86_feature_detected!("avx2") {
                // SAFETY: runtime AVX2 check passed above.
                return unsafe { from_bytes_avx2(bytes) };
            }
        }
        from_bytes_scalar(bytes)
    }

    /// Closed-form O(1) `PhaseFold` for an RLE1 run of `count` copies of `byte`.
    #[inline]
    pub fn from_run(byte: u8, count: u8) -> Self {
        let a = byte as u32;
        let c = count as u32;
        let q = c >> 3;
        let rem = (c & 7) as usize;
        let base = a * q;
        let plus = base + a;
        let mut lanes = [base; 8];
        for lane in lanes.iter_mut().take(rem) {
            *lane = plus;
        }
        Self { lanes, len: c }
    }

    /// O(1) monoid concatenation: `self` followed by `other`.
    #[inline]
    pub fn append(&mut self, other: &Self) {
        if other.len == 0 {
            return;
        }
        let shift = (self.len & 7) as usize;
        if shift == 0 {
            for r in 0..8 {
                self.lanes[r] = self.lanes[r].wrapping_add(other.lanes[r]);
            }
        } else {
            for r in 0..8 {
                let dst = (r + shift) & 7;
                self.lanes[dst] = self.lanes[dst].wrapping_add(other.lanes[r]);
            }
        }
        self.len = self.len.wrapping_add(other.len);
    }

    /// Evaluate the exact `u64` contribution of this piece when placed at logical phase
    /// `phase = pos & 7`, assuming all bytes lie in `[0, N & !7)`.
    #[inline]
    pub fn eval_at_phase(&self, phase: usize) -> u64 {
        let p = phase & 7;
        let mut sum = 0u64;
        for r in 0..8 {
            let shift = ((r + p) & 7) * 8;
            sum = sum.wrapping_add((self.lanes[r] as u64).wrapping_shl(shift as u32));
        }
        sum
    }

    /// Evaluate a full block's `PhaseFold` assuming the final `tail_bytes` (length `N & 7`,
    /// at logical positions `[N & !7 .. N)`) are supplied separately for unshifted addition.
    ///
    /// Notice: if `self` already accumulated ALL bytes of the block `[0..N)`, then the final
    /// `k = N & 7` bytes at positions `0..k (mod 8)` were included in `lanes[0..k]`!
    /// Subtracting them from `lanes[0..k]` and adding them unshifted gives the exact `Fold(B)`!
    #[inline]
    pub fn finish_with_tail(&self, tail_bytes: &[u8]) -> u64 {
        debug_assert_eq!(tail_bytes.len(), (self.len & 7) as usize);
        let mut lanes = self.lanes;
        let mut tail_sum = 0u64;
        for (r, &b) in tail_bytes.iter().enumerate() {
            lanes[r] -= b as u32;
            tail_sum = tail_sum.wrapping_add(b as u64);
        }
        let mut sum = tail_sum;
        for (r, &v) in lanes.iter().enumerate() {
            sum = sum.wrapping_add((v as u64).wrapping_shl((r * 8) as u32));
        }
        sum
    }
}

/// Scalar reference implementation of `PhaseFold::from_bytes`.
#[inline]
pub fn from_bytes_scalar(bytes: &[u8]) -> PhaseFold {
    let mut lanes = [0u32; 8];
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        lanes[0] += c[0] as u32;
        lanes[1] += c[1] as u32;
        lanes[2] += c[2] as u32;
        lanes[3] += c[3] as u32;
        lanes[4] += c[4] as u32;
        lanes[5] += c[5] as u32;
        lanes[6] += c[6] as u32;
        lanes[7] += c[7] as u32;
    }
    for (r, &b) in chunks.remainder().iter().enumerate() {
        lanes[r] += b as u32;
    }
    PhaseFold {
        lanes,
        len: bytes.len() as u32,
    }
}

/// AVX2-vectorized `PhaseFold::from_bytes`: processes 32 bytes/iter into 8 lane sums!
///
/// Layout insight:
///   A 32-byte YMM load contains 4 consecutive 8-byte groups `[g0, g1, g2, g3]`:
///     - Low 128-bit lane: `g0 = bytes[0..8]`, `g1 = bytes[8..16]`
///     - High 128-bit lane: `g2 = bytes[16..24]`, `g3 = bytes[24..32]`
///   `_mm256_unpacklo_epi8(v, zero)` puts `g0` as 8×u16 in low128 and `g2` as 8×u16 in high128!
///   `_mm256_unpackhi_epi8(v, zero)` puts `g1` as 8×u16 in low128 and `g3` as 8×u16 in high128!
///   So summing `lo + hi` into a single `u16` accumulator `acc16` accumulates BOTH `g0+g1` (in low128)
///   and `g2+g3` (in high128) in exact lane order `0..7`!
///   Safe for up to 128 iterations (= 4 KiB: max 256 * 255 = 65280 <= 65535) before widening to u32!
///
/// # Safety
/// Caller guarantees AVX2 support.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn from_bytes_avx2(bytes: &[u8]) -> PhaseFold {
    use std::arch::x86_64::*;
    let zero = _mm256_setzero_si256();
    let mut acc32_lo = _mm256_setzero_si256(); // lanes 0..3 (low128) + lanes 0..3 (high128)
    let mut acc32_hi = _mm256_setzero_si256(); // lanes 4..7 (low128) + lanes 4..7 (high128)

    let mut ptr = bytes.as_ptr();
    let mut rem = bytes.len();

    while rem >= 32 {
        // Up to 127 iterations of 32B (4064B) without overflowing u16 (2 * 127 * 255 = 64770 <= 65535).
        let iters = (rem / 32).min(127);
        let mut acc16 = _mm256_setzero_si256();
        for _ in 0..iters {
            let v = _mm256_loadu_si256(ptr as *const __m256i);
            let lo = _mm256_unpacklo_epi8(v, zero); // low128: g0[0..8], high128: g2[0..8]
            let hi = _mm256_unpackhi_epi8(v, zero); // low128: g1[0..8], high128: g3[0..8]
            acc16 = _mm256_add_epi16(acc16, lo);
            acc16 = _mm256_add_epi16(acc16, hi);
            ptr = ptr.add(32);
        }
        rem -= iters * 32;
        // Widen u16 -> u32 into acc32_lo (lanes 0..3) and acc32_hi (lanes 4..7).
        acc32_lo = _mm256_add_epi32(acc32_lo, _mm256_unpacklo_epi16(acc16, zero));
        acc32_hi = _mm256_add_epi32(acc32_hi, _mm256_unpackhi_epi16(acc16, zero));
    }

    // Collapse high128 + low128 of acc32_lo and acc32_hi.
    let lo128 = _mm_add_epi32(
        _mm256_castsi256_si128(acc32_lo),
        _mm256_extracti128_si256(acc32_lo, 1),
    );
    let hi128 = _mm_add_epi32(
        _mm256_castsi256_si128(acc32_hi),
        _mm256_extracti128_si256(acc32_hi, 1),
    );
    let mut lanes = [0u32; 8];
    _mm_storeu_si128(lanes.as_mut_ptr() as *mut __m128i, lo128);
    _mm_storeu_si128(lanes.as_mut_ptr().add(4) as *mut __m128i, hi128);

    // Handle remaining 0..31 bytes.
    let tail_slice = std::slice::from_raw_parts(ptr, rem);
    let mut chunks = tail_slice.chunks_exact(8);
    for c in &mut chunks {
        for r in 0..8 {
            lanes[r] += c[r] as u32;
        }
    }
    for (r, &b) in chunks.remainder().iter().enumerate() {
        lanes[r] += b as u32;
    }

    PhaseFold {
        lanes,
        len: bytes.len() as u32,
    }
}

/// Evaluate the exact `Fold` of a block composed of pre-digested physical pieces `summaries[0..M]`
/// visited in logical `order`, touching ZERO output bytes except at most the final `N & 7 <= 7`
/// bytes of the block (extracted from the last piece(s) in `order`).
///
/// `get_tail_bytes(phys_idx)` returns the byte slice of physical piece `phys_idx` (ONLY called
/// for the final 1..7 bytes of the entire block, i.e., <= 7 bytes total per 500 KB block!).
pub fn compose_phase_folds<'a>(
    summaries: &[PhaseFold],
    order: &[u32],
    get_piece_bytes: impl Fn(usize) -> &'a [u8],
) -> u64 {
    let mut total_len = 0usize;
    for &idx in order {
        total_len += summaries[idx as usize].len as usize;
    }
    let aligned_end = total_len & !7;
    let tail_len = total_len - aligned_end;

    // Accumulate all pieces in O(1) per piece using ONLY their pre-placement PhaseFold!
    let mut pos = 0usize;
    let mut sum = 0u64;
    for &idx in order {
        let pf = &summaries[idx as usize];
        sum = sum.wrapping_add(pf.eval_at_phase(pos & 7));
        pos += pf.len as usize;
    }
    if tail_len == 0 {
        return sum;
    }

    // Correct the final `tail_len` (1..=7) bytes of the block:
    // They were added shifted by `8 * r` (where r = logical_pos & 7 in 0..tail_len);
    // subtract their shifted values and add them unshifted!
    let mut need = tail_len;
    let mut tail_buf = [0u8; 7];
    for &idx in order.iter().rev() {
        let bytes = get_piece_bytes(idx as usize);
        if bytes.is_empty() {
            continue;
        }
        let take = need.min(bytes.len());
        tail_buf[need - take..need].copy_from_slice(&bytes[bytes.len() - take..]);
        need -= take;
        if need == 0 {
            break;
        }
    }
    debug_assert_eq!(need, 0);
    for (r, &b) in tail_buf[..tail_len].iter().enumerate() {
        let shifted = (b as u64).wrapping_shl((r * 8) as u32);
        sum = sum.wrapping_sub(shifted).wrapping_add(b as u64);
    }
    sum
}

/// Pure-summary variant when each piece also stores its final up-to-7 bytes (`tail7: [u8; 7]`)
/// so composition touches **ZERO output memory at all** (even for the final 7 bytes!).
#[derive(Debug, Default, Clone, Copy)]
pub struct PieceFoldDigest {
    pub pf: PhaseFold,
    pub tail7: [u8; 7],
}

impl PieceFoldDigest {
    #[inline]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let pf = PhaseFold::from_bytes(bytes);
        let mut tail7 = [0u8; 7];
        let k = bytes.len().min(7);
        if k > 0 {
            tail7[7 - k..7].copy_from_slice(&bytes[bytes.len() - k..]);
        }
        Self { pf, tail7 }
    }

    /// Compose from pre-placement `PieceFoldDigest`s with ZERO output buffer reads!
    pub fn compose_zero_read(digests: &[Self], order: &[u32]) -> u64 {
        let mut pos = 0usize;
        let mut sum = 0u64;
        for &idx in order {
            let d = &digests[idx as usize];
            sum = sum.wrapping_add(d.pf.eval_at_phase(pos & 7));
            pos += d.pf.len as usize;
        }
        let tail_len = pos & 7;
        if tail_len == 0 {
            return sum;
        }
        let mut need = tail_len;
        let mut tail_buf = [0u8; 7];
        for &idx in order.iter().rev() {
            let d = &digests[idx as usize];
            let l = d.pf.len as usize;
            if l == 0 {
                continue;
            }
            let take = need.min(l);
            tail_buf[need - take..need].copy_from_slice(&d.tail7[7 - take..7]);
            need -= take;
            if need == 0 {
                break;
            }
        }
        for (r, &b) in tail_buf[..tail_len].iter().enumerate() {
            let shifted = (b as u64).wrapping_shl((r * 8) as u32);
            sum = sum.wrapping_sub(shifted).wrapping_add(b as u64);
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_fold(x: &[u8]) -> u64 {
        let mut sum = 0u64;
        for w in x.chunks(8) {
            let value = if w.len() == 8 {
                u64::from_le_bytes(w.try_into().unwrap())
            } else {
                w.iter().map(|&x| u64::from(x)).sum()
            };
            sum = sum.wrapping_add(value);
        }
        sum
    }

    #[test]
    fn avx2_matches_scalar_all_lengths() {
        let data: Vec<u8> = (0..10_000)
            .map(|i| ((i * 73 + (i >> 3) * 19 + 7) & 0xff) as u8)
            .collect();
        for len in (0..=300).chain([511, 512, 4064, 4096, 4097, 8192, 9999, 10_000]) {
            let s = from_bytes_scalar(&data[..len]);
            let f = PhaseFold::from_bytes(&data[..len]);
            assert_eq!(f, s, "len={len}");
            assert_eq!(
                f.finish_with_tail(&data[len & !7..len]),
                reference_fold(&data[..len]),
                "finish len={len}"
            );
        }
    }

    #[test]
    fn exhaustive_rle1_runs() {
        let mut buf = [0u8; 255];
        for byte in 0..=255u8 {
            buf.fill(byte);
            for count in 0..=255u8 {
                let got = PhaseFold::from_run(byte, count);
                let want = from_bytes_scalar(&buf[..count as usize]);
                assert_eq!(got, want, "byte={byte} count={count}");
            }
        }
    }

    #[test]
    fn arbitrary_fragmented_permuted_phase_folds() {
        let mut x = 0x1234_5678_9abc_def0u64;
        let mut draw = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for trial in 0..500 {
            let m = (draw() % 25) as usize + 1;
            let mut pieces = Vec::with_capacity(m);
            for _ in 0..m {
                let len = match draw() % 4 {
                    0 => 0,
                    1 => (draw() % 7) as usize + 1,
                    2 => (draw() % 64) as usize + 1,
                    _ => (draw() % 400) as usize + 1,
                };
                let mut p = vec![0u8; len];
                for b in &mut p {
                    *b = draw() as u8;
                }
                pieces.push(p);
            }
            let mut order: Vec<u32> = (0..m as u32).collect();
            for k in (1..m).rev() {
                let j = (draw() as usize) % (k + 1);
                order.swap(k, j);
            }
            let mut flat = Vec::new();
            for &idx in &order {
                flat.extend_from_slice(&pieces[idx as usize]);
            }
            let want = reference_fold(&flat);

            let summaries: Vec<PhaseFold> =
                pieces.iter().map(|p| PhaseFold::from_bytes(p)).collect();
            let got1 = compose_phase_folds(&summaries, &order, |i| &pieces[i]);
            assert_eq!(got1, want, "compose_phase_folds trial={trial}");

            let zero_read: Vec<PieceFoldDigest> = pieces
                .iter()
                .map(|p| PieceFoldDigest::from_bytes(p))
                .collect();
            let got2 = PieceFoldDigest::compose_zero_read(&zero_read, &order);
            assert_eq!(got2, want, "compose_zero_read trial={trial}");

            // Test monoid append associative check across all pieces in order.
            let mut acc = PhaseFold::ZERO;
            for &idx in &order {
                acc.append(&summaries[idx as usize]);
            }
            let got3 = acc.finish_with_tail(&flat[flat.len() & !7..]);
            assert_eq!(got3, want, "monoid append trial={trial}");
        }
    }
}
