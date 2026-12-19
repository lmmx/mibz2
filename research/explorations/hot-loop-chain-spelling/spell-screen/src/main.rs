//! Critical-path micro-screen for Open's spelling hot loops:
//!   Track P: `Program::spell` (`src/open/out_tail_tour/program.rs`)
//!     P0: verbatim safe copy
//!     P1: safe Rust, no `codes` stack copy, `u128` register-shifted `low` (no STLF), outlined cold LONG
//!     P2: B5-unsafe P1 (hoisted bounds checks, raw pointers)
//!     P3: B5-unsafe SSSE3 `pshufb` XMM-resident `low` + outlined cold LONG (`memcpy`)
//!     P4: B5-unsafe AVX2 16-code `vpackuswb`/`pshufb` + inline AVX2 32B LONG copy (zero calls in hot loop)
//!     P5: B5-unsafe SSSE3 `pshufb` XMM-resident `low` + inline 32B/16B LONG copy (zero calls in hot loop)
//!   Track T: `spell_direct_no_settle` + `spell_codes_until_long` + `evacuate_to_edges_u16`
//!            + `spell_evac_u16_no_settle` (`src/open/out_tail_tour.rs`)
//!     T0: verbatim copy
//!     T1: in-loop LONG (no `ChunkHit::Long` exit/re-entry), no dead `len < 16` memcpy call, clean pointer loop
//!     T2: 4x-unrolled T1 (`((l0|l1|l2|l3) & 0x80) == 0`)
//!     T3: SSSE3 16-code `pshufb` direct-page + evac speller (brings P3/P5 into Track T)
//!     T4: AVX2 16-code `vpackuswb`/`pshufb` + inline AVX2 32B LONG in Track T
//!
//! Driven by real per-block inputs dumped from all 233 Open Wikidata blocks.

use std::time::Instant;

const N: usize = 96;
const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

#[repr(align(64))]
struct ShiftTable([[u8; 16]; 16]);

// For prev in 0..16, SHIFT_TABLE.0[prev] shifts an XMM register right by `prev` bytes via pshufb.
const SHIFT_TABLE: ShiftTable = ShiftTable([
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80],
    [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80],
    [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80,
    ],
    [
        4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        7, 8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        8, 9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        9, 10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        10, 11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        11, 12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        12, 13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        13, 14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        14, 15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    ],
    [
        15, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
        0x80,
    ],
]);

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], long: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &long[start..end]
}

#[inline(always)]
unsafe fn long_word_unchecked<'a>(
    slot: *const [u8; INLINE],
    long: *const u8,
) -> (*const u8, usize) {
    let p = slot as *const u32;
    let start = u32::from_le(p.read_unaligned()) as usize;
    let end = u32::from_le(p.add(1).read_unaligned()) as usize;
    (long.add(start), end - start)
}

#[cold]
#[inline(never)]
unsafe fn copy_small_cold(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

#[inline(always)]
unsafe fn copy_long_sse_inline(dst: *mut u8, src: *const u8, len: usize) {
    if len >= 16 {
        let mut i = 0usize;
        while i + 32 <= len {
            std::ptr::copy_nonoverlapping(src.add(i), dst.add(i), 32);
            i += 32;
        }
        if i + 16 <= len {
            std::ptr::copy_nonoverlapping(src.add(i), dst.add(i), 16);
        }
        std::ptr::copy_nonoverlapping(src.add(len - 16), dst.add(len - 16), 16);
    } else {
        copy_small_cold(dst, src, len);
    }
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_inline(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len >= 32 {
        let mut i = 0usize;
        while i + 64 <= len {
            let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
            _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
            i += 64;
        }
        if i + 32 <= len {
            let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        }
        let vtail = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, vtail);
    } else if len >= 16 {
        let v0 = _mm_loadu_si128(src as *const __m128i);
        let v1 = _mm_loadu_si128(src.add(len - 16) as *const __m128i);
        _mm_storeu_si128(dst as *mut __m128i, v0);
        _mm_storeu_si128(dst.add(len - 16) as *mut __m128i, v1);
    } else {
        copy_small_cold(dst, src, len);
    }
}

struct ProgBlock {
    len: usize,
    scratch: Vec<u8>,
    segments: Vec<(u16, u16, u16)>,
    next_page: Vec<u16>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

struct TourBlock {
    n: usize,
    safe_top: usize,
    links_len: usize,
    path: [usize; N],
    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_tail_len: [u16; N],
    next_page: Vec<u16>,
    tail_pages: Vec<u8>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
}

fn rd_u32(d: &[u8], i: &mut usize) -> u32 {
    let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
    *i += 4;
    v
}

fn rd_u16(d: &[u8], i: &mut usize) -> u16 {
    let v = u16::from_le_bytes(d[*i..*i + 2].try_into().unwrap());
    *i += 2;
    v
}

fn load_prog(path: &str) -> Vec<ProgBlock> {
    let d = std::fs::read(path).unwrap();
    let mut i = 0;
    let mut out = Vec::new();
    while i < d.len() {
        let len = rd_u32(&d, &mut i) as usize;
        let slen = rd_u32(&d, &mut i) as usize;
        let scratch = d[i..i + slen].to_vec();
        i += slen;
        let nseg = rd_u32(&d, &mut i) as usize;
        let mut segments = Vec::with_capacity(nseg);
        for _ in 0..nseg {
            let a = rd_u16(&d, &mut i);
            let b = rd_u16(&d, &mut i);
            let c = rd_u16(&d, &mut i);
            segments.push((a, b, c));
        }
        let np = rd_u32(&d, &mut i) as usize;
        let mut next_page = Vec::with_capacity(np);
        for _ in 0..np {
            next_page.push(rd_u16(&d, &mut i));
        }
        let nslots = rd_u32(&d, &mut i) as usize;
        let mut slots = Vec::with_capacity(nslots);
        for _ in 0..nslots {
            let s: [u8; INLINE] = d[i..i + INLINE].try_into().unwrap();
            i += INLINE;
            slots.push(s);
        }
        let nw = rd_u32(&d, &mut i) as usize;
        let widths = d[i..i + nw].to_vec();
        i += nw;
        let nl = rd_u32(&d, &mut i) as usize;
        let long = d[i..i + nl].to_vec();
        i += nl;
        out.push(ProgBlock {
            len,
            scratch,
            segments,
            next_page,
            slots,
            widths,
            long,
        });
    }
    out
}

fn load_tour(path: &str) -> Vec<TourBlock> {
    let d = std::fs::read(path).unwrap();
    let mut i = 0;
    let mut out = Vec::new();
    while i < d.len() {
        let n = rd_u32(&d, &mut i) as usize;
        let safe_top = rd_u32(&d, &mut i) as usize;
        let links_len = rd_u32(&d, &mut i) as usize;
        let mut path_arr = [0usize; N];
        for x in &mut path_arr {
            *x = rd_u32(&d, &mut i) as usize;
        }
        let mut seg_head = [0u16; N];
        for x in &mut seg_head {
            *x = rd_u16(&d, &mut i);
        }
        let mut seg_tail = [0u16; N];
        for x in &mut seg_tail {
            *x = rd_u16(&d, &mut i);
        }
        let mut seg_tail_len = [0u16; N];
        for x in &mut seg_tail_len {
            *x = rd_u16(&d, &mut i);
        }
        let np = rd_u32(&d, &mut i) as usize;
        let mut next_page = Vec::with_capacity(np);
        for _ in 0..np {
            next_page.push(rd_u16(&d, &mut i));
        }
        let tlen = rd_u32(&d, &mut i) as usize;
        let tail_pages = d[i..i + tlen].to_vec();
        i += tlen;
        let nslots = rd_u32(&d, &mut i) as usize;
        let mut slots = Vec::with_capacity(nslots);
        for _ in 0..nslots {
            let s: [u8; INLINE] = d[i..i + INLINE].try_into().unwrap();
            i += INLINE;
            slots.push(s);
        }
        let nw = rd_u32(&d, &mut i) as usize;
        let widths = d[i..i + nw].to_vec();
        i += nw;
        let nl = rd_u32(&d, &mut i) as usize;
        let long = d[i..i + nl].to_vec();
        i += nl;
        out.push(TourBlock {
            n,
            safe_top,
            links_len,
            path: path_arr,
            seg_head,
            seg_tail,
            seg_tail_len,
            next_page,
            tail_pages,
            slots,
            widths,
            long,
        });
    }
    out
}

fn run_prog_with(
    b: &ProgBlock,
    dst: &mut [u8],
    f: fn(&[[u8; INLINE]], &[u8], &[u8], &[u8], &mut [u8]) -> Option<usize>,
) -> usize {
    let mut d = 0;
    for &(first, last, count) in &b.segments {
        let mut p = first;
        loop {
            let words = if p == last {
                count as usize
            } else {
                PAGE_CODES
            };
            let start = page_start(b.scratch.len(), p, U16_PAGE_BYTES);
            let raw = &b.scratch[start..start + words * 2];
            d += f(&b.slots, &b.widths, &b.long, raw, &mut dst[d..]).unwrap();
            if p == last {
                break;
            }
            p = b.next_page[usize::from(p)];
        }
    }
    d
}

// ============================================================================
// Track P: Program::spell variants
// ============================================================================

// P0: Verbatim safe copy from src/open/out_tail_tour/program.rs
mod p0 {
    #![forbid(unsafe_code)]
    use super::{long_word, INLINE, LONG};

    #[inline(never)]
    pub fn p0_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut low = [0u8; 32];
        let mut d = 0usize;
        let mut pos = 0usize;
        'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
            let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
            let mut codes = [0u16; 16];
            for q in 0..4 {
                let v = u64::from_le_bytes(raw[q * 8..q * 8 + 8].try_into().unwrap());
                codes[q * 4] = v as u16;
                codes[q * 4 + 1] = (v >> 16) as u16;
                codes[q * 4 + 2] = (v >> 32) as u16;
                codes[q * 4 + 3] = (v >> 48) as u16;
            }
            let mut mask = 0u32;
            for i in 0..16 {
                low[i] = codes[i] as u8;
                mask |= u32::from(codes[i] >= 256) << i;
            }
            let mut prev = 0;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                d += i - prev;
                let w = usize::from(codes[i]);
                let len = widths[w];
                if len == LONG {
                    let bytes = long_word(&slots[w], long);
                    dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                    d += bytes.len();
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                d += 16 - prev;
            }
            pos += 32;
        }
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
}

// P1: Safe Rust (#![forbid(unsafe_code)]):
//   - No `codes` stack array (reads directly from `raw[2*i..2*i+2]`)
//   - No `low[32]` stack STLF: packs 16 low bytes into `u128` register and shifts `low128 >> (prev * 8)`
//   - Outlined #[cold] LONG copy helper
mod p1 {
    #![forbid(unsafe_code)]
    use super::{long_word, INLINE, LONG};

    #[cold]
    #[inline(never)]
    fn copy_long_safe(slot: &[u8; INLINE], long: &[u8], dst: &mut [u8], d: usize) -> Option<usize> {
        let bytes = long_word(slot, long);
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
        Some(d + bytes.len())
    }

    #[inline(never)]
    pub fn p1_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut d = 0usize;
        let mut pos = 0usize;
        'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
            let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
            let mut low_arr = [0u8; 16];
            let mut mask = 0u32;
            for i in 0..16 {
                let c = u16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]);
                low_arr[i] = c as u8;
                mask |= u32::from(c >= 256) << i;
            }
            let low128 = u128::from_le_bytes(low_arr);
            if mask == 0 {
                dst[d..d + INLINE].copy_from_slice(&low128.to_le_bytes());
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shifted = (low128 >> (prev * 8)).to_le_bytes();
                dst[d..d + INLINE].copy_from_slice(&shifted);
                d += i - prev;
                let w = usize::from(u16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]));
                let len = widths[w];
                if len == LONG {
                    d = copy_long_safe(&slots[w], long, dst, d)?;
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shifted = (low128 >> (prev * 8)).to_le_bytes();
                dst[d..d + INLINE].copy_from_slice(&shifted);
                d += 16 - prev;
            }
            pos += 32;
        }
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
}

// P2: B5-unsafe P1 (u128 register-shifted low, no codes stack copy, hoisted bounds checks, outlined cold LONG)
mod p2 {
    use super::{long_word_unchecked, INLINE, LONG};

    #[cold]
    #[inline(never)]
    unsafe fn copy_long_cold(
        slot: *const [u8; INLINE],
        long: *const u8,
        dst_ptr: *mut u8,
        dst_len: usize,
        d: usize,
    ) -> Option<usize> {
        let (src, len) = long_word_unchecked(slot, long);
        let end = d.checked_add(len)?;
        if end > dst_len {
            return None;
        }
        std::ptr::copy_nonoverlapping(src, dst_ptr.add(d), len);
        Some(end)
    }

    #[inline(never)]
    #[no_mangle]
    pub fn p2_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut d = 0usize;
        let mut pos = 0usize;
        let page_len = page.len();
        let dst_len = dst.len();
        let p_ptr = page.as_ptr();
        let d_ptr = dst.as_mut_ptr();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        unsafe {
            'groups: while pos + 32 <= page_len && d + 16 * INLINE <= dst_len {
                let raw = p_ptr.add(pos);
                let mut low_arr = [0u8; 16];
                let mut mask = 0u32;
                for i in 0..16 {
                    let c = u16::from_le((raw.add(2 * i) as *const u16).read_unaligned());
                    low_arr[i] = c as u8;
                    mask |= u32::from(c >= 256) << i;
                }
                let low128 = u128::from_le_bytes(low_arr);
                if mask == 0 {
                    (d_ptr.add(d) as *mut u128).write_unaligned(low128.to_le());
                    d += 16;
                    pos += 32;
                    continue;
                }
                let mut prev = 0usize;
                while mask != 0 {
                    let i = mask.trailing_zeros() as usize;
                    let shifted = (low128 >> (prev * 8)).to_le();
                    (d_ptr.add(d) as *mut u128).write_unaligned(shifted);
                    d += i - prev;
                    let w = usize::from(u16::from_le(
                        (raw.add(2 * i) as *const u16).read_unaligned(),
                    ));
                    let len = *w_ptr.add(w);
                    if len == LONG {
                        d = copy_long_cold(s_ptr.add(w), l_ptr, d_ptr, dst_len, d)?;
                        if d + (15 - i) * INLINE > dst_len {
                            pos += 2 * (i + 1);
                            break 'groups;
                        }
                    } else {
                        std::ptr::copy_nonoverlapping(
                            s_ptr.add(w) as *const u8,
                            d_ptr.add(d),
                            INLINE,
                        );
                        d += usize::from(len);
                    }
                    prev = i + 1;
                    mask &= mask - 1;
                }
                if prev < 16 {
                    let shifted = (low128 >> (prev * 8)).to_le();
                    (d_ptr.add(d) as *mut u128).write_unaligned(shifted);
                    d += 16 - prev;
                }
                pos += 32;
            }
        }
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }
}

// P3: B5-unsafe SSSE3 pshufb XMM-resident `low` + no `codes` stack copy + outlined #[cold] LONG (memcpy)
mod p3 {
    use super::{long_word_unchecked, INLINE, LONG, SHIFT_TABLE};
    use std::arch::x86_64::*;

    #[cold]
    #[inline(never)]
    unsafe fn copy_long_cold(
        slot: *const [u8; INLINE],
        long: *const u8,
        dst_ptr: *mut u8,
        dst_len: usize,
        d: usize,
    ) -> Option<usize> {
        let (src, len) = long_word_unchecked(slot, long);
        let end = d.checked_add(len)?;
        if end > dst_len {
            return None;
        }
        std::ptr::copy_nonoverlapping(src, dst_ptr.add(d), len);
        Some(end)
    }

    #[target_feature(enable = "ssse3")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn p3_spell_page_ssse3(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut d = 0usize;
        let mut pos = 0usize;
        let page_len = page.len();
        let dst_len = dst.len();
        let p_ptr = page.as_ptr();
        let d_ptr = dst.as_mut_ptr();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();
        let shuf_base = SHIFT_TABLE.0.as_ptr() as *const __m128i;

        let mask_ff = _mm_set1_epi16(0x00ff);
        let zero = _mm_setzero_si128();
        let thresh = _mm_set1_epi16(255);

        'groups: while pos + 32 <= page_len && d + 16 * INLINE <= dst_len {
            let raw = p_ptr.add(pos);
            let v0 = _mm_loadu_si128(raw as *const __m128i);
            let v1 = _mm_loadu_si128(raw.add(16) as *const __m128i);
            // Non-literal mask: u16 >= 256 <=> subs_epu16(255, v) == 0
            let m0 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v0), zero);
            let m1 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v1), zero);
            let mut mask = _mm_movemask_epi8(_mm_packs_epi16(m0, m1)) as u32;
            let low_vec = _mm_packus_epi16(_mm_and_si128(v0, mask_ff), _mm_and_si128(v1, mask_ff));

            if mask == 0 {
                _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, low_vec);
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += i - prev;
                let w = usize::from(u16::from_le(
                    (raw.add(2 * i) as *const u16).read_unaligned(),
                ));
                let len = *w_ptr.add(w);
                if len == LONG {
                    d = copy_long_cold(s_ptr.add(w), l_ptr, d_ptr, dst_len, d)?;
                    if d + (15 - i) * INLINE > dst_len {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                    _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, sv);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += 16 - prev;
            }
            pos += 32;
        }
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }

    pub fn p3_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { p3_spell_page_ssse3(slots, widths, long, page, dst) }
    }
}

// P4: B5-unsafe AVX2 16-code pack+mask + pshufb XMM-resident `low` + inline AVX2 32B/64B LONG copy (ZERO calls in hot loop!)
mod p4 {
    use super::{copy_long_avx2_inline, long_word_unchecked, INLINE, LONG, SHIFT_TABLE};
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn p4_spell_page_avx2(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut d = 0usize;
        let mut pos = 0usize;
        let page_len = page.len();
        let dst_len = dst.len();
        let p_ptr = page.as_ptr();
        let d_ptr = dst.as_mut_ptr();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();
        let shuf_base = SHIFT_TABLE.0.as_ptr() as *const __m128i;

        let mask_ff = _mm256_set1_epi16(0x00ff);
        let zero256 = _mm256_setzero_si256();
        let thresh256 = _mm256_set1_epi16(255);

        'groups: while pos + 32 <= page_len && d + 16 * INLINE <= dst_len {
            let raw = p_ptr.add(pos);
            let v = _mm256_loadu_si256(raw as *const __m256i);
            let m = _mm256_cmpeq_epi16(_mm256_subs_epu16(thresh256, v), zero256);
            // Pack 16-bit lane masks -> 8-bit in 2x128 lanes, then extract lo/hi
            let m_lo = _mm256_castsi256_si128(m);
            let m_hi = _mm256_extracti128_si256::<1>(m);
            let mut mask = _mm_movemask_epi8(_mm_packs_epi16(m_lo, m_hi)) as u32;

            let v_low = _mm256_and_si256(v, mask_ff);
            let vl_lo = _mm256_castsi256_si128(v_low);
            let vl_hi = _mm256_extracti128_si256::<1>(v_low);
            let low_vec = _mm_packus_epi16(vl_lo, vl_hi);

            if mask == 0 {
                _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, low_vec);
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += i - prev;
                let w = usize::from(u16::from_le(
                    (raw.add(2 * i) as *const u16).read_unaligned(),
                ));
                let len = *w_ptr.add(w);
                if len == LONG {
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let end = d + blen;
                    if end > dst_len {
                        return None;
                    }
                    copy_long_avx2_inline(d_ptr.add(d), src, blen);
                    d = end;
                    if d + (15 - i) * INLINE > dst_len {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                    _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, sv);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += 16 - prev;
            }
            pos += 32;
        }
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }

    pub fn p4_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { p4_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// P5: B5-unsafe SSSE3 pshufb XMM-resident `low` + inline SSE 32B/16B LONG copy (zero calls in hot loop)
mod p5 {
    use super::{copy_long_sse_inline, long_word_unchecked, INLINE, LONG, SHIFT_TABLE};
    use std::arch::x86_64::*;

    #[target_feature(enable = "ssse3")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn p5_spell_page_ssse3(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let mut d = 0usize;
        let mut pos = 0usize;
        let page_len = page.len();
        let dst_len = dst.len();
        let p_ptr = page.as_ptr();
        let d_ptr = dst.as_mut_ptr();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();
        let shuf_base = SHIFT_TABLE.0.as_ptr() as *const __m128i;

        let mask_ff = _mm_set1_epi16(0x00ff);
        let zero = _mm_setzero_si128();
        let thresh = _mm_set1_epi16(255);

        'groups: while pos + 32 <= page_len && d + 16 * INLINE <= dst_len {
            let raw = p_ptr.add(pos);
            let v0 = _mm_loadu_si128(raw as *const __m128i);
            let v1 = _mm_loadu_si128(raw.add(16) as *const __m128i);
            let m0 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v0), zero);
            let m1 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v1), zero);
            let mut mask = _mm_movemask_epi8(_mm_packs_epi16(m0, m1)) as u32;
            let low_vec = _mm_packus_epi16(_mm_and_si128(v0, mask_ff), _mm_and_si128(v1, mask_ff));

            if mask == 0 {
                _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, low_vec);
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += i - prev;
                let w = usize::from(u16::from_le(
                    (raw.add(2 * i) as *const u16).read_unaligned(),
                ));
                let len = *w_ptr.add(w);
                if len == LONG {
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let end = d + blen;
                    if end > dst_len {
                        return None;
                    }
                    copy_long_sse_inline(d_ptr.add(d), src, blen);
                    d = end;
                    if d + (15 - i) * INLINE > dst_len {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                    _mm_storeu_si128(d_ptr.add(d) as *mut __m128i, sv);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    d_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += 16 - prev;
            }
            pos += 32;
        }
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }

    pub fn p5_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { p5_spell_page_ssse3(slots, widths, long, page, dst) }
    }
}

// ============================================================================
// Track T: Out-tail tour spelling + evacuation variants
// ============================================================================

#[inline(always)]
fn edges_as_bytes_mut(edges: &mut [u32]) -> &mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(edges.as_mut_ptr() as *mut u8, edges.len() * 4) }
}

#[cold]
#[inline(never)]
#[no_mangle]
fn shared_evacuate_to_edges_u16(
    next_page: &[u16],
    cur_rem_bytes: &[u8],
    path: &[usize; N],
    cur_idx: usize,
    next_in_cur: u16,
    seg_head: &[u16; N],
    seg_tail: &[u16; N],
    seg_tail_len: &[u16; N],
    n: usize,
    out: &[u8],
    edges_buf: &mut [u32],
) -> usize {
    let dst = edges_as_bytes_mut(edges_buf);
    let mut bpos = cur_rem_bytes.len();
    dst[..bpos].copy_from_slice(cur_rem_bytes);
    let mut p = next_in_cur;
    let cur_seg = path[cur_idx];
    while p != NONE_PAGE {
        let cnt = if p == seg_tail[cur_seg] {
            usize::from(seg_tail_len[cur_seg])
        } else {
            PAGE_CODES
        };
        let base = page_start(n, p, U16_PAGE_BYTES);
        let bytes = cnt * 2;
        dst[bpos..bpos + bytes].copy_from_slice(&out[base..base + bytes]);
        bpos += bytes;
        p = next_page[usize::from(p)];
    }
    for &seg in &path[cur_idx + 1..] {
        let mut q = seg_head[seg];
        while q != NONE_PAGE {
            let cnt = if q == seg_tail[seg] {
                usize::from(seg_tail_len[seg])
            } else {
                PAGE_CODES
            };
            let base = page_start(n, q, U16_PAGE_BYTES);
            let bytes = cnt * 2;
            dst[bpos..bpos + bytes].copy_from_slice(&out[base..base + bytes]);
            bpos += bytes;
            q = next_page[usize::from(q)];
        }
    }
    bpos / 2
}

// T0: Verbatim copy from src/open/out_tail_tour.rs
mod t0 {
    use super::{
        edges_as_bytes_mut, long_word, page_start, shared_evacuate_to_edges_u16, TourBlock, INLINE,
        LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES,
    };

    enum ChunkHit {
        Done(usize),
        Long { wi: usize, w: usize, d: usize },
    }

    #[inline(always)]
    fn copy_long_slice(dst: &mut [u8], src: &[u8]) {
        let len = src.len();
        assert_eq!(dst.len(), len);
        if len >= 16 {
            let s = src.as_ptr();
            let d = dst.as_mut_ptr();
            unsafe {
                let mut i = 0usize;
                while i + 32 <= len {
                    std::ptr::copy_nonoverlapping(s.add(i), d.add(i), 32);
                    i += 32;
                }
                if i + 16 <= len {
                    std::ptr::copy_nonoverlapping(s.add(i), d.add(i), 16);
                }
                std::ptr::copy_nonoverlapping(s.add(len - 16), d.add(len - 16), 16);
            }
        } else {
            dst.copy_from_slice(src);
        }
    }

    #[inline(always)]
    unsafe fn spell_codes_until_long(
        page_bytes: &[u8],
        start_wi: usize,
        cnt: usize,
        out_ptr: *mut u8,
        d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
    ) -> ChunkHit {
        let p_base = page_bytes.as_ptr();
        let mut p_cur = p_base.add(start_wi * 2);
        let p_end = p_base.add(cnt * 2);
        let pair_end = p_cur.add(((cnt - start_wi) & !1) * 2);
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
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
            if l0 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                let wi = ((p_cur.offset_from(p_base) as usize) >> 1) + 1;
                let cur_d = dst.offset_from(out_ptr) as usize;
                return ChunkHit::Long {
                    wi,
                    w: w1,
                    d: cur_d,
                };
            }
            let wi = (p_cur.offset_from(p_base) as usize) >> 1;
            let cur_d = dst.offset_from(out_ptr) as usize;
            return ChunkHit::Long {
                wi,
                w: w0,
                d: cur_d,
            };
        }
        if p_cur < p_end {
            let word = u16::from_le((p_cur as *const u16).read_unaligned());
            let w = usize::from(word);
            let len = *w_ptr.add(w);
            if len == LONG {
                let wi = (p_cur.offset_from(p_base) as usize) >> 1;
                let cur_d = dst.offset_from(out_ptr) as usize;
                return ChunkHit::Long { wi, w, d: cur_d };
            }
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
        }
        ChunkHit::Done(dst.offset_from(out_ptr) as usize)
    }

    #[inline(never)]
    #[no_mangle]
    fn t0_spell_evac_u16_no_settle(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let mut wi = 0usize;
                while wi < cnt {
                    let hit = unsafe {
                        spell_codes_until_long(chunk, wi, cnt, out.as_mut_ptr(), d, slots, widths)
                    };
                    match hit {
                        ChunkHit::Done(new_d) => {
                            d = new_d;
                            break;
                        }
                        ChunkHit::Long { wi: lwi, w, d: ld } => {
                            let value = long_word(&slots[w], long);
                            let end = ld + value.len();
                            if end > n {
                                out[ld..n].copy_from_slice(&value[..n - ld]);
                                return n;
                            }
                            copy_long_slice(&mut out[ld..end], value);
                            d = end;
                            wi = lwi + 1;
                            if d + (cnt - wi) * INLINE > n {
                                for pair in chunk[wi * 2..].chunks_exact(2) {
                                    if d >= n {
                                        return d;
                                    }
                                    let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                    let len = widths[cw];
                                    if len == LONG {
                                        let val = long_word(&slots[cw], long);
                                        if d + val.len() > n {
                                            out[d..n].copy_from_slice(&val[..n - d]);
                                            return n;
                                        }
                                        copy_long_slice(&mut out[d..d + val.len()], val);
                                        d += val.len();
                                    } else {
                                        out[d..d + INLINE].copy_from_slice(&slots[cw]);
                                        d += usize::from(len);
                                    }
                                }
                                break;
                            }
                        }
                    }
                }
            } else {
                for pair in chunk.chunks_exact(2) {
                    if d >= n {
                        return d;
                    }
                    let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                    let len = widths[w];
                    if len == LONG {
                        let value = long_word(&slots[w], long);
                        if d + value.len() > n {
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return n;
                        }
                        copy_long_slice(&mut out[d..d + value.len()], value);
                        d += value.len();
                    } else {
                        out[d..d + INLINE].copy_from_slice(&slots[w]);
                        d += usize::from(len);
                    }
                }
            }
        }
        d
    }

    #[inline(never)]
    #[no_mangle]
    pub fn t0_spell_direct_no_settle(
        next_page: &[u16],
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        links: &mut [u32],
    ) -> usize {
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t0_spell_evac_u16_no_settle(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                let mut wi = 0usize;
                while wi < cnt {
                    let hit = {
                        let (head, tail) = out.split_at_mut(safe_top);
                        let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                        unsafe {
                            spell_codes_until_long(
                                page_bytes,
                                wi,
                                cnt,
                                head.as_mut_ptr(),
                                d,
                                slots,
                                widths,
                            )
                        }
                    };
                    match hit {
                        ChunkHit::Done(new_d) => {
                            d = new_d;
                            break;
                        }
                        ChunkHit::Long { wi: lwi, w, d: ld } => {
                            let value = long_word(&slots[w], long);
                            let end = ld + value.len();
                            if end > n {
                                out[ld..n].copy_from_slice(&value[..n - ld]);
                                return n;
                            }
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = shared_evacuate_to_edges_u16(
                                    next_page,
                                    &out[base + (lwi + 1) * 2..base + cnt * 2],
                                    path,
                                    idx,
                                    next_p,
                                    seg_head,
                                    seg_tail,
                                    seg_tail_len,
                                    n,
                                    out,
                                    links,
                                );
                                copy_long_slice(&mut out[ld..end], value);
                                return t0_spell_evac_u16_no_settle(
                                    &edges_as_bytes_mut(links)[..evac_codes * 2],
                                    end,
                                    slots,
                                    widths,
                                    long,
                                    n,
                                    out,
                                );
                            }
                            copy_long_slice(&mut out[ld..end], value);
                            d = end;
                            wi = lwi + 1;
                        }
                    }
                }
                p = next_p;
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        t0_spell_direct_no_settle(
            &b.next_page,
            &b.path,
            &b.seg_head,
            &b.seg_tail,
            &b.seg_tail_len,
            b.safe_top,
            &b.slots,
            &b.widths,
            &b.long,
            b.n,
            out,
            &mut links[..b.links_len],
        )
    }
}

// Shared tail fallback for evacuated pages near `n`
#[cold]
#[inline(never)]
fn spell_tail_checked(
    rem_bytes: &[u8],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut [u8],
) -> usize {
    for pair in rem_bytes.chunks_exact(2) {
        if d >= n {
            return d;
        }
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        if len == LONG {
            let value = long_word(&slots[w], long);
            if d + value.len() > n {
                out[d..n].copy_from_slice(&value[..n - d]);
                return n;
            }
            out[d..d + value.len()].copy_from_slice(value);
            d += value.len();
        } else {
            out[d..d + INLINE].copy_from_slice(&slots[w]);
            d += usize::from(len);
        }
    }
    d
}

// T1: In-loop LONG handling (no ChunkHit::Long exit/re-entry, no dead len<16 memcpy, clean pointer loop)
mod t1 {
    use super::{
        copy_long_sse_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, N, NONE_PAGE,
        PAGE_CODES, U16_PAGE_BYTES,
    };

    /// Spells `page_bytes` directly into `out_ptr + d` while `d + remaining*INLINE <= limit`.
    /// Returns `(new_d, next_byte_offset)` — `next_byte_offset == page_bytes.len()` on normal completion,
    /// or `< page_bytes.len()` if a LONG word pushed `d + remaining*INLINE > limit` (needs evac or tail).
    #[inline(always)]
    unsafe fn spell_page_inloop_2x(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        mut d: usize,
        limit: usize,
        n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        let mut p_cur = p_base;
        let p_end = p_base.add(p_len);
        let pair_end = p_base.add(p_len & !3);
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
            // Handle w0
            if l0 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                // w1 must be LONG
                let (src, blen) = long_word_unchecked(s_ptr.add(w1), l_ptr);
                let ld = dst.offset_from(out_ptr) as usize;
                let end = ld + blen;
                p_cur = p_cur.add(4);
                let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                if end > n || end + rem_codes * INLINE > limit {
                    return (ld, p_cur.offset_from(p_base) as usize - 2);
                }
                copy_long_sse_inline(dst, src, blen);
                dst = out_ptr.add(end);
                continue;
            }
            // w0 is LONG
            let (src, blen) = long_word_unchecked(s_ptr.add(w0), l_ptr);
            let ld = dst.offset_from(out_ptr) as usize;
            let end = ld + blen;
            let rem_codes_after_w0 = (p_end.offset_from(p_cur.add(2)) as usize) >> 1;
            if end > n || end + rem_codes_after_w0 * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_sse_inline(dst, src, blen);
            dst = out_ptr.add(end);
            // Now handle w1
            if l1 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l1));
                p_cur = p_cur.add(4);
                continue;
            }
            let (src1, blen1) = long_word_unchecked(s_ptr.add(w1), l_ptr);
            let ld1 = end;
            let end1 = ld1 + blen1;
            p_cur = p_cur.add(4);
            let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
            if end1 > n || end1 + rem_codes * INLINE > limit {
                return (ld1, p_cur.offset_from(p_base) as usize - 2);
            }
            copy_long_sse_inline(dst, src1, blen1);
            dst = out_ptr.add(end1);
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
                copy_long_sse_inline(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
        d = dst.offset_from(out_ptr) as usize;
        (d, p_len)
    }

    #[inline(never)]
    #[no_mangle]
    fn t1_spell_evac(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = unsafe {
                    spell_page_inloop_2x(
                        chunk.as_ptr(),
                        chunk.len(),
                        out_ptr,
                        d,
                        n,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    #[inline(never)]
    #[no_mangle]
    pub fn t1_spell_direct_no_settle(
        next_page: &[u16],
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        links: &mut [u32],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t1_spell_evac(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                let (nd, next_off) = unsafe {
                    let out_ptr = out.as_mut_ptr();
                    spell_page_inloop_2x(
                        out_ptr.add(base),
                        cnt * 2,
                        out_ptr,
                        d,
                        safe_top,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < cnt * 2 {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base + next_off..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t1_spell_evac(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        t1_spell_direct_no_settle(
            &b.next_page,
            &b.path,
            &b.seg_head,
            &b.seg_tail,
            &b.seg_tail_len,
            b.safe_top,
            &b.slots,
            &b.widths,
            &b.long,
            b.n,
            out,
            &mut links[..b.links_len],
        )
    }
}

// T2: 4x-unrolled in-loop LONG speller (`((l0|l1|l2|l3) & 0x80) == 0`)
mod t2 {
    use super::{
        copy_long_sse_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, N, NONE_PAGE,
        PAGE_CODES, U16_PAGE_BYTES,
    };

    #[inline(always)]
    unsafe fn spell_page_inloop_4x(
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
        let quad_end = p_base.add(p_len & !7);
        let mut dst = out_ptr.add(d);

        while p_cur < quad_end {
            let quad = u64::from_le((p_cur as *const u64).read_unaligned());
            let w0 = (quad & 0xFFFF) as usize;
            let w1 = ((quad >> 16) & 0xFFFF) as usize;
            let w2 = ((quad >> 32) & 0xFFFF) as usize;
            let w3 = (quad >> 48) as usize;
            let l0 = *w_ptr.add(w0);
            let l1 = *w_ptr.add(w1);
            let l2 = *w_ptr.add(w2);
            let l3 = *w_ptr.add(w3);
            if ((l0 | l1 | l2 | l3) & 0x80) == 0 {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l1));
                std::ptr::copy_nonoverlapping(s_ptr.add(w2) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l2));
                std::ptr::copy_nonoverlapping(s_ptr.add(w3) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l3));
                p_cur = p_cur.add(8);
                continue;
            }
            for (k, (w, l)) in [(w0, l0), (w1, l1), (w2, l2), (w3, l3)]
                .into_iter()
                .enumerate()
            {
                if l != LONG {
                    std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                    dst = dst.add(usize::from(l));
                } else {
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let ld = dst.offset_from(out_ptr) as usize;
                    let end = ld + blen;
                    let off = p_cur.offset_from(p_base) as usize + k * 2;
                    let rem_codes = (p_len - off - 2) >> 1;
                    if end > n || end + rem_codes * INLINE > limit {
                        return (ld, off);
                    }
                    copy_long_sse_inline(dst, src, blen);
                    dst = out_ptr.add(end);
                }
            }
            p_cur = p_cur.add(8);
        }
        while p_cur < p_end {
            let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
            let len = *w_ptr.add(w);
            if len == LONG {
                let ld = dst.offset_from(out_ptr) as usize;
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let end = ld + blen;
                let off = p_cur.offset_from(p_base) as usize;
                let rem_codes = (p_len - off - 2) >> 1;
                if end > n || end + rem_codes * INLINE > limit {
                    return (ld, off);
                }
                copy_long_sse_inline(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
            p_cur = p_cur.add(2);
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    #[inline(never)]
    #[no_mangle]
    fn t2_spell_evac(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = unsafe {
                    spell_page_inloop_4x(
                        chunk.as_ptr(),
                        chunk.len(),
                        out_ptr,
                        d,
                        n,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    #[inline(never)]
    #[no_mangle]
    pub fn t2_spell_direct_no_settle(
        next_page: &[u16],
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        links: &mut [u32],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t2_spell_evac(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                let (nd, next_off) = unsafe {
                    let out_ptr = out.as_mut_ptr();
                    spell_page_inloop_4x(
                        out_ptr.add(base),
                        cnt * 2,
                        out_ptr,
                        d,
                        safe_top,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < cnt * 2 {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base + next_off..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t2_spell_evac(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        t2_spell_direct_no_settle(
            &b.next_page,
            &b.path,
            &b.seg_head,
            &b.seg_tail,
            &b.seg_tail_len,
            b.safe_top,
            &b.slots,
            &b.widths,
            &b.long,
            b.n,
            out,
            &mut links[..b.links_len],
        )
    }
}

// T3: SSSE3 16-code pshufb direct-page + evac speller (zero STLF, zero ChunkHit::Long re-entry, inline SSE LONG)
mod t3 {
    use super::{
        copy_long_sse_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, N, NONE_PAGE,
        PAGE_CODES, SHIFT_TABLE, U16_PAGE_BYTES,
    };
    use std::arch::x86_64::*;

    #[target_feature(enable = "ssse3")]
    #[inline]
    unsafe fn spell_page_ssse3(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        mut d: usize,
        limit: usize,
        n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        let shuf_base = SHIFT_TABLE.0.as_ptr() as *const __m128i;
        let mask_ff = _mm_set1_epi16(0x00ff);
        let zero = _mm_setzero_si128();
        let thresh = _mm_set1_epi16(255);
        let mut pos = 0usize;

        while pos + 32 <= p_len {
            let raw = p_base.add(pos);
            let v0 = _mm_loadu_si128(raw as *const __m128i);
            let v1 = _mm_loadu_si128(raw.add(16) as *const __m128i);
            let m0 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v0), zero);
            let m1 = _mm_cmpeq_epi16(_mm_subs_epu16(thresh, v1), zero);
            let mut mask = _mm_movemask_epi8(_mm_packs_epi16(m0, m1)) as u32;
            let low_vec = _mm_packus_epi16(_mm_and_si128(v0, mask_ff), _mm_and_si128(v1, mask_ff));

            if mask == 0 {
                _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, low_vec);
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    out_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += i - prev;
                let w = usize::from(u16::from_le(
                    (raw.add(2 * i) as *const u16).read_unaligned(),
                ));
                let len = *w_ptr.add(w);
                if len == LONG {
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let end = d + blen;
                    let off = pos + 2 * i;
                    let rem_codes = (p_len - off - 2) >> 1;
                    if end > n || end + rem_codes * INLINE > limit {
                        return (d, off);
                    }
                    copy_long_sse_inline(out_ptr.add(d), src, blen);
                    d = end;
                } else {
                    let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                    _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, sv);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    out_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += 16 - prev;
            }
            pos += 32;
        }
        while pos < p_len {
            let w = usize::from(u16::from_le(
                (p_base.add(pos) as *const u16).read_unaligned(),
            ));
            let len = *w_ptr.add(w);
            if len == LONG {
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let end = d + blen;
                let rem_codes = (p_len - pos - 2) >> 1;
                if end > n || end + rem_codes * INLINE > limit {
                    return (d, pos);
                }
                copy_long_sse_inline(out_ptr.add(d), src, blen);
                d = end;
            } else {
                let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, sv);
                d += usize::from(len);
            }
            pos += 2;
        }
        (d, p_len)
    }

    #[target_feature(enable = "ssse3")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn t3_spell_evac_ssse3(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = spell_page_ssse3(
                    chunk.as_ptr(),
                    chunk.len(),
                    out_ptr,
                    d,
                    n,
                    n,
                    s_ptr,
                    w_ptr,
                    l_ptr,
                );
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    #[target_feature(enable = "ssse3")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn t3_spell_direct_ssse3(
        next_page: &[u16],
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        links: &mut [u32],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t3_spell_evac_ssse3(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                let out_ptr = out.as_mut_ptr();
                let (nd, next_off) = spell_page_ssse3(
                    out_ptr.add(base),
                    cnt * 2,
                    out_ptr,
                    d,
                    safe_top,
                    n,
                    s_ptr,
                    w_ptr,
                    l_ptr,
                );
                d = nd;
                if next_off < cnt * 2 {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base + next_off..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t3_spell_evac_ssse3(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        unsafe {
            t3_spell_direct_ssse3(
                &b.next_page,
                &b.path,
                &b.seg_head,
                &b.seg_tail,
                &b.seg_tail_len,
                b.safe_top,
                &b.slots,
                &b.widths,
                &b.long,
                b.n,
                out,
                &mut links[..b.links_len],
            )
        }
    }
}

// T4: AVX2 16-code pack+mask + pshufb + inline AVX2 32B/64B LONG in Track T
mod t4 {
    use super::{
        copy_long_avx2_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, N, NONE_PAGE,
        PAGE_CODES, SHIFT_TABLE, U16_PAGE_BYTES,
    };
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx2")]
    #[inline]
    unsafe fn spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        mut d: usize,
        limit: usize,
        n: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        let shuf_base = SHIFT_TABLE.0.as_ptr() as *const __m128i;
        let mask_ff = _mm256_set1_epi16(0x00ff);
        let zero256 = _mm256_setzero_si256();
        let thresh256 = _mm256_set1_epi16(255);
        let mut pos = 0usize;

        while pos + 32 <= p_len {
            let raw = p_base.add(pos);
            let v = _mm256_loadu_si256(raw as *const __m256i);
            let m = _mm256_cmpeq_epi16(_mm256_subs_epu16(thresh256, v), zero256);
            let m_lo = _mm256_castsi256_si128(m);
            let m_hi = _mm256_extracti128_si256::<1>(m);
            let mut mask = _mm_movemask_epi8(_mm_packs_epi16(m_lo, m_hi)) as u32;

            let v_low = _mm256_and_si256(v, mask_ff);
            let vl_lo = _mm256_castsi256_si128(v_low);
            let vl_hi = _mm256_extracti128_si256::<1>(v_low);
            let low_vec = _mm_packus_epi16(vl_lo, vl_hi);

            if mask == 0 {
                _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, low_vec);
                d += 16;
                pos += 32;
                continue;
            }
            let mut prev = 0usize;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    out_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += i - prev;
                let w = usize::from(u16::from_le(
                    (raw.add(2 * i) as *const u16).read_unaligned(),
                ));
                let len = *w_ptr.add(w);
                if len == LONG {
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let end = d + blen;
                    let off = pos + 2 * i;
                    let rem_codes = (p_len - off - 2) >> 1;
                    if end > n || end + rem_codes * INLINE > limit {
                        return (d, off);
                    }
                    copy_long_avx2_inline(out_ptr.add(d), src, blen);
                    d = end;
                } else {
                    let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                    _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, sv);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let shuf = _mm_load_si128(shuf_base.add(prev));
                _mm_storeu_si128(
                    out_ptr.add(d) as *mut __m128i,
                    _mm_shuffle_epi8(low_vec, shuf),
                );
                d += 16 - prev;
            }
            pos += 32;
        }
        while pos < p_len {
            let w = usize::from(u16::from_le(
                (p_base.add(pos) as *const u16).read_unaligned(),
            ));
            let len = *w_ptr.add(w);
            if len == LONG {
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let end = d + blen;
                let rem_codes = (p_len - pos - 2) >> 1;
                if end > n || end + rem_codes * INLINE > limit {
                    return (d, pos);
                }
                copy_long_avx2_inline(out_ptr.add(d), src, blen);
                d = end;
            } else {
                let sv = _mm_loadu_si128(s_ptr.add(w) as *const __m128i);
                _mm_storeu_si128(out_ptr.add(d) as *mut __m128i, sv);
                d += usize::from(len);
            }
            pos += 2;
        }
        (d, p_len)
    }

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn t4_spell_evac_avx2(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = spell_page_avx2(
                    chunk.as_ptr(),
                    chunk.len(),
                    out_ptr,
                    d,
                    n,
                    n,
                    s_ptr,
                    w_ptr,
                    l_ptr,
                );
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn t4_spell_direct_avx2(
        next_page: &[u16],
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
        links: &mut [u32],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t4_spell_evac_avx2(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                let out_ptr = out.as_mut_ptr();
                let (nd, next_off) = spell_page_avx2(
                    out_ptr.add(base),
                    cnt * 2,
                    out_ptr,
                    d,
                    safe_top,
                    n,
                    s_ptr,
                    w_ptr,
                    l_ptr,
                );
                d = nd;
                if next_off < cnt * 2 {
                    let evac_codes = shared_evacuate_to_edges_u16(
                        next_page,
                        &out[base + next_off..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return t4_spell_evac_avx2(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        unsafe {
            t4_spell_direct_avx2(
                &b.next_page,
                &b.path,
                &b.seg_head,
                &b.seg_tail,
                &b.seg_tail_len,
                b.safe_top,
                &b.slots,
                &b.widths,
                &b.long,
                b.n,
                out,
                &mut links[..b.links_len],
            )
        }
    }
}

// P6: B5-unsafe 2x-unrolled in-loop LONG speller with AVX2 32B/64B LONG copy (zero ChunkHit exit/re-entry, zero mask-loop mispredicts, zero low STLF)
mod p6 {
    use super::{copy_long_avx2_inline, long_word_unchecked, INLINE, LONG};

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    pub unsafe fn p6_spell_page_avx2(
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
                // Single-code advance on LONG pair (keeps code tiny and spill-free)
                let (w, l) = if l0 != LONG {
                    std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_p, INLINE);
                    dst_p = dst_p.add(usize::from(l0));
                    p_cur = p_cur.add(2);
                    (w1, l1)
                } else {
                    (w0, l0)
                };
                debug_assert_eq!(l, LONG);
                let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                let cur_d = dst_p.offset_from(d_base) as usize;
                let end = cur_d + blen;
                if end > dst_len {
                    return None;
                }
                copy_long_avx2_inline(dst_p, src, blen);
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
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }

    pub fn p6_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        unsafe { p6_spell_page_avx2(slots, widths, long, page, dst) }
    }
}

// P7: B5-unsafe 2x-unrolled in-loop LONG speller with SSE2 32B/16B LONG copy (portable baseline x86-64!)
mod p7 {
    use super::{copy_long_sse_inline, long_word_unchecked, INLINE, LONG};

    #[inline(never)]
    #[no_mangle]
    pub fn p7_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let p_base = page.as_ptr();
        let p_len = page.len();
        let p_end = unsafe { p_base.add(p_len) };
        let pair_end = unsafe { p_base.add(p_len.saturating_sub(3)) };
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut d = 0usize;

        unsafe {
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
                    let w = if l0 != LONG {
                        std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst_p, INLINE);
                        dst_p = dst_p.add(usize::from(l0));
                        p_cur = p_cur.add(2);
                        w1
                    } else {
                        w0
                    };
                    let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
                    let cur_d = dst_p.offset_from(d_base) as usize;
                    let end = cur_d + blen;
                    if end > dst_len {
                        return None;
                    }
                    copy_long_sse_inline(dst_p, src, blen);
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
        }
        let pos = unsafe { p_cur.offset_from(p_base) as usize };
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = widths[w];
            let bytes = if len == LONG {
                super::long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }
}

// T5: Clean single-LONG-block outlined 2x speller with AVX2 32B/64B LONG copy
mod t5 {
    use super::{
        copy_long_avx2_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, NONE_PAGE,
        PAGE_CODES, U16_PAGE_BYTES,
    };

    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[no_mangle]
    unsafe fn t5_spell_page_avx2(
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
            let w = if l0 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                p_cur = p_cur.add(2);
                w1
            } else {
                w0
            };
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_ptr) as usize;
            let end = ld + blen;
            let next_p = p_cur.add(2);
            let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
            if end > n || end + rem_codes * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_avx2_inline(dst, src, blen);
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
                copy_long_avx2_inline(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    #[inline(never)]
    fn t5_spell_evac(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = unsafe {
                    t5_spell_page_avx2(
                        chunk.as_ptr(),
                        chunk.len(),
                        out_ptr,
                        d,
                        n,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        let s_ptr = b.slots.as_ptr();
        let w_ptr = b.widths.as_ptr();
        let l_ptr = b.long.as_ptr();
        let mut d = 0usize;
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
                    return t5_spell_evac(
                        &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                        d,
                        &b.slots,
                        &b.widths,
                        &b.long,
                        b.n,
                        out,
                    );
                }
                let (nd, next_off) = unsafe {
                    let out_ptr = out.as_mut_ptr();
                    t5_spell_page_avx2(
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
                    return t5_spell_evac(
                        &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                        d,
                        &b.slots,
                        &b.widths,
                        &b.long,
                        b.n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
    }
}

// T6: Clean single-LONG-block outlined 2x speller with portable SSE2 32B/16B LONG copy
mod t6 {
    use super::{
        copy_long_sse_inline, edges_as_bytes_mut, long_word_unchecked, page_start,
        shared_evacuate_to_edges_u16, spell_tail_checked, TourBlock, INLINE, LONG, NONE_PAGE,
        PAGE_CODES, U16_PAGE_BYTES,
    };

    #[inline(never)]
    #[no_mangle]
    unsafe fn t6_spell_page_sse2(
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
            let w = if l0 != LONG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(l0));
                p_cur = p_cur.add(2);
                w1
            } else {
                w0
            };
            let (src, blen) = long_word_unchecked(s_ptr.add(w), l_ptr);
            let ld = dst.offset_from(out_ptr) as usize;
            let end = ld + blen;
            let next_p = p_cur.add(2);
            let rem_codes = (p_end.offset_from(next_p) as usize) >> 1;
            if end > n || end + rem_codes * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_sse_inline(dst, src, blen);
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
                copy_long_sse_inline(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    #[inline(never)]
    fn t6_spell_evac(
        evac_bytes: &[u8],
        mut d: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut [u8],
    ) -> usize {
        let s_ptr = slots.as_ptr();
        let w_ptr = widths.as_ptr();
        let l_ptr = long.as_ptr();
        let out_ptr = out.as_mut_ptr();
        for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
            let cnt = chunk.len() / 2;
            if d + cnt * INLINE <= n {
                let (nd, next_off) = unsafe {
                    t6_spell_page_sse2(
                        chunk.as_ptr(),
                        chunk.len(),
                        out_ptr,
                        d,
                        n,
                        n,
                        s_ptr,
                        w_ptr,
                        l_ptr,
                    )
                };
                d = nd;
                if next_off < chunk.len() {
                    d = spell_tail_checked(&chunk[next_off..], d, slots, widths, long, n, out);
                    if d >= n {
                        return n;
                    }
                }
            } else {
                d = spell_tail_checked(chunk, d, slots, widths, long, n, out);
                if d >= n {
                    return n;
                }
            }
        }
        d
    }

    pub fn run(b: &TourBlock, out: &mut [u8], links: &mut [u32]) -> usize {
        out[b.safe_top..b.n].copy_from_slice(&b.tail_pages);
        let s_ptr = b.slots.as_ptr();
        let w_ptr = b.widths.as_ptr();
        let l_ptr = b.long.as_ptr();
        let mut d = 0usize;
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
                    return t6_spell_evac(
                        &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                        d,
                        &b.slots,
                        &b.widths,
                        &b.long,
                        b.n,
                        out,
                    );
                }
                let (nd, next_off) = unsafe {
                    let out_ptr = out.as_mut_ptr();
                    t6_spell_page_sse2(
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
                    return t6_spell_evac(
                        &edges_as_bytes_mut(&mut links[..b.links_len])[..evac_codes * 2],
                        d,
                        &b.slots,
                        &b.widths,
                        &b.long,
                        b.n,
                        out,
                    );
                }
                p = next_p;
            }
        }
        d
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
    let prog_path = &args[1];
    let tour_path = &args[2];
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);

    let pblocks = load_prog(prog_path);
    let tblocks = load_tour(tour_path);
    let total_p_bytes: usize = pblocks.iter().map(|b| b.len).sum();
    let total_t_bytes: usize = tblocks.iter().map(|b| b.n).sum();

    // ---- Track P exactness verification ----
    let p_arms: &[(
        &str,
        fn(&[[u8; INLINE]], &[u8], &[u8], &[u8], &mut [u8]) -> Option<usize>,
    )] = &[
        ("P0", p0::p0_spell_page),
        ("P1", p1::p1_spell_page),
        ("P2", p2::p2_spell_page),
        ("P3", p3::p3_spell_page),
        ("P4", p4::p4_spell_page),
        ("P5", p5::p5_spell_page),
        ("P6", p6::p6_spell_page),
        ("P7", p7::p7_spell_page),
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

    // ---- Track T exactness verification ----
    let t_arms: &[(&str, fn(&TourBlock, &mut [u8], &mut [u32]) -> usize)] = &[
        ("T0", t0::run),
        ("T1", t1::run),
        ("T2", t2::run),
        ("T3", t3::run),
        ("T4", t4::run),
        ("T5", t5::run),
        ("T6", t6::run),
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

    // ---- Warmup ----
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

    // ---- Track P interleaved rotated timing ----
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
    println!("arm\tmed_ms\tGB_s\tpaired_vs_P0\tmin\tmax");
    for ai in 0..np {
        let mut raw = p_ms[ai].clone();
        let med = median(&mut raw);
        let gbs = (total_p_bytes as f64 / 1e9) / (med / 1000.0);
        let mut ratios: Vec<f64> = (0..rounds).map(|r| p_ms[ai][r] / p_ms[0][r]).collect();
        let rmed = median(&mut ratios);
        let rmin = ratios[0];
        let rmax = ratios[rounds - 1];
        println!(
            "{}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}",
            p_arms[ai].0, med, gbs, rmed, rmin, rmax
        );
    }

    // ---- Track T interleaved rotated timing ----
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
    println!("arm\tmed_ms\tGB_s\tpaired_vs_T0\tmin\tmax");
    for ai in 0..nt {
        let mut raw = t_ms[ai].clone();
        let med = median(&mut raw);
        let gbs = (total_t_bytes as f64 / 1e9) / (med / 1000.0);
        let mut ratios: Vec<f64> = (0..rounds).map(|r| t_ms[ai][r] / t_ms[0][r]).collect();
        let rmed = median(&mut ratios);
        let rmin = ratios[0];
        let rmax = ratios[rounds - 1];
        println!(
            "{}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.4}",
            t_arms[ai].0, med, gbs, rmed, rmin, rmax
        );
    }
}
