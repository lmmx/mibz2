#!/usr/bin/env python3
"""Stage isolated copies of pinned master for decoder-composition--write-output-once.

Usage:
  stage.py PIN ARM DEST

Arms:
  Q    Unchanged pinned origin/master control (4 KiB demand-zero, normal stores, tile CRC)
  H    MADV_HUGEPAGE only on 2 MiB-aligned dst interior (normal stores, tile CRC)
  N    Zero-tile direct NT + in-register PCLMULQDQ CRC on ordinary 4 KiB pages
  HN   2 MiB huge pages prepared ahead (MADV_HUGEPAGE + MADV_POPULATE_WRITE) + direct NT + in-register CRC
  HNA  2 MiB huge pages prepared asynchronously on idle/helper thread(s) + direct NT + in-register CRC
"""

import pathlib
import subprocess
import sys


def sub(text: str, old: str, new: str, what: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {what}: expected 1 match, found {n}")
    return text.replace(old, new)


NT_CRC_RS = r"""//! Zero-tile non-temporal streaming writer with fused in-register PCLMULQDQ CRC-32/BZIP2.
//!
//! B5 safety invariants:
//! - `NtCrcWriter` exclusively borrows `dst: &'a mut [u8]`.
//! - `buf` is 64-byte aligned with length 80 (`64 + 16` slack); `fill < limit <= 64` holds
//!   at every method entry, so `buf[fill..fill + 16]` is always strictly in bounds (`<= 79 < 80`).
//! - `stream_and_fold_64(src, dst_ptr)` is called ONLY when:
//!   (a) runtime `Kernels` has `avx2 && clmul` (guaranteeing AVX2, PCLMULQDQ, SSE4.1, SSSE3, SSE2),
//!   (b) `dst_ptr` is 64-byte aligned (guaranteed because `head_end = (64 - (dst.as_ptr() as usize & 63)) & 63`
//!       is drained before `limit` transitions to `64`, and `pos` advances only by multiples of `64`),
//!   (c) `self.pos + 64 <= self.dst.len()` (checked before every call),
//!   (d) `src` points to at least 64 readable bytes (`self.buf.as_ptr()` or a checked slice chunk).
//! - `_mm_sfence()` is issued in `finish()` (and on `Drop` if any NT store occurred) before
//!   releasing `&mut [u8]`, ensuring all weakly-ordered NT stores are globally visible.

use crate::{crc, Kernels};

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(target_arch = "x86_64")]
const fn xpow_mod(n: u32) -> u64 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1 << 32) != 0 {
            r ^= (1 << 32) | crc::POLY as u64;
        }
        i += 1;
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[repr(align(64))]
pub(crate) struct NtCrcWriter<'a> {
    buf: [u8; 80],
    fill: usize,
    limit: usize,
    dst: &'a mut [u8],
    pos: usize,
    head_crc: u32,
    x0: __m128i,
    x1: __m128i,
    x2: __m128i,
    x3: __m128i,
    primed: bool,
    streamed: bool,
}

#[cfg(target_arch = "x86_64")]
impl<'a> NtCrcWriter<'a> {
    #[inline]
    pub(crate) fn supported(k: Kernels) -> bool {
        k.avx2 && k.clmul
    }

    #[inline]
    pub(crate) fn new(dst: &'a mut [u8], k: Kernels) -> Option<Self> {
        if !Self::supported(k) {
            return None;
        }
        let addr = dst.as_ptr() as usize;
        let head = ((64 - (addr & 63)) & 63).min(dst.len());
        let limit = if head > 0 { head } else { 64 };
        // SAFETY: `supported(k)` verified AVX2 + SSE2.
        let z = unsafe { _mm_setzero_si128() };
        Some(Self {
            buf: [0u8; 80],
            fill: 0,
            limit,
            dst,
            pos: 0,
            head_crc: !0,
            x0: z,
            x1: z,
            x2: z,
            x3: z,
            primed: false,
            streamed: false,
        })
    }

    #[inline(always)]
    pub(crate) fn written(&self) -> usize {
        self.pos + self.fill
    }

    #[inline(always)]
    pub(crate) fn remaining(&self) -> usize {
        self.dst.len().saturating_sub(self.pos + self.fill)
    }

    #[inline(always)]
    pub(crate) fn push_inline16(&mut self, src: &[u8; 16], len: usize) -> Option<()> {
        debug_assert!(len <= 16);
        debug_assert!(self.fill < self.limit && self.limit <= 64);
        self.buf[self.fill..self.fill + 16].copy_from_slice(src);
        self.fill += len;
        if self.fill >= self.limit {
            self.flush_line()?;
        }
        Some(())
    }

    #[inline(never)]
    fn flush_line(&mut self) -> Option<()> {
        if self.limit < 64 {
            let h = self.limit;
            self.dst.get_mut(self.pos..self.pos + h)?.copy_from_slice(&self.buf[..h]);
            self.head_crc = crc::update(self.head_crc, &self.buf[..h]);
            let rem = self.fill - h;
            self.buf.copy_within(h..self.fill, 0);
            self.pos += h;
            self.fill = rem;
            self.limit = 64;
            return Some(());
        }
        if self.pos + 64 > self.dst.len() {
            return None;
        }
        // SAFETY: `self.limit == 64` guarantees `dst.as_ptr().add(pos)` is 64-byte aligned,
        // `pos + 64 <= dst.len()`, `buf` has 80 readable bytes, and `new()` verified `avx2 && clmul`.
        unsafe {
            let src_ptr = self.buf.as_ptr();
            let dst_ptr = self.dst.as_mut_ptr().add(self.pos);
            self.stream_and_fold_64(src_ptr, dst_ptr);
        }
        self.pos += 64;
        self.fill -= 64;
        // Move overshoot (0..=15 bytes) from buf[64..80] to buf[0..16].
        let tail: [u8; 16] = self.buf[64..80].try_into().unwrap();
        self.buf[0..16].copy_from_slice(&tail);
        Some(())
    }

    #[inline]
    pub(crate) fn push_slice(&mut self, mut bytes: &[u8]) -> Option<()> {
        if bytes.is_empty() {
            return Some(());
        }
        if self.pos + self.fill + bytes.len() > self.dst.len() {
            return None;
        }
        if self.limit < 64 {
            let need = self.limit - self.fill;
            if bytes.len() < need {
                self.buf[self.fill..self.fill + bytes.len()].copy_from_slice(bytes);
                self.fill += bytes.len();
                return Some(());
            }
            self.buf[self.fill..self.limit].copy_from_slice(&bytes[..need]);
            self.fill = self.limit;
            bytes = &bytes[need..];
            self.flush_line()?;
        }
        // Now `self.limit == 64` and `dst.as_ptr().add(self.pos)` is 64-byte aligned.
        if self.fill + bytes.len() < 64 {
            self.buf[self.fill..self.fill + bytes.len()].copy_from_slice(bytes);
            self.fill += bytes.len();
            return Some(());
        }
        if self.fill > 0 {
            let need = 64 - self.fill;
            self.buf[self.fill..64].copy_from_slice(&bytes[..need]);
            // SAFETY: checked `pos + fill + bytes.len() <= dst.len()` above, so `pos + 64 <= dst.len()`.
            unsafe {
                let src_ptr = self.buf.as_ptr();
                let dst_ptr = self.dst.as_mut_ptr().add(self.pos);
                self.stream_and_fold_64(src_ptr, dst_ptr);
            }
            self.pos += 64;
            self.fill = 0;
            bytes = &bytes[need..];
        }
        let chunks = bytes.len() / 64;
        if chunks > 0 {
            // SAFETY: `chunks * 64 <= bytes.len()` and `pos + chunks * 64 <= dst.len()`,
            // `dst_ptr` is 64-byte aligned, and `new()` verified `avx2 && clmul`.
            unsafe {
                let dst_ptr = self.dst.as_mut_ptr().add(self.pos);
                self.stream_and_fold_64n(bytes.as_ptr(), dst_ptr, chunks);
            }
            let n = chunks * 64;
            self.pos += n;
            bytes = &bytes[n..];
        }
        if !bytes.is_empty() {
            self.buf[..bytes.len()].copy_from_slice(bytes);
            self.fill = bytes.len();
        }
        Some(())
    }

    #[inline]
    pub(crate) fn push_fill(&mut self, byte: u8, mut count: usize) -> Option<()> {
        if count == 0 {
            return Some(());
        }
        let block = [byte; 64];
        while count >= 64 {
            self.push_slice(&block)?;
            count -= 64;
        }
        if count > 0 {
            self.push_slice(&block[..count])?;
        }
        Some(())
    }

    #[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    unsafe fn stream_and_fold_64(&mut self, src: *const u8, dst: *mut u8) {
        const K_HI: u64 = xpow_mod(512 + 64);
        const K_LO: u64 = xpow_mod(512);
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let v0 = _mm256_loadu_si256(src as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
        _mm256_stream_si256(dst as *mut __m256i, v0);
        _mm256_stream_si256(dst.add(32) as *mut __m256i, v1);
        self.streamed = true;
        let c0 = _mm_shuffle_epi8(_mm256_castsi256_si128(v0), rev);
        let c1 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v0), rev);
        let c2 = _mm_shuffle_epi8(_mm256_castsi256_si128(v1), rev);
        let c3 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v1), rev);
        if !self.primed {
            self.x0 = _mm_xor_si128(c0, _mm_set_epi32(self.head_crc as i32, 0, 0, 0));
            self.x1 = c1;
            self.x2 = c2;
            self.x3 = c3;
            self.primed = true;
        } else {
            let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
            let fold = |x: __m128i, y: __m128i| {
                let h = _mm_clmulepi64_si128(x, k, 0x11);
                let l = _mm_clmulepi64_si128(x, k, 0x00);
                _mm_xor_si128(_mm_xor_si128(h, l), y)
            };
            self.x0 = fold(self.x0, c0);
            self.x1 = fold(self.x1, c1);
            self.x2 = fold(self.x2, c2);
            self.x3 = fold(self.x3, c3);
        }
    }

    #[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
    #[inline]
    unsafe fn stream_and_fold_64n(&mut self, src: *const u8, dst: *mut u8, chunks: usize) {
        const K_HI: u64 = xpow_mod(512 + 64);
        const K_LO: u64 = xpow_mod(512);
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
        let mut x0 = self.x0;
        let mut x1 = self.x1;
        let mut x2 = self.x2;
        let mut x3 = self.x3;
        let mut idx = 0usize;
        if !self.primed {
            let v0 = _mm256_loadu_si256(src as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
            _mm256_stream_si256(dst as *mut __m256i, v0);
            _mm256_stream_si256(dst.add(32) as *mut __m256i, v1);
            let c0 = _mm_shuffle_epi8(_mm256_castsi256_si128(v0), rev);
            let c1 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v0), rev);
            let c2 = _mm_shuffle_epi8(_mm256_castsi256_si128(v1), rev);
            let c3 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v1), rev);
            x0 = _mm_xor_si128(c0, _mm_set_epi32(self.head_crc as i32, 0, 0, 0));
            x1 = c1;
            x2 = c2;
            x3 = c3;
            self.primed = true;
            idx = 1;
        }
        while idx < chunks {
            let off = idx * 64;
            let v0 = _mm256_loadu_si256(src.add(off) as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(off + 32) as *const __m256i);
            _mm256_stream_si256(dst.add(off) as *mut __m256i, v0);
            _mm256_stream_si256(dst.add(off + 32) as *mut __m256i, v1);
            let c0 = _mm_shuffle_epi8(_mm256_castsi256_si128(v0), rev);
            let c1 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v0), rev);
            let c2 = _mm_shuffle_epi8(_mm256_castsi256_si128(v1), rev);
            let c3 = _mm_shuffle_epi8(_mm256_extracti128_si256::<1>(v1), rev);
            let h0 = _mm_clmulepi64_si128(x0, k, 0x11);
            let l0 = _mm_clmulepi64_si128(x0, k, 0x00);
            x0 = _mm_xor_si128(_mm_xor_si128(h0, l0), c0);
            let h1 = _mm_clmulepi64_si128(x1, k, 0x11);
            let l1 = _mm_clmulepi64_si128(x1, k, 0x00);
            x1 = _mm_xor_si128(_mm_xor_si128(h1, l1), c1);
            let h2 = _mm_clmulepi64_si128(x2, k, 0x11);
            let l2 = _mm_clmulepi64_si128(x2, k, 0x00);
            x2 = _mm_xor_si128(_mm_xor_si128(h2, l2), c2);
            let h3 = _mm_clmulepi64_si128(x3, k, 0x11);
            let l3 = _mm_clmulepi64_si128(x3, k, 0x00);
            x3 = _mm_xor_si128(_mm_xor_si128(h3, l3), c3);
            idx += 1;
        }
        self.x0 = x0;
        self.x1 = x1;
        self.x2 = x2;
        self.x3 = x3;
        self.streamed = true;
    }

    pub(crate) fn finish(mut self) -> Option<u32> {
        if self.pos + self.fill != self.dst.len() {
            return None;
        }
        if self.fill > 0 {
            self.dst[self.pos..self.pos + self.fill].copy_from_slice(&self.buf[..self.fill]);
        }
        let s = if self.primed {
            // SAFETY: `primed` is only true when `avx2 && clmul` was verified in `new()`.
            let tail = unsafe { self.extract_state() };
            crc::update(0, &tail)
        } else {
            self.head_crc
        };
        let s = crc::update(s, &self.buf[..self.fill]);
        if self.streamed {
            // SAFETY: SSE2 is guaranteed on x86_64.
            unsafe { _mm_sfence() };
            self.streamed = false;
        }
        Some(!s)
    }

    #[target_feature(enable = "ssse3,sse2")]
    unsafe fn extract_state(&self) -> [u8; 64] {
        let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let mut tail = [0u8; 64];
        for (i, x) in [self.x0, self.x1, self.x2, self.x3].into_iter().enumerate() {
            _mm_storeu_si128(
                tail.as_mut_ptr().add(i * 16) as *mut __m128i,
                _mm_shuffle_epi8(x, rev),
            );
        }
        tail
    }
}

#[cfg(target_arch = "x86_64")]
impl Drop for NtCrcWriter<'_> {
    fn drop(&mut self) {
        if self.streamed {
            // SAFETY: SSE2 is guaranteed on x86_64; fence on early-return / error drop too.
            unsafe { _mm_sfence() };
        }
    }
}

/// Non-temporal memcpy for already-CRC-verified contiguous slices (`settled_crc`).
#[cfg(target_arch = "x86_64")]
pub(crate) fn nt_copy_slice(dst: &mut [u8], src: &[u8], k: Kernels) {
    debug_assert_eq!(dst.len(), src.len());
    if !k.avx2 || dst.len() < 128 {
        dst.copy_from_slice(src);
        return;
    }
    let addr = dst.as_ptr() as usize;
    let head = ((64 - (addr & 63)) & 63).min(dst.len());
    if head > 0 {
        dst[..head].copy_from_slice(&src[..head]);
    }
    let rem = dst.len() - head;
    let chunks = rem / 64;
    if chunks > 0 {
        // SAFETY: `k.avx2` verified; `dst.as_mut_ptr().add(head)` is 64-byte aligned;
        // `head + chunks * 64 <= dst.len() == src.len()`.
        unsafe {
            nt_copy_64n(
                src.as_ptr().add(head),
                dst.as_mut_ptr().add(head),
                chunks,
            );
        }
    }
    let tail_start = head + chunks * 64;
    if tail_start < dst.len() {
        dst[tail_start..].copy_from_slice(&src[tail_start..]);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,sse2")]
unsafe fn nt_copy_64n(src: *const u8, dst: *mut u8, chunks: usize) {
    for i in 0..chunks {
        let off = i * 64;
        let v0 = _mm256_loadu_si256(src.add(off) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(off + 32) as *const __m256i);
        _mm256_stream_si256(dst.add(off) as *mut __m256i, v0);
        _mm256_stream_si256(dst.add(off + 32) as *mut __m256i, v1);
    }
    _mm_sfence();
}
"""

PROGRAM_EMIT_NT = r"""    /// Zero-tile direct non-temporal streaming emit with in-register PCLMULQDQ CRC-32.
    /// Falls back to stock `emit` on tiny slices or hosts without AVX2+PCLMULQDQ.
    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        #[cfg(target_arch = "x86_64")]
        if dst.len() >= 192 {
            if let Some(mut w) = crate::nt_crc::NtCrcWriter::new(dst, k) {
                for &(first, last, count) in &self.segments {
                    let mut p = first;
                    loop {
                        let words = if p == last {
                            count as usize
                        } else {
                            PAGE_CODES
                        };
                        let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                        let raw = scratch.get(start..start + words * 2)?;
                        self.spell_nt(raw, &mut w)?;
                        if p == last {
                            break;
                        }
                        p = self.arena.next_page[usize::from(p)];
                    }
                }
                return w.finish();
            }
        }
        self.emit_stock(scratch, dst, k)
    }

    #[inline(never)]
    fn emit_stock(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell(raw, dst.get_mut(d..)?)?;
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(never)]
    fn spell_nt(&self, page: &[u8], w: &mut crate::nt_crc::NtCrcWriter<'_>) -> Option<()> {
        let mut low = [0u8; 32];
        let mut pos = 0usize;
        while pos + 32 <= page.len() {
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
                let lit_chunk: &[u8; 16] = low[prev..prev + INLINE].try_into().unwrap();
                w.push_inline16(lit_chunk, i - prev)?;
                let code = usize::from(codes[i]);
                let len = self.widths[code];
                if len == LONG {
                    let bytes = long_word(&self.slots[code], &self.long);
                    w.push_slice(bytes)?;
                } else {
                    w.push_inline16(&self.slots[code], usize::from(len))?;
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                let lit_chunk: &[u8; 16] = low[prev..prev + INLINE].try_into().unwrap();
                w.push_inline16(lit_chunk, 16 - prev)?;
            }
            pos += 32;
        }
        for pair in page[pos..].chunks_exact(2) {
            let code = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[code];
            let bytes = if len == LONG {
                long_word(&self.slots[code], &self.long)
            } else {
                &self.slots[code][..usize::from(len)]
            };
            w.push_slice(bytes)?;
        }
        Some(())
    }"""

BUFFER_FINISH_NT = r"""    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            #[cfg(target_arch = "x86_64")]
            crate::nt_crc::nt_copy_slice(dst, &self.pre, k);
            #[cfg(not(target_arch = "x86_64"))]
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            #[cfg(target_arch = "x86_64")]
            if dst.len() >= 192 {
                if let Some(mut w) = crate::nt_crc::NtCrcWriter::new(dst, k) {
                    w.push_slice(&self.pre)?;
                    return w.finish();
                }
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(target_arch = "x86_64")]
        if dst.len() >= 192 {
            if let Some(mut w) = crate::nt_crc::NtCrcWriter::new(dst, k) {
                let mut src = 0;
                for &(offset, byte, extra) in &self.runs {
                    let from = offset as usize;
                    let literal = self.pre.get(src..from)?;
                    if !literal.is_empty() {
                        w.push_slice(literal)?;
                    }
                    w.push_fill(byte, 4 + extra as usize)?;
                    src = from + 5;
                }
                let rest = self.pre.get(src..)?;
                w.push_slice(rest)?;
                return w.finish();
            }
        }
        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                let stop = end + literal.len();
                dst.get_mut(end..stop)?.copy_from_slice(literal);
                end = stop;
            }
            let stop = end + 4 + extra as usize;
            dst.get_mut(end..stop)?.fill(byte);
            end = stop;
            src = from + 5;
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        dst[end..].copy_from_slice(rest);
        Some(!crc::update_with(sum, &dst[at..], k))
    }"""

HUGEPAGE_HELPERS = r"""
#[cfg(target_os = "linux")]
pub(crate) mod hugepage {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    const HP: usize = 2 << 20;
    const CHUNK: usize = 8 << 20; // 4 x 2 MiB huge pages per async prep chunk
    const MADV_HUGEPAGE: i32 = 14;
    const MADV_POPULATE_WRITE: i32 = 23;

    extern "C" {
        fn madvise(addr: *mut c_void, length: usize, advice: i32) -> i32;
    }

    pub(crate) fn aligned_range(ptr: *mut u8, len: usize) -> Option<(usize, usize)> {
        let base = ptr as usize;
        let end = base.checked_add(len)?;
        let start = (base.checked_add(HP - 1)?) & !(HP - 1);
        let stop = end & !(HP - 1);
        (stop > start).then_some((start, stop))
    }

    /// Advise MADV_HUGEPAGE on the 2 MiB-aligned interior of `dst`.
    /// B5 safety: `madvise(MADV_HUGEPAGE)` is advisory and does not alter memory contents or aliasing.
    pub(crate) fn advise(dst: &mut [u8]) -> Option<(usize, usize)> {
        let (start, stop) = aligned_range(dst.as_mut_ptr(), dst.len())?;
        // SAFETY: `[start, stop)` lies strictly within `dst` and is page-aligned.
        unsafe {
            madvise(start as *mut c_void, stop - start, MADV_HUGEPAGE);
        }
        Some((start, stop))
    }

    /// Synchronously populate `[start, stop)` with `MADV_POPULATE_WRITE` (falling back to 2 MiB touch).
    pub(crate) fn populate_range(start: usize, stop: usize) {
        if stop <= start {
            return;
        }
        // SAFETY: `[start, stop)` lies strictly within the live owned `dst` allocation and is
        // disjoint from any concurrent Rust `&mut` access (called before `Finish` accesses that range).
        let rc = unsafe { madvise(start as *mut c_void, stop - start, MADV_POPULATE_WRITE) };
        if rc != 0 {
            let mut p = start;
            while p < stop {
                // SAFETY: `p` is within `[start, stop)` and no other thread accesses this chunk yet.
                unsafe {
                    std::ptr::write_volatile(p as *mut u8, 0);
                }
                p += HP;
            }
        }
    }

    /// Async 2 MiB huge-page preparer shared between idle prep threads and Finish workers.
    pub(crate) struct AsyncPrep {
        hp_start: usize,
        hp_end: usize,
        chunks: usize,
        next_chunk: AtomicUsize,
        ready: Vec<AtomicBool>,
        stop: AtomicBool,
    }

    impl AsyncPrep {
        pub(crate) fn new(hp_start: usize, hp_end: usize) -> Self {
            let chunks = (hp_end - hp_start).div_ceil(CHUNK);
            let ready = (0..chunks).map(|_| AtomicBool::new(false)).collect();
            Self {
                hp_start,
                hp_end,
                chunks,
                next_chunk: AtomicUsize::new(0),
                ready,
                stop: AtomicBool::new(false),
            }
        }

        pub(crate) fn run_helper(&self) {
            loop {
                if self.stop.load(Ordering::Relaxed) {
                    return;
                }
                let idx = self.next_chunk.fetch_add(1, Ordering::Relaxed);
                if idx >= self.chunks {
                    return;
                }
                let s = self.hp_start + idx * CHUNK;
                let e = (s + CHUNK).min(self.hp_end);
                populate_range(s, e);
                self.ready[idx].store(true, Ordering::Release);
            }
        }

        pub(crate) fn stop(&self) {
            self.stop.store(true, Ordering::Release);
        }

        /// Wait until every 8 MiB chunk overlapping `[addr, addr + len)` inside `[hp_start, hp_end)`
        /// has been populated by a helper thread.
        #[inline]
        pub(crate) fn wait_for(&self, addr: usize, len: usize) {
            if len == 0 {
                return;
            }
            let s = addr.max(self.hp_start);
            let e = addr.saturating_add(len).min(self.hp_end);
            if e <= s {
                return;
            }
            let first = (s - self.hp_start) / CHUNK;
            let last = (e - 1 - self.hp_start) / CHUNK;
            for idx in first..=last {
                while !self.ready[idx].load(Ordering::Acquire) {
                    if self.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    std::hint::spin_loop();
                    std::thread::yield_now();
                }
            }
        }
    }
}
"""

WOO_DECODE_FN = r"""
/// Research entry (write-output-once staged copies only).
/// Charges fallback to `decode_parallel_shaped` on any refusal of `attempt_budget`.
pub fn woo_decode(data: &[u8], workers: usize) -> Result<(Vec<u8>, usize), crate::Error> {
    if let Some(out) = attempt_budget(data, workers, MAX_OUTPUT) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, workers, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}
"""

WOO_BENCH_RS = r"""use std::env;
use std::fs;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    fn madvise(addr: *mut std::ffi::c_void, length: usize, advice: i32) -> i32;
    fn mmap(
        addr: *mut std::ffi::c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut std::ffi::c_void;
    fn munmap(addr: *mut std::ffi::c_void, length: usize) -> i32;
}

fn rusage_self() -> Rusage {
    let mut ru = Rusage::default();
    unsafe {
        getrusage(0, &mut ru);
    }
    ru
}

fn tv_sec(tv: Timeval) -> f64 {
    tv.tv_sec as f64 + (tv.tv_usec as f64) * 1e-6
}

fn proc_status_kib(key: &str) -> u64 {
    let Ok(text) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(v) = tok.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

fn buddy_order9_total() -> u64 {
    let Ok(text) = fs::read_to_string("/proc/buddyinfo") else {
        return 0;
    };
    let mut sum = 0u64;
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        // Format: Node 0, zone Normal  c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 c10
        if parts.len() >= 14 {
            if let Ok(v) = parts[4 + 9].parse::<u64>() {
                sum += v;
            }
        }
    }
    sum
}

/// Deliberately fragment physical 2 MiB (order-9) buddy blocks by mapping `mb` MiB of
/// anonymous 4 KiB pages, touching every page, then MADV_DONTNEED-ing 511 of every 512
/// pages (leaving 1 pinned 4 KiB page inside each 2 MiB block -> ~0.2% RSS overhead).
struct Fragmenter {
    ptr: *mut u8,
    len: usize,
}

impl Fragmenter {
    fn new(mb: usize) -> Option<Self> {
        if mb == 0 {
            return None;
        }
        const PROT_READ: i32 = 1;
        const PROT_WRITE: i32 = 2;
        const MAP_PRIVATE: i32 = 0x02;
        const MAP_ANONYMOUS: i32 = 0x20;
        const MADV_NOHUGEPAGE: i32 = 15;
        const MADV_DONTNEED: i32 = 4;
        let len = mb * (1 << 20);
        let raw = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if raw as isize == -1 {
            return None;
        }
        unsafe {
            madvise(raw, len, MADV_NOHUGEPAGE);
        }
        let ptr = raw as *mut u8;
        // Touch every 4 KiB page to claim physical frames across 2 MiB blocks.
        let mut off = 0usize;
        while off < len {
            unsafe {
                std::ptr::write_volatile(ptr.add(off), 1);
            }
            off += 4096;
        }
        // Release 511 of every 512 pages (leaving 1 page per 2 MiB pinned).
        let mut blk = 0usize;
        while blk + (2 << 20) <= len {
            unsafe {
                madvise(
                    ptr.add(blk + 4096) as *mut std::ffi::c_void,
                    (2 << 20) - 4096,
                    MADV_DONTNEED,
                );
            }
            blk += 2 << 20;
        }
        Some(Self { ptr, len })
    }
}

impl Drop for Fragmenter {
    fn drop(&mut self) {
        unsafe {
            munmap(self.ptr as *mut std::ffi::c_void, self.len);
        }
    }
}

fn verify_files(files: &[String]) {
    for path in files {
        let data = fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        let expected = mibz2::decode(&data).unwrap_or_else(|e| panic!("ref decode {path}: {e}"));
        for w in [1usize, 2, 4] {
            let (got, used) =
                mibz2::woo_decode(&data, w).unwrap_or_else(|e| panic!("woo {path} w={w}: {e}"));
            assert_eq!(got.len(), expected.len(), "{path} w={w} len mismatch");
            assert_eq!(got, expected, "{path} w={w} byte mismatch");
            assert!(used > 0, "{path} w={w} fell back instead of direct route");
        }
        // Malformed-input parity on the first 256 KiB or full file if small.
        let sample = if data.len() > 2_000_000 {
            // Take first stream / full small file for fast malformed checks.
            &data[..data.len().min(500_000)]
        } else {
            &data[..]
        };
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("header-only", b"BZh9".to_vec()),
        ];
        for cut in [1usize, 7, sample.len() / 3, sample.len().saturating_sub(1)] {
            if cut < sample.len() {
                cases.push(("trunc", sample[..sample.len() - cut].to_vec()));
            }
        }
        for frac in [10usize, sample.len() / 4, sample.len() / 2, sample.len().saturating_sub(6)] {
            if frac < sample.len() {
                let mut bad = sample.to_vec();
                bad[frac] ^= 0x10;
                cases.push(("bitflip", bad));
            }
        }
        for (kind, bad) in cases {
            let ref_res = mibz2::decode(&bad);
            let got_res = mibz2::woo_decode(&bad, 4).map(|(v, _)| v);
            match (&ref_res, &got_res) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "{path} {kind} Ok mismatch"),
                (Err(_), Err(_)) => {}
                _ => panic!(
                    "{path} {kind} error parity mismatch: ref={:?} got={:?}",
                    ref_res.is_ok(),
                    got_res.is_ok()
                ),
            }
        }
        eprintln!("verify OK: {path} ({} bytes decoded, direct route + malformed parity)", expected.len());
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: woo_bench verify <files...> | woo_bench bench <file> <workers> <arm> <fragment_mb>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => verify_files(&args[2..]),
        "bench" => {
            let path = &args[2];
            let workers: usize = args[3].parse().expect("workers");
            let arm = &args[4];
            let frag_mb: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(0);
            let data = fs::read(path).expect("read corpus");
            let buddy_before = buddy_order9_total();
            let _frag = Fragmenter::new(frag_mb);
            let buddy_after = buddy_order9_total();

            let ru0 = rusage_self();
            let t0 = Instant::now();
            let (out, used) = mibz2::woo_decode(&data, workers).expect("decode ok");
            let t1 = Instant::now();
            let ru1 = rusage_self();

            let out_len = out.len();
            let anon_huge_kib = proc_status_kib("AnonHugePages:");
            let vm_hwm_kib = proc_status_kib("VmHWM:");

            let t2 = Instant::now();
            drop(out);
            let t3 = Instant::now();
            let ru2 = rusage_self();

            let api_ms = t1.duration_since(t0).as_secs_f64() * 1e3;
            let drop_ms = t3.duration_since(t2).as_secs_f64() * 1e3;
            let api_user_s = tv_sec(ru1.ru_utime) - tv_sec(ru0.ru_utime);
            let api_sys_s = tv_sec(ru1.ru_stime) - tv_sec(ru0.ru_stime);
            let drop_user_s = tv_sec(ru2.ru_utime) - tv_sec(ru1.ru_utime);
            let drop_sys_s = tv_sec(ru2.ru_stime) - tv_sec(ru1.ru_stime);
            let api_minflt = ru1.ru_minflt - ru0.ru_minflt;
            let api_majflt = ru1.ru_majflt - ru0.ru_majflt;

            println!(
                "{{\"arm\":\"{}\",\"workers\":{},\"workers_used\":{},\"frag_mb\":{},\"out_len\":{},\"api_ms\":{:.3},\"drop_ms\":{:.3},\"total_ms\":{:.3},\"api_user_s\":{:.6},\"api_sys_s\":{:.6},\"api_cpu_s\":{:.6},\"drop_user_s\":{:.6},\"drop_sys_s\":{:.6},\"api_minflt\":{},\"api_majflt\":{},\"anon_huge_kib\":{},\"vm_hwm_kib\":{},\"buddy9_before\":{},\"buddy9_after\":{}}}",
                arm,
                workers,
                used,
                frag_mb,
                out_len,
                api_ms,
                drop_ms,
                api_ms + drop_ms,
                api_user_s,
                api_sys_s,
                api_user_s + api_sys_s,
                drop_user_s,
                drop_sys_s,
                api_minflt,
                api_majflt,
                anon_huge_kib,
                vm_hwm_kib,
                buddy_before,
                buddy_after,
            );
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
"""


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit("usage: stage.py PIN ARM DEST")
    pin, arm, dest_arg = sys.argv[1], sys.argv[2], sys.argv[3]
    if arm not in ("Q", "H", "N", "HN", "HNA"):
        sys.exit(f"unknown arm: {arm}")

    dest = pathlib.Path(dest_arg)
    if dest.exists():
        subprocess.run(["rm", "-rf", str(dest)], check=True)
    dest.mkdir(parents=True, exist_ok=True)

    # Export clean pinned tree
    archive = subprocess.Popen(
        ["git", "archive", pin],
        stdout=subprocess.PIPE,
    )
    subprocess.run(["tar", "-x", "-C", str(dest)], stdin=archive.stdout, check=True)
    archive.wait()
    if archive.returncode != 0:
        sys.exit(f"git archive {pin} failed")

    # 1. Add examples/woo_bench.rs and expose woo_decode on every arm (including Q)
    (dest / "examples" / "woo_bench.rs").write_text(WOO_BENCH_RS)

    budget_p = dest / "src" / "placed" / "contiguous" / "budget.rs"
    budget_s = budget_p.read_text()
    budget_s = budget_s + "\n" + WOO_DECODE_FN
    budget_p.write_text(budget_s)

    lib_p = dest / "src" / "lib.rs"
    lib_s = lib_p.read_text()
    lib_s = sub(
        lib_s,
        "pub mod placed;\n",
        "pub mod placed;\npub use placed::contiguous::budget::woo_decode;\n",
        "lib.rs re-export woo_decode",
    )

    use_nt = arm in ("N", "HN", "HNA")
    use_hp = arm in ("H", "HN", "HNA")

    if use_nt:
        (dest / "src" / "nt_crc.rs").write_text(NT_CRC_RS)
        lib_s = sub(
            lib_s,
            "mod demand_zero;\n",
            "mod demand_zero;\nmod nt_crc;\n",
            "lib.rs add mod nt_crc",
        )
    lib_p.write_text(lib_s)

    # 2. Patch Program::emit and Buffer::finish for NT + in-register CRC arms (N, HN, HNA)
    if use_nt:
        prog_p = dest / "src" / "open" / "out_tail_tour" / "program.rs"
        prog_s = prog_p.read_text()
        old_emit = """    /// Spells each page directly in the assigned interval. The CRC is
    /// folded over each completed 32 KiB tile while it is still hot.
    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell(raw, dst.get_mut(d..)?)?;
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }"""
        prog_s = sub(prog_s, old_emit, PROGRAM_EMIT_NT, "program.rs emit_nt")
        prog_p.write_text(prog_s)

        contig_p = dest / "src" / "placed" / "contiguous.rs"
        contig_s = contig_p.read_text()
        old_finish = """    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // We own the complete range. No ring boundary can interrupt
        // a run or require resuming a partial literal in the next piece.
        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                let stop = end + literal.len();
                dst.get_mut(end..stop)?.copy_from_slice(literal);
                end = stop;
            }
            let stop = end + 4 + extra as usize;
            dst.get_mut(end..stop)?.fill(byte);
            end = stop;
            src = from + 5;
            // CRC only complete tiles, up to the latest written byte.
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        dst[end..].copy_from_slice(rest);
        Some(!crc::update_with(sum, &dst[at..], k))
    }"""
        contig_s = sub(contig_s, old_finish, BUFFER_FINISH_NT, "contiguous.rs finish_nt")
        contig_p.write_text(contig_s)

    # 3. Patch huge-page provisioning in demand_zero.rs, budget.rs and contiguous.rs
    if use_hp:
        dz_p = dest / "src" / "demand_zero.rs"
        dz_p.write_text(dz_p.read_text() + "\n" + HUGEPAGE_HELPERS)

        contig_p = dest / "src" / "placed" / "contiguous.rs"
        contig_s = contig_p.read_text()
        contig_s = sub(
            contig_s,
            "use super::{header_level, read48, PAGE, WINDOW_PER_WORKER};\n",
            "use super::{header_level, read48, PAGE, WINDOW_PER_WORKER};\nuse crate::demand_zero::hugepage;\n",
            "contiguous.rs import hugepage",
        )
        contig_p.write_text(contig_s)

        budget_p = dest / "src" / "placed" / "contiguous" / "budget.rs"
        budget_s = budget_p.read_text()

        if arm == "H":
            budget_s = sub(
                budget_s,
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
                "    #[cfg(target_os = \"linux\")]\n"
                "    let _ = hugepage::advise(&mut dst);\n",
                "budget.rs arm H",
            )
            budget_p.write_text(budget_s)
        elif arm == "HN":
            budget_s = sub(
                budget_s,
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
                "    #[cfg(target_os = \"linux\")]\n"
                "    if let Some((hp_s, hp_e)) = hugepage::advise(&mut dst) {\n"
                "        hugepage::populate_range(hp_s, hp_e);\n"
                "    }\n",
                "budget.rs arm HN",
            )
            budget_p.write_text(budget_s)
        elif arm == "HNA":
            # Thread-scoped async prep overlapping Decode::epoch with per-chunk readiness wait in Finish
            contig_s = contig_p.read_text()
            contig_s = sub(
                contig_s,
                "    fn worker(\n"
                "        &self,\n"
                "        data: &[u8],\n"
                "        bits: &[u64],\n"
                "        levels: &[u32],\n"
                "        k: Kernels,\n"
                "        decoder: &mut Decoder,\n"
                "    ) -> Option<()> {\n"
                "        while let Some(job) = self.take() {\n"
                "            match job {\n"
                "                Work::Plan(i, mut buf) => {\n"
                "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n"
                "                    let mut st = self.state.lock().unwrap();\n"
                "                    st.plans[i] = Some(plan);\n"
                "                    st.pending[i] = Some(buf);\n"
                "                    if i == st.front {\n"
                "                        self.moved.notify_all();\n"
                "                    }\n"
                "                }\n"
                "                Work::Finish(buf, dst, stored) => {\n"
                "                    if buf.finish(dst, k)? != stored {\n"
                "                        return None;\n"
                "                    }\n"
                "                    self.state.lock().unwrap().free.push(buf);\n"
                "                }\n"
                "            }\n"
                "        }\n"
                "        Some(())\n"
                "    }",
                "    fn worker(\n"
                "        &self,\n"
                "        data: &[u8],\n"
                "        bits: &[u64],\n"
                "        levels: &[u32],\n"
                "        k: Kernels,\n"
                "        decoder: &mut Decoder,\n"
                "        prep: Option<&hugepage::AsyncPrep>,\n"
                "    ) -> Option<()> {\n"
                "        while let Some(job) = self.take() {\n"
                "            match job {\n"
                "                Work::Plan(i, mut buf) => {\n"
                "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n"
                "                    let mut st = self.state.lock().unwrap();\n"
                "                    st.plans[i] = Some(plan);\n"
                "                    st.pending[i] = Some(buf);\n"
                "                    if i == st.front {\n"
                "                        self.moved.notify_all();\n"
                "                    }\n"
                "                }\n"
                "                Work::Finish(buf, dst, stored) => {\n"
                "                    if let Some(p) = prep {\n"
                "                        p.wait_for(dst.as_ptr() as usize, dst.len());\n"
                "                    }\n"
                "                    if buf.finish(dst, k)? != stored {\n"
                "                        return None;\n"
                "                    }\n"
                "                    self.state.lock().unwrap().free.push(buf);\n"
                "                }\n"
                "            }\n"
                "        }\n"
                "        Some(())\n"
                "    }",
                "contiguous.rs worker prep wait",
            )
            contig_s = sub(
                contig_s,
                "    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {\n",
                "    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {\n"
                "        self.epoch_with_prep(state, None, 0)\n"
                "    }\n\n"
                "    fn epoch_with_prep<'b>(\n"
                "        &mut self,\n"
                "        state: State<'b>,\n"
                "        prep: Option<&hugepage::AsyncPrep>,\n"
                "        prep_threads: usize,\n"
                "    ) -> Option<State<'b>> {\n",
                "contiguous.rs epoch_with_prep signature",
            )
            contig_s = sub(
                contig_s,
                "                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder)\n",
                "                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder, prep)\n",
                "contiguous.rs pass prep to worker",
            )
            contig_s = sub(
                contig_s,
                "        std::thread::scope(|scope| {\n"
                "            let (primary, others) = self.decoders.split_first_mut().unwrap();\n"
                "            for decoder in others {\n"
                "                if std::thread::Builder::new()\n"
                "                    .spawn_scoped(scope, || run(decoder))\n"
                "                    .is_err()\n"
                "                {\n"
                "                    pool.cancel();\n"
                "                    return;\n"
                "                }\n"
                "            }\n"
                "            run(primary);\n"
                "        });",
                "        let remaining_workers = std::sync::atomic::AtomicUsize::new(self.decoders.len());\n"
                "        std::thread::scope(|scope| {\n"
                "            if let Some(p) = prep {\n"
                "                for _ in 0..prep_threads {\n"
                "                    let _ = std::thread::Builder::new()\n"
                "                        .spawn_scoped(scope, move || p.run_helper());\n"
                "                }\n"
                "            }\n"
                "            let (primary, others) = self.decoders.split_first_mut().unwrap();\n"
                "            let rem_ref = &remaining_workers;\n"
                "            for decoder in others {\n"
                "                if std::thread::Builder::new()\n"
                "                    .spawn_scoped(scope, || {\n"
                "                        run(decoder);\n"
                "                        if rem_ref.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {\n"
                "                            if let Some(p) = prep {\n"
                "                                p.stop();\n"
                "                            }\n"
                "                        }\n"
                "                    })\n"
                "                    .is_err()\n"
                "                {\n"
                "                    pool.cancel();\n"
                "                    if let Some(p) = prep {\n"
                "                        p.stop();\n"
                "                    }\n"
                "                    return;\n"
                "                }\n"
                "            }\n"
                "            run(primary);\n"
                "            if rem_ref.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {\n"
                "                if let Some(p) = prep {\n"
                "                    p.stop();\n"
                "                }\n"
                "            }\n"
                "        });",
                "contiguous.rs spawn prep threads",
            )
            contig_p.write_text(contig_s)

            budget_s = sub(
                budget_s,
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
                "    decode.decoders.resize_with(shape.workers, Decoder::default);\n"
                "    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n",
                "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
                "    decode.decoders.resize_with(shape.workers, Decoder::default);\n"
                "    let prep_threads: usize = std::env::var(\"WOO_PREP_THREADS\")\n"
                "        .ok()\n"
                "        .and_then(|v| v.parse().ok())\n"
                "        .unwrap_or(1);\n"
                "    let prep = if prep_threads > 0 {\n"
                "        hugepage::advise(&mut dst).map(|(s, e)| hugepage::AsyncPrep::new(s, e))\n"
                "    } else {\n"
                "        let _ = hugepage::advise(&mut dst);\n"
                "        None\n"
                "    };\n"
                "    let state = decode.epoch_with_prep(\n"
                "        State::fresh(bits.len()).rebind(&mut dst),\n"
                "        prep.as_ref(),\n"
                "        prep_threads,\n"
                "    )?;\n",
                "budget.rs arm HNA",
            )
            budget_p.write_text(budget_s)

    print(f"staged {arm} at {dest} (pin {pin})")


if __name__ == "__main__":
    main()
