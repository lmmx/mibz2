#![forbid(unsafe_code)]

use mibz2::{crc, Kernels};

const POLY: u32 = crc::POLY;

#[inline(always)]
const fn mul_x(v: u32) -> u32 {
    if (v & 0x8000_0000) != 0 {
        (v << 1) ^ POLY
    } else {
        v << 1
    }
}

const fn shift_one_zero_byte(mut v: u32) -> u32 {
    let mut i = 0;
    while i < 8 {
        v = mul_x(v);
        i += 1;
    }
    v
}

const fn mat_vec(mat: &[u32; 32], mut vec: u32) -> u32 {
    let mut acc = 0u32;
    let mut bit = 0;
    while vec != 0 {
        if (vec & 1) != 0 {
            acc ^= mat[bit];
        }
        vec >>= 1;
        bit += 1;
    }
    acc
}

const fn mat_square(mat: &[u32; 32]) -> [u32; 32] {
    let mut out = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = mat_vec(mat, mat[i]);
        i += 1;
    }
    out
}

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

/// GF(2) matrices for multiplying a CRC-32/BZIP2 register by x^(8 * 2^k) mod P(x).
static POW_MATS: [[u32; 32]; 32] = build_pow_mats();

/// Advance CRC register `state` across `len` zero bytes: (state * x^(8*len)) mod P.
#[inline]
pub fn shift_crc(mut state: u32, mut len: usize) -> u32 {
    if state == 0 || len == 0 {
        return state;
    }
    let mut bit = 0;
    while len != 0 {
        if (len & 1) != 0 {
            state = mat_vec(&POW_MATS[bit], state);
        }
        len >>= 1;
        bit += 1;
    }
    state
}

/// Combine an incoming CRC register `prev_state` with a zero-initialized CRC `body_zero_crc`
/// computed over a slice of length `body_len`.
#[inline]
pub fn combine_state(prev_state: u32, body_zero_crc: u32, body_len: usize) -> u32 {
    shift_crc(prev_state, body_len) ^ body_zero_crc
}

/// Compute the zero-initialized CRC register of `data`.
#[inline]
pub fn zero_crc(data: &[u8], k: Kernels) -> u32 {
    if data.is_empty() {
        0
    } else {
        crc::update_with(0, data, k)
    }
}

/// Extend CRC register `state` by a single byte.
#[inline]
pub fn extend_byte(state: u32, byte: u8) -> u32 {
    crc::update(state, &[byte])
}

/// Extend CRC register `state` by `count` (0..=255) copies of `byte`.
#[inline]
pub fn extend_repeat(state: u32, byte: u8, count: usize) -> u32 {
    if count == 0 {
        return state;
    }
    let buf = [byte; 256];
    crc::update(state, &buf[..count])
}

/// Streaming 8-byte little-endian carry fold matching `island-loans-i9` and `deferred-placement`.
/// Handles arbitrary unaligned fragment slices and seam repeat fills without copying into a
/// contiguous buffer.
#[derive(Clone, Copy, Debug, Default)]
pub struct CarryFold {
    acc: u64,
    tail: [u8; 8],
    rem: usize,
}

impl CarryFold {
    #[inline]
    pub fn new(initial_acc: u64) -> Self {
        Self {
            acc: initial_acc,
            tail: [0; 8],
            rem: 0,
        }
    }

    #[inline]
    pub fn push_slice(&mut self, mut bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if self.rem > 0 {
            let need = 8 - self.rem;
            if bytes.len() < need {
                self.tail[self.rem..self.rem + bytes.len()].copy_from_slice(bytes);
                self.rem += bytes.len();
                return;
            }
            self.tail[self.rem..8].copy_from_slice(&bytes[..need]);
            self.acc = self.acc.wrapping_add(u64::from_le_bytes(self.tail));
            self.rem = 0;
            bytes = &bytes[need..];
        }
        let mut chunks = bytes.chunks_exact(8);
        for w in &mut chunks {
            self.acc = self
                .acc
                .wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let left = chunks.remainder();
        if !left.is_empty() {
            self.tail[..left.len()].copy_from_slice(left);
            self.rem = left.len();
        }
    }

    #[inline]
    pub fn push_repeat(&mut self, byte: u8, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.rem > 0 {
            let need = (8 - self.rem).min(count);
            self.tail[self.rem..self.rem + need].fill(byte);
            self.rem += need;
            count -= need;
            if self.rem == 8 {
                self.acc = self.acc.wrapping_add(u64::from_le_bytes(self.tail));
                self.rem = 0;
            } else {
                return;
            }
        }
        let full = count / 8;
        if full > 0 {
            let word = u64::from_le_bytes([byte; 8]);
            self.acc = self.acc.wrapping_add(word.wrapping_mul(full as u64));
        }
        let left = count & 7;
        if left > 0 {
            self.tail[..left].fill(byte);
            self.rem = left;
        }
    }

    /// Finish one block's fold (adding remaining < 8 bytes individually, matching `island-loans-i9`).
    #[inline]
    pub fn finish_block(mut self) -> u64 {
        for &b in &self.tail[..self.rem] {
            self.acc = self.acc.wrapping_add(u64::from(b));
        }
        self.acc
    }
}

/// Reference contiguous block fold matching `island-loans-i9/main.rs`.
#[inline(never)]
pub fn fold_contiguous(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

pub fn self_test(k: Kernels) {
    let sample: Vec<u8> = (0..4096)
        .map(|i| ((i * 73 + 19) ^ (i >> 3)) as u8)
        .collect();
    let full_crc = crc::crc32(&sample, k);
    let full_fold = fold_contiguous(0, &sample);

    for cuts in [
        &[0usize, 1, 2, 3, 7, 8, 9, 127, 128, 129, 513, 1024, 4096][..],
        &[
            0, 5, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1597, 2584, 4096,
        ][..],
    ] {
        let mut st = !0u32;
        let mut cf = CarryFold::new(0);
        for w in cuts.windows(2) {
            let s = &sample[w[0]..w[1]];
            let zc = zero_crc(s, k);
            st = combine_state(st, zc, s.len());
            cf.push_slice(s);
        }
        assert_eq!(!st, full_crc, "crc combine mismatch");
        assert_eq!(cf.finish_block(), full_fold, "carry fold mismatch");
    }

    // Test repeat fill CRC & CarryFold across all repeat lengths 0..=255 and offsets 0..8
    for off in 0..8 {
        for count in [0usize, 1, 3, 7, 8, 9, 15, 16, 17, 63, 64, 127, 255] {
            let mut full = Vec::new();
            full.extend_from_slice(&sample[..off]);
            full.resize(off + count, 0xA5);
            full.extend_from_slice(&sample[off..off + 37]);

            let mut st = crc::update_with(!0, &sample[..off], k);
            st = extend_repeat(st, 0xA5, count);
            let tail_zc = zero_crc(&sample[off..off + 37], k);
            st = combine_state(st, tail_zc, 37);
            assert_eq!(!st, crc::crc32(&full, k), "repeat crc mismatch");

            let mut cf = CarryFold::new(0);
            cf.push_slice(&sample[..off]);
            cf.push_repeat(0xA5, count);
            cf.push_slice(&sample[off..off + 37]);
            assert_eq!(
                cf.finish_block(),
                fold_contiguous(0, &full),
                "repeat fold mismatch"
            );
        }
    }
}
