//! Branch-misprediction copied-kernel screen for Open's spelling hot loops.
//!
//! Coordinates with `hot-loop-chain-spelling` (#3721, keepers `P6`/`T5`): every variant is
//! measured against BOTH verbatim (`P0`/`T0`) AND the `#3721` keepers (`P6`/`T5`) on all
//! 233 Open Wikidata blocks in both `default` and `jcc32` builds.
//!
//! Track P (`Program::spell`):
//!   P0   verbatim safe copy
//!   P6   #3721 keeper (2x in-loop LONG + AVX2 32B/64B LONG copy)
//!   PB1  P6 + branchless `l0 != LONG` select + branch-reduced `copy_long_avx2_br`
//!   PB2  Two-pass page-batched branchless dispatch (1x): Pass 1 copies 16B & computes
//!        `step = cmov(is_long, end-start, l)` from the already-loaded XMM register,
//!        appending `(dst_p, raw_u64)` to an L1 stack buffer with zero inline/LONG branches;
//!        Pass 2 copies the ~16 LONGs per page into L1-hot `dst_p`.
//!   PB3  2x-unrolled two-pass page-batched branchless dispatch
//!   PB4  Two-pass page-batched + size-bucketed Pass 2 (`17..=32` branchless 2x16B, `>32` AVX2 loop)
//!   PB5  1x scalar loop (`6.43%` LONG rate vs `10.86%` in 2x, no `l0 != LONG`) + branch-reduced LONG
//!
//! Track T (`out_tail_tour` direct + evacuation):
//!   T0   verbatim copy
//!   T5   #3721 keeper (outlined 2x in-loop LONG + AVX2 32B/64B LONG copy)
//!   TB1..TB5  Track T counterparts of PB1..PB5.

mod base;

use base::{
    edges_as_bytes_mut, load_prog, load_tour, long_word, long_word_unchecked, p0, p6, page_start,
    run_prog_with, shared_evacuate_to_edges_u16, spell_tail_checked, t0, t5, ProgBlock, TourBlock,
    INLINE, LONG, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES,
};
use std::time::Instant;

#[cold]
#[inline(never)]
unsafe fn copy_small_cold(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

/// Branch-reduced AVX2 LONG copy:
/// - `17..=32`: branchless 2x16B overlapping copy
/// - `> 32`: single 32B loop + overlapping 32B tail (eliminates the 50/50 `if i + 32 <= len` branch)
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_br(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 32 {
        if len >= 16 {
            let v0 = _mm_loadu_si128(src as *const __m128i);
            let v1 = _mm_loadu_si128(src.add(len - 16) as *const __m128i);
            _mm_storeu_si128(dst as *mut __m128i, v0);
            _mm_storeu_si128(dst.add(len - 16) as *mut __m128i, v1);
        } else {
            copy_small_cold(dst, src, len);
        }
        return;
    }
    let mut i = 0usize;
    while i + 32 < len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        i += 32;
    }
    let vt = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vt);
}

/// Unconditional `> 32` AVX2 copy for size-bucketed Pass 2b (no `<= 32` branch).
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_gt32(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    let mut i = 0usize;
    while i + 32 < len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        i += 32;
    }
    let vt = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vt);
}

/// Branchless `16..=64` (61.3% of LONG words) via 4 overlapping 16B XMM loads/stores with a
/// single `cmov` (`a = (len - 16).min(16)`), plus 64B-stepped AVX2 loop + 64B tail for `> 64`.
/// Eliminates the unpredictable `len <= 32` branch and `if i + 32 <= len` branch completely.
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_bl64(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 64 {
        if len >= 16 {
            let a = (len - 16).min(16);
            let e1 = len - 16 - a;
            let e2 = len - 16;
            let v0 = _mm_loadu_si128(src as *const __m128i);
            let v1 = _mm_loadu_si128(src.add(a) as *const __m128i);
            let v2 = _mm_loadu_si128(src.add(e1) as *const __m128i);
            let v3 = _mm_loadu_si128(src.add(e2) as *const __m128i);
            _mm_storeu_si128(dst as *mut __m128i, v0);
            _mm_storeu_si128(dst.add(a) as *mut __m128i, v1);
            _mm_storeu_si128(dst.add(e1) as *mut __m128i, v2);
            _mm_storeu_si128(dst.add(e2) as *mut __m128i, v3);
        } else {
            copy_small_cold(dst, src, len);
        }
        return;
    }
    let mut i = 0usize;
    while i + 64 < len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
        i += 64;
    }
    let vt0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
    let vt1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, vt0);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vt1);
}

/// Branchless `16..=64` (4x16B) + branchless `65..=128` (4x32B) = 76.7% of LONG words with zero
/// loop branches, plus 64B-stepped AVX2 loop + 64B tail for `> 128`.
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_bl128(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 64 {
        if len >= 16 {
            let a = (len - 16).min(16);
            let e1 = len - 16 - a;
            let e2 = len - 16;
            let v0 = _mm_loadu_si128(src as *const __m128i);
            let v1 = _mm_loadu_si128(src.add(a) as *const __m128i);
            let v2 = _mm_loadu_si128(src.add(e1) as *const __m128i);
            let v3 = _mm_loadu_si128(src.add(e2) as *const __m128i);
            _mm_storeu_si128(dst as *mut __m128i, v0);
            _mm_storeu_si128(dst.add(a) as *mut __m128i, v1);
            _mm_storeu_si128(dst.add(e1) as *mut __m128i, v2);
            _mm_storeu_si128(dst.add(e2) as *mut __m128i, v3);
        } else {
            copy_small_cold(dst, src, len);
        }
        return;
    }
    if len <= 128 {
        let v0 = _mm256_loadu_si256(src as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
        let v2 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
        let v3 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst as *mut __m256i, v0);
        _mm256_storeu_si256(dst.add(32) as *mut __m256i, v1);
        _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, v2);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, v3);
        return;
    }
    let mut i = 0usize;
    while i + 64 < len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
        i += 64;
    }
    let vt0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
    let vt1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, vt0);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vt1);
}

#[inline(always)]
unsafe fn spell_prog_tail(
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    page: &[u8],
    pos: usize,
    mut d: usize,
    dst: &mut [u8],
) -> Option<usize> {
    for pair in page[pos..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        let bytes = if len == LONG {
            long_word(&slots[w], long)
        } else {
            &slots[w][..usize::from(len)]
        };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
        d += bytes.len();
    }
    Some(d)
}

// ---------------- PB1: P6 + branchless l0!=LONG + branch-reduced AVX2 LONG ----------------
mod pb1 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn pb1_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = p_base.add(p_len);
        let pair_end = p_base.add(p_len.saturating_sub(3));
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut d = 0usize;

        if p_len * (INLINE / 2) <= dst_len {
            let mut dst_p = d_base;
            while p_cur < pair_end {
                let pair = u32::from_le((p_cur as *const u32).read_unaligned());
                let w0 = (pair & 0xFFFF) as usize;
                let w1 = (pair >> 16) as usize;
                let l0 = *w_ptr.add(w0);
                let l1 = *w_ptr.add(w1);
                if ((l0 | l1) & 0x80) == 0 {
                    std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_p, INLINE);
                    dst_p = dst_p.add(usize::from(l0));
                    std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst_p, INLINE);
                    dst_p = dst_p.add(usize::from(l1));
                    p_cur = p_cur.add(4);
                    continue;
                }
                // Branchless l0 != LONG: unconditionally copy 16B of w0 (always in bounds since
                // remaining codes * INLINE <= remaining dst), then cmov-advance if l0 != LONG.
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_p, INLINE);
                let first_short = l0 != LONG;
                dst_p = dst_p.add(if first_short { usize::from(l0) } else { 0 });
                p_cur = p_cur.add(if first_short { 2 } else { 0 });
                let w = if first_short { w1 } else { w0 };
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let cur_d = dst_p.offset_from(d_base) as usize;
                let end = cur_d + blen;
                if end > dst_len {
                    return None;
                }
                copy_long_avx2_br(dst_p, src, blen);
                dst_p = d_base.add(end);
                p_cur = p_cur.add(2);
                let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                if end + rem_codes * INLINE > dst_len {
                    d = end;
                    break;
                }
            }
            if d == 0 {
                d = dst_p.offset_from(d_base) as usize;
            }
        }
        let pos = p_cur.offset_from(p_base) as usize;
        spell_prog_tail(slots, widths, long, page, pos, d, dst)
    }

    pub fn run_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { pb1_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// ---------------- PB2: Two-pass page-batched branchless dispatch (1x) ----------------
mod pb2 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn pb2_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        use std::arch::x86_64::*;
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = p_base.add(p_len);
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut dst_p = d_base;
        if dst_len >= INLINE {
            let safe_dst = d_base.add(dst_len - INLINE);
            let dst_end = d_base.add(dst_len);
            // Stack buffer for up to PAGE_CODES+1 deferred LONG copies (L1-resident).
            let mut long_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
            let mut long_raw = [0u64; PAGE_CODES + 1];
            let mut long_cnt = 0usize;

            while p_cur < p_end && dst_p <= safe_dst {
                let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                let l = *w_ptr.add(w);
                let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                _mm_storeu_si128(dst_p as *mut __m128i, v);
                let raw = _mm_cvtsi128_si64(v) as u64;
                let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
                let is_long = l == LONG;
                *long_dst.get_unchecked_mut(long_cnt) = dst_p;
                *long_raw.get_unchecked_mut(long_cnt) = raw;
                long_cnt += is_long as usize;
                let step = if is_long { blen } else { usize::from(l) };
                dst_p = dst_p.add(step);
                p_cur = p_cur.add(2);
            }
            if dst_p > dst_end {
                return None;
            }
            // Pass 2: copy only the deferred LONG words into L1-hot `dst_p` slots.
            for i in 0..long_cnt {
                let lp = *long_dst.get_unchecked(i);
                let raw = *long_raw.get_unchecked(i);
                let start = raw as u32 as usize;
                let end = (raw >> 32) as u32 as usize;
                copy_long_avx2_br(lp, l_ptr.add(start), end - start);
            }
        }
        let d = dst_p.offset_from(d_base) as usize;
        let pos = p_cur.offset_from(p_base) as usize;
        spell_prog_tail(slots, widths, long, page, pos, d, dst)
    }

    pub fn run_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { pb2_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// ---------------- PB3: 2x-unrolled two-pass page-batched branchless dispatch ----------------
mod pb3 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn pb3_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        use std::arch::x86_64::*;
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = p_base.add(p_len);
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut dst_p = d_base;
        if dst_len >= INLINE {
            let safe_dst = d_base.add(dst_len - INLINE);
            let dst_end = d_base.add(dst_len);
            let mut long_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 2];
            let mut long_raw = [0u64; PAGE_CODES + 2];
            let mut long_cnt = 0usize;

            let pair_end = p_base.add(p_len.saturating_sub(3));
            while p_cur < pair_end && dst_p <= safe_dst {
                let pair = u32::from_le((p_cur as *const u32).read_unaligned());
                let w0 = (pair & 0xFFFF) as usize;
                let w1 = (pair >> 16) as usize;
                let l0 = *w_ptr.add(w0);
                let l1 = *w_ptr.add(w1);
                let v0 = _mm_loadu_si128(s_ptr.add(w0) as *const __m128i);
                let v1 = _mm_loadu_si128(s_ptr.add(w1) as *const __m128i);

                _mm_storeu_si128(dst_p as *mut __m128i, v0);
                let raw0 = _mm_cvtsi128_si64(v0) as u64;
                let blen0 = ((raw0 >> 32) as u32).wrapping_sub(raw0 as u32) as usize;
                let is_l0 = l0 == LONG;
                *long_dst.get_unchecked_mut(long_cnt) = dst_p;
                *long_raw.get_unchecked_mut(long_cnt) = raw0;
                long_cnt += is_l0 as usize;
                dst_p = dst_p.add(if is_l0 { blen0 } else { usize::from(l0) });
                p_cur = p_cur.add(2);

                if dst_p > safe_dst {
                    break;
                }
                _mm_storeu_si128(dst_p as *mut __m128i, v1);
                let raw1 = _mm_cvtsi128_si64(v1) as u64;
                let blen1 = ((raw1 >> 32) as u32).wrapping_sub(raw1 as u32) as usize;
                let is_l1 = l1 == LONG;
                *long_dst.get_unchecked_mut(long_cnt) = dst_p;
                *long_raw.get_unchecked_mut(long_cnt) = raw1;
                long_cnt += is_l1 as usize;
                dst_p = dst_p.add(if is_l1 { blen1 } else { usize::from(l1) });
                p_cur = p_cur.add(2);
            }
            while p_cur < p_end && dst_p <= safe_dst {
                let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                let l = *w_ptr.add(w);
                let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                _mm_storeu_si128(dst_p as *mut __m128i, v);
                let raw = _mm_cvtsi128_si64(v) as u64;
                let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
                let is_long = l == LONG;
                *long_dst.get_unchecked_mut(long_cnt) = dst_p;
                *long_raw.get_unchecked_mut(long_cnt) = raw;
                long_cnt += is_long as usize;
                dst_p = dst_p.add(if is_long { blen } else { usize::from(l) });
                p_cur = p_cur.add(2);
            }
            if dst_p > dst_end {
                return None;
            }
            for i in 0..long_cnt {
                let lp = *long_dst.get_unchecked(i);
                let raw = *long_raw.get_unchecked(i);
                let start = raw as u32 as usize;
                let end = (raw >> 32) as u32 as usize;
                copy_long_avx2_br(lp, l_ptr.add(start), end - start);
            }
        }
        let d = dst_p.offset_from(d_base) as usize;
        let pos = p_cur.offset_from(p_base) as usize;
        spell_prog_tail(slots, widths, long, page, pos, d, dst)
    }

    pub fn run_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { pb3_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// ---------------- PB4: Two-pass page-batched + size-bucketed Pass 2 (<=32 vs >32) ----------------
mod pb4 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn pb4_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        use std::arch::x86_64::*;
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = p_base.add(p_len);
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut dst_p = d_base;
        if dst_len >= INLINE {
            let safe_dst = d_base.add(dst_len - INLINE);
            let dst_end = d_base.add(dst_len);
            let mut sm_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
            let mut sm_raw = [0u64; PAGE_CODES + 1];
            let mut sm_cnt = 0usize;
            let mut bg_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
            let mut bg_raw = [0u64; PAGE_CODES + 1];
            let mut bg_cnt = 0usize;

            while p_cur < p_end && dst_p <= safe_dst {
                let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                let l = *w_ptr.add(w);
                let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                _mm_storeu_si128(dst_p as *mut __m128i, v);
                let raw = _mm_cvtsi128_si64(v) as u64;
                let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
                let is_long = l == LONG;
                let is_big = blen > 32;
                *sm_dst.get_unchecked_mut(sm_cnt) = dst_p;
                *sm_raw.get_unchecked_mut(sm_cnt) = raw;
                sm_cnt += (is_long & !is_big) as usize;
                *bg_dst.get_unchecked_mut(bg_cnt) = dst_p;
                *bg_raw.get_unchecked_mut(bg_cnt) = raw;
                bg_cnt += (is_long & is_big) as usize;
                dst_p = dst_p.add(if is_long { blen } else { usize::from(l) });
                p_cur = p_cur.add(2);
            }
            if dst_p > dst_end {
                return None;
            }
            // Pass 2a: 17..=32 (or <16 safety fallback): branchless 2x16B copy for >=16.
            for i in 0..sm_cnt {
                let lp = *sm_dst.get_unchecked(i);
                let raw = *sm_raw.get_unchecked(i);
                let start = raw as u32 as usize;
                let blen = ((raw >> 32) as u32 as usize) - start;
                let src = l_ptr.add(start);
                if blen >= 16 {
                    let v0 = _mm_loadu_si128(src as *const __m128i);
                    let v1 = _mm_loadu_si128(src.add(blen - 16) as *const __m128i);
                    _mm_storeu_si128(lp as *mut __m128i, v0);
                    _mm_storeu_si128(lp.add(blen - 16) as *mut __m128i, v1);
                } else {
                    copy_small_cold(lp, src, blen);
                }
            }
            // Pass 2b: > 32: unconditional AVX2 32B loop + tail 32B.
            for i in 0..bg_cnt {
                let lp = *bg_dst.get_unchecked(i);
                let raw = *bg_raw.get_unchecked(i);
                let start = raw as u32 as usize;
                let blen = ((raw >> 32) as u32 as usize) - start;
                copy_long_avx2_gt32(lp, l_ptr.add(start), blen);
            }
        }
        let d = dst_p.offset_from(d_base) as usize;
        let pos = p_cur.offset_from(p_base) as usize;
        spell_prog_tail(slots, widths, long, page, pos, d, dst)
    }

    pub fn run_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { pb4_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// ---------------- PB5: 1x loop (6.43% LONG rate, zero l0!=LONG) + branch-reduced LONG ----------------
mod pb5 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn pb5_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = p_base.add(p_len);
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut d = 0usize;

        if p_len * (INLINE / 2) <= dst_len {
            let mut dst_p = d_base;
            while p_cur < p_end {
                let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                let l = *w_ptr.add(w);
                if (l & 0x80) == 0 {
                    std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst_p, INLINE);
                    dst_p = dst_p.add(usize::from(l));
                    p_cur = p_cur.add(2);
                    continue;
                }
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let cur_d = dst_p.offset_from(d_base) as usize;
                let end = cur_d + blen;
                if end > dst_len {
                    return None;
                }
                copy_long_avx2_br(dst_p, src, blen);
                dst_p = d_base.add(end);
                p_cur = p_cur.add(2);
                let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                if end + rem_codes * INLINE > dst_len {
                    d = end;
                    break;
                }
            }
            if d == 0 {
                d = dst_p.offset_from(d_base) as usize;
            }
        }
        let pos = p_cur.offset_from(p_base) as usize;
        spell_prog_tail(slots, widths, long, page, pos, d, dst)
    }

    pub fn run_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { pb5_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

macro_rules! def_prog_1x {
    ($mod_name:ident, $fn_name:ident, $copy_fn:path) => {
        mod $mod_name {
            use super::*;
            #[target_feature(enable = "avx2")]
            #[inline(never)]
            #[no_mangle]
            pub unsafe fn $fn_name(
                slots: &[[u8; INLINE]],
                widths: &[u8],
                long: &[u8],
                page: &[u8],
                dst: &mut [u8],
            ) -> Option<usize> {
                let p_base = page.as_ptr();
                let p_len = page.len();
                let p_end = p_base.add(p_len);
                let d_base = dst.as_mut_ptr();
                let dst_len = dst.len();
                let w_ptr = widths.as_ptr();
                let s_ptr = slots.as_ptr();
                let l_ptr = long.as_ptr();
                let mut p_cur = p_base;
                let mut d = 0usize;
                if p_len * (INLINE / 2) <= dst_len {
                    let mut dst_p = d_base;
                    while p_cur < p_end {
                        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                        let l = *w_ptr.add(w);
                        if (l & 0x80) == 0 {
                            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst_p, INLINE);
                            dst_p = dst_p.add(usize::from(l));
                            p_cur = p_cur.add(2);
                            continue;
                        }
                        let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                        let cur_d = dst_p.offset_from(d_base) as usize;
                        let end = cur_d + blen;
                        if end > dst_len {
                            return None;
                        }
                        $copy_fn(dst_p, src, blen);
                        dst_p = d_base.add(end);
                        p_cur = p_cur.add(2);
                        let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                        if end + rem_codes * INLINE > dst_len {
                            d = end;
                            break;
                        }
                    }
                    if d == 0 {
                        d = dst_p.offset_from(d_base) as usize;
                    }
                }
                let pos = p_cur.offset_from(p_base) as usize;
                spell_prog_tail(slots, widths, long, page, pos, d, dst)
            }
            pub fn run_page(
                slots: &[[u8; INLINE]],
                widths: &[u8],
                long: &[u8],
                page: &[u8],
                dst: &mut [u8],
            ) -> Option<usize> {
                unsafe { $fn_name(slots, widths, long, page, dst) }
            }
        }
    };
}

macro_rules! def_prog_2x {
    ($mod_name:ident, $fn_name:ident, $copy_fn:path) => {
        mod $mod_name {
            use super::*;
            #[target_feature(enable = "avx2")]
            #[inline(never)]
            #[no_mangle]
            pub unsafe fn $fn_name(
                slots: &[[u8; INLINE]],
                widths: &[u8],
                long: &[u8],
                page: &[u8],
                dst: &mut [u8],
            ) -> Option<usize> {
                let p_base = page.as_ptr();
                let p_len = page.len();
                let p_end = p_base.add(p_len);
                let pair_end = p_base.add(p_len.saturating_sub(3));
                let d_base = dst.as_mut_ptr();
                let dst_len = dst.len();
                let w_ptr = widths.as_ptr();
                let s_ptr = slots.as_ptr();
                let l_ptr = long.as_ptr();
                let mut p_cur = p_base;
                let mut d = 0usize;
                if p_len * (INLINE / 2) <= dst_len {
                    let mut dst_p = d_base;
                    while p_cur < pair_end {
                        let pair = u32::from_le((p_cur as *const u32).read_unaligned());
                        let w0 = (pair & 0xFFFF) as usize;
                        let w1 = (pair >> 16) as usize;
                        let l0 = *w_ptr.add(w0);
                        let l1 = *w_ptr.add(w1);
                        if ((l0 | l1) & 0x80) == 0 {
                            std::ptr::copy_nonoverlapping(
                                s_ptr.add(w0) as *const u8,
                                dst_p,
                                INLINE,
                            );
                            dst_p = dst_p.add(usize::from(l0));
                            std::ptr::copy_nonoverlapping(
                                s_ptr.add(w1) as *const u8,
                                dst_p,
                                INLINE,
                            );
                            dst_p = dst_p.add(usize::from(l1));
                            p_cur = p_cur.add(4);
                            continue;
                        }
                        std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_p, INLINE);
                        let first_short = l0 != LONG;
                        dst_p = dst_p.add(if first_short { usize::from(l0) } else { 0 });
                        p_cur = p_cur.add(if first_short { 2 } else { 0 });
                        let w = if first_short { w1 } else { w0 };
                        let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                        let cur_d = dst_p.offset_from(d_base) as usize;
                        let end = cur_d + blen;
                        if end > dst_len {
                            return None;
                        }
                        $copy_fn(dst_p, src, blen);
                        dst_p = d_base.add(end);
                        p_cur = p_cur.add(2);
                        let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                        if end + rem_codes * INLINE > dst_len {
                            d = end;
                            break;
                        }
                    }
                    if d == 0 {
                        d = dst_p.offset_from(d_base) as usize;
                    }
                }
                let pos = p_cur.offset_from(p_base) as usize;
                spell_prog_tail(slots, widths, long, page, pos, d, dst)
            }
            pub fn run_page(
                slots: &[[u8; INLINE]],
                widths: &[u8],
                long: &[u8],
                page: &[u8],
                dst: &mut [u8],
            ) -> Option<usize> {
                unsafe { $fn_name(slots, widths, long, page, dst) }
            }
        }
    };
}

def_prog_1x!(pb6, pb6_spell_page_avx2, copy_long_avx2_bl64);
def_prog_2x!(pb7, pb7_spell_page_avx2, copy_long_avx2_bl64);
def_prog_1x!(pb8, pb8_spell_page_avx2, copy_long_avx2_bl128);
def_prog_2x!(pb9, pb9_spell_page_avx2, copy_long_avx2_bl128);

// ---------------- Track T generic driver for TB1..TB5 ----------------
#[inline(always)]
fn run_tour_with(
    b: &TourBlock,
    out: &mut [u8],
    links: &mut [u32],
    page_fn: unsafe fn(
        *const u8,
        usize,
        *mut u8,
        usize,
        usize,
        usize,
        *const [u8; INLINE],
        *const u8,
        *const u8,
    ) -> (usize, usize),
) -> usize {
    out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
    let s_ptr = b.slots.as_ptr();
    let w_ptr = b.widths.as_ptr();
    let l_ptr = b.long.as_ptr();
    let mut d = 0usize;

    let spell_evac = |evac_bytes: &[u8], mut d: usize, out: &mut [u8]| -> usize {
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= b.n {
                let (nd, next_off) = unsafe {
                    page_fn(
                        chunk.as_ptr(),
                        chunk.len(),
                        out_ptr,
                        d,
                        b.n,
                        b.n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(
                        &chunk[next_off..],
                        d,
                        &b.slots,
                        &b.widths,
                        &b.long,
                        b.n,
                        out,
                    );
                    if d >= b.n {
                        return b.n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, &b.slots, &b.widths, &b.long, b.n, out);
                if d >= b.n {
                    return b.n;
                }
            }
        }
        d
    };

    for (idx, &seg) in b.path.iter().enumerate() {
        let mut p = b.seg_head[seg];
        while p != NONE_PAGE {
            let cnt = if p == b.seg_tail[seg] {
                usize::from(b.seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let next_p = b.next_page[usize::from(p)];
            let base = page_start(b.n, p, U16_PAGE_BYTES);
            if d + cnt * INLINE > b.safe_top {
                let evac_codes = shared_evacuate_to_edges_u16(
                    &b.next_page,
                    &out[base..base + cnt * 2],
                    &b.path,
                    idx,
                    next_p,
                    &b.seg_head,
                    &b.seg_tail,
                    &b.seg_tail_len,
                    b.n,
                    out,
                    &mut links[..b.links_len],
                );
                return spell_evac(
                    &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                    d,
                    out,
                );
            }
            let (nd, next_off) = unsafe {
                let out_ptr = out.as_mut_ptr();
                page_fn(
                    out_ptr.add(base),
                    cnt * 2,
                    out_ptr,
                    d,
                    b.safe_top,
                    b.n,
                    s_ptr,
                    w_ptr,
                    l_ptr,
                )
            };
            d = nd;
            if next_off < cnt * 2 {
                let evac_codes = shared_evacuate_to_edges_u16(
                    &b.next_page,
                    &out[base + next_off..base + cnt * 2],
                    &b.path,
                    idx,
                    next_p,
                    &b.seg_head,
                    &b.seg_tail,
                    &b.seg_tail_len,
                    b.n,
                    out,
                    &mut links[..b.links_len],
                );
                return spell_evac(
                    &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                    d,
                    out,
                );
            }
            p = next_p;
        }
    }
    d
}

mod tb1 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn tb1_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let pair_end = p_base.add(p_len.saturating_sub(3));
        let mut dst = out_ptr.add(d);

        while p_cur < pair_end {
            let pair = u32::from_le((p_cur as *const u32).read_unaligned());
            let w0 = (pair & 0xFFFF) as usize;
            let w1 = (pair >> 16) as usize;
            let l0 = *w_ptr.add(w0);
            let l1 = *w_ptr.add(w1);
            if ((l0 | l1) & 0x80) == 0 {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l1));
                p_cur = p_cur.add(4);
                continue;
            }
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            let first_short = l0 != LONG;
            dst = dst.add(if first_short { usize::from(l0) } else { 0 });
            p_cur = p_cur.add(if first_short { 2 } else { 0 });
            let w = if first_short { w1 } else { w0 };
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_ptr) as usize;
            let end = ld + blen;
            let next_p = p_cur.add(2);
            let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
            if end > n || end + rem_codes * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_avx2_br(dst, src, blen);
            dst = out_ptr.add(end);
            p_cur = next_p;
        }
        if p_cur < p_end {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let len = *w_ptr.add(w);
            if len == LONG {
                let ld = dst.offset_from(out_ptr) as usize;
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let end = ld + blen;
                if end > n || end > limit {
                    return (ld, p_cur.offset_from(p_base) as usize);
                }
                copy_long_avx2_br(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        run_tour_with(b, out, links, tb1_spell_page_avx2)
    }
}

mod tb2 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn tb2_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        _n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        use std::arch::x86_64::*;
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let mut dst = out_ptr.add(d);
        let lim_ptr = out_ptr.add(limit);
        let safe_lim = out_ptr.add(limit.saturating_sub(INLINE));

        let mut long_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
        let mut long_raw = [0u64; PAGE_CODES + 1];
        let mut long_cnt = 0usize;

        while p_cur < p_end && dst <= safe_lim {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let l = *w_ptr.add(w);
            let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
            let raw = _mm_cvtsi128_si64(v) as u64;
            let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
            let is_long = l == LONG;
            let step = if is_long { blen } else { usize::from(l) };
            let next_dst = dst.add(step);
            if next_dst > lim_ptr {
                break;
            }
            _mm_storeu_si128(dst as *mut __m128i, v);
            *long_dst.get_unchecked_mut(long_cnt) = dst;
            *long_raw.get_unchecked_mut(long_cnt) = raw;
            long_cnt += is_long as usize;
            dst = next_dst;
            p_cur = p_cur.add(2);
        }
        for i in 0..long_cnt {
            let lp = *long_dst.get_unchecked(i);
            let raw = *long_raw.get_unchecked(i);
            let start = raw as u32 as usize;
            let end = (raw >> 32) as u32 as usize;
            copy_long_avx2_br(lp, l_ptr.add(start), end - start);
        }
        (
            dst.offset_from(out_ptr) as usize,
            p_cur.offset_from(p_base) as usize,
        )
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        run_tour_with(b, out, links, tb2_spell_page_avx2)
    }
}

mod tb3 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn tb3_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        _n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        use std::arch::x86_64::*;
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let pair_end = p_base.add(p_len.saturating_sub(3));
        let mut dst = out_ptr.add(d);
        let lim_ptr = out_ptr.add(limit);
        let safe_lim = out_ptr.add(limit.saturating_sub(INLINE));

        let mut long_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 2];
        let mut long_raw = [0u64; PAGE_CODES + 2];
        let mut long_cnt = 0usize;

        while p_cur < pair_end && dst <= safe_lim {
            let pair = u32::from_le((p_cur as *const u32).read_unaligned());
            let w0 = (pair & 0xFFFF) as usize;
            let w1 = (pair >> 16) as usize;
            let l0 = *w_ptr.add(w0);
            let l1 = *w_ptr.add(w1);
            let v0 = _mm_loadu_si128(s_ptr.add(w0) as *const __m128i);
            let v1 = _mm_loadu_si128(s_ptr.add(w1) as *const __m128i);

            let raw0 = _mm_cvtsi128_si64(v0) as u64;
            let blen0 = ((raw0 >> 32) as u32).wrapping_sub(raw0 as u32) as usize;
            let is_l0 = l0 == LONG;
            let next0 = dst.add(if is_l0 { blen0 } else { usize::from(l0) });
            if next0 > lim_ptr {
                break;
            }
            _mm_storeu_si128(dst as *mut __m128i, v0);
            *long_dst.get_unchecked_mut(long_cnt) = dst;
            *long_raw.get_unchecked_mut(long_cnt) = raw0;
            long_cnt += is_l0 as usize;
            dst = next0;
            p_cur = p_cur.add(2);

            if dst > safe_lim {
                break;
            }
            let raw1 = _mm_cvtsi128_si64(v1) as u64;
            let blen1 = ((raw1 >> 32) as u32).wrapping_sub(raw1 as u32) as usize;
            let is_l1 = l1 == LONG;
            let next1 = dst.add(if is_l1 { blen1 } else { usize::from(l1) });
            if next1 > lim_ptr {
                break;
            }
            _mm_storeu_si128(dst as *mut __m128i, v1);
            *long_dst.get_unchecked_mut(long_cnt) = dst;
            *long_raw.get_unchecked_mut(long_cnt) = raw1;
            long_cnt += is_l1 as usize;
            dst = next1;
            p_cur = p_cur.add(2);
        }
        while p_cur < p_end && dst <= safe_lim {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let l = *w_ptr.add(w);
            let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
            let raw = _mm_cvtsi128_si64(v) as u64;
            let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
            let is_long = l == LONG;
            let next_dst = dst.add(if is_long { blen } else { usize::from(l) });
            if next_dst > lim_ptr {
                break;
            }
            _mm_storeu_si128(dst as *mut __m128i, v);
            *long_dst.get_unchecked_mut(long_cnt) = dst;
            *long_raw.get_unchecked_mut(long_cnt) = raw;
            long_cnt += is_long as usize;
            dst = next_dst;
            p_cur = p_cur.add(2);
        }
        for i in 0..long_cnt {
            let lp = *long_dst.get_unchecked(i);
            let raw = *long_raw.get_unchecked(i);
            let start = raw as u32 as usize;
            let end = (raw >> 32) as u32 as usize;
            copy_long_avx2_br(lp, l_ptr.add(start), end - start);
        }
        (
            dst.offset_from(out_ptr) as usize,
            p_cur.offset_from(p_base) as usize,
        )
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        run_tour_with(b, out, links, tb3_spell_page_avx2)
    }
}

mod tb4 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn tb4_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        _n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        use std::arch::x86_64::*;
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let mut dst = out_ptr.add(d);
        let lim_ptr = out_ptr.add(limit);
        let safe_lim = out_ptr.add(limit.saturating_sub(INLINE));

        let mut sm_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
        let mut sm_raw = [0u64; PAGE_CODES + 1];
        let mut sm_cnt = 0usize;
        let mut bg_dst = [std::ptr::null_mut::<u8>(); PAGE_CODES + 1];
        let mut bg_raw = [0u64; PAGE_CODES + 1];
        let mut bg_cnt = 0usize;

        while p_cur < p_end && dst <= safe_lim {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let l = *w_ptr.add(w);
            let v = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
            let raw = _mm_cvtsi128_si64(v) as u64;
            let blen = ((raw >> 32) as u32).wrapping_sub(raw as u32) as usize;
            let is_long = l == LONG;
            let next_dst = dst.add(if is_long { blen } else { usize::from(l) });
            if next_dst > lim_ptr {
                break;
            }
            _mm_storeu_si128(dst as *mut __m128i, v);
            let is_big = blen > 32;
            *sm_dst.get_unchecked_mut(sm_cnt) = dst;
            *sm_raw.get_unchecked_mut(sm_cnt) = raw;
            sm_cnt += (is_long & !is_big) as usize;
            *bg_dst.get_unchecked_mut(bg_cnt) = dst;
            *bg_raw.get_unchecked_mut(bg_cnt) = raw;
            bg_cnt += (is_long & is_big) as usize;
            dst = next_dst;
            p_cur = p_cur.add(2);
        }
        for i in 0..sm_cnt {
            let lp = *sm_dst.get_unchecked(i);
            let raw = *sm_raw.get_unchecked(i);
            let start = raw as u32 as usize;
            let blen = ((raw >> 32) as u32 as usize) - start;
            let src = l_ptr.add(start);
            if blen >= 16 {
                let v0 = _mm_loadu_si128(src as *const __m128i);
                let v1 = _mm_loadu_si128(src.add(blen - 16) as *const __m128i);
                _mm_storeu_si128(lp as *mut __m128i, v0);
                _mm_storeu_si128(lp.add(blen - 16) as *mut __m128i, v1);
            } else {
                copy_small_cold(lp, src, blen);
            }
        }
        for i in 0..bg_cnt {
            let lp = *bg_dst.get_unchecked(i);
            let raw = *bg_raw.get_unchecked(i);
            let start = raw as u32 as usize;
            let blen = ((raw >> 32) as u32 as usize) - start;
            copy_long_avx2_gt32(lp, l_ptr.add(start), blen);
        }
        (
            dst.offset_from(out_ptr) as usize,
            p_cur.offset_from(p_base) as usize,
        )
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        run_tour_with(b, out, links, tb4_spell_page_avx2)
    }
}

mod tb5 {
    use super::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn tb5_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let mut dst = out_ptr.add(d);

        while p_cur < p_end {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let l = *w_ptr.add(w);
            if (l & 0x80) == 0 {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l));
                p_cur = p_cur.add(2);
                continue;
            }
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_ptr) as usize;
            let end = ld + blen;
            let next_p = p_cur.add(2);
            let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
            if end > n || end + rem_codes * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_avx2_br(dst, src, blen);
            dst = out_ptr.add(end);
            p_cur = next_p;
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        run_tour_with(b, out, links, tb5_spell_page_avx2)
    }
}

macro_rules! def_tour_1x {
    ($mod_name:ident, $fn_name:ident, $copy_fn:path) => {
        mod $mod_name {
            use super::*;
            #[target_feature(enable = "avx2")]
            #[inline(never)]
            #[no_mangle]
            unsafe fn $fn_name(
                p_base: *const u8,
                p_len: usize,
                out_ptr: *mut u8,
                d: usize,
                limit: usize,
                n: usize,
                s_ptr: *const [u8; INLINE],
                w_ptr: *const u8,
                l_ptr: *const u8,
            ) -> (usize, usize) {
                let mut p_cur = p_base;
                let p_end = p_base.add(p_len);
                let mut dst = out_ptr.add(d);
                while p_cur < p_end {
                    let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                    let l = *w_ptr.add(w);
                    if (l & 0x80) == 0 {
                        std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(l));
                        p_cur = p_cur.add(2);
                        continue;
                    }
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let ld = dst.offset_from(out_ptr) as usize;
                    let end = ld + blen;
                    let next_p = p_cur.add(2);
                    let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
                    if end > n || end + rem_codes * INLINE > limit {
                        return (ld, p_cur.offset_from(p_base) as usize);
                    }
                    $copy_fn(dst, src, blen);
                    dst = out_ptr.add(end);
                    p_cur = next_p;
                }
                (dst.offset_from(out_ptr) as usize, p_len)
            }
            pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
                run_tour_with(b, out, links, $fn_name)
            }
        }
    };
}

macro_rules! def_tour_2x {
    ($mod_name:ident, $fn_name:ident, $copy_fn:path) => {
        mod $mod_name {
            use super::*;
            #[target_feature(enable = "avx2")]
            #[inline(never)]
            #[no_mangle]
            unsafe fn $fn_name(
                p_base: *const u8,
                p_len: usize,
                out_ptr: *mut u8,
                d: usize,
                limit: usize,
                n: usize,
                s_ptr: *const [u8; INLINE],
                w_ptr: *const u8,
                l_ptr: *const u8,
            ) -> (usize, usize) {
                let mut p_cur = p_base;
                let p_end = p_base.add(p_len);
                let pair_end = p_base.add(p_len.saturating_sub(3));
                let mut dst = out_ptr.add(d);
                while p_cur < pair_end {
                    let pair = u32::from_le((p_cur as *const u32).read_unaligned());
                    let w0 = (pair & 0xFFFF) as usize;
                    let w1 = (pair >> 16) as usize;
                    let l0 = *w_ptr.add(w0);
                    let l1 = *w_ptr.add(w1);
                    if ((l0 | l1) & 0x80) == 0 {
                        std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(l0));
                        std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(l1));
                        p_cur = p_cur.add(4);
                        continue;
                    }
                    std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                    let first_short = l0 != LONG;
                    dst = dst.add(if first_short { usize::from(l0) } else { 0 });
                    p_cur = p_cur.add(if first_short { 2 } else { 0 });
                    let w = if first_short { w1 } else { w0 };
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let ld = dst.offset_from(out_ptr) as usize;
                    let end = ld + blen;
                    let next_p = p_cur.add(2);
                    let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
                    if end > n || end + rem_codes * INLINE > limit {
                        return (ld, p_cur.offset_from(p_base) as usize);
                    }
                    $copy_fn(dst, src, blen);
                    dst = out_ptr.add(end);
                    p_cur = next_p;
                }
                if p_cur < p_end {
                    let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
                    let len = *w_ptr.add(w);
                    if len == LONG {
                        let ld = dst.offset_from(out_ptr) as usize;
                        let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                        let end = ld + blen;
                        if end > n || end > limit {
                            return (ld, p_cur.offset_from(p_base) as usize);
                        }
                        $copy_fn(dst, src, blen);
                        dst = out_ptr.add(end);
                    } else {
                        std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                        dst = dst.add(usize::from(len));
                    }
                }
                (dst.offset_from(out_ptr) as usize, p_len)
            }
            pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
                run_tour_with(b, out, links, $fn_name)
            }
        }
    };
}

def_tour_1x!(tb6, tb6_spell_page_avx2, copy_long_avx2_bl64);
def_tour_2x!(tb7, tb7_spell_page_avx2, copy_long_avx2_bl64);
def_tour_1x!(tb8, tb8_spell_page_avx2, copy_long_avx2_bl128);
def_tour_2x!(tb9, tb9_spell_page_avx2, copy_long_avx2_bl128);

fn run_census(pblocks: &[ProgBlock]) {
    let mut tot_codes = 0u64;
    let mut tot_long = 0u64;
    let mut pair_ss = 0u64;
    let mut pair_sl = 0u64;
    let mut pair_ls = 0u64;
    let mut pair_ll = 0u64;
    let mut hist = [0u64; 6]; // <16, 16..=32, 33..=64, 65..=128, 129..=256, >256
    let mut pages = 0u64;
    let mut zero_long_pages = 0u64;
    for b in pblocks {
        for &(head, tail, tail_len) in &b.segments {
            let mut p = head;
            while p != NONE_PAGE {
                pages += 1;
                let cnt = if p == tail {
                    usize::from(tail_len)
                } else {
                    PAGE_CODES
                };
                let base = page_start(b.scratch.len(), p, U16_PAGE_BYTES);
                let slice = &b.scratch[base..base + cnt * 2];
                let mut page_long = 0u64;
                let mut i = 0usize;
                while i + 4 <= slice.len() {
                    let w0 = usize::from(u16::from_le_bytes([slice[i], slice[i + 1]]));
                    let w1 = usize::from(u16::from_le_bytes([slice[i + 2], slice[i + 3]]));
                    let l0 = b.widths[w0] == LONG;
                    let l1 = b.widths[w1] == LONG;
                    match (l0, l1) {
                        (false, false) => pair_ss += 1,
                        (false, true) => pair_sl += 1,
                        (true, false) => pair_ls += 1,
                        (true, true) => pair_ll += 1,
                    }
                    i += 4;
                }
                for c in slice.chunks_exact(2) {
                    tot_codes += 1;
                    let w = usize::from(u16::from_le_bytes([c[0], c[1]]));
                    if b.widths[w] == LONG {
                        tot_long += 1;
                        page_long += 1;
                        let blen = long_word(&b.slots[w], &b.long).len();
                        let bucket = if blen < 16 {
                            0
                        } else if blen <= 32 {
                            1
                        } else if blen <= 64 {
                            2
                        } else if blen <= 128 {
                            3
                        } else if blen <= 256 {
                            4
                        } else {
                            5
                        };
                        hist[bucket] += 1;
                    }
                }
                if page_long == 0 {
                    zero_long_pages += 1;
                }
                p = b.next_page[usize::from(p)];
            }
        }
    }
    let pairs = pair_ss + pair_sl + pair_ls + pair_ll;
    println!("=== Spelling Branch Census (233 Open Wikidata blocks) ===");
    println!(
        "pages: {pages}, zero-LONG pages: {zero_long_pages} ({:.2}%)",
        100.0 * zero_long_pages as f64 / pages as f64
    );
    println!(
        "codes: {tot_codes}, LONG: {tot_long} ({:.2}%)",
        100.0 * tot_long as f64 / tot_codes as f64
    );
    println!(
        "pairs ({pairs}): SS {:.2}%, SL {:.2}%, LS {:.2}%, LL {:.2}%",
        100.0 * pair_ss as f64 / pairs as f64,
        100.0 * pair_sl as f64 / pairs as f64,
        100.0 * pair_ls as f64 / pairs as f64,
        100.0 * pair_ll as f64 / pairs as f64
    );
    let labels = ["<16", "16..=32", "33..=64", "65..=128", "129..=256", ">256"];
    println!("LONG length histogram:");
    for (lbl, &cnt) in labels.iter().zip(&hist) {
        println!(
            "  {lbl:10}: {cnt:8} ({:.2}%)",
            100.0 * cnt as f64 / tot_long as f64
        );
    }
}

struct KbPerfCtl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}
impl KbPerfCtl {
    fn open() -> Self {
        if let (Ok(ctl_p), Ok(ack_p)) = (
            std::env::var("KERNEL_BENCH_PERF_CTL"),
            std::env::var("KERNEL_BENCH_PERF_ACK"),
        ) {
            let ctl = std::fs::OpenOptions::new()
                .write(true)
                .open(&ctl_p)
                .expect("open perf ctl fifo");
            let ack =
                std::io::BufReader::new(std::fs::File::open(&ack_p).expect("open perf ack fifo"));
            Self {
                ctl: Some(ctl),
                ack: Some(ack),
            }
        } else {
            Self {
                ctl: None,
                ack: None,
            }
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        use std::io::{BufRead, Write};
        if let (Some(ctl), Some(ack)) = (&mut self.ctl, &mut self.ack) {
            ctl.write_all(cmd).expect("write perf ctl");
            ctl.flush().expect("flush perf ctl");
            let mut line = String::new();
            let _ = ack.read_line(&mut line);
        }
    }
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--census") {
        let pblocks = load_prog(&args[2]);
        run_census(&pblocks);
        return;
    }
    let prog_path = &args[1];
    let tour_path = &args[2];
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);

    let pblocks = load_prog(prog_path);
    let tblocks = load_tour(tour_path);

    if let Ok(only_arm) = std::env::var("KERNEL_BENCH_COUNTER_ARM") {
        let inner_reps: usize = std::env::var("KERNEL_BENCH_COUNTER_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        let mut pctl = KbPerfCtl::open();
        if only_arm.starts_with('P') {
            let f: fn(&[[u8; INLINE]], &[u8], &[u8], &[u8], &mut [u8]) -> Option<usize> =
                match only_arm.as_str() {
                    "P0" => p0::p0_spell_page,
                    "P6" => p6::p6_spell_page,
                    "PB1" => pb1::run_page,
                    "PB2" => pb2::run_page,
                    "PB3" => pb3::run_page,
                    "PB4" => pb4::run_page,
                    "PB5" => pb5::run_page,
                    "PB6" => pb6::run_page,
                    "PB7" => pb7::run_page,
                    "PB8" => pb8::run_page,
                    "PB9" => pb9::run_page,
                    other => panic!("unknown P arm {other}"),
                };
            let max_p_len = pblocks.iter().map(|b| b.len).max().unwrap_or(0) + 64;
            let mut dst = vec![0u8; max_p_len];
            let mut acc = 0usize;
            for b in &pblocks {
                acc += run_prog_with(b, &mut dst[..b.len], f);
            }
            std::hint::black_box(acc);
            pctl.send(b"enable\n");
            let mut tot = 0usize;
            for _ in 0..inner_reps {
                for b in &pblocks {
                    tot += run_prog_with(b, &mut dst[..b.len], f);
                }
            }
            pctl.send(b"disable\n");
            std::hint::black_box(tot);
            return;
        } else {
            let f: fn(&TourBlock, &mut [u8], &mut [u32]) -> usize = match only_arm.as_str() {
                "T0" => t0::run,
                "T5" => t5::run,
                "TB1" => tb1::run,
                "TB2" => tb2::run,
                "TB3" => tb3::run,
                "TB4" => tb4::run,
                "TB5" => tb5::run,
                "TB6" => tb6::run,
                "TB7" => tb7::run,
                "TB8" => tb8::run,
                "TB9" => tb9::run,
                other => panic!("unknown T arm {other}"),
            };
            let max_t_n = tblocks.iter().map(|b| b.n).max().unwrap_or(0) + INLINE + 64;
            let max_links = tblocks.iter().map(|b| b.links_len).max().unwrap_or(0);
            let mut out = vec![0u8; max_t_n];
            let mut links = vec![0u32; max_links];
            let mut acc = 0usize;
            for b in &tblocks {
                acc += f(b, &mut out[..b.n + INLINE], &mut links);
            }
            std::hint::black_box(acc);
            pctl.send(b"enable\n");
            let mut tot = 0usize;
            for _ in 0..inner_reps {
                for b in &tblocks {
                    tot += f(b, &mut out[..b.n + INLINE], &mut links);
                }
            }
            pctl.send(b"disable\n");
            std::hint::black_box(tot);
            return;
        }
    }

    let total_p_bytes: usize = pblocks.iter().map(|b| b.len).sum();
    let total_t_bytes: usize = tblocks.iter().map(|b| b.n).sum();

    let p_arms: &[(
        &str,
        fn(&[[u8; INLINE]], &[u8], &[u8], &[u8], &mut [u8]) -> Option<usize>,
    )] = &[
        ("P0", p0::p0_spell_page),
        ("P6", p6::p6_spell_page),
        ("PB1", pb1::run_page),
        ("PB5", pb5::run_page),
        ("PB6", pb6::run_page),
        ("PB7", pb7::run_page),
        ("PB8", pb8::run_page),
        ("PB9", pb9::run_page),
    ];
    let max_p_len = pblocks.iter().map(|b| b.len).max().unwrap_or(0) + 64;
    let mut ref_dst = vec![0u8; max_p_len];
    let mut cand_dst = vec![0u8; max_p_len];
    for (bi, b) in pblocks.iter().enumerate() {
        ref_dst[..b.len].fill(0xAA);
        let rlen = run_prog_with(b, &mut ref_dst[..b.len], p0::p0_spell_page);
        assert_eq!(rlen, b.len, "P0 block {bi} len mismatch");
        for &(name, f) in &p_arms[1..] {
            cand_dst[..b.len].fill(0x55);
            let clen = run_prog_with(b, &mut cand_dst[..b.len], f);
            assert_eq!(clen, rlen, "{name} block {bi} len mismatch");
            assert_eq!(
                &cand_dst[..rlen],
                &ref_dst[..rlen],
                "{name} block {bi} byte mismatch"
            );
        }
    }
    println!(
        "Track P exactness: ALL {} arms byte-exact on {}/{} blocks ({} bytes)",
        p_arms.len(),
        pblocks.len(),
        pblocks.len(),
        total_p_bytes
    );

    let t_arms: &[(&str, fn(&TourBlock, &mut [u8], &mut [u32]) -> usize)] = &[
        ("T0", t0::run),
        ("T5", t5::run),
        ("TB1", tb1::run),
        ("TB5", tb5::run),
        ("TB6", tb6::run),
        ("TB7", tb7::run),
        ("TB8", tb8::run),
        ("TB9", tb9::run),
    ];
    let max_t_n = tblocks.iter().map(|b| b.n).max().unwrap_or(0) + INLINE + 64;
    let max_links = tblocks.iter().map(|b| b.links_len).max().unwrap_or(0);
    let mut ref_out = vec![0u8; max_t_n];
    let mut cand_out = vec![0u8; max_t_n];
    let mut links = vec![0u32; max_links];
    for (bi, b) in tblocks.iter().enumerate() {
        ref_out[..b.n + INLINE].fill(0xAA);
        let rlen = t0::run(b, &mut ref_out[..b.n + INLINE], &mut links);
        assert_eq!(rlen, b.n, "T0 block {bi} len mismatch");
        for &(name, f) in &t_arms[1..] {
            cand_out[..b.n + INLINE].fill(0x55);
            let clen = f(b, &mut cand_out[..b.n + INLINE], &mut links);
            assert_eq!(clen, rlen, "{name} block {bi} len mismatch");
            assert_eq!(
                &cand_out[..rlen],
                &ref_out[..rlen],
                "{name} block {bi} byte mismatch"
            );
        }
    }
    println!(
        "Track T exactness: ALL {} arms byte-exact on {}/{} blocks ({} bytes)",
        t_arms.len(),
        tblocks.len(),
        tblocks.len(),
        total_t_bytes
    );

    for &(_, f) in p_arms {
        for b in &pblocks {
            let _ = std::hint::black_box(run_prog_with(b, &mut cand_dst[..b.len], f));
        }
    }
    for &(_, f) in t_arms {
        for b in &tblocks {
            let _ = std::hint::black_box(f(b, &mut cand_out[..b.n + INLINE], &mut links));
        }
    }

    let np = p_arms.len();
    let mut p_ms = vec![vec![0.0f64; rounds]; np];
    for r in 0..rounds {
        for k in 0..np {
            let ai = (r + k) % np;
            let f = p_arms[ai].1;
            let t = Instant::now();
            let mut acc = 0usize;
            for b in &pblocks {
                acc += run_prog_with(b, &mut cand_dst[..b.len], f);
            }
            let elapsed = t.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(acc);
            p_ms[ai][r] = elapsed;
        }
    }
    println!("\n=== Track P Paired Medians ({rounds} interleaved rotated rounds, 233 Open Wikidata blocks) ===");
    println!("arm\tmed_ms\tGB_s\tpaired_vs_P0\tmin\tmax\tpaired_vs_P6");
    for ai in 0..np {
        let mut raw = p_ms[ai].clone();
        let med = median(&mut raw);
        let gbs = (total_p_bytes as f64 / 1e9) / (med / 1000.0);
        let mut r0: Vec<f64> = (0..rounds).map(|r| p_ms[ai][r] / p_ms[0][r]).collect();
        let rmed0 = median(&mut r0);
        let mut r6: Vec<f64> = (0..rounds).map(|r| p_ms[ai][r] / p_ms[1][r]).collect();
        let rmed6 = median(&mut r6);
        println!(
            "{}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            p_arms[ai].0,
            med,
            gbs,
            rmed0,
            r0[0],
            r0[rounds - 1],
            rmed6
        );
    }

    let nt = t_arms.len();
    let mut t_ms = vec![vec![0.0f64; rounds]; nt];
    for r in 0..rounds {
        for k in 0..nt {
            let ai = (r + k) % nt;
            let f = t_arms[ai].1;
            let t = Instant::now();
            let mut acc = 0usize;
            for b in &tblocks {
                acc += f(b, &mut cand_out[..b.n + INLINE], &mut links);
            }
            let elapsed = t.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(acc);
            t_ms[ai][r] = elapsed;
        }
    }
    println!("\n=== Track T Paired Medians ({rounds} interleaved rotated rounds, 233 Open Wikidata blocks) ===");
    println!("arm\tmed_ms\tGB_s\tpaired_vs_T0\tmin\tmax\tpaired_vs_T5");
    for ai in 0..nt {
        let mut raw = t_ms[ai].clone();
        let med = median(&mut raw);
        let gbs = (total_t_bytes as f64 / 1e9) / (med / 1000.0);
        let mut r0: Vec<f64> = (0..rounds).map(|r| t_ms[ai][r] / t_ms[0][r]).collect();
        let rmed0 = median(&mut r0);
        let mut r5: Vec<f64> = (0..rounds).map(|r| t_ms[ai][r] / t_ms[1][r]).collect();
        let rmed5 = median(&mut r5);
        println!(
            "{}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            t_arms[ai].0,
            med,
            gbs,
            rmed0,
            r0[0],
            r0[rounds - 1],
            rmed5
        );
    }
}
