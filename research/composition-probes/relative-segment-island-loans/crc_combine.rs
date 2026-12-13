//! Exact algebraic GF(2) CRC-32/BZIP2 shift-combine (`POLY = 0x04C1_1DB7`, MSB-first non-reflected).
//!
//! No unsafe code. Given zero-initialised CRC registers `c_i = crc::update_with(0, slice_i, k)`
//! of independent segments of post-RLE1 lengths `len_i`, combines them into the exact block
//! CRC-32/BZIP2 in `O(K log N)` operations (~100 ns per segment) without re-reading any output byte.

#![forbid(unsafe_code)]

use crate::crc::POLY;

/// Precomputed 32x32 GF(2) shift matrices for MSB-first CRC-32/BZIP2:
/// `SHIFT_POW2[p]` maps register `r` to `crc::update(r, &[0u8; 1 << p])` for `p in 0..24`
/// (covering lengths up to `2^24 - 1 = 16,777,215` bytes; a bzip2 block is at most ~45 MB in
/// adversarial all-255 RLE1, so we precompute `0..28` = up to 256 MiB!).
const LEVELS: usize = 28;

const fn shift_one_bit(r: u32) -> u32 {
    if r & 0x8000_0000 != 0 {
        (r << 1) ^ POLY
    } else {
        r << 1
    }
}

const fn shift_one_byte(mut r: u32) -> u32 {
    let mut i = 0;
    while i < 8 {
        r = shift_one_bit(r);
        i += 1;
    }
    r
}

const fn mat_vec(mat: &[u32; 32], mut v: u32) -> u32 {
    let mut sum = 0u32;
    let mut bit = 0;
    while v != 0 {
        if (v & 1) != 0 {
            sum ^= mat[bit];
        }
        v >>= 1;
        bit += 1;
    }
    sum
}

const fn mat_square(src: &[u32; 32]) -> [u32; 32] {
    let mut dst = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        dst[i] = mat_vec(src, src[i]);
        i += 1;
    }
    dst
}

const fn build_tables() -> [[u32; 32]; LEVELS] {
    let mut tables = [[0u32; 32]; LEVELS];
    // Level 0: shift by 1 zero byte (8 bits).
    let mut i = 0;
    while i < 32 {
        tables[0][i] = shift_one_byte(1u32 << i);
        i += 1;
    }
    let mut p = 1;
    while p < LEVELS {
        tables[p] = mat_square(&tables[p - 1]);
        p += 1;
    }
    tables
}

static SHIFT_POW2: [[u32; 32]; LEVELS] = build_tables();

/// Apply `SHIFT_POW2[p]` to `v` using trailing-zeros skip for fast sparse bit traversal.
#[inline(always)]
fn apply_mat(mat: &[u32; 32], mut v: u32) -> u32 {
    let mut sum = 0u32;
    while v != 0 {
        let tz = v.trailing_zeros() as usize;
        sum ^= mat[tz];
        v &= v - 1;
    }
    sum
}

/// Shift MSB-first CRC-32/BZIP2 register `reg` forward by `len` zero bytes:
/// mathematically equal to `crc::update(reg, &vec![0u8; len])`.
#[inline]
pub fn shift_zeros(mut reg: u32, mut len: usize) -> u32 {
    if reg == 0 || len == 0 {
        return reg;
    }
    let mut level = 0usize;
    while len != 0 {
        if (len & 1) != 0 {
            if level < LEVELS {
                reg = apply_mat(&SHIFT_POW2[level], reg);
            } else {
                // Fallback for absurdly large >256 MiB blocks: repeat top level.
                let reps = 1usize << (level - (LEVELS - 1));
                for _ in 0..reps {
                    reg = apply_mat(&SHIFT_POW2[LEVELS - 1], reg);
                }
            }
        }
        len >>= 1;
        level += 1;
    }
    reg
}

/// Combine an existing CRC register `acc` (started at `!0` for a block) with a subsequent
/// segment whose zero-initialised CRC register is `seg_crc_zero = crc::update_with(0, seg, k)`
/// and whose post-RLE1 byte length is `seg_len`.
#[inline(always)]
pub fn combine_register(acc: u32, seg_crc_zero: u32, seg_len: usize) -> u32 {
    shift_zeros(acc, seg_len) ^ seg_crc_zero
}

/// Streaming carry-over fold identical to `island-loans-i9/main.rs::fold` (`wrapping_add` of
/// little-endian `u64` words across the full block, then remaining `0..7` bytes individually).
///
/// Handles arbitrary slice boundaries (Seat D's #3102 alignment invariant) by carrying `0..7`
/// trailing bytes between slices until a full 8-byte word closes!
#[derive(Clone, Copy, Debug, Default)]
pub struct CarryFold {
    pub sum: u64,
    tail: [u8; 8],
    tail_len: usize,
}

impl CarryFold {
    #[inline(always)]
    pub fn new(initial_sum: u64) -> Self {
        Self {
            sum: initial_sum,
            tail: [0; 8],
            tail_len: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, mut bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if self.tail_len > 0 {
            let need = 8 - self.tail_len;
            if bytes.len() < need {
                self.tail[self.tail_len..self.tail_len + bytes.len()].copy_from_slice(bytes);
                self.tail_len += bytes.len();
                return;
            }
            self.tail[self.tail_len..8].copy_from_slice(&bytes[..need]);
            self.sum = self.sum.wrapping_add(u64::from_le_bytes(self.tail));
            self.tail_len = 0;
            bytes = &bytes[need..];
        }
        let mut chunks = bytes.chunks_exact(8);
        for w in &mut chunks {
            self.sum = self
                .sum
                .wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tail_len = rem.len();
        }
    }

    /// Finalize a single block's fold (matching `island-loans-i9`'s per-block byte tail).
    #[inline(always)]
    pub fn finish_block(mut self) -> u64 {
        for &b in &self.tail[..self.tail_len] {
            self.sum = self.sum.wrapping_add(u64::from(b));
        }
        self.sum
    }
}
