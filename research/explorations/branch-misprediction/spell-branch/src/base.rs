#![allow(dead_code, unused_imports, clippy::all)]
pub(crate) const N: usize = 96;
pub(crate) const INLINE: usize = 16;
pub(crate) const LONG: u8 = u8::MAX;
pub(crate) const PAGE_CODES: usize = 256;
pub(crate) const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
pub(crate) const NONE_PAGE: u16 = u16::MAX;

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
pub(crate) fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
pub(crate) fn long_word<'a>(slot: &[u8; INLINE], long: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &long[start..end]
}

#[inline(always)]
pub(crate) unsafe fn long_word_unchecked<'a>(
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
pub(crate) unsafe fn copy_long_avx2_inline(dst: *mut u8, src: *const u8, len: usize) {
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

pub(crate) struct ProgBlock {
    pub(crate) len: usize,
    pub(crate) scratch: Vec<u8>,
    pub(crate) segments: Vec<(u16, u16, u16)>,
    pub(crate) next_page: Vec<u16>,
    pub(crate) slots: Vec<[u8; INLINE]>,
    pub(crate) widths: Vec<u8>,
    pub(crate) long: Vec<u8>,
}

pub(crate) struct TourBlock {
    pub(crate) n: usize,
    pub(crate) safe_top: usize,
    pub(crate) links_len: usize,
    pub(crate) path: [usize; N],
    pub(crate) seg_head: [u16; N],
    pub(crate) seg_tail: [u16; N],
    pub(crate) seg_tail_len: [u16; N],
    pub(crate) next_page: Vec<u16>,
    pub(crate) tail_pages: Vec<u8>,
    pub(crate) slots: Vec<[u8; INLINE]>,
    pub(crate) widths: Vec<u8>,
    pub(crate) long: Vec<u8>,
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

pub(crate) fn load_prog(path: &str) -> Vec<ProgBlock> {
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

pub(crate) fn load_tour(path: &str) -> Vec<TourBlock> {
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

pub(crate) fn run_prog_with(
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
pub(crate) mod p0 {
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
pub(crate) fn edges_as_bytes_mut(edges: &mut [u32]) -> &mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(edges.as_mut_ptr() as *mut u8, edges.len() * 4) }
}

#[cold]
#[inline(never)]
#[no_mangle]
pub(crate) fn shared_evacuate_to_edges_u16(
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
pub(crate) mod t0 {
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
pub(crate) fn spell_tail_checked(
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
// P6: B5-unsafe 2x-unrolled in-loop LONG speller with AVX2 32B/64B LONG copy (zero ChunkHit exit/re-entry, zero mask-loop mispredicts, zero low STLF)
pub(crate) mod p6 {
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

// T5: Clean single-LONG-block outlined 2x speller with AVX2 32B/64B LONG copy
pub(crate) mod t5 {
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
