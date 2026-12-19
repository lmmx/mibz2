//! Research only (`big-leap-wire`): branchless AVX2 `vpmaskmovd` forward wiring for `OutQ`.
//!
//! Collapses `fill_fwd_overlap`'s 5-branch `n >= 8 / >= 4 / >= 2 / == 3 / == 1` cascade into a
//! single `n <= 8` branch using `_mm256_cvtepu16_epi32` + `_mm256_maskstore_epi32`, targeting
//! `wiring`'s 10.2–12.6% branch mispredict rate (25–42% Bad Speculation on i9 `stage-counters-i9`).

#[cfg(target_arch = "x86_64")]
#[repr(align(32))]
struct Masks([[i32; 8]; 9]);

#[cfg(target_arch = "x86_64")]
static MASK_TABLE: Masks = Masks([
    [0, 0, 0, 0, 0, 0, 0, 0],
    [-1, 0, 0, 0, 0, 0, 0, 0],
    [-1, -1, 0, 0, 0, 0, 0, 0],
    [-1, -1, -1, 0, 0, 0, 0, 0],
    [-1, -1, -1, -1, 0, 0, 0, 0],
    [-1, -1, -1, -1, -1, 0, 0, 0],
    [-1, -1, -1, -1, -1, -1, 0, 0],
    [-1, -1, -1, -1, -1, -1, -1, 0],
    [-1, -1, -1, -1, -1, -1, -1, -1],
]);

/// Branchless AVX2 `vpmaskmovd` forward fill for `1 <= dst.len() <= 8` when `cur.len() >= 16`.
///
/// Safe wrapper: verifies `n <= 8` and `cur.len() >= 16` before calling the AVX2 kernel.
#[inline(always)]
pub(super) fn try_fill_fwd_short_avx2(dst: &mut [u32], cur: &[u8], hi: u32) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        let n = dst.len();
        if n <= 8 && cur.len() >= 16 {
            // SAFETY: `n <= 8` guarantees `MASK_TABLE.0[n]` is in bounds and has `-1` only in
            // lanes `0..n`, so `_mm256_maskstore_epi32` writes strictly within `dst[..n]` (and
            // never faults on masked-off lanes per Intel SDM `VPMASKMOVD`). `cur.len() >= 16`
            // guarantees `_mm_loadu_si128` reads strictly within `cur`.
            unsafe {
                fill_fwd_short_avx2_inner(dst.as_mut_ptr(), cur.as_ptr(), n, hi);
            }
            return true;
        }
    }
    let _ = (dst, cur, hi);
    false
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill_fwd_short_avx2_inner(dst: *mut u32, src: *const u8, n: usize, hi: u32) {
    use std::arch::x86_64::*;
    let raw = _mm_loadu_si128(src as *const __m128i);
    let wide = _mm256_cvtepu16_epi32(raw);
    let hiv = _mm256_set1_epi32(hi as i32);
    let vals = _mm256_or_si256(wide, hiv);
    let mask = _mm256_load_si256(MASK_TABLE.0.as_ptr().add(n) as *const __m256i);
    _mm256_maskstore_epi32(dst as *mut i32, mask, vals);
}
