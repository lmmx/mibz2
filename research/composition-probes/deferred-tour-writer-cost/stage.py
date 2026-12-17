#!/usr/bin/env python3
"""Stage isolated copies of pinned master (c85b6d2c5c5f) for deferred-tour-writer-cost.

Usage:
  stage.py PIN ARM DEST [--instrument]

Arms:
  Q  Unchanged Qbase control (c85b6d2c5c5f)
  A  direct-safe-inline-long (#![forbid(unsafe_code)] 2x-unrolled + inline 32B/16B LONG copy)
  B  direct-hoisted-inline-long (B5 spell_codes_until_long + copy_long_slice straight to dst)
  C  tile-fused-crc-reg (8 KiB L1 tile + single-pass fused PCLMULQDQ CRC + _mm_store_si128)
  D  tile-fused-crc-nt  (8 KiB L1 tile + single-pass fused PCLMULQDQ CRC + _mm_stream_si128 + sfence)
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, what: str) -> str:
    """Replace an exact single occurrence or exit on mismatch."""
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {what}: expected 1 match, found {n}")
    return text.replace(old, new)


DTWC_BUDGET_FN = r"""
/// Research entry (deferred-tour-writer-cost staged copies only).
/// Charges fallback to `decode_parallel_shaped` on any refusal of `attempt_budget`.
pub fn dtwc_decode(data: &[u8], workers: usize) -> Result<(Vec<u8>, usize), crate::Error> {
    if let Some(out) = attempt_budget(data, workers, MAX_OUTPUT) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, workers, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}
"""

ARM_A_SPELL = r"""    #[inline(always)]
    fn copy_long_safe(dst: &mut [u8], src: &[u8]) {
        let len = src.len();
        debug_assert_eq!(dst.len(), len);
        if len >= 16 {
            let mut i = 0usize;
            while i + 32 <= len {
                let chunk: &[u8; 32] = src[i..i + 32].try_into().unwrap();
                dst[i..i + 32].copy_from_slice(chunk);
                i += 32;
            }
            if i + 16 <= len {
                let chunk: &[u8; 16] = src[i..i + 16].try_into().unwrap();
                dst[i..i + 16].copy_from_slice(chunk);
            }
            let tail: &[u8; 16] = src[len - 16..len].try_into().unwrap();
            dst[len - 16..len].copy_from_slice(tail);
        } else {
            dst.copy_from_slice(src);
        }
    }

    // Arm A: safe-Rust 2x-unrolled direct lookup + inline 32B/16B LONG copy (no low[]/mask loop, no memcpy PLT).
    #[inline(never)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        let cnt = page.len() / 2;
        let widths = &self.widths;
        let slots = &self.slots;
        let long = &self.long;
        let mut wi = 0usize;
        let mut d = 0usize;
        while wi < cnt && d + (cnt - wi) * INLINE <= dst.len() {
            while wi + 1 < cnt {
                let p = wi * 2;
                let pair = u32::from_le_bytes(page[p..p + 4].try_into().unwrap());
                let w0 = (pair & 0xFFFF) as usize;
                let w1 = (pair >> 16) as usize;
                let l0 = *widths.get(w0)?;
                let l1 = *widths.get(w1)?;
                if ((l0 | l1) & 0x80) == 0 {
                    dst[d..d + INLINE].copy_from_slice(&slots[w0]);
                    d += usize::from(l0);
                    dst[d..d + INLINE].copy_from_slice(&slots[w1]);
                    d += usize::from(l1);
                    wi += 2;
                    continue;
                }
                if l0 != LONG {
                    dst[d..d + INLINE].copy_from_slice(&slots[w0]);
                    d += usize::from(l0);
                    let bytes = long_word(&slots[w1], long);
                    let end = d.checked_add(bytes.len())?;
                    Self::copy_long_safe(dst.get_mut(d..end)?, bytes);
                    d = end;
                    wi += 2;
                } else {
                    let bytes = long_word(&slots[w0], long);
                    let end = d.checked_add(bytes.len())?;
                    Self::copy_long_safe(dst.get_mut(d..end)?, bytes);
                    d = end;
                    wi += 1;
                }
                if d + (cnt - wi) * INLINE > dst.len() {
                    break;
                }
            }
            if wi < cnt && d + (cnt - wi) * INLINE <= dst.len() {
                let p = wi * 2;
                let w = usize::from(u16::from_le_bytes([page[p], page[p + 1]]));
                let len = *widths.get(w)?;
                if len == LONG {
                    let bytes = long_word(&slots[w], long);
                    let end = d.checked_add(bytes.len())?;
                    Self::copy_long_safe(dst.get_mut(d..end)?, bytes);
                    d = end;
                } else {
                    dst[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
                wi += 1;
            }
        }
        for pair in page[wi * 2..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = *widths.get(w)?;
            if len == LONG {
                let bytes = long_word(&slots[w], long);
                let end = d.checked_add(bytes.len())?;
                Self::copy_long_safe(dst.get_mut(d..end)?, bytes);
                d = end;
            } else {
                let l = usize::from(len);
                dst.get_mut(d..d + l)?.copy_from_slice(&slots[w][..l]);
                d += l;
            }
        }
        Some(d)
    }"""

ARM_B_SPELL = r"""    // Arm B: B5-audited hoisted-bounds 2x-unrolled short loop + inline 32B/16B LONG copy.
    #[inline(never)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        let cnt = page.len() / 2;
        let page = &page[..cnt * 2];
        assert_eq!(self.slots.len(), self.widths.len());
        let mut wi = 0usize;
        let mut d = 0usize;
        while wi < cnt && d + (cnt - wi) * INLINE <= dst.len() {
            // SAFETY (B5): `d + (cnt - wi) * INLINE <= dst.len()`, `dst` and `page` are disjoint,
            // `slots.len() == widths.len()`, every u16 code in `page` came from `capture`
            // (`< widths.len()`), and every non-`LONG` width is in `0..=INLINE` (`(w & 0x80) == 0`).
            match unsafe {
                super::spell_codes_until_long(
                    page,
                    wi,
                    cnt,
                    dst.as_mut_ptr(),
                    d,
                    &self.slots,
                    &self.widths,
                )
            } {
                super::ChunkHit::Done(new_d) => {
                    d = new_d;
                    wi = cnt;
                    break;
                }
                super::ChunkHit::Long { wi: lwi, w, d: ld } => {
                    let bytes = long_word(&self.slots[w], &self.long);
                    let end = ld.checked_add(bytes.len())?;
                    super::copy_long_slice(dst.get_mut(ld..end)?, bytes);
                    d = end;
                    wi = lwi + 1;
                }
            }
        }
        for pair in page[wi * 2..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            if len == LONG {
                let bytes = long_word(&self.slots[w], &self.long);
                let end = d.checked_add(bytes.len())?;
                super::copy_long_slice(dst.get_mut(d..end)?, bytes);
                d = end;
            } else {
                let l = usize::from(len);
                dst.get_mut(d..d + l)?.copy_from_slice(&self.slots[w][..l]);
                d += l;
            }
        }
        Some(d)
    }"""

ARM_R_SPELL = r"""    // Arm R (post-screen refinement): SSE2 16-code pack+mask (all-literal fast path + skip
    // redundant i==prev stores) + B5-hoisted non-literal lookup + inline 32B/16B LONG copy.
    #[inline(never)]
    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {
        let cnt = page.len() / 2;
        let page = &page[..cnt * 2];
        assert_eq!(self.slots.len(), self.widths.len());
        let mut d = 0usize;
        let mut pos = 0usize;

        #[cfg(target_arch = "x86_64")]
        {
            use std::arch::x86_64::*;
            let mut low = [0u8; 32];
            let p_base = page.as_ptr();
            let dst_base = dst.as_mut_ptr();
            let dst_len = dst.len();
            let w_ptr = self.widths.as_ptr();
            let s_ptr = self.slots.as_ptr();
            let long = &self.long;

            // SAFETY (B5):
            // - SSE2 is baseline x86-64.
            // - Loop invariant: `pos + 32 <= page.len()` and `d + 16 * INLINE <= dst_len`,
            //   maintained on every literal/short store and re-checked after every LONG copy
            //   as `d + (15 - i) * INLINE <= dst_len` (when `i == 15`, no further stores occur
            //   in this group; when `i < 15`, `(15 - i) * INLINE >= INLINE`).
            // - `slots.len() == widths.len()`, every code `w` in `page` came from `capture`
            //   (`< widths.len()`), and every non-`LONG` width is in `0..=INLINE`.
            // - `low` has 32 initialized bytes so `low[prev..prev+16]` is valid for `prev < 16`.
            unsafe {
                let mask_ff = _mm_set1_epi16(0x00FF);
                'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst_len {
                    let gp = p_base.add(pos);
                    let lo128 = _mm_loadu_si128(gp as *const __m128i);
                    let hi128 = _mm_loadu_si128(gp.add(16) as *const __m128i);
                    let lo_b = _mm_and_si128(lo128, mask_ff);
                    let hi_b = _mm_and_si128(hi128, mask_ff);
                    let bytes = _mm_packus_epi16(lo_b, hi_b);
                    let is_lit = _mm_packs_epi16(
                        _mm_cmpeq_epi16(lo128, lo_b),
                        _mm_cmpeq_epi16(hi128, hi_b),
                    );
                    let mut mask = (!_mm_movemask_epi8(is_lit)) as u32 & 0xFFFF;
                    if mask == 0 {
                        _mm_storeu_si128(dst_base.add(d) as *mut __m128i, bytes);
                        d += 16;
                        pos += 32;
                        continue;
                    }
                    _mm_storeu_si128(low.as_mut_ptr() as *mut __m128i, bytes);
                    let mut prev = 0usize;
                    while mask != 0 {
                        let i = mask.trailing_zeros() as usize;
                        if i > prev {
                            std::ptr::copy_nonoverlapping(
                                low.as_ptr().add(prev),
                                dst_base.add(d),
                                INLINE,
                            );
                            d += i - prev;
                        }
                        let w = usize::from(u16::from_le(
                            (gp.add(i * 2) as *const u16).read_unaligned(),
                        ));
                        debug_assert!(w < self.widths.len());
                        let len = *w_ptr.add(w);
                        if len != LONG {
                            debug_assert!(usize::from(len) <= INLINE);
                            std::ptr::copy_nonoverlapping(
                                s_ptr.add(w) as *const u8,
                                dst_base.add(d),
                                INLINE,
                            );
                            d += usize::from(len);
                        } else {
                            let lbytes = long_word(&*s_ptr.add(w), long);
                            let blen = lbytes.len();
                            let end = d.checked_add(blen)?;
                            if end > dst_len {
                                return None;
                            }
                            super::copy_long_slice(&mut dst[d..end], lbytes);
                            d = end;
                            if d + (15 - i) * INLINE > dst_len {
                                pos += 2 * (i + 1);
                                break 'groups;
                            }
                        }
                        prev = i + 1;
                        mask &= mask - 1;
                    }
                    if prev < 16 {
                        std::ptr::copy_nonoverlapping(
                            low.as_ptr().add(prev),
                            dst_base.add(d),
                            INLINE,
                        );
                        d += 16 - prev;
                    }
                    pos += 32;
                }
            }
        }

        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            if len == LONG {
                let bytes = long_word(&self.slots[w], &self.long);
                let end = d.checked_add(bytes.len())?;
                super::copy_long_slice(dst.get_mut(d..end)?, bytes);
                d = end;
            } else {
                let l = usize::from(len);
                dst.get_mut(d..d + l)?.copy_from_slice(&self.slots[w][..l]);
                d += l;
            }
        }
        Some(d)
    }"""

FUSED_HELPERS = r"""
const TILE_FLUSH: usize = 8192;
const TILE_CAP: usize = TILE_FLUSH + PAGE_CODES * INLINE + 64;

#[repr(align(64))]
struct AlignedTile([u8; TILE_CAP]);

#[cfg(target_arch = "x86_64")]
const fn dtwc_xpow_mod(n: u32) -> u64 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1 << 32) != 0 {
            r ^= (1 << 32) | (crc::POLY as u64);
        }
        i += 1;
    }
    r
}

/// Single-pass fused PCLMULQDQ CRC-32/BZIP2 + 16B-aligned store (`NT=false`: `_mm_store_si128`,
/// `NT=true`: `_mm_stream_si128`). Zero reads from `dst`.
///
/// # Safety (B5)
/// - CPU supports `pclmulqdq`, `sse4.1`, `ssse3`, `sse2` (checked via `k.clmul`).
/// - `src.len() == dst.len()`, `src.len() >= 128`, `src.len() % 64 == 0`.
/// - `(dst.as_ptr() as usize) % 16 == 0`.
/// - `src` and `dst` are disjoint (guaranteed by `&[u8]` vs `&mut [u8]`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clmul_copy_64n<const NT: bool>(state: u32, src: &[u8], dst: &mut [u8]) -> u32 {
    use std::arch::x86_64::*;
    const K_HI: u64 = dtwc_xpow_mod(512 + 64);
    const K_LO: u64 = dtwc_xpow_mod(512);
    debug_assert_eq!(src.len(), dst.len());
    debug_assert!(src.len() >= 128 && src.len() % 64 == 0);
    debug_assert_eq!((dst.as_ptr() as usize) & 15, 0);

    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let sp = src.as_ptr();
    let dp = dst.as_mut_ptr();
    let blocks = src.len() / 64;

    let v0 = _mm_loadu_si128(sp as *const __m128i);
    let v1 = _mm_loadu_si128(sp.add(16) as *const __m128i);
    let v2 = _mm_loadu_si128(sp.add(32) as *const __m128i);
    let v3 = _mm_loadu_si128(sp.add(48) as *const __m128i);
    if NT {
        _mm_stream_si128(dp as *mut __m128i, v0);
        _mm_stream_si128(dp.add(16) as *mut __m128i, v1);
        _mm_stream_si128(dp.add(32) as *mut __m128i, v2);
        _mm_stream_si128(dp.add(48) as *mut __m128i, v3);
    } else {
        _mm_store_si128(dp as *mut __m128i, v0);
        _mm_store_si128(dp.add(16) as *mut __m128i, v1);
        _mm_store_si128(dp.add(32) as *mut __m128i, v2);
        _mm_store_si128(dp.add(48) as *mut __m128i, v3);
    }
    let mut x0 = _mm_xor_si128(_mm_shuffle_epi8(v0, rev), _mm_set_epi32(state as i32, 0, 0, 0));
    let mut x1 = _mm_shuffle_epi8(v1, rev);
    let mut x2 = _mm_shuffle_epi8(v2, rev);
    let mut x3 = _mm_shuffle_epi8(v3, rev);

    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };

    for b in 1..blocks {
        let off = b * 64;
        let s = sp.add(off);
        let o = dp.add(off);
        let w0 = _mm_loadu_si128(s as *const __m128i);
        let w1 = _mm_loadu_si128(s.add(16) as *const __m128i);
        let w2 = _mm_loadu_si128(s.add(32) as *const __m128i);
        let w3 = _mm_loadu_si128(s.add(48) as *const __m128i);
        if NT {
            _mm_stream_si128(o as *mut __m128i, w0);
            _mm_stream_si128(o.add(16) as *mut __m128i, w1);
            _mm_stream_si128(o.add(32) as *mut __m128i, w2);
            _mm_stream_si128(o.add(48) as *mut __m128i, w3);
        } else {
            _mm_store_si128(o as *mut __m128i, w0);
            _mm_store_si128(o.add(16) as *mut __m128i, w1);
            _mm_store_si128(o.add(32) as *mut __m128i, w2);
            _mm_store_si128(o.add(48) as *mut __m128i, w3);
        }
        x0 = fold(x0, _mm_shuffle_epi8(w0, rev));
        x1 = fold(x1, _mm_shuffle_epi8(w1, rev));
        x2 = fold(x2, _mm_shuffle_epi8(w2, rev));
        x3 = fold(x3, _mm_shuffle_epi8(w3, rev));
    }

    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    crc::update(0, &tail)
}

#[inline(always)]
fn flush_slice<const NT: bool>(mut sum: u32, src: &[u8], dst: &mut [u8], k: Kernels) -> u32 {
    debug_assert_eq!(src.len(), dst.len());
    if src.is_empty() {
        return sum;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if k.clmul {
            let head = (16 - (dst.as_ptr() as usize & 15)) & 15;
            if src.len() >= head + 128 {
                if head > 0 {
                    dst[..head].copy_from_slice(&src[..head]);
                    sum = crc::update(sum, &src[..head]);
                }
                let body = (src.len() - head) & !63;
                // SAFETY (B5): `k.clmul` verified, `body >= 128 && body % 64 == 0`,
                // `(dst[head..].as_ptr() as usize) % 16 == 0`, slices equal length & disjoint.
                sum = unsafe {
                    clmul_copy_64n::<NT>(sum, &src[head..head + body], &mut dst[head..head + body])
                };
                let tail = head + body;
                if tail < src.len() {
                    dst[tail..].copy_from_slice(&src[tail..]);
                    sum = crc::update(sum, &src[tail..]);
                }
                return sum;
            }
        }
    }
    dst.copy_from_slice(src);
    crc::update_with(sum, src, k)
}
"""


def make_tile_emit(nt: bool) -> str:
    """Generate the Program::emit source for regular (nt=False) or NT (nt=True) tile flush."""
    nt_s = "true" if nt else "false"
    return f"""    /// Spells into an L1-hot 8 KiB tile, then flushes 64B-aligned chunks to `dst` in one
    /// single-pass fused PCLMULQDQ CRC + {"NT" if nt else "regular"} store loop (zero reads from `dst`).
    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {{
        const NT: bool = {nt_s};
        assert_eq!(self.slots.len(), self.widths.len());
        let mut tile_buf = AlignedTile([0u8; TILE_CAP]);
        let tile = &mut tile_buf.0;
        let mut tpos = 0usize;
        let mut d = 0usize;
        let mut sum = !0u32;

        // Flush `tile[0..tpos]` keeping `dst + d` 16B-aligned whenever `tpos >= head + 128`,
        // leaving `< 64` remainder bytes at `tile[0..rem]`.
        let flush_aligned = |tile: &mut [u8; TILE_CAP], tpos: &mut usize, d: &mut usize, sum: &mut u32, dst: &mut [u8]| -> Option<()> {{
            if *tpos == 0 {{
                return Some(());
            }}
            let head = (16 - (dst[*d..].as_ptr() as usize & 15)) & 15;
            if *tpos < head + 128 {{
                return Some(());
            }}
            let body = (*tpos - head) & !63;
            let take = head + body;
            let end = d.checked_add(take)?;
            let out = dst.get_mut(*d..end)?;
            if head > 0 {{
                out[..head].copy_from_slice(&tile[..head]);
                *sum = crc::update(*sum, &tile[..head]);
            }}
            #[cfg(target_arch = "x86_64")]
            {{
                if k.clmul {{
                    // SAFETY (B5): `k.clmul` verified, `body >= 128 && body % 64 == 0`,
                    // `(out[head..].as_ptr() as usize) % 16 == 0`, slices equal length & disjoint.
                    *sum = unsafe {{
                        clmul_copy_64n::<NT>(*sum, &tile[head..take], &mut out[head..take])
                    }};
                }} else {{
                    out[head..take].copy_from_slice(&tile[head..take]);
                    *sum = crc::update_with(*sum, &tile[head..take], k);
                }}
            }}
            #[cfg(not(target_arch = "x86_64"))]
            {{
                out[head..take].copy_from_slice(&tile[head..take]);
                *sum = crc::update_with(*sum, &tile[head..take], k);
            }}
            *d = end;
            let rem = *tpos - take;
            if rem > 0 {{
                tile.copy_within(take..*tpos, 0);
            }}
            *tpos = rem;
            Some(())
        }};

        for &(first, last, count) in &self.segments {{
            let mut p = first;
            loop {{
                let words = if p == last {{
                    count as usize
                }} else {{
                    PAGE_CODES
                }};
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;

                if tpos >= TILE_FLUSH {{
                    flush_aligned(tile, &mut tpos, &mut d, &mut sum, dst)?;
                }}
                let mut wi = 0usize;
                while wi < words {{
                    debug_assert!(tpos + (words - wi) * INLINE <= TILE_CAP);
                    // SAFETY (B5): `tpos + (words - wi) * INLINE <= TILE_CAP`, `tile` and `raw`
                    // are disjoint, `slots.len() == widths.len()`, every code in `raw` is
                    // `< widths.len()` and non-`LONG` widths are in `0..=INLINE`.
                    match unsafe {{
                        super::spell_codes_until_long(
                            raw,
                            wi,
                            words,
                            tile.as_mut_ptr(),
                            tpos,
                            &self.slots,
                            &self.widths,
                        )
                    }} {{
                        super::ChunkHit::Done(new_tpos) => {{
                            tpos = new_tpos;
                            if d.checked_add(tpos)? > dst.len() {{
                                return None;
                            }}
                            break;
                        }}
                        super::ChunkHit::Long {{ wi: lwi, w, d: ld }} => {{
                            let bytes = long_word(&self.slots[w], &self.long);
                            let total_end = d.checked_add(ld)?.checked_add(bytes.len())?;
                            if total_end > dst.len() {{
                                return None;
                            }}
                            let rem_codes = words - lwi - 1;
                            if ld + bytes.len() + rem_codes * INLINE <= TILE_CAP {{
                                super::copy_long_slice(&mut tile[ld..ld + bytes.len()], bytes);
                                tpos = ld + bytes.len();
                                if tpos >= TILE_FLUSH {{
                                    flush_aligned(tile, &mut tpos, &mut d, &mut sum, dst)?;
                                }}
                            }} else {{
                                // Flush entire buffered tile, then place or stream `bytes`.
                                if ld > 0 {{
                                    let out = dst.get_mut(d..d + ld)?;
                                    sum = flush_slice::<NT>(sum, &tile[..ld], out, k);
                                    d += ld;
                                }}
                                tpos = 0;
                                if bytes.len() + rem_codes * INLINE <= TILE_CAP {{
                                    super::copy_long_slice(&mut tile[..bytes.len()], bytes);
                                    tpos = bytes.len();
                                    if tpos >= TILE_FLUSH {{
                                        flush_aligned(tile, &mut tpos, &mut d, &mut sum, dst)?;
                                    }}
                                }} else {{
                                    let out = dst.get_mut(d..d + bytes.len())?;
                                    sum = flush_slice::<NT>(sum, bytes, out, k);
                                    d += bytes.len();
                                }}
                            }}
                            wi = lwi + 1;
                        }}
                    }}
                }}

                if p == last {{
                    break;
                }}
                p = self.arena.next_page[usize::from(p)];
            }}
        }}

        if tpos > 0 {{
            let end = d.checked_add(tpos)?;
            let out = dst.get_mut(d..end)?;
            sum = flush_slice::<NT>(sum, &tile[..tpos], out, k);
            d = end;
        }}
        #[cfg(target_arch = "x86_64")]
        if NT && k.clmul {{
            // SAFETY (B5): SFENCE orders all prior non-temporal stores before returning `dst`.
            unsafe {{ std::arch::x86_64::_mm_sfence() }};
        }}
        (d == self.len).then_some(!sum)
    }}"""


EXTRA_CHECKS = r"""
#[test]
fn dtwc_emit_alignments_and_tile_boundaries() {
    let mut p = fixture();
    // Mix of literals, zero-length code 256, short words 257..=272, and LONG words 273..=276.
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    for total_codes in [0usize, 1, 2, 15, 16, 17, 63, 64, 128, 255, 256, 400, 1200] {
        let mut all_codes = Vec::with_capacity(total_codes);
        for _ in 0..total_codes {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = (seed >> 32) as u16;
            let code = match x % 16 {
                0 => 256,             // zero-length edited code
                1..=4 => 257 + (x % 16), // short 1..=16
                5 => 273 + (x % 3),   // LONG 17, 63, 491
                _ => x & 255,         // literal
            };
            all_codes.push(code);
        }
        // Pack into pages
        let n_pages = total_codes.div_ceil(PAGE_CODES).max(1);
        let mut scratch = vec![0x5au8; U16_PAGE_BYTES * n_pages];
        p.arena.next_page = vec![NONE_PAGE; n_pages];
        for pg in 0..n_pages {
            let lo = pg * PAGE_CODES;
            let hi = (lo + PAGE_CODES).min(total_codes);
            let raw = packed(&all_codes[lo..hi]);
            let start = page_start(scratch.len(), pg as u16, U16_PAGE_BYTES);
            scratch[start..start + raw.len()].copy_from_slice(&raw);
            if pg + 1 < n_pages {
                p.arena.next_page[pg] = (pg + 1) as u16;
            }
        }
        let last_cnt = if total_codes == 0 {
            0
        } else {
            ((total_codes - 1) % PAGE_CODES) + 1
        };
        p.segments = vec![(0, (n_pages - 1) as u16, last_cnt as u16)];
        let expected = reference(&p, &all_codes);
        p.len = expected.len();
        let want_crc = crc::crc32(&expected, Kernels::scalar());

        for align_off in [0usize, 1, 3, 7, 15, 16, 17, 31] {
            for k in [Kernels::scalar(), Kernels::detect()] {
                let mut buf = vec![0xeeu8; align_off + expected.len() + 33];
                let slice = &mut buf[align_off..align_off + expected.len()];
                let got = p.emit(&scratch, slice, k);
                assert_eq!(got, Some(want_crc), "total_codes={total_codes} align={align_off}");
                assert_eq!(&buf[align_off..align_off + expected.len()], &expected);
                assert!(buf[..align_off].iter().all(|&b| b == 0xee));
                assert!(buf[align_off + expected.len()..].iter().all(|&b| b == 0xee));
            }
        }
    }
}
"""

INSTRUMENT_MOD = r"""
/// Diagnostic census & finish timer (instrumented build only, never used for headline timing).
pub mod dtwc_diag {
    use std::sync::atomic::{AtomicU64, Ordering};
    pub static PROGRAMS: AtomicU64 = AtomicU64::new(0);
    pub static FINISH_NS: AtomicU64 = AtomicU64::new(0);
    pub static CRC_NS: AtomicU64 = AtomicU64::new(0);
    pub static CODES_TOTAL: AtomicU64 = AtomicU64::new(0);
    pub static CODES_LIT: AtomicU64 = AtomicU64::new(0);
    pub static CODES_SHORT: AtomicU64 = AtomicU64::new(0);
    pub static CODES_ZERO: AtomicU64 = AtomicU64::new(0);
    pub static CODES_LONG: AtomicU64 = AtomicU64::new(0);
    pub static BYTES_LIT: AtomicU64 = AtomicU64::new(0);
    pub static BYTES_SHORT: AtomicU64 = AtomicU64::new(0);
    pub static BYTES_LONG: AtomicU64 = AtomicU64::new(0);
    pub static GROUPS_16: AtomicU64 = AtomicU64::new(0);
    pub static GROUPS_MASK0: AtomicU64 = AtomicU64::new(0);
    pub static REDUNDANT_LOW: AtomicU64 = AtomicU64::new(0);
    pub static LONG_16_32: AtomicU64 = AtomicU64::new(0);
    pub static LONG_33_64: AtomicU64 = AtomicU64::new(0);
    pub static LONG_65_PLUS: AtomicU64 = AtomicU64::new(0);

    pub fn reset() {
        for x in [
            &PROGRAMS, &FINISH_NS, &CRC_NS, &CODES_TOTAL, &CODES_LIT, &CODES_SHORT,
            &CODES_ZERO, &CODES_LONG, &BYTES_LIT, &BYTES_SHORT, &BYTES_LONG,
            &GROUPS_16, &GROUPS_MASK0, &REDUNDANT_LOW, &LONG_16_32, &LONG_33_64, &LONG_65_PLUS,
        ] {
            x.store(0, Ordering::Relaxed);
        }
    }
}
"""


def main() -> None:
    """Stage one arm from a pinned commit into a fresh temporary directory."""
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    pin = sys.argv[1]
    arm = sys.argv[2]
    dest = pathlib.Path(sys.argv[3])
    instrument = "--instrument" in sys.argv[4:]
    if arm not in ("Q", "A", "B", "C", "D", "R"):
        sys.exit(f"unknown arm: {arm}")
    if dest.exists():
        sys.exit(f"stage: {dest} already exists")
    dest.mkdir(parents=True)

    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    archive = subprocess.run(
        [
            "git",
            "-C",
            root,
            "archive",
            pin,
            "Cargo.toml",
            "Cargo.lock",
            "src",
            "examples",
            "tests",
            "benches",
        ],
        check=True,
        capture_output=True,
    ).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)

    # Expose budget module + dtwc_decode entry point.
    contig = dest / "src/placed/contiguous.rs"
    ct = contig.read_text()
    ct = sub(ct, "pub(crate) mod budget;", "pub mod budget;", "expose budget mod")
    if instrument:
        ct = sub(
            ct,
            "#[derive(Default)]\nstruct Buffer {",
            INSTRUMENT_MOD + "\n#[derive(Default)]\nstruct Buffer {",
            "add dtwc_diag",
        )
    contig.write_text(ct)

    budget = dest / "src/placed/contiguous/budget.rs"
    bt = budget.read_text()
    if instrument:
        bt = sub(
            bt,
            "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
            """    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    if std::env::var_os("DTWC_PREFAULT").is_some() {
        for i in (0..dst.len()).step_by(4096) {
            dst[i] = 0;
        }
    }
""",
            "instrument prefault",
        )
    bt = sub(
        bt,
        "    Some((dst, shape.workers))\n}\n",
        "    Some((dst, shape.workers))\n}\n" + DTWC_BUDGET_FN,
        "add dtwc_decode",
    )
    budget.write_text(bt)

    if arm in ("B", "C", "D", "R"):
        ott = dest / "src/open/out_tail_tour.rs"
        ott.write_text(
            sub(
                ott.read_text(),
                "fn copy_long_slice(dst: &mut [u8], src: &[u8]) {",
                "pub(super) fn copy_long_slice(dst: &mut [u8], src: &[u8]) {",
                "expose copy_long_slice",
            )
        )

    prog = dest / "src/open/out_tail_tour/program.rs"
    pt = prog.read_text()

    orig_spell_start = pt.index("    // Each vector store can overshoot")
    orig_spell_end = pt.index("\n}\n\n#[cfg(test)]")
    orig_spell = pt[orig_spell_start:orig_spell_end]

    orig_emit_start = pt.index("    /// Spells each page directly in the assigned interval.")
    orig_emit_end = pt.index("\n\n    // Each vector store can overshoot")
    orig_emit = pt[orig_emit_start:orig_emit_end]

    if arm == "A":
        pt = sub(pt, orig_spell, ARM_A_SPELL, "patch Arm A spell")
    elif arm == "B":
        pt = sub(pt, "#![forbid(unsafe_code)]\n", "", "allow B5 unsafe in Arm B")
        pt = sub(pt, orig_spell, ARM_B_SPELL, "patch Arm B spell")
    elif arm == "R":
        pt = sub(pt, "#![forbid(unsafe_code)]\n", "", "allow B5 unsafe in Arm R")
        pt = sub(pt, orig_spell, ARM_R_SPELL, "patch Arm R spell")
    elif arm in ("C", "D"):
        pt = sub(pt, "#![forbid(unsafe_code)]\n", "", f"allow B5 unsafe in Arm {arm}")
        pt = sub(
            pt,
            "const TILE: usize = 32 << 10;\n",
            FUSED_HELPERS + "\n",
            f"add fused helpers Arm {arm}",
        )
        pt = sub(pt, orig_emit, make_tile_emit(arm == "D"), f"patch Arm {arm} emit")
        pt = sub(pt, orig_spell, ARM_B_SPELL, f"patch Arm {arm} spell")

    if instrument:
        pt = sub(
            pt,
            "        self.len = end;\n",
            "        self.len = end;\n        crate::placed::contiguous::dtwc_diag::PROGRAMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n",
            "count programs",
        )
        pt = sub(
            pt,
            "        self.emit(scratch, dst, kernels)\n",
            """        if std::env::var_os("DTWC_CENSUS").is_some() {
            use std::sync::atomic::Ordering::Relaxed;
            use crate::placed::contiguous::dtwc_diag as diag;
            let (mut tot, mut lit, mut sh, mut zr, mut lg) = (0u64, 0u64, 0u64, 0u64, 0u64);
            let (mut blit, mut bsh, mut blg) = (0u64, 0u64, 0u64);
            let (mut g16, mut gm0, mut rlow) = (0u64, 0u64, 0u64);
            let (mut l32, mut l64, mut l65) = (0u64, 0u64, 0u64);
            for &(first, last, count) in &self.segments {
                let mut p = first;
                loop {
                    let words = if p == last { count as usize } else { PAGE_CODES };
                    let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    let raw = &scratch[start..start + words * 2];
                    let mut pos = 0usize;
                    while pos + 32 <= raw.len() {
                        g16 += 1;
                        let mut mask = 0u32;
                        for i in 0..16 {
                            let w = u16::from_le_bytes([raw[pos + i * 2], raw[pos + i * 2 + 1]]) as usize;
                            if w >= 256 { mask |= 1 << i; }
                        }
                        if mask == 0 {
                            gm0 += 1;
                        } else {
                            let mut prev = 0usize;
                            let mut m = mask;
                            while m != 0 {
                                let i = m.trailing_zeros() as usize;
                                if i == prev { rlow += 1; }
                                prev = i + 1;
                                m &= m - 1;
                            }
                        }
                        pos += 32;
                    }
                    for pair in raw.chunks_exact(2) {
                        let w = u16::from_le_bytes([pair[0], pair[1]]) as usize;
                        tot += 1;
                        let len = self.widths[w];
                        if len == LONG {
                            let blen = long_word(&self.slots[w], &self.long).len() as u64;
                            lg += 1;
                            blg += blen;
                            if blen <= 32 { l32 += 1; } else if blen <= 64 { l64 += 1; } else { l65 += 1; }
                        } else if len == 0 {
                            zr += 1;
                        } else if w < 256 {
                            lit += 1;
                            blit += len as u64;
                        } else {
                            sh += 1;
                            bsh += len as u64;
                        }
                    }
                    if p == last { break; }
                    p = self.arena.next_page[usize::from(p)];
                }
            }
            diag::CODES_TOTAL.fetch_add(tot, Relaxed);
            diag::CODES_LIT.fetch_add(lit, Relaxed);
            diag::CODES_SHORT.fetch_add(sh, Relaxed);
            diag::CODES_ZERO.fetch_add(zr, Relaxed);
            diag::CODES_LONG.fetch_add(lg, Relaxed);
            diag::BYTES_LIT.fetch_add(blit, Relaxed);
            diag::BYTES_SHORT.fetch_add(bsh, Relaxed);
            diag::BYTES_LONG.fetch_add(blg, Relaxed);
            diag::GROUPS_16.fetch_add(g16, Relaxed);
            diag::GROUPS_MASK0.fetch_add(gm0, Relaxed);
            diag::REDUNDANT_LOW.fetch_add(rlow, Relaxed);
            diag::LONG_16_32.fetch_add(l32, Relaxed);
            diag::LONG_33_64.fetch_add(l64, Relaxed);
            diag::LONG_65_PLUS.fetch_add(l65, Relaxed);
        }
        let t0 = std::time::Instant::now();
        let res = self.emit(scratch, dst, kernels);
        crate::placed::contiguous::dtwc_diag::FINISH_NS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        res
""",
            "time finish and census",
        )
        if arm in ("Q", "A", "B", "R"):
            pt = sub(
                pt,
                "                    sum = crc::update_with(sum, &dst[at..d], k);",
                """                    let c0 = std::time::Instant::now();
                    sum = crc::update_with(sum, &dst[at..d], k);
                    crate::placed::contiguous::dtwc_diag::CRC_NS.fetch_add(c0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
                "time tile crc",
            )
            pt = sub(
                pt,
                "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len).then_some(!sum)",
                """        let c0 = std::time::Instant::now();
        sum = crc::update_with(sum, &dst[at..d], k);
        crate::placed::contiguous::dtwc_diag::CRC_NS.fetch_add(c0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        (d == self.len).then_some(!sum)""",
                "time tail crc",
            )

    prog.write_text(pt)

    checks = dest / "src/open/out_tail_tour/program/checks.rs"
    checks.write_text(checks.read_text() + EXTRA_CHECKS)

    if instrument:
        (dest / "examples/dtwc_diag.rs").write_text((HERE / "dtwc_diag.rs").read_text())
    else:
        (dest / "examples/dtwc.rs").write_text((HERE / "dtwc.rs").read_text())

    print(f"staged pin={pin[:12]} arm={arm} instrument={instrument} -> {dest}")


if __name__ == "__main__":
    main()
