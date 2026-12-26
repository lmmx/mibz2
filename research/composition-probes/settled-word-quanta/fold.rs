//! Exact CRC-32/BZIP2 on completed tiles with omissions selected at copy time.
//! Every value represents a polynomial, MSB first. A register represents
//! the running CRC divided by x^32, before the final complement.
#![forbid(unsafe_code)]

use super::{count, Action, MAX_WORD};
use crate::{crc, Kernels};
use std::convert::TryInto;

const EPOCH: usize = 4096;
const POS: usize = MAX_WORD + EPOCH + 16;
const NEG: usize = MAX_WORD + 4;

const fn powers<const N: usize>(negative: bool) -> [u32; N] {
    let mut t = [0; N];
    t[0] = 1;
    let mut i = 1;
    while i < N {
        let mut v = t[i - 1];
        let mut j = 0;
        while j < 8 {
            if negative {
                // P has constant term one, so x is invertible in the quotient.
                v = if v & 1 == 0 {
                    v >> 1
                } else {
                    ((v ^ crc::POLY) >> 1) | 0x80000000
                };
            } else {
                v = if v >> 31 == 0 {
                    v << 1
                } else {
                    (v << 1) ^ crc::POLY
                };
            }
            j += 1;
        }
        t[i] = v;
        i += 1;
    }
    t
}

const DIRECT: [u32; POS + 9] = powers(false);
const INVERSE: [u32; NEG + 1] = powers(true);
static PRE: [u32; NEG + 1] = INVERSE;
const fn factors<const N: usize>(inverse: bool) -> [u128; N] {
    let mut q = [0u128; N];
    let mut n = 0;
    while n < N {
        let low = if inverse { INVERSE[n] } else { DIRECT[n] };
        let high = if !inverse {
            DIRECT[n + 8]
        } else if n < 8 {
            DIRECT[8 - n]
        } else {
            INVERSE[n - 8]
        };
        q[n] = low as u128 | ((high as u128) << 64);
        n += 1;
    }
    q
}
static FORWARD: [u128; POS + 1] = factors(false);
static BACK: [u128; 2 * EPOCH + 1] = factors(true);
const fn ramp() -> [u8; 128] {
    let mut v = [0; 128];
    let mut i = 64;
    while i < 128 {
        v[i] = 0xff;
        i += 1;
    }
    v
}
static MASK: [u8; 128] = ramp();

#[cfg(all(target_arch = "x86_64", target_feature = "pclmulqdq"))]
#[inline(always)]
fn product<const IMM: i32>(a: u128, b: u128) -> u128 {
    use safe_arch::mul_i64_carryless_m128i;
    count("poly_mul", 1);
    mul_i64_carryless_m128i::<IMM>(a.into(), b.into()).into()
}

#[cfg(not(all(target_arch = "x86_64", target_feature = "pclmulqdq")))]
#[inline(always)]
fn product<const IMM: i32>(a: u128, b: u128) -> u128 {
    count("poly_mul", 1);
    // Portable executable specification. The right factors have degree <= 31.
    let x = if IMM & 1 == 0 {
        a as u64
    } else {
        (a >> 64) as u64
    } as u128;
    let mut y = if IMM & 16 == 0 {
        b as u32
    } else {
        (b >> 64) as u32
    };
    let mut z = 0;
    while y != 0 {
        z ^= x << y.trailing_zeros();
        y &= y - 1;
    }
    z
}

#[inline(always)]
fn times(x: u128, pair: u128) -> u128 {
    product::<0>(x, pair) ^ product::<17>(x, pair)
}

#[inline(always)]
fn precondition(s: u32, n: usize) -> u64 {
    // Degree <= 62. Holding this unreduced product loses no bits.
    product::<0>(s.into(), PRE[n + 4].into()) as u64
}

#[inline]
pub(super) fn seed(word: &[u8], k: Kernels) -> u64 {
    count("seed_bytes", word.len());
    count("seed_words", 1);
    if word.len() >= 128 {
        count("poly_mul", 8 * (word.len() / 64 - 1));
        count("seed_tail", 64 + word.len() % 64);
    } else {
        count("seed_tail", word.len());
    }
    precondition(crc::update_with(0, word, k), word.len())
}

#[inline(always)]
fn vector(b: &[u8]) -> u128 {
    u128::from_be_bytes(b[..16].try_into().unwrap())
}

#[inline(always)]
fn group(b: &[u8]) -> [u128; 4] {
    let b: &[u8; 64] = b[..64].try_into().unwrap();
    [
        vector(b),
        vector(&b[16..]),
        vector(&b[32..]),
        vector(&b[48..]),
    ]
}

#[inline(always)]
fn advance(v: &mut [u128; 4], keys: u128, add: [u128; 4]) {
    v[0] = times(v[0], keys) ^ add[0];
    v[1] = times(v[1], keys) ^ add[1];
    v[2] = times(v[2], keys) ^ add[2];
    v[3] = times(v[3], keys) ^ add[3];
}

#[inline(always)]
fn action_seed(mark: Action, slots: &[[u8; 16]]) -> u128 {
    let slot = &slots[usize::from(mark.code)];
    u64::from_le_bytes(slot[8..].try_into().unwrap()) as u128
}

#[inline(always)]
fn regular(v: &mut [u128; 4], gap: &[u8]) {
    debug_assert_eq!(gap.len() % 64, 0);
    count("full64", gap.len() / 64);
    count("output_read", gap.len());
    for bytes in gap.chunks_exact(64) {
        advance(v, FORWARD[64], group(bytes));
    }
}

#[inline(never)]
fn four(s: u32, dst: &[u8], marks: &[Action], slots: &[[u8; 16]]) -> u32 {
    // First gap has no preceding word to mask, so zero-extend at most
    // 63 bytes once per tile in private storage.
    let end = marks[0].start as usize;
    let r = end % 64;
    let mut first = [0u8; 64];
    first[64 - r..].copy_from_slice(&dst[..r]);
    let mut v = [0, 0, 0, u128::from(precondition(s, 0))];
    advance(&mut v, FORWARD[r], group(&first));
    count("output_read", r);
    count("initial64", 1);
    regular(&mut v, &dst[r..end]);
    for (i, &mark) in marks.iter().enumerate() {
        let start = mark.start as usize;
        let n = usize::from(mark.len);
        let from = start + n;
        let to = marks.get(i + 1).map_or(dst.len(), |m| m.start as usize);
        let rem = (to - from) % 64;
        let mid = from + rem;
        // n > 128 guarantees mid-64 >= start. Only the bytes of this
        // completed tile are read, including any masked word suffix.
        let full = group(&dst[mid - 64..mid]);
        let mask = group(&MASK[rem..]);
        let add = [
            full[0] & mask[0],
            full[1] & mask[1],
            full[2] & mask[2],
            full[3] & mask[3],
        ];
        v[3] ^= action_seed(mark, slots);
        advance(&mut v, FORWARD[n + rem], add);
        count("output_read", 64);
        count("jump64", 1);
        regular(&mut v, &dst[mid..to]);
    }
    let mut buf = [0; 64];
    for (dst, x) in buf.chunks_exact_mut(16).zip(v) {
        dst.copy_from_slice(&x.to_be_bytes());
    }
    crc::update(0, &buf)
}

#[inline(always)]
fn weighted_span(v: &mut u128, origin: &mut usize, dst: &[u8], begin: usize, end: usize) {
    let mut i = begin;
    while i < end {
        // An epoch can cross a word. Make the table independent of block
        // length by shifting the unfinished polynomial, without reducing.
        if i - *origin >= EPOCH {
            *v = times(*v, FORWARD[i - *origin]);
            *origin = i;
            count("epoch", 1);
        }
        let stop = end.min(i + EPOCH);
        let rem = (stop - i) % 16;
        let mut q = i;
        for bytes in dst[i..stop - rem].chunks_exact(16) {
            q += 16;
            *v ^= times(vector(bytes), BACK[q - *origin]);
        }
        count("output_read", q - i);
        count("full16", (q - i) / 16);
        if rem != 0 {
            // Only the initial gap can meet the very start of a tile.
            let x = if stop >= 16 {
                count("output_read", 16);
                vector(&dst[stop - 16..stop]) & vector(&MASK[48 + rem..])
            } else {
                let mut a = [0u8; 16];
                a[16 - rem..].copy_from_slice(&dst[q..stop]);
                count("output_read", rem);
                u128::from_be_bytes(a)
            };
            *v ^= times(x, BACK[stop - *origin]);
            count("partial16", 1);
        }
        i = stop;
    }
}

#[inline(never)]
fn weighted(s: u32, dst: &[u8], marks: &[Action], slots: &[[u8; 16]]) -> u32 {
    let mut v = u128::from(precondition(s, 0));
    let mut origin = 0;
    let mut i = 0;
    for &mark in marks {
        let start = mark.start as usize;
        weighted_span(&mut v, &mut origin, dst, i, start);
        if start - origin >= EPOCH {
            v = times(v, FORWARD[start - origin]);
            origin = start;
            count("epoch", 1);
        }
        v ^= product::<0>(action_seed(mark, slots), BACK[start - origin]);
        count("weighted_word", 1);
        i = start + usize::from(mark.len);
    }
    weighted_span(&mut v, &mut origin, dst, i, dst.len());
    let end = times(v, FORWARD[dst.len() - origin]);
    crc::update(0, &end.to_be_bytes())
}

#[inline]
pub(super) fn tile<const HEAD: usize>(
    s: u32,
    dst: &[u8],
    marks: &[Action],
    slots: &[[u8; 16]],
    k: Kernels,
) -> u32 {
    count("tile_calls", 1);
    if marks.is_empty() {
        count("empty_tiles", 1);
        count("output_read", dst.len());
        if dst.len() >= 128 {
            count("poly_mul", 8 * (dst.len() / 64 - 1));
        }
        return crc::update_with(s, dst, k);
    }
    if HEAD == 128 {
        four(s, dst, marks, slots)
    } else {
        weighted(s, dst, marks, slots)
    }
}
