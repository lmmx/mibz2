//! Exact 48-bit `BLOCK_MAGIC` boundary discovery engines and zero-alloc header pre-validator.
//!
//! Compares five 100%-complete discovery engines:
//! - `D0_pooled`: shipped `src/pooled.rs` stride-4 64-pattern (`BLOCK_MAGIC + END_MAGIC`) `BITSET`
//! - `D1_safe32`: `#![forbid(unsafe_code)]`-compatible stride-4 32-pattern `BLOCK_MAGIC`-only `BITSET`
//! - `D2_safe_pair`: safe 2 KiB L1d `M0[b0] & M1[b1]` stride-4 `BLOCK_MAGIC`-only filter
//! - `D3_avx2_shift2`: exact-shift AVX2 `vpshufb` 2-byte filter (`m1 & m2`, 64 B unrolled)
//! - `D4_avx2_shift3`: exact-shift AVX2 `vpshufb` 3-byte filter (`m1 & m2 & m3`, 1 FP / 2 MiB)

use crate::block::{BLOCK_MAGIC, END_MAGIC};

/// The 48 bits starting at `bit`, if all 48 lie inside `data`.
#[inline(always)]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit >> 3) as usize;
    let rem = data.len() - p;
    let word = if rem >= 8 {
        u64::from_be_bytes(data[p..p + 8].try_into().unwrap())
    } else {
        let mut buf = [0u8; 8];
        buf[..rem].copy_from_slice(&data[p..]);
        u64::from_be_bytes(buf)
    };
    Some((word << (bit & 7)) >> 16)
}

/// Level of `BZh[1-9]` immediately preceding byte-aligned candidate `bit`, if any.
#[inline(always)]
pub fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if (bit & 7) != 0 || bit < 32 {
        return None;
    }
    let at = (bit >> 3) as usize;
    match data.get(at - 4..at)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

/// Zero-allocation header plausibility pre-filter at a candidate `BLOCK_MAGIC` bit offset.
///
/// Checks only invariants that EVERY valid non-randomised bzip2 block must satisfy:
/// - 48-bit magic == `BLOCK_MAGIC` (assumed already confirmed)
/// - `randomised == 0` (1 bit at +80)
/// - `orig_ptr <= 10 + 100_000 * level` (24 bits at +81..+105)
/// - `in_use16 != 0` (16 bits at +105..+121)
/// - `2 <= n_groups <= 6` (3 bits after `in_use` bitmap)
/// - `n_sel >= 1` (15 bits after `n_groups`)
///
/// Returns `true` if plausible (or if the buffer ends before the header completes, so truncated
/// real blocks are never spuriously rejected before the chain checks them).
#[inline]
pub fn header_plausible(data: &[u8], bit: u64, level: u32) -> bool {
    let total_bits = (data.len() as u64) * 8;
    // Need at least magic(48) + crc(32) + rand(1) + orig_ptr(24) + in_use16(16) = 121 bits.
    if bit + 121 > total_bits {
        return true;
    }
    // Read bits [bit+80 .. bit+121) = 41 bits.
    let read_bits = |from: u64, n: u32| -> u32 {
        let p = (from >> 3) as usize;
        let rem = data.len() - p;
        let w = if rem >= 8 {
            u64::from_be_bytes(data[p..p + 8].try_into().unwrap())
        } else {
            let mut b = [0u8; 8];
            b[..rem].copy_from_slice(&data[p..]);
            u64::from_be_bytes(b)
        };
        ((w << (from & 7)) >> (64 - n)) as u32
    };
    let rand = read_bits(bit + 80, 1);
    if rand != 0 {
        return false;
    }
    let orig_ptr = read_bits(bit + 81, 24);
    if orig_ptr > 10 + 100_000 * level {
        return false;
    }
    let in_use16 = read_bits(bit + 105, 16);
    if in_use16 == 0 {
        return false;
    }
    let after_in_use = bit + 121 + (in_use16.count_ones() as u64) * 16;
    if after_in_use + 18 > total_bits {
        return true;
    }
    let gs = read_bits(after_in_use, 18);
    let n_groups = gs >> 15;
    let n_sel = gs & 0x7FFF;
    (2..=6).contains(&n_groups) && n_sel >= 1
}

// ---------------------------------------------------------------------------
// D0_pooled (64-pattern BLOCK_MAGIC + END_MAGIC) & D1_safe32 (32-pattern BLOCK_MAGIC-only)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Pattern {
    u_ne: u16,
    d: u8,
    end: bool,
}

const fn patterns_all() -> [Pattern; 64] {
    let mut p = [Pattern {
        u_ne: 0,
        d: 0,
        end: false,
    }; 64];
    let mut i = 0;
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = Pattern {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
            end: false,
        };
        let e = ((END_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i + 1] = Pattern {
            u_ne: u16::from_ne_bytes(e.to_be_bytes()),
            d,
            end: true,
        };
        i += 2;
        d += 1;
    }
    p
}

const PATTERNS_ALL: [Pattern; 64] = patterns_all();

const fn bitset_all() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        let u = PATTERNS_ALL[i].u_ne as usize;
        s[u >> 6] |= 1 << (u & 63);
        i += 1;
    }
    s
}

const fn bitset_block_only() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        if !PATTERNS_ALL[i].end {
            let u = PATTERNS_ALL[i].u_ne as usize;
            s[u >> 6] |= 1 << (u & 63);
        }
        i += 1;
    }
    s
}

static BITSET_64: [u64; 1024] = bitset_all();
static BITSET_32: [u64; 1024] = bitset_block_only();

// Safe byte-pair L1d filter (2 KiB total: M0[256] and M1[256], bit d-1 in u32)
const fn pair_masks() -> ([u32; 256], [u32; 256]) {
    let mut m0 = [0u32; 256];
    let mut m1 = [0u32; 256];
    let mut d = 1u32;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d)) & 0xFFFF) as u16;
        let b0 = (b >> 8) as usize;
        let b1 = (b & 0xFF) as usize;
        let bit = 1u32 << (d - 1);
        m0[b0] |= bit;
        m1[b1] |= bit;
        d += 1;
    }
    (m0, m1)
}

static PAIR_MASKS: ([u32; 256], [u32; 256]) = pair_masks();

#[inline(always)]
fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

#[cold]
#[inline(never)]
fn confirm_stride4(data: &[u8], q: usize, out: &mut Vec<u64>, raw_hits: &mut u64) {
    *raw_hits += 1;
    let m = PAIR_MASKS.0[data[q] as usize] & PAIR_MASKS.1[data[q + 1] as usize];
    if m == 0 {
        return;
    }
    // Iterate largest d first (bit 31 down to 0) so emitted bit offsets are strictly ascending.
    let mut rem = m;
    while rem != 0 {
        let lz = rem.leading_zeros();
        let d = 32 - lz;
        rem &= !(1u32 << (d - 1));
        let bit = (q as u64) * 8 - d as u64;
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

/// D0_pooled: exact replica of `src/pooled.rs` 64-pattern stride-4 finder.
pub fn find_d0_pooled(data: &[u8], out: &mut Vec<u64>) -> u64 {
    let mut raw_hits = 0u64;
    let to = last_probe(data.len());
    let mut q = 4usize;
    if q > to {
        return 0;
    }
    #[inline(always)]
    fn hit(u: u16) -> u64 {
        let u = u as usize;
        (BITSET_64[u >> 6] >> (u & 63)) & 1
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit(w0 as u16)
            | hit((w0 >> 32) as u16)
            | hit(w1 as u16)
            | hit((w1 >> 32) as u16)
            | hit(w2 as u16)
            | hit((w2 >> 32) as u16)
            | hit(w3 as u16)
            | hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm_stride4(data, at, out, &mut raw_hits);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_stride4(data, q, out, &mut raw_hits);
        }
        q += 4;
    }
    raw_hits
}

/// D1_safe32: safe stride-4 32-pattern `BLOCK_MAGIC`-only `BITSET` finder.
pub fn find_d1_safe32(data: &[u8], out: &mut Vec<u64>) -> u64 {
    let mut raw_hits = 0u64;
    let to = last_probe(data.len());
    let mut q = 4usize;
    if q > to {
        return 0;
    }
    #[inline(always)]
    fn hit(u: u16) -> u64 {
        let u = u as usize;
        (BITSET_32[u >> 6] >> (u & 63)) & 1
    }
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit(w0 as u16)
            | hit((w0 >> 32) as u16)
            | hit(w1 as u16)
            | hit((w1 >> 32) as u16)
            | hit(w2 as u16)
            | hit((w2 >> 32) as u16)
            | hit(w3 as u16)
            | hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm_stride4(data, at, out, &mut raw_hits);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_stride4(data, q, out, &mut raw_hits);
        }
        q += 4;
    }
    raw_hits
}

/// D2_safe_pair: safe 2 KiB L1d `M0[b0] & M1[b1]` stride-4 `BLOCK_MAGIC`-only finder.
pub fn find_d2_safe_pair(data: &[u8], out: &mut Vec<u64>) -> u64 {
    let mut raw_hits = 0u64;
    let to = last_probe(data.len());
    let mut q = 4usize;
    if q > to {
        return 0;
    }
    let m0 = &PAIR_MASKS.0;
    let m1 = &PAIR_MASKS.1;
    let limit = (to + 4).min(data.len());
    for chunk in data[q..limit].chunks_exact(32) {
        let any = (m0[chunk[0] as usize] & m1[chunk[1] as usize])
            | (m0[chunk[4] as usize] & m1[chunk[5] as usize])
            | (m0[chunk[8] as usize] & m1[chunk[9] as usize])
            | (m0[chunk[12] as usize] & m1[chunk[13] as usize])
            | (m0[chunk[16] as usize] & m1[chunk[17] as usize])
            | (m0[chunk[20] as usize] & m1[chunk[21] as usize])
            | (m0[chunk[24] as usize] & m1[chunk[25] as usize])
            | (m0[chunk[28] as usize] & m1[chunk[29] as usize]);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if (m0[data[at] as usize] & m1[data[at + 1] as usize]) != 0 {
                    confirm_stride4(data, at, out, &mut raw_hits);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if (m0[data[q] as usize] & m1[data[q + 1] as usize]) != 0 {
            confirm_stride4(data, q, out, &mut raw_hits);
        }
        q += 4;
    }
    raw_hits
}

// ---------------------------------------------------------------------------
// Exact-Shift 8-bit Nibble Tables for D3_avx2_shift2 & D4_avx2_shift3
// ---------------------------------------------------------------------------

/// Interior byte `k` (1..=5) of `BLOCK_MAGIC` when starting at bit offset `8*p + s` (`s in 0..8`).
const fn interior_byte(k: u32, s: u32) -> u8 {
    let shifted = BLOCK_MAGIC << (16 - s);
    ((shifted >> (56 - 8 * k)) & 0xFF) as u8
}

/// Exact nibble-lookup tables `(lo, hi)` for interior byte `k` (1..=5):
/// `(lo[b & 0xF] & hi[b >> 4])` has bit `s` set IFF `b == interior_byte(k, s)` (zero false positives).
const fn exact_shift_nibble_tables(k: u32) -> ([u8; 16], [u8; 16]) {
    let mut lo = [0u8; 16];
    let mut hi = [0u8; 16];
    let mut s = 0u32;
    while s < 8 {
        let b = interior_byte(k, s);
        let mask = 1u8 << s;
        lo[(b & 0xF) as usize] |= mask;
        hi[(b >> 4) as usize] |= mask;
        s += 1;
    }
    (lo, hi)
}

const B1_T: ([u8; 16], [u8; 16]) = exact_shift_nibble_tables(1);
const B2_T: ([u8; 16], [u8; 16]) = exact_shift_nibble_tables(2);
const B3_T: ([u8; 16], [u8; 16]) = exact_shift_nibble_tables(3);

#[inline(always)]
fn verify_shift_hit(data: &[u8], i: usize, mut smask: u8, out: &mut Vec<u64>, raw_hits: &mut u64) {
    *raw_hits += 1;
    let base_bit = ((i - 1) as u64) * 8;
    while smask != 0 {
        let s = smask.trailing_zeros() as u64;
        smask &= smask - 1;
        let bit = base_bit + s;
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

/// Scalar tail for `i in start..=end_incl` using the exact-shift 3-byte filter.
#[inline]
fn tail_shift3(data: &[u8], start: usize, end_incl: usize, out: &mut Vec<u64>, raw_hits: &mut u64) {
    for i in start..=end_incl {
        let b1 = data[i];
        let m1 = B1_T.0[(b1 & 0xF) as usize] & B1_T.1[(b1 >> 4) as usize];
        if m1 == 0 {
            continue;
        }
        let b2 = data[i + 1];
        let m12 = m1 & B2_T.0[(b2 & 0xF) as usize] & B2_T.1[(b2 >> 4) as usize];
        if m12 == 0 {
            continue;
        }
        let b3 = data[i + 2];
        let m123 = m12 & B3_T.0[(b3 & 0xF) as usize] & B3_T.1[(b3 >> 4) as usize];
        if m123 != 0 {
            verify_shift_hit(data, i, m123, out, raw_hits);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_d3_avx2_shift2_inner(data: &[u8], start: usize, end_incl: usize, out: &mut Vec<u64>) -> u64 {
    use std::arch::x86_64::*;

    let mut raw_hits = 0u64;
    let len = data.len();
    if len < 6 || start > end_incl {
        return 0;
    }

    let dup16 = |t: [u8; 16]| -> __m256i {
        let mut arr = [0u8; 32];
        arr[..16].copy_from_slice(&t);
        arr[16..].copy_from_slice(&t);
        unsafe { _mm256_loadu_si256(arr.as_ptr() as *const __m256i) }
    };

    let b1_lo = dup16(B1_T.0);
    let b1_hi = dup16(B1_T.1);
    let b2_lo = dup16(B2_T.0);
    let b2_hi = dup16(B2_T.1);
    let nib_mask = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    let ptr = data.as_ptr();
    let mut i = start;
    // Unrolled 64 bytes per iteration: reads up to `i + 64` (i.e. 65 bytes from `i`).
    let limit64 = (end_incl + 1).min(len.saturating_sub(1));
    while i + 64 <= limit64 {
        let v0a = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let lo0a = _mm256_and_si256(v0a, nib_mask);
        let hi0a = _mm256_and_si256(_mm256_srli_epi16::<4>(v0a), nib_mask);
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, lo0a),
            _mm256_shuffle_epi8(b1_hi, hi0a),
        );
        let lo1a = _mm256_and_si256(v1a, nib_mask);
        let hi1a = _mm256_and_si256(_mm256_srli_epi16::<4>(v1a), nib_mask);
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, lo1a),
            _mm256_shuffle_epi8(b2_hi, hi1a),
        );
        let ha = _mm256_and_si256(m1a, m2a);

        let v0b = unsafe { _mm256_loadu_si256(ptr.add(i + 32) as *const __m256i) };
        let v1b = unsafe { _mm256_loadu_si256(ptr.add(i + 33) as *const __m256i) };
        let lo0b = _mm256_and_si256(v0b, nib_mask);
        let hi0b = _mm256_and_si256(_mm256_srli_epi16::<4>(v0b), nib_mask);
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, lo0b),
            _mm256_shuffle_epi8(b1_hi, hi0b),
        );
        let lo1b = _mm256_and_si256(v1b, nib_mask);
        let hi1b = _mm256_and_si256(_mm256_srli_epi16::<4>(v1b), nib_mask);
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, lo1b),
            _mm256_shuffle_epi8(b2_hi, hi1b),
        );
        let hb = _mm256_and_si256(m1b, m2b);

        let combined = _mm256_or_si256(ha, hb);
        if _mm256_testz_si256(combined, combined) == 0 {
            let mut ma = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(ha, zero)) as u32);
            if ma != 0 {
                let mut lanes = [0u8; 32];
                unsafe { _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, ha) };
                while ma != 0 {
                    let lane = ma.trailing_zeros() as usize;
                    ma &= ma - 1;
                    verify_shift_hit(data, i + lane, lanes[lane], out, &mut raw_hits);
                }
            }
            let mut mb = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(hb, zero)) as u32);
            if mb != 0 {
                let mut lanes = [0u8; 32];
                unsafe { _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, hb) };
                while mb != 0 {
                    let lane = mb.trailing_zeros() as usize;
                    mb &= mb - 1;
                    verify_shift_hit(data, i + 32 + lane, lanes[lane], out, &mut raw_hits);
                }
            }
        }
        i += 64;
    }
    if i <= end_incl {
        tail_shift3(data, i, end_incl, out, &mut raw_hits);
    }
    raw_hits
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_d4_avx2_shift3_inner(data: &[u8], start: usize, end_incl: usize, out: &mut Vec<u64>) -> u64 {
    use std::arch::x86_64::*;

    let mut raw_hits = 0u64;
    let len = data.len();
    if len < 6 || start > end_incl {
        return 0;
    }

    let dup16 = |t: [u8; 16]| -> __m256i {
        let mut arr = [0u8; 32];
        arr[..16].copy_from_slice(&t);
        arr[16..].copy_from_slice(&t);
        unsafe { _mm256_loadu_si256(arr.as_ptr() as *const __m256i) }
    };

    let b1_lo = dup16(B1_T.0);
    let b1_hi = dup16(B1_T.1);
    let b2_lo = dup16(B2_T.0);
    let b2_hi = dup16(B2_T.1);
    let b3_lo = dup16(B3_T.0);
    let b3_hi = dup16(B3_T.1);
    let nib_mask = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    let ptr = data.as_ptr();
    let mut i = start;
    // Reads up to `i + 65` (66 bytes from `i`), safe whenever `i + 64 <= len - 2` and `i + 63 <= end_incl`.
    let limit64 = (end_incl + 1).min(len.saturating_sub(2));
    while i + 64 <= limit64 {
        let v0a = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(i + 1) as *const __m256i) };
        let v2a = unsafe { _mm256_loadu_si256(ptr.add(i + 2) as *const __m256i) };
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v0a, nib_mask)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v0a), nib_mask)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v1a, nib_mask)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v1a), nib_mask)),
        );
        let m3a = _mm256_and_si256(
            _mm256_shuffle_epi8(b3_lo, _mm256_and_si256(v2a, nib_mask)),
            _mm256_shuffle_epi8(b3_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v2a), nib_mask)),
        );
        let ha = _mm256_and_si256(_mm256_and_si256(m1a, m2a), m3a);

        let v0b = unsafe { _mm256_loadu_si256(ptr.add(i + 32) as *const __m256i) };
        let v1b = unsafe { _mm256_loadu_si256(ptr.add(i + 33) as *const __m256i) };
        let v2b = unsafe { _mm256_loadu_si256(ptr.add(i + 34) as *const __m256i) };
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(b1_lo, _mm256_and_si256(v0b, nib_mask)),
            _mm256_shuffle_epi8(b1_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v0b), nib_mask)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(b2_lo, _mm256_and_si256(v1b, nib_mask)),
            _mm256_shuffle_epi8(b2_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v1b), nib_mask)),
        );
        let m3b = _mm256_and_si256(
            _mm256_shuffle_epi8(b3_lo, _mm256_and_si256(v2b, nib_mask)),
            _mm256_shuffle_epi8(b3_hi, _mm256_and_si256(_mm256_srli_epi16::<4>(v2b), nib_mask)),
        );
        let hb = _mm256_and_si256(_mm256_and_si256(m1b, m2b), m3b);

        let combined = _mm256_or_si256(ha, hb);
        if _mm256_testz_si256(combined, combined) == 0 {
            let mut ma = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(ha, zero)) as u32);
            if ma != 0 {
                let mut lanes = [0u8; 32];
                unsafe { _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, ha) };
                while ma != 0 {
                    let lane = ma.trailing_zeros() as usize;
                    ma &= ma - 1;
                    verify_shift_hit(data, i + lane, lanes[lane], out, &mut raw_hits);
                }
            }
            let mut mb = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(hb, zero)) as u32);
            if mb != 0 {
                let mut lanes = [0u8; 32];
                unsafe { _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, hb) };
                while mb != 0 {
                    let lane = mb.trailing_zeros() as usize;
                    mb &= mb - 1;
                    verify_shift_hit(data, i + 32 + lane, lanes[lane], out, &mut raw_hits);
                }
            }
        }
        i += 64;
    }
    if i <= end_incl {
        tail_shift3(data, i, end_incl, out, &mut raw_hits);
    }
    raw_hits
}

/// D3_avx2_shift2: exact-shift AVX2 `vpshufb` 2-byte filter over `data` (range `i in [from_i..=to_i]`).
pub fn find_d3_avx2_shift2_range(
    data: &[u8],
    from_i: usize,
    to_i_incl: usize,
    out: &mut Vec<u64>,
) -> u64 {
    if data.len() < 6 {
        return 0;
    }
    let lo = from_i.max(1);
    let hi = to_i_incl.min(data.len() - 5);
    if lo > hi {
        return 0;
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime AVX2 detection passed; `lo >= 1` and `hi <= data.len() - 5` keep all
        // unaligned 32-byte loads strictly inside `data`.
        return unsafe { find_d3_avx2_shift2_inner(data, lo, hi, out) };
    }
    let mut raw_hits = 0u64;
    tail_shift3(data, lo, hi, out, &mut raw_hits);
    raw_hits
}

/// D4_avx2_shift3: exact-shift AVX2 `vpshufb` 3-byte filter over `data` (range `i in [from_i..=to_i]`).
pub fn find_d4_avx2_shift3_range(
    data: &[u8],
    from_i: usize,
    to_i_incl: usize,
    out: &mut Vec<u64>,
) -> u64 {
    if data.len() < 6 {
        return 0;
    }
    let lo = from_i.max(1);
    let hi = to_i_incl.min(data.len() - 5);
    if lo > hi {
        return 0;
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime AVX2 detection passed; `lo >= 1` and `hi <= data.len() - 5` keep all
        // unaligned 32-byte loads strictly inside `data`.
        return unsafe { find_d4_avx2_shift3_inner(data, lo, hi, out) };
    }
    let mut raw_hits = 0u64;
    tail_shift3(data, lo, hi, out, &mut raw_hits);
    raw_hits
}

pub fn find_d3_avx2_shift2(data: &[u8], out: &mut Vec<u64>) -> u64 {
    if data.len() < 6 {
        return 0;
    }
    find_d3_avx2_shift2_range(data, 1, data.len() - 5, out)
}

pub fn find_d4_avx2_shift3(data: &[u8], out: &mut Vec<u64>) -> u64 {
    if data.len() < 6 {
        return 0;
    }
    find_d4_avx2_shift3_range(data, 1, data.len() - 5, out)
}

/// Multi-threaded exact-shift AVX2 `vpshufb` 3-byte discovery across disjoint `i` ranges.
pub fn find_d4_parallel(data: &[u8], threads: usize) -> Vec<u64> {
    if data.len() < 6 {
        return Vec::new();
    }
    let threads = threads.max(1);
    let lo = 1usize;
    let hi = data.len() - 5;
    if threads == 1 || hi - lo < 65_536 {
        let mut out = Vec::new();
        find_d4_avx2_shift3_range(data, lo, hi, &mut out);
        return out;
    }
    let total = hi - lo + 1;
    let stripe = total.div_ceil(threads);
    let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let a = lo + t * stripe;
                let b = (a + stripe).saturating_sub(1).min(hi);
                s.spawn(move || {
                    let mut v = Vec::new();
                    if a <= b {
                        find_d4_avx2_shift3_range(data, a, b, &mut v);
                    }
                    v
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    parts.concat()
}
