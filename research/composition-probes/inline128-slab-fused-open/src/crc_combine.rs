//! Exact GF(2) CRC-32/BZIP2 (non-reflected, MSB-first, poly 0x04C11DB7) register combination.
//!
//! `mibz2::crc::update_with(s, data, k)` computes the linear affine map:
//!   `R(s, data) = (s * x^(8 * data.len()) mod P) ^ R(0, data)`
//! where `P(x) = x^32 + 0x04C11DB7`.
//!
//! Therefore, if segment 0 starts from `!0u32` (`reg_0 = R(!0, X_0)`) and every subsequent
//! segment `i > 0` starts from `0u32` (`reg_i = R(0, X_i)`), combining segment `i` of length
//! `len_i` into running register `acc` is exact:
//!   `acc = gf2_shift_bytes(acc, len_i) ^ reg_i`
//! and the final bzip2 block CRC is `!acc`.

#![forbid(unsafe_code)]

use mibz2::crc::POLY;

const fn gf2_mul_mat_vec(mat: &[u32; 32], mut v: u32) -> u32 {
    let mut sum = 0u32;
    let mut i = 0usize;
    while v != 0 {
        if (v & 1) != 0 {
            sum ^= mat[i];
        }
        v >>= 1;
        i += 1;
    }
    sum
}

const fn gf2_mul_mat_mat(a: &[u32; 32], b: &[u32; 32]) -> [u32; 32] {
    let mut out = [0u32; 32];
    let mut i = 0usize;
    while i < 32 {
        out[i] = gf2_mul_mat_vec(a, b[i]);
        i += 1;
    }
    out
}

/// Matrix for multiplying a 32-bit MSB-first CRC register by `x` mod `P(x)`.
/// Bit `i` (LSB = 0, MSB = 31) maps to `(1 << (i + 1))` for `i < 31`, and `POLY` for `i == 31`.
const fn mat_shift_1bit() -> [u32; 32] {
    let mut m = [0u32; 32];
    let mut i = 0usize;
    while i < 31 {
        m[i] = 1u32 << (i + 1);
        i += 1;
    }
    m[31] = POLY;
    m
}

/// Matrix for multiplying by `x^8` mod `P(x)` (1 zero byte).
const fn mat_shift_1byte() -> [u32; 32] {
    let m1 = mat_shift_1bit();
    let m2 = gf2_mul_mat_mat(&m1, &m1);
    let m4 = gf2_mul_mat_mat(&m2, &m2);
    gf2_mul_mat_mat(&m4, &m4)
}

/// Precomputed `POW2_BYTE_MAT[k]` = matrix for shifting by `2^k` zero bytes (`k = 0..24`,
/// covering segment lengths up to 16 MiB — well above bzip2's 900 KiB block limit and max RLE1).
const fn build_pow2_byte_mats() -> [[u32; 32]; 24] {
    let mut mats = [[0u32; 32]; 24];
    mats[0] = mat_shift_1byte();
    let mut k = 1usize;
    while k < 24 {
        mats[k] = gf2_mul_mat_mat(&mats[k - 1], &mats[k - 1]);
        k += 1;
    }
    mats
}

static POW2_BYTE_MAT: [[u32; 32]; 24] = build_pow2_byte_mats();

/// Shift raw CRC register `reg` forward by `len` zero bytes: `reg * x^(8 * len) mod P`.
#[inline]
pub fn shift_bytes(mut reg: u32, mut len: usize) -> u32 {
    if len == 0 || reg == 0 {
        return reg;
    }
    let mut bit = 0usize;
    while len != 0 {
        if (len & 1) != 0 {
            if bit < POW2_BYTE_MAT.len() {
                reg = gf2_mul_mat_vec(&POW2_BYTE_MAT[bit], reg);
            } else {
                // Fallback for lengths >= 16 MiB (not reached on bzip2 blocks, kept exact)
                let mut m = POW2_BYTE_MAT[23];
                for _ in 23..bit {
                    m = gf2_mul_mat_mat(&m, &m);
                }
                reg = gf2_mul_mat_vec(&m, reg);
            }
        }
        len >>= 1;
        bit += 1;
    }
    reg
}

/// Combine running CRC register `acc` (`R(init, A)`) with independent segment register
/// `seg_zero_reg` (`R(0, B)`) of length `seg_len` (`|B|`), returning `R(init, A || B)`.
#[inline]
pub fn combine_reg(acc: u32, seg_zero_reg: u32, seg_len: usize) -> u32 {
    shift_bytes(acc, seg_len) ^ seg_zero_reg
}

/// Compute `R(0, X^reps)` from `reg = R(0, X)` and `len = |X|` in `O(log reps)` combines
/// (used for periodic blocks where the marked cycle repeats to `n` bytes).
pub fn repeat_zero_reg(reg: u32, len: usize, mut reps: usize) -> u32 {
    let mut acc = 0u32;
    let mut base_reg = reg;
    let mut base_len = len;
    while reps != 0 {
        if (reps & 1) != 0 {
            acc = combine_reg(acc, base_reg, base_len);
        }
        reps >>= 1;
        if reps != 0 {
            base_reg = combine_reg(base_reg, base_reg, base_len);
            base_len = base_len.saturating_mul(2);
        }
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::crc::{crc32, update_with};
    use mibz2::Kernels;

    #[test]
    fn combine_exact_across_lengths_and_splits() {
        let k = Kernels::detect();
        let mut data = vec![0u8; 100_007];
        let mut x = 0x1234_5678u32;
        for b in &mut data {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            *b = (x >> 24) as u8;
        }
        let expected = crc32(&data, k);

        // Single split at many alignments
        for &cut in &[0usize, 1, 2, 3, 7, 15, 16, 63, 64, 127, 128, 4095, 4096, 4097, 65536, 100_006, 100_007] {
            let r0 = update_with(!0, &data[..cut], k);
            let r1 = update_with(0, &data[cut..], k);
            let got = !combine_reg(r0, r1, data.len() - cut);
            assert_eq!(got, expected, "split at {cut}");
        }

        // 16-way arbitrary segment split
        let cuts = [0, 3, 17, 128, 4096, 4097, 9000, 12345, 20000, 31111, 45000, 50000, 61000, 77777, 88888, 99999, 100_007];
        let mut acc = !0u32;
        for w in cuts.windows(2) {
            let seg = &data[w[0]..w[1]];
            let r = update_with(0, seg, k);
            acc = combine_reg(acc, r, seg.len());
        }
        assert_eq!(!acc, expected, "16-way combine");

        // Periodic repeat combine
        let unit = &data[..137];
        let mut full = Vec::new();
        for _ in 0..73 {
            full.extend_from_slice(unit);
        }
        let ureg = update_with(0, unit, k);
        let rep_reg = repeat_zero_reg(ureg, unit.len(), 73);
        let got = !combine_reg(!0, rep_reg, full.len());
        assert_eq!(got, crc32(&full, k), "periodic repeat");
    }
}
