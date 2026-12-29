//! `J_1`, `J_2`, `J_4`: for every bit position, the distance to the position exactly 1, 2, 4
//! codewords later, under one canonical table. Research kernel (raw pointers, AVX2 + BMI2).
use crate::a::huff::Huff;
use std::arch::x86_64::*;

/// Distances of `POISON` or more: a code longer than 10 bits is on the way.
pub const POISON: u8 = 0x40;
/// Positions a segment may cover before it restarts.
pub const CAP: usize = 4096;

/// A table's code lengths as thresholds on the window at a position.
#[derive(Clone, Copy, Default)]
#[repr(C, align(32))]
pub struct Steps {
    /// by the window's top 4 bits: the shortest length not excluded by lengths up to 4
    nib: [u8; 16],
    /// `last8[k]`: the greatest top byte (sign-biased) whose code is at most `5 + k` bits
    last8: [i8; 4],
    /// the same for 9 and 10 bits, on window bits 2..10
    last10: [i8; 2],
    /// whether every code over 8 bits starts `11` (so window bits 2..10 decide its length)
    pub ok: bool,
}

impl Steps {
    pub fn new(h: &Huff) -> Steps {
        let min = h.min_len;
        // one past the last window of `bits` bits whose code has at most `l` bits
        let end = |l: u32, bits: u32| -> i64 {
            if l < min { 0 } else { ((h.limit[l as usize] as i64 + 1) << (bits - l)).min(1 << bits) }
        };
        let mut s = Steps::default();
        for n in 0..16i64 {
            let mut len = min.min(5);
            for l in min..5 {
                len += (n >= end(l, 4)) as u32;
            }
            s.nib[n as usize] = len as u8;
        }
        for k in 0..4 {
            // below the shortest length nothing fits: every window is past the end
            s.last8[k as usize] = ((end(5 + k, 8) - 1).max(0) as u8 ^ 0x80) as i8;
        }
        for k in 0..2 {
            s.last10[k as usize] = (((end(9 + k, 10) - 1) & 255) as u8 ^ 0x80) as i8;
        }
        // a window of 0 is a shortest code, so a table whose shortest code is over 5 bits
        // would misread it; those tables have single-symbol entries and stay on arm A
        s.ok = min <= 5 && end(8, 8) >= 0xc0 && end(9, 10) > 0x300 && end(10, 10) > 0x300;
        s
    }
}

#[repr(C, align(64))]
pub struct Jumps {
    pub j1: [u8; CAP + 128],
    pub j2: [u8; CAP + 128],
    pub j4: [u8; CAP + 128],
}

/// Positions computed (`j1` to `f`; `j2` and `j4` lag it by lookahead).
#[derive(Clone, Copy)]
pub struct Fill {
    pub f: usize,
}

impl Fill {
    /// Every one of `j1`, `j2`, `j4` is valid below this.
    #[inline(always)]
    pub fn ready(self) -> usize {
        self.f.saturating_sub(64)
    }
}

/// Another 128 positions, from the 16 bytes at `src + f / 8`.
#[target_feature(enable = "avx2,bmi2")]
#[inline]
pub unsafe fn extend<const D: usize>(s: &Steps, src: *const u8, j: &mut Jumps, fill: &mut Fill) {
    let f = fill.f;
    debug_assert!(f + 128 <= CAP + 128);
    let b = src.add(f / 8);
    let v0 = _mm_loadu_si128(b as *const __m128i);
    let v1 = _mm_loadu_si128(b.add(1) as *const __m128i);
    let v2 = _mm_loadu_si128(b.add(2) as *const __m128i);
    let m4 = _mm_set1_epi8(15);
    // low lane: windows at bit offset 0 of each byte; high lane: at bit offset 4
    let at4 = |a: __m128i, b: __m128i| {
        _mm_or_si128(_mm_andnot_si128(m4, _mm_slli_epi16::<4>(a)), _mm_and_si128(m4, _mm_srli_epi16::<4>(b)))
    };
    let mut x = _mm256_set_m128i(at4(v0, v1), v0);
    let mut y = _mm256_set_m128i(at4(v1, v2), v1);
    let zero = _mm256_setzero_si256();
    let bias = _mm256_set1_epi8(-128);
    let mut w = [zero; 6];
    for k in 0..6 {
        w[k] = _mm256_xor_si256(x, bias);
        if k < 5 {
            x = _mm256_sub_epi8(_mm256_add_epi8(x, x), _mm256_cmpgt_epi8(zero, y));
            y = _mm256_add_epi8(y, y);
        }
    }
    let nib = _mm256_broadcastsi128_si256(_mm_load_si128(s.nib.as_ptr() as *const __m128i));
    let t = |v: i8| _mm256_set1_epi8(v);
    let (t5, t6, t7, t8) = (t(s.last8[0]), t(s.last8[1]), t(s.last8[2]), t(s.last8[3]));
    let (t9, t10) = (t(s.last10[0]), t(s.last10[1]));
    let m4 = _mm256_set1_epi8(15);
    let hi8 = _mm256_set1_epi8(8);
    let poison = _mm256_set1_epi8(POISON as i8);
    let mut r = [zero; 4];
    for k in 0..4 {
        let x = w[k];
        let z = w[k + 2];
        let n = _mm256_xor_si256(_mm256_and_si256(_mm256_srli_epi16::<4>(x), m4), hi8);
        let mut len = _mm256_shuffle_epi8(nib, n);
        len = _mm256_sub_epi8(len, _mm256_cmpgt_epi8(x, t5));
        len = _mm256_sub_epi8(len, _mm256_cmpgt_epi8(x, t6));
        len = _mm256_sub_epi8(len, _mm256_cmpgt_epi8(x, t7));
        let long = _mm256_cmpgt_epi8(x, t8);
        // 9 bits: long; 10: long and past the 9-bit codes; more: poison
        len = _mm256_sub_epi8(len, long);
        len = _mm256_sub_epi8(len, _mm256_and_si256(_mm256_cmpgt_epi8(z, t9), long));
        len = _mm256_or_si256(len, _mm256_and_si256(_mm256_and_si256(_mm256_cmpgt_epi8(z, t10), long), poison));
        r[k] = len;
    }
    let a = _mm256_unpacklo_epi8(r[0], r[1]);
    let bb = _mm256_unpackhi_epi8(r[0], r[1]);
    let c = _mm256_unpacklo_epi8(r[2], r[3]);
    let d = _mm256_unpackhi_epi8(r[2], r[3]);
    let ord = _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7);
    let p1 = j.j1.as_mut_ptr();
    let st = |i: usize, u: __m256i| {
        _mm256_store_si256(p1.add(f + 32 * i) as *mut __m256i, _mm256_permutevar8x32_epi32(u, ord))
    };
    st(0, _mm256_unpacklo_epi16(a, c));
    st(1, _mm256_unpackhi_epi16(a, c));
    st(2, _mm256_unpacklo_epi16(bb, d));
    st(3, _mm256_unpackhi_epi16(bb, d));
    let f1 = f + 128;
    if D == 1 {
        fill.f = f1;
        return;
    }
    // j2 on [f - 32, f1 - 32), j4 on [f - 64, f1 - 64)
    let iota = _mm256_broadcastsi128_si256(_mm_setr_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15));
    let c70 = _mm256_set1_epi8(0x70);
    let c16 = _mm256_set1_epi8(16);
    let p2 = j.j2.as_mut_ptr();
    let p4 = j.j4.as_mut_ptr();
    let ld = |p: *const u8, i: usize| _mm256_loadu_si256(p.add(i) as *const __m256i);
    let mut i = f.saturating_sub(32);
    while i < f1 - 32 {
        let l = ld(p1, i);
        let n = ld(p1, i + 16);
        let ix = _mm256_add_epi8(iota, l);
        let u = _mm256_shuffle_epi8(l, _mm256_adds_epu8(ix, c70));
        let v = _mm256_shuffle_epi8(n, _mm256_sub_epi8(ix, c16));
        _mm256_store_si256(p2.add(i) as *mut __m256i, _mm256_adds_epu8(l, _mm256_or_si256(u, v)));
        i += 32;
    }
    if D == 2 {
        fill.f = f1;
        return;
    }
    let mut i = f.saturating_sub(64);
    while i < f1 - 64 {
        let l = ld(p2, i);
        let n = ld(p2, i + 16);
        let o = ld(p2, i + 32);
        let ix = _mm256_adds_epu8(iota, l);
        let iy = _mm256_sub_epi8(ix, c16);
        let iz = _mm256_sub_epi8(iy, c16);
        let u = _mm256_shuffle_epi8(l, _mm256_adds_epu8(ix, c70));
        let v = _mm256_shuffle_epi8(n, _mm256_adds_epu8(iy, c70));
        let q = _mm256_shuffle_epi8(o, _mm256_adds_epu8(iz, c70));
        let sum = _mm256_or_si256(_mm256_or_si256(u, v), q);
        _mm256_store_si256(p4.add(i) as *mut __m256i, _mm256_adds_epu8(l, sum));
        i += 32;
    }
    fill.f = f1;
}
