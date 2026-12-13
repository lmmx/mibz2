#![forbid(unsafe_code)]
//! Exact GF(2) algebraic combination for CRC-32/BZIP2 (MSB-first, poly 0x04C11DB7).
//!
//! Because `mibz2::crc::update_with(s, data, k)` is affine over GF(2):
//!   `update(s, A || B) = shift_bytes(update(s, A), |B|) ^ update(0, B)`
//! we can compute zero-initialized piece CRCs `c_i = update(0, P_i)` in any order while
//! pieces are L1/L2-hot, combine them algebraically in `O(log |P_i|)` per piece, and obtain
//! the exact block CRC as `!combine_init(!0, combined_zero_crc, total_len)`.

use mibz2::crc::POLY;

/// Multiply a 32-bit CRC register by `x^8 mod P` (shifting in one zero byte, MSB-first).
#[inline]
const fn shift_one_zero_byte(mut c: u32) -> u32 {
    let mut i = 0;
    while i < 8 {
        c = if c & 0x8000_0000 != 0 {
            (c << 1) ^ POLY
        } else {
            c << 1
        };
        i += 1;
    }
    c
}

/// Apply 32x32 GF(2) matrix `mat` (column `j` is image of bit `j`) to vector `v`.
#[inline]
const fn mat_vec(mat: &[u32; 32], mut v: u32) -> u32 {
    let mut sum = 0u32;
    let mut bit = 0;
    while v != 0 {
        if v & 1 != 0 {
            sum ^= mat[bit];
        }
        v >>= 1;
        bit += 1;
    }
    sum
}

/// Square a 32x32 GF(2) matrix: `out = mat * mat`.
const fn mat_square(mat: &[u32; 32]) -> [u32; 32] {
    let mut out = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = mat_vec(mat, mat[i]);
        i += 1;
    }
    out
}

/// Precomputed byte-shift powers `POW_MAT[k]` = operator for shifting `2^k` zero bytes (`k = 0..32`).
const fn build_pow_mats() -> [[u32; 32]; 32] {
    let mut mats = [[0u32; 32]; 32];
    let mut i = 0;
    while i < 32 {
        mats[0][i] = shift_one_zero_byte(1u32 << i);
        i += 1;
    }
    let mut k = 1;
    while k < 32 {
        mats[k] = mat_square(&mats[k - 1]);
        k += 1;
    }
    mats
}

static POW_MATS: [[u32; 32]; 32] = build_pow_mats();

/// Shift a CRC-32/BZIP2 register by `len` zero bytes in `O(popcount(len))`.
#[inline]
pub fn shift_zero_bytes(mut crc: u32, mut len: usize) -> u32 {
    let mut k = 0;
    while len != 0 {
        if len & 1 != 0 {
            crc = mat_vec(&POW_MATS[k], crc);
        }
        len >>= 1;
        k += 1;
    }
    crc
}

/// Combine two zero-initialized CRC registers `crc_a = update(0, A)` and
/// `crc_b = update(0, B)` where `|B| = len_b`, returning `update(0, A || B)`.
#[inline]
pub fn combine_zero(crc_a: u32, crc_b: u32, len_b: usize) -> u32 {
    shift_zero_bytes(crc_a, len_b) ^ crc_b
}

/// Finalize a zero-initialized CRC register `zero_crc = update(0, X)` of length `total_len`
/// into the standard bzip2 block CRC `!update(!0, X)`.
#[inline]
pub fn finalize_from_zero(zero_crc: u32, total_len: usize) -> u32 {
    !(shift_zero_bytes(!0u32, total_len) ^ zero_crc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::Kernels;

    #[test]
    fn gf2_combine_matches_direct_crc() {
        let k = Kernels::detect();
        let data: Vec<u8> = (0..13579).map(|i| ((i * 131 + 17) & 0xFF) as u8).collect();
        let want = mibz2::crc::crc32(&data, k);
        let splits = [0, 1, 7, 128, 129, 1024, 4096, 9999, data.len()];
        let mut acc_crc = 0u32;
        let mut acc_len = 0usize;
        for w in splits.windows(2) {
            let slice = &data[w[0]..w[1]];
            let c = mibz2::crc::update_with(0, slice, k);
            acc_crc = combine_zero(acc_crc, c, slice.len());
            acc_len += slice.len();
        }
        assert_eq!(acc_len, data.len());
        assert_eq!(finalize_from_zero(acc_crc, acc_len), want);
    }
}
