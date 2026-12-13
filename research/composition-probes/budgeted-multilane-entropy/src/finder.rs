#![deny(unsafe_op_in_unsafe_fn)]
//! 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) discovery kernels:
//! - `find_f0_ref`: bit-by-bit reference ground truth (safe)
//! - `find_f4_scalar`: shipped stride-4 `chunks_exact(32)` + 8 KiB bitset (`BLOCK_MAGIC` only, safe)
//! - `find_avx2_5n`: AVX2 stride-2 5-nibble `vpshufb` Bloom filter (32 B/iter = 16 probes/iter)
//! - `find_avx2_6n`: AVX2 stride-2 6-nibble `vpshufb` Bloom filter (32 B/iter = 16 probes/iter)
//! - `find_avx2_6n_64b`: 2x unrolled 64 B/iter OR-coalesced branch (`find_avx2_6n`)

pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;

#[inline(always)]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit % 8)) >> 16)
}

/// Bit-by-bit reference finder for `BLOCK_MAGIC` in `[0, 8*data.len() - 48]`.
pub fn find_f0_ref(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    let total_bits = (data.len() as u64) * 8;
    if total_bits < 48 {
        return;
    }
    for bit in 0..=(total_bits - 48) {
        if read48(data, bit) == Some(BLOCK_MAGIC) {
            out.push(bit);
        }
    }
}

// ============================================================================
// F4_scalar: stride-4 aligned u16 8 KiB bitset (`BLOCK_MAGIC` only, 32 shifts)
// ============================================================================

#[derive(Clone, Copy)]
struct Stride4Pat {
    u_ne: u16,
    d: u8,
}

const fn build_s4_patterns() -> [Stride4Pat; 32] {
    let mut p = [Stride4Pat { u_ne: 0, d: 0 }; 32];
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[(d - 1) as usize] = Stride4Pat {
            u_ne: u16::from_ne_bytes(b.to_be_bytes()),
            d,
        };
        d += 1;
    }
    p
}

const S4_PATTERNS: [Stride4Pat; 32] = build_s4_patterns();

const fn build_s4_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = S4_PATTERNS[i].u_ne as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static S4_BITSET: [u64; 1024] = build_s4_bitset();

#[inline(always)]
fn s4_hit(u: u16) -> u64 {
    let u = u as usize;
    (S4_BITSET[u >> 6] >> (u & 63)) & 1
}

#[cold]
#[inline(never)]
fn confirm_s4(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // largest d first -> ascending bit positions
    for d in (1..=32u8).rev() {
        let pat = S4_PATTERNS[(d - 1) as usize];
        if pat.u_ne == u {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

#[inline(always)]
fn last_probe_s4(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Find every `BLOCK_MAGIC` whose stride-4 probe `q` lies in `(from, to]` (multiples of 4).
pub fn find_f4_scalar_range(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    let to = to.min(last_probe_s4(data.len()));
    let mut q = from + 4;
    if q > to {
        return;
    }
    let limit = (to + 4).min(data.len());
    let slice = &data[q..limit];
    let (chunks, _) = slice.as_chunks::<32>();
    for chunk in chunks {
        let w0 = u64::from_ne_bytes(chunk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(chunk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(chunk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(chunk[24..32].try_into().unwrap());
        let any = s4_hit(w0 as u16)
            | s4_hit((w0 >> 32) as u16)
            | s4_hit(w1 as u16)
            | s4_hit((w1 >> 32) as u16)
            | s4_hit(w2 as u16)
            | s4_hit((w2 >> 32) as u16)
            | s4_hit(w3 as u16)
            | s4_hit((w3 >> 32) as u16);
        if any != 0 {
            confirm_s4_chunk(data, q, out);
        }
        q += 32;
    }
    while q <= to {
        if s4_hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_s4(data, q, out);
        }
        q += 4;
    }
}

#[cold]
#[inline(never)]
fn confirm_s4_chunk(data: &[u8], q: usize, out: &mut Vec<u64>) {
    for i in 0..8 {
        let at = q + 4 * i;
        if s4_hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
            confirm_s4(data, at, out);
        }
    }
}

pub fn find_f4_scalar(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    find_f4_scalar_range(data, 0, data.len(), out);
}

// ============================================================================
// Stride-2 16-shift exact Bloom tables (for AVX2 `vpshufb` 5-nibble / 6-nibble)
// ============================================================================
// Bijection theorem (stride-2):
// For any 48-bit BLOCK_MAGIC starting at bit `b` (`b + 48 <= 8 * len`):
//   let q = 2 * (1 + b / 16)  (even byte index, >= 2)
//   let d = 16 - (b % 16)     (in 1..=16)
// Then:
//   8*q - d = b
//   8*q + 32 = b + d + 32 <= b + 48 <= 8 * len   =>   q + 4 <= len
// The 4 aligned bytes `data[q..q+4]` equal the exact 32-bit slice:
//   ((BLOCK_MAGIC >> (16 - d)) & 0xFFFF_FFFF) as u32  (big-endian bytes [b0, b1, b2, b3])
// Conversely, each even q >= 2 owns the disjoint 16-bit interval [8q - 16, 8q - 1].

#[derive(Clone, Copy)]
struct Stride2Pat {
    bytes: [u8; 4],
    d: u8,
}

const fn build_s2_patterns() -> [Stride2Pat; 16] {
    let mut p = [Stride2Pat {
        bytes: [0; 4],
        d: 0,
    }; 16];
    let mut d = 1u8;
    while d <= 16 {
        let w = ((BLOCK_MAGIC >> (16 - d as u32)) & 0xFFFF_FFFF) as u32;
        p[(d - 1) as usize] = Stride2Pat {
            bytes: w.to_be_bytes(),
            d,
        };
        d += 1;
    }
    p
}

const S2_PATTERNS: [Stride2Pat; 16] = build_s2_patterns();

/// Build 6 16-byte nibble lookup tables (`b0_lo, b0_hi, b1_lo, b1_hi, b2_lo, b2_hi`)
/// where each of the 16 shifts `d in 1..=16` is assigned to bit `(d - 1) & 7` (2 shifts/bit).
const fn build_s2_nibble_tables() -> [[u8; 16]; 6] {
    let mut t = [[0u8; 16]; 6];
    let mut i = 0usize;
    while i < 16 {
        let bit = 1u8 << (i & 7);
        let b0 = S2_PATTERNS[i].bytes[0];
        let b1 = S2_PATTERNS[i].bytes[1];
        let b2 = S2_PATTERNS[i].bytes[2];
        t[0][(b0 & 0x0F) as usize] |= bit;
        t[1][(b0 >> 4) as usize] |= bit;
        t[2][(b1 & 0x0F) as usize] |= bit;
        t[3][(b1 >> 4) as usize] |= bit;
        t[4][(b2 & 0x0F) as usize] |= bit;
        t[5][(b2 >> 4) as usize] |= bit;
        i += 1;
    }
    t
}

const S2_NIB_TABLES: [[u8; 16]; 6] = build_s2_nibble_tables();

#[cold]
#[inline(never)]
fn confirm_s2_mask(data: &[u8], base_q: usize, mut even_mask: u32, out: &mut Vec<u64>) {
    while even_mask != 0 {
        let lane = even_mask.trailing_zeros() as usize;
        even_mask &= even_mask - 1;
        let q = base_q + lane;
        confirm_s2_one(data, q, out);
    }
}

#[cold]
#[inline(never)]
fn confirm_s2_one(data: &[u8], q: usize, out: &mut Vec<u64>) {
    if q + 4 > data.len() {
        return;
    }
    let w = [data[q], data[q + 1], data[q + 2], data[q + 3]];
    // largest d first -> ascending bit positions
    for d in (1..=16u8).rev() {
        if S2_PATTERNS[(d - 1) as usize].bytes == w {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

#[inline(always)]
fn last_probe_s2(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 4) / 2) * 2
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_5n_inner(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    use std::arch::x86_64::*;

    let to = to.min(last_probe_s2(data.len()));
    let mut q = from + 2;
    if q > to {
        return;
    }
    let tbl_b0_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[0].as_ptr() as *const __m128i)
    });
    let tbl_b0_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[1].as_ptr() as *const __m128i)
    });
    let tbl_b1_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[2].as_ptr() as *const __m128i)
    });
    let tbl_b1_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[3].as_ptr() as *const __m128i)
    });
    let tbl_b2_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[4].as_ptr() as *const __m128i)
    });
    let low_nib = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    // Need q + 34 <= data.len() so loadu at q, q+1, q+2 (32 bytes each) are all strictly in bounds,
    // and q + 30 <= to so all 16 even lanes (q, q+2, ..., q+30) lie in (from, to].
    let ptr = data.as_ptr();
    while q + 30 <= to && q + 34 <= data.len() {
        // SAFETY: q + 34 <= data.len(), so ptr.add(q), ptr.add(q+1), ptr.add(q+2) each have >= 32 bytes.
        let v0 = unsafe { _mm256_loadu_si256(ptr.add(q) as *const __m256i) };
        let v1 = unsafe { _mm256_loadu_si256(ptr.add(q + 1) as *const __m256i) };
        let v2 = unsafe { _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i) };

        let m0_lo = _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0, low_nib));
        let m0_hi =
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0, 4), low_nib));
        let m1_lo = _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1, low_nib));
        let m1_hi =
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1, 4), low_nib));
        let m2_lo = _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2, low_nib));

        let m01 = _mm256_and_si256(_mm256_and_si256(m0_lo, m0_hi), _mm256_and_si256(m1_lo, m1_hi));
        let m = _mm256_and_si256(m01, m2_lo);

        let eq_zero = _mm256_cmpeq_epi8(m, zero);
        let hits = (!(_mm256_movemask_epi8(eq_zero) as u32)) & 0x5555_5555;
        if hits != 0 {
            confirm_s2_mask(data, q, hits, out);
        }
        q += 32;
    }
    while q <= to {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m = S2_NIB_TABLES[0][(b0 & 0x0F) as usize]
            & S2_NIB_TABLES[1][(b0 >> 4) as usize]
            & S2_NIB_TABLES[2][(b1 & 0x0F) as usize]
            & S2_NIB_TABLES[3][(b1 >> 4) as usize]
            & S2_NIB_TABLES[4][(b2 & 0x0F) as usize];
        if m != 0 {
            confirm_s2_one(data, q, out);
        }
        q += 2;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_6n_inner(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    use std::arch::x86_64::*;

    let to = to.min(last_probe_s2(data.len()));
    let mut q = from + 2;
    if q > to {
        return;
    }
    let tbl_b0_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[0].as_ptr() as *const __m128i)
    });
    let tbl_b0_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[1].as_ptr() as *const __m128i)
    });
    let tbl_b1_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[2].as_ptr() as *const __m128i)
    });
    let tbl_b1_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[3].as_ptr() as *const __m128i)
    });
    let tbl_b2_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[4].as_ptr() as *const __m128i)
    });
    let tbl_b2_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[5].as_ptr() as *const __m128i)
    });
    let low_nib = _mm256_set1_epi8(0x0F);
    let zero = _mm256_setzero_si256();

    let ptr = data.as_ptr();
    while q + 30 <= to && q + 34 <= data.len() {
        // SAFETY: q + 34 <= data.len() guarantees 32 bytes readable at q, q+1, q+2.
        let v0 = unsafe { _mm256_loadu_si256(ptr.add(q) as *const __m256i) };
        let v1 = unsafe { _mm256_loadu_si256(ptr.add(q + 1) as *const __m256i) };
        let v2 = unsafe { _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i) };

        let m0 = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0, low_nib)),
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0, 4), low_nib)),
        );
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1, low_nib)),
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1, 4), low_nib)),
        );
        let m2 = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2, low_nib)),
            _mm256_shuffle_epi8(tbl_b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2, 4), low_nib)),
        );

        let m = _mm256_and_si256(_mm256_and_si256(m0, m1), m2);
        let eq_zero = _mm256_cmpeq_epi8(m, zero);
        let hits = (!(_mm256_movemask_epi8(eq_zero) as u32)) & 0x5555_5555;
        if hits != 0 {
            confirm_s2_mask(data, q, hits, out);
        }
        q += 32;
    }
    while q <= to {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m = S2_NIB_TABLES[0][(b0 & 0x0F) as usize]
            & S2_NIB_TABLES[1][(b0 >> 4) as usize]
            & S2_NIB_TABLES[2][(b1 & 0x0F) as usize]
            & S2_NIB_TABLES[3][(b1 >> 4) as usize]
            & S2_NIB_TABLES[4][(b2 & 0x0F) as usize]
            & S2_NIB_TABLES[5][(b2 >> 4) as usize];
        if m != 0 {
            confirm_s2_one(data, q, out);
        }
        q += 2;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_6n_64b_inner(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    use std::arch::x86_64::*;

    let to = to.min(last_probe_s2(data.len()));
    let mut q = from + 2;
    if q > to {
        return;
    }
    let tbl_b0_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[0].as_ptr() as *const __m128i)
    });
    let tbl_b0_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[1].as_ptr() as *const __m128i)
    });
    let tbl_b1_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[2].as_ptr() as *const __m128i)
    });
    let tbl_b1_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[3].as_ptr() as *const __m128i)
    });
    let tbl_b2_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[4].as_ptr() as *const __m128i)
    });
    let tbl_b2_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[5].as_ptr() as *const __m128i)
    });
    let low_nib = _mm256_set1_epi8(0x0F);
    let even_byte_mask = _mm256_set1_epi16(0x00FF);

    let ptr = data.as_ptr();
    while q + 62 <= to && q + 66 <= data.len() {
        // SAFETY: q + 66 <= data.len() guarantees 32 bytes readable at q..q+34 and q+32..q+66.
        let v0a = unsafe { _mm256_loadu_si256(ptr.add(q) as *const __m256i) };
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(q + 1) as *const __m256i) };
        let v2a = unsafe { _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i) };
        let m0a = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0a, low_nib)),
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0a, 4), low_nib)),
        );
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1a, low_nib)),
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), low_nib)),
        );
        let m2a = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2a, low_nib)),
            _mm256_shuffle_epi8(tbl_b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2a, 4), low_nib)),
        );
        let ma = _mm256_and_si256(_mm256_and_si256(m0a, m1a), m2a);

        let v0b = unsafe { _mm256_loadu_si256(ptr.add(q + 32) as *const __m256i) };
        let v1b = unsafe { _mm256_loadu_si256(ptr.add(q + 33) as *const __m256i) };
        let v2b = unsafe { _mm256_loadu_si256(ptr.add(q + 34) as *const __m256i) };
        let m0b = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0b, low_nib)),
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0b, 4), low_nib)),
        );
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1b, low_nib)),
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), low_nib)),
        );
        let m2b = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2b, low_nib)),
            _mm256_shuffle_epi8(tbl_b2_hi, _mm256_and_si256(_mm256_srli_epi16(v2b, 4), low_nib)),
        );
        let mb = _mm256_and_si256(_mm256_and_si256(m0b, m1b), m2b);

        // Single vptest across 64 bytes (32 even probes)!
        let combined = _mm256_or_si256(ma, mb);
        if _mm256_testz_si256(combined, even_byte_mask) == 0 {
            let zero = _mm256_setzero_si256();
            let ha = (!(_mm256_movemask_epi8(_mm256_cmpeq_epi8(ma, zero)) as u32)) & 0x5555_5555;
            if ha != 0 {
                confirm_s2_mask(data, q, ha, out);
            }
            let hb = (!(_mm256_movemask_epi8(_mm256_cmpeq_epi8(mb, zero)) as u32)) & 0x5555_5555;
            if hb != 0 {
                confirm_s2_mask(data, q + 32, hb, out);
            }
        }
        q += 64;
    }
    while q <= to {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m = S2_NIB_TABLES[0][(b0 & 0x0F) as usize]
            & S2_NIB_TABLES[1][(b0 >> 4) as usize]
            & S2_NIB_TABLES[2][(b1 & 0x0F) as usize]
            & S2_NIB_TABLES[3][(b1 >> 4) as usize]
            & S2_NIB_TABLES[4][(b2 & 0x0F) as usize]
            & S2_NIB_TABLES[5][(b2 >> 4) as usize];
        if m != 0 {
            confirm_s2_one(data, q, out);
        }
        q += 2;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_avx2_5n_64b_inner(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    use std::arch::x86_64::*;

    let to = to.min(last_probe_s2(data.len()));
    let mut q = from + 2;
    if q > to {
        return;
    }
    let tbl_b0_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[0].as_ptr() as *const __m128i)
    });
    let tbl_b0_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[1].as_ptr() as *const __m128i)
    });
    let tbl_b1_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[2].as_ptr() as *const __m128i)
    });
    let tbl_b1_hi = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[3].as_ptr() as *const __m128i)
    });
    let tbl_b2_lo = _mm256_broadcastsi128_si256(unsafe {
        _mm_loadu_si128(S2_NIB_TABLES[4].as_ptr() as *const __m128i)
    });
    let low_nib = _mm256_set1_epi8(0x0F);
    let even_byte_mask = _mm256_set1_epi16(0x00FF);

    let ptr = data.as_ptr();
    while q + 62 <= to && q + 66 <= data.len() {
        // SAFETY: q + 66 <= data.len() guarantees 32 bytes readable at q..q+34 and q+32..q+66.
        let v0a = unsafe { _mm256_loadu_si256(ptr.add(q) as *const __m256i) };
        let v1a = unsafe { _mm256_loadu_si256(ptr.add(q + 1) as *const __m256i) };
        let v2a = unsafe { _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i) };
        let m0a = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0a, low_nib)),
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0a, 4), low_nib)),
        );
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1a, low_nib)),
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1a, 4), low_nib)),
        );
        let m2a = _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2a, low_nib));
        let ma = _mm256_and_si256(_mm256_and_si256(m0a, m1a), m2a);

        let v0b = unsafe { _mm256_loadu_si256(ptr.add(q + 32) as *const __m256i) };
        let v1b = unsafe { _mm256_loadu_si256(ptr.add(q + 33) as *const __m256i) };
        let v2b = unsafe { _mm256_loadu_si256(ptr.add(q + 34) as *const __m256i) };
        let m0b = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b0_lo, _mm256_and_si256(v0b, low_nib)),
            _mm256_shuffle_epi8(tbl_b0_hi, _mm256_and_si256(_mm256_srli_epi16(v0b, 4), low_nib)),
        );
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(tbl_b1_lo, _mm256_and_si256(v1b, low_nib)),
            _mm256_shuffle_epi8(tbl_b1_hi, _mm256_and_si256(_mm256_srli_epi16(v1b, 4), low_nib)),
        );
        let m2b = _mm256_shuffle_epi8(tbl_b2_lo, _mm256_and_si256(v2b, low_nib));
        let mb = _mm256_and_si256(_mm256_and_si256(m0b, m1b), m2b);

        let combined = _mm256_or_si256(ma, mb);
        if _mm256_testz_si256(combined, even_byte_mask) == 0 {
            let zero = _mm256_setzero_si256();
            let ha = (!(_mm256_movemask_epi8(_mm256_cmpeq_epi8(ma, zero)) as u32)) & 0x5555_5555;
            if ha != 0 {
                confirm_s2_mask(data, q, ha, out);
            }
            let hb = (!(_mm256_movemask_epi8(_mm256_cmpeq_epi8(mb, zero)) as u32)) & 0x5555_5555;
            if hb != 0 {
                confirm_s2_mask(data, q + 32, hb, out);
            }
        }
        q += 64;
    }
    while q <= to {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m = S2_NIB_TABLES[0][(b0 & 0x0F) as usize]
            & S2_NIB_TABLES[1][(b0 >> 4) as usize]
            & S2_NIB_TABLES[2][(b1 & 0x0F) as usize]
            & S2_NIB_TABLES[3][(b1 >> 4) as usize]
            & S2_NIB_TABLES[4][(b2 & 0x0F) as usize];
        if m != 0 {
            confirm_s2_one(data, q, out);
        }
        q += 2;
    }
}

pub fn find_avx2_5n(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_5n_inner(data, 0, data.len(), out) };
        return;
    }
    find_f4_scalar(data, out);
}

pub fn find_avx2_5n_64b(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_5n_64b_inner(data, 0, data.len(), out) };
        return;
    }
    find_f4_scalar(data, out);
}

pub fn find_avx2_5n_64b_range(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_5n_64b_inner(data, from, to, out) };
        return;
    }
    find_f4_scalar_range(data, from, to, out);
}

pub fn find_avx2_6n(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_6n_inner(data, 0, data.len(), out) };
        return;
    }
    find_f4_scalar(data, out);
}

pub fn find_avx2_6n_64b(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_6n_64b_inner(data, 0, data.len(), out) };
        return;
    }
    find_f4_scalar(data, out);
}

pub fn find_avx2_6n_64b_range(data: &[u8], from: usize, to: usize, out: &mut Vec<u64>) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: runtime feature check guarantees AVX2 support.
        unsafe { find_avx2_6n_64b_inner(data, from, to, out) };
        return;
    }
    find_f4_scalar_range(data, from, to, out);
}

/// Exact exhaustive finder verification (Rule 0).
pub fn verify_finders() -> Result<usize, String> {
    let mut checks = 0usize;
    let mut ref_out = Vec::new();
    let mut f4_out = Vec::new();
    let mut a5_out = Vec::new();
    let mut a5_64_out = Vec::new();
    let mut a6_out = Vec::new();
    let mut a64_out = Vec::new();

    // 1. Exhaustive: 2 magics x 8 bit shifts x 4 byte alignments x 4 fills x lengths 0..=80
    for &magic in &[BLOCK_MAGIC, END_MAGIC] {
        for &fill in &[0x00u8, 0xFF, 0xAA, 0x55] {
            for align in 0..4usize {
                for shift in 0..8usize {
                    for len in 0..=80usize {
                        let mut buf = vec![fill; len];
                        let bit = (align * 8 + shift) as u64;
                        if bit + 48 <= (len as u64) * 8 {
                            for k in 0..48u64 {
                                let b = ((magic >> (47 - k)) & 1) as u8;
                                let p = (bit + k) as usize;
                                let byte = p / 8;
                                let bi = 7 - (p % 8);
                                if b == 1 {
                                    buf[byte] |= 1 << bi;
                                } else {
                                    buf[byte] &= !(1 << bi);
                                }
                            }
                        }
                        find_f0_ref(&buf, &mut ref_out);
                        find_f4_scalar(&buf, &mut f4_out);
                        find_avx2_5n(&buf, &mut a5_out);
                        find_avx2_5n_64b(&buf, &mut a5_64_out);
                        find_avx2_6n(&buf, &mut a6_out);
                        find_avx2_6n_64b(&buf, &mut a64_out);
                        if f4_out != ref_out
                            || a5_out != ref_out
                            || a5_64_out != ref_out
                            || a6_out != ref_out
                            || a64_out != ref_out
                        {
                            return Err(format!(
                                "finder mismatch magic={magic:#x} fill={fill:#x} align={align} shift={shift} len={len}: ref={ref_out:?} f4={f4_out:?} a5={a5_out:?} a5_64={a5_64_out:?} a6={a6_out:?} a64={a64_out:?}"
                            ));
                        }
                        checks += 1;
                    }
                }
            }
        }
    }

    // 2. Disjoint stripe-split test across 256 KiB pseudo-random buffer with planted magics
    let mut rng = 0x1234_5678_9ABC_DEF0u64;
    let mut big = vec![0u8; 262_144];
    for b in &mut big {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *b = (rng >> 56) as u8;
    }
    // Plant 128 BLOCK_MAGICs at varied byte & bit offsets (including 32/64-byte boundaries)
    for idx in 0..128usize {
        let bit = ((idx * 1999 + 17) * 8 + (idx % 8)) as u64;
        if bit + 48 <= (big.len() as u64) * 8 {
            for k in 0..48u64 {
                let b = ((BLOCK_MAGIC >> (47 - k)) & 1) as u8;
                let p = (bit + k) as usize;
                let byte = p / 8;
                let bi = 7 - (p % 8);
                if b == 1 {
                    big[byte] |= 1 << bi;
                } else {
                    big[byte] &= !(1 << bi);
                }
            }
        }
    }
    find_f0_ref(&big, &mut ref_out);
    find_f4_scalar(&big, &mut f4_out);
    find_avx2_5n(&big, &mut a5_out);
    find_avx2_5n_64b(&big, &mut a5_64_out);
    find_avx2_6n(&big, &mut a6_out);
    find_avx2_6n_64b(&big, &mut a64_out);
    if f4_out != ref_out
        || a5_out != ref_out
        || a5_64_out != ref_out
        || a6_out != ref_out
        || a64_out != ref_out
    {
        return Err(format!(
            "random 256KiB mismatch: ref={} f4={} a5={} a5_64={} a6={} a64={}",
            ref_out.len(),
            f4_out.len(),
            a5_out.len(),
            a5_64_out.len(),
            a6_out.len(),
            a64_out.len()
        ));
    }
    // Verify disjoint stride-2 splits (both 5n_64b and 6n_64b)
    let mut split_out = Vec::new();
    let mut split5_out = Vec::new();
    let cuts = [0usize, 1024, 65536, 131072, 200000, big.len()];
    for w in cuts.windows(2) {
        find_avx2_6n_64b_range(&big, w[0], w[1], &mut split_out);
        find_avx2_5n_64b_range(&big, w[0], w[1], &mut split5_out);
    }
    if split_out != ref_out || split5_out != ref_out {
        return Err(format!(
            "disjoint stripe split mismatch: got 6n={} 5n={} want {}",
            split_out.len(),
            split5_out.len(),
            ref_out.len()
        ));
    }
    checks += 2;
    Ok(checks)
}
