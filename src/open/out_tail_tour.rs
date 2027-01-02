//! The out-tail paged tour with direct-page hoisted spelling, packed-`u16` zero-widen
//! evacuation, and fused single-pass PCLMULQDQ+RLE1 local 8 KiB page settlement.
//!
//! Safety: all unsafe blocks are confined to `spell_page_direct` and `edges_as_u16_mut`,
//! documented with explicit B5 preconditions verified by `Kernel` invariants and debug assertions.

use crate::crc;
use crate::rle::{find_runs, Run};
use crate::Kernels;

use super::{long_word, INLINE, LONG};

#[cfg(feature = "c4-l2b")]
const N: usize = 384;
#[cfg(all(feature = "c4-l2n256", not(feature = "c4-l2b")))]
const N: usize = 256;
#[cfg(all(feature = "c4-l2a", not(feature = "c4-l2n256"), not(feature = "c4-l2b")))]
const N: usize = 192;
#[cfg(not(feature = "c4-l2a"))]
const N: usize = 96;
const LANES: usize = 8;
#[cfg(feature = "c4-l2c")]
const CONST_LANES: usize = 16;
#[cfg(not(feature = "c4-l2c"))]
const CONST_LANES: usize = 12;
const QUANTUM: usize = 32;
/// Exactly eight quanta, so a quantum never straddles a page
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;
/// Local settlement target chunk size (fits comfortably in 32 KiB L1d alongside dictionary).
const SETTLE_TARGET: usize = 8192;

/// Phase 1 setup: the eight chase starts, the first run length, and three u16 page lanes.
type Phase1Setup = ([usize; N], usize, [u16; N], [u16; N], [u16; N]);

/// Outcome of `Arena::try_walk_settle`:
/// - `NotApplied`: Phase 1 declined (`out` untouched / `edges` restored -> run fallback walk).
/// - `Finished(crc)`: Block spelled, RLE1-expanded, and CRC-32 computed directly into `out`.
/// - `RetryFromRuns`: Phase 2 hit a short cycle, clamp, >2n expansion, or terminal quartet;
///   `edges` may have been overwritten by evacuation -> caller must re-invert from retained `Runs`.
pub(super) enum SettleOutcome {
    NotApplied,
    Finished(u32),
    RetryFromRuns,
}

/// Where a chase writes its pages of codes
pub(super) trait Tape {
    /// Codes a page holds: whole quanta, so a quantum never straddles a page
    const CODES: usize;
    /// `len` codes of a page, `at` codes in, two bytes each
    fn codes(&mut self, page: u16, at: usize, len: usize) -> &mut [u8];
}

/// Pages of one buffer, backwards from its byte `n`
pub(super) struct Back<'a> {
    out: &'a mut [u8],
    n: usize,
}

impl Tape for Back<'_> {
    const CODES: usize = PAGE_CODES;
    #[inline(always)]
    fn codes(&mut self, page: u16, at: usize, len: usize) -> &mut [u8] {
        let base = page_start(self.n, page, U16_PAGE_BYTES) + at * 2;
        &mut self.out[base..base + len * 2]
    }
}

/// Wider 1 KiB pages (`512` u16 codes) for direct-claim tour into `dst`, halving page-flush
/// branches in `chase_pages` and page transitions in `spell_direct_crc` while still fitting
/// comfortably in `dst` tail with ~50% pre-crossing spelling headroom. Under `c4-l2n256`,
/// compact 512 B (`256`-code) pages keep total page overhead small with `N = 256/384`.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64", feature = "c4-l2n256"))]
const DIRECT_CODES: usize = 256;
#[cfg(all(
    feature = "front-ranks",
    target_arch = "x86_64",
    not(feature = "c4-l2n256")
))]
const DIRECT_CODES: usize = 512;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
const DIRECT_PAGE_BYTES: usize = DIRECT_CODES * 2;

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
struct BackDirect<'a> {
    out: &'a mut [u8],
    n: usize,
}

#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
impl Tape for BackDirect<'_> {
    const CODES: usize = DIRECT_CODES;
    #[inline(always)]
    fn codes(&mut self, page: u16, at: usize, len: usize) -> &mut [u8] {
        let base = page_start(self.n, page, DIRECT_PAGE_BYTES) + at * 2;
        &mut self.out[base..base + len * 2]
    }
}

/// Codes a frame holds
const FRAME_CODES: usize = 1024;
#[cfg(feature = "c4-l2n256")]
const SUB_CODES: usize = 256;
#[cfg(all(feature = "c4-l2a", not(feature = "c4-l2n256")))]
const SUB_CODES: usize = 512;
#[cfg(feature = "c4-l2a")]
const SUBS_PER_FRAME: usize = FRAME_CODES / SUB_CODES;

/// A page a frame (or 2 compact 512-code sub-pages per 2 KiB frame under `c4-l2a`)
#[cfg(not(feature = "c4-l2a"))]
impl Tape for &mut [&mut [u8; 2 * FRAME_CODES]] {
    const CODES: usize = FRAME_CODES;
    #[inline(always)]
    fn codes(&mut self, page: u16, at: usize, len: usize) -> &mut [u8] {
        &mut self[usize::from(page)][at * 2..(at + len) * 2]
    }
}

#[cfg(feature = "c4-l2a")]
impl Tape for &mut [&mut [u8; 2 * FRAME_CODES]] {
    const CODES: usize = SUB_CODES;
    #[inline(always)]
    fn codes(&mut self, page: u16, at: usize, len: usize) -> &mut [u8] {
        let frame = usize::from(page) / SUBS_PER_FRAME;
        let slot = usize::from(page) % SUBS_PER_FRAME;
        let base = slot * (SUB_CODES * 2) + at * 2;
        &mut self[frame][base..base + len * 2]
    }
}

/// The tour's only retained state: the page list
#[derive(Default)]
pub(super) struct Arena {
    next_page: Vec<u16>,
    #[cfg(feature = "c4-l1a")]
    pub(super) digram_map: Vec<u16>,
    #[cfg(feature = "c4-l1a")]
    pub(super) digram_used: Vec<u16>,
    #[cfg(feature = "c4-l3b")]
    direct_tape: Vec<u8>,
}

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    debug_assert_eq!(dst.len(), src.len() * 2);
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        let b = val.to_le_bytes();
        chunk[0] = b[0];
        chunk[1] = b[1];
    }
}

#[inline(always)]
fn write_u16_quantum32_fast(dst: &mut [u8; 64], src: &[u16; QUANTUM]) {
    #[cfg(target_endian = "little")]
    {
        // SAFETY: `src` is 32 initialized `u16`s (64 bytes) in little-endian layout, `dst` is
        // `[u8; 64]`, and `src` (`&`) is disjoint from `dst` (`&mut`).
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst.as_mut_ptr(), 64);
        }
    }
    #[cfg(not(target_endian = "little"))]
    {
        write_u16_slice_le(dst, src);
    }
}

/// Inline copy for unclamped LONG dictionary words (`len >= INLINE == 16`), avoiding GLIBC
/// `memcpy` PLT dispatch overhead on ~1.71M calls per Wikidata x1.
#[inline(always)]
fn copy_long_slice(dst: &mut [u8], src: &[u8]) {
    let len = src.len();
    assert_eq!(dst.len(), len);
    if len >= 16 {
        let s = src.as_ptr();
        let d = dst.as_mut_ptr();
        // SAFETY: `dst` and `src` are disjoint slices of equal length `len >= 16` (asserted above).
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

/// View dead `edges: &mut [u32]` as a byte buffer for zero-widen packed-`u16` evacuation.
#[inline(always)]
fn edges_as_bytes_mut(edges: &mut [u32]) -> &mut [u8] {
    // SAFETY: `u32` has no uninitialized padding bytes, alignment 4 >= 1, and `edges.len() * 4`
    // is the exact byte length of the uniquely borrowed slice.
    unsafe { std::slice::from_raw_parts_mut(edges.as_mut_ptr() as *mut u8, edges.len() * 4) }
}

/// Local 8 KiB RLE1 + CRC-32 page settlement state (stack-local per block, zero `thread_local!`).
struct PageSettlement<'a, const FUSED: bool> {
    k: Kernels,
    runs: &'a mut Vec<Run>,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
}

impl<'a, const FUSED: bool> PageSettlement<'a, FUSED> {
    #[inline]
    fn new(k: Kernels, runs: &'a mut Vec<Run>) -> Self {
        Self {
            k,
            runs,
            at: 0,
            raw: 0,
            dest: 0,
            crc: !0u32,
        }
    }

    #[inline(always)]
    fn ceiling(&self, raw_n: usize) -> usize {
        self.dest + (raw_n - self.raw)
    }

    #[inline(always)]
    fn page(&mut self, out: &mut Vec<u8>, d: &mut usize, top: Option<usize>, raw_n: usize) -> bool {
        *d - self.at < SETTLE_TARGET || self.settle(out, d, top, raw_n, false)
    }

    #[inline]
    fn complete(&mut self, out: &mut Vec<u8>, mut d: usize, raw_n: usize) -> Option<u32> {
        if self.raw + (d - self.dest) != raw_n || !self.settle(out, &mut d, None, raw_n, true) {
            return None;
        }
        out.truncate(d);
        Some(!self.crc)
    }

    #[inline(never)]
    fn settle(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        raw_n: usize,
        last: bool,
    ) -> bool {
        let raw = self.raw + (*d - self.dest);
        if raw > raw_n {
            return false;
        }
        let at = self.at;
        let data = &out[at..*d];
        let carry_default = if last { 0 } else { data.len().min(4) };

        #[cfg(feature = "atlas-settle-v6")]
        let mut prefix_hint: Option<(usize, u32)> = None;

        if FUSED {
            // Check <=7-byte commit/carry seam first, then run single-pass early-break AVX2+PCLMULQDQ.
            // On run-free 8 KiB chunks (~65%), both RLE1 verification and CRC-32 finish in one pass;
            // on chunks with a quartet, early-break exits on the first 64B hit with minimal work.
            let commit_len = data.len() - carry_default;
            let seam_start = commit_len.saturating_sub(3);
            if !crc::has_rle1_quartet(&data[seam_start..]) {
                #[cfg(feature = "atlas-settle-v6")]
                match crc::try_update_clean_rle1_v6_with(self.crc, &data[..commit_len], self.k) {
                    crc::CleanRle1Result::Clean(new_crc) => {
                        self.raw = raw;
                        self.dest = *d;
                        self.at = *d - carry_default;
                        self.crc = new_crc;
                        return true;
                    }
                    crc::CleanRle1Result::Quartet {
                        prefix_len,
                        prefix_crc,
                    } => {
                        if prefix_len > 0 {
                            prefix_hint = Some((prefix_len, prefix_crc));
                        }
                    }
                }
                #[cfg(not(feature = "atlas-settle-v6"))]
                if let Some(new_crc) =
                    crc::try_update_clean_rle1_with(self.crc, &data[..commit_len], self.k)
                {
                    self.raw = raw;
                    self.dest = *d;
                    self.at = *d - carry_default;
                    self.crc = new_crc;
                    return true;
                }
            }
        }

        let runs = &mut *self.runs;
        if find_runs(data, runs, self.k).is_err() && last {
            // Unfinished terminal quartet must reach the stock RunUnfinished error path.
            return false;
        }
        self.raw = raw;
        self.dest = *d;
        let mut carry = carry_default;
        #[cfg(feature = "atlas-settle-v6")]
        let first_rel = runs.first().map_or(usize::MAX, |&(j, _, _)| j as usize);
        if let Some(&(first, _, _)) = runs.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in runs.iter() {
                excess += e as isize - 1;
                shift = shift.max(excess);
            }
            let shift = shift as usize;
            let end = *d + shift;
            if top.is_some_and(|limit| end > limit) {
                // Moving upwards could touch unread tail pages: defer entire unsettled region.
                return true;
            }
            if end + (raw_n - raw) > 2 * raw_n {
                // Large positive excursion: decline and rebuild via stock staging.
                return false;
            }
            let first = at + first as usize;
            if shift != 0 {
                if out.len() < end + INLINE {
                    let need = end + INLINE - out.len();
                    out.reserve_exact(need);
                    out.resize(end + INLINE, 0);
                }
                out.copy_within(first..*d, first + shift);
            }
            let (mut src, mut dst) = (first + shift, first);
            for &(j, b, c) in runs.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    out.copy_within(src..next, dst);
                }
                dst += next - src;
                let len = c as usize + 4;
                out[dst..dst + len].fill(b);
                src = next + 5;
                dst += len;
            }
            if src != dst && src < end {
                out.copy_within(src..end, dst);
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
            self.dest = *d;
        }
        self.at = *d - carry;
        #[cfg(feature = "atlas-settle-v6")]
        {
            if let Some((prefix_len, prefix_crc)) = prefix_hint {
                if prefix_len <= first_rel && prefix_len <= (self.at - at) {
                    self.crc = crc::update_with(prefix_crc, &out[at + prefix_len..self.at], self.k);
                    return true;
                }
            }
        }
        self.crc = crc::update_with(self.crc, &out[at..self.at], self.k);
        true
    }
}

/// Step result from spelling a direct-page slice until either completion or a `LONG` word.
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(super) enum ChunkHit {
    Done(usize),
    Long { wi: usize, w: usize, d: usize },
}

/// Direct zero-copy, hoisted-bounds, 2x-unrolled spelling inner loop over `cnt` little-endian
/// `u16` codes. Loads two `u16` codes per `u32` read and tests both lengths with a single
/// `((l0 | l1) & 0x80) == 0` check (all short lengths are in `1..=16`, while `LONG == 0xFF`).
///
/// # Safety (B5)
/// - `start_wi <= cnt` and `page_bytes.len() == cnt * 2`.
/// - `out_ptr` points to a writable buffer of at least `d + (cnt - start_wi) * INLINE` bytes,
///   disjoint from `page_bytes`.
/// - `slots.len() == widths.len()`, every `u16` code `w` in `page_bytes` satisfies
///   `(w as usize) < widths.len()`, and every non-`LONG` entry `widths[w]` satisfies
///   `usize::from(widths[w]) <= INLINE` (hence `(len & 0x80) == 0`).
#[inline(always)]
#[cfg_attr(all(not(test), feature = "spell-inline-long"), allow(dead_code))]
pub(super) unsafe fn spell_codes_until_long(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
) -> ChunkHit {
    debug_assert!(start_wi <= cnt);
    debug_assert_eq!(page_bytes.len(), cnt * 2);
    debug_assert_eq!(slots.len(), widths.len());
    let p_base = page_bytes.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let pair_end = p_cur.add(((cnt - start_wi) & !1) * 2);
    let w_ptr = widths.as_ptr();
    let s_ptr = slots.as_ptr();
    let mut dst = out_ptr.add(d);

    while p_cur < pair_end {
        // SAFETY: `pair_end <= p_end` and `pair_end - p_cur` is a positive multiple of 4, so
        // `p_cur..p_cur + 4` is strictly within `page_bytes` and `p_cur.add(4)` never exceeds `p_end`.
        let pair = u32::from_le((p_cur as *const u32).read_unaligned());
        let w0 = (pair & 0xFFFF) as usize;
        let w1 = (pair >> 16) as usize;
        debug_assert!(w0 < widths.len() && w1 < widths.len());
        let l0 = *w_ptr.add(w0);
        let l1 = *w_ptr.add(w1);
        if ((l0 | l1) & 0x80) == 0 {
            debug_assert!(usize::from(l0) <= INLINE && usize::from(l1) <= INLINE);
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l0));
            std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l1));
            p_cur = p_cur.add(4);
            continue;
        }
        if l0 != LONG {
            debug_assert!(usize::from(l0) <= INLINE);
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
        debug_assert!(w < widths.len());
        let len = *w_ptr.add(w);
        if len == LONG {
            let wi = (p_cur.offset_from(p_base) as usize) >> 1;
            let cur_d = dst.offset_from(out_ptr) as usize;
            return ChunkHit::Long { wi, w, d: cur_d };
        }
        debug_assert!(usize::from(len) <= INLINE);
        std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
        dst = dst.add(usize::from(len));
    }
    ChunkHit::Done(dst.offset_from(out_ptr) as usize)
}

/// Branchless `16..=64` B + 64 B-stepped AVX2 `LONG`-word copy (Rank 4a / `#3734` `bl64` shape).
///
/// # Safety (B5)
/// - `dst..dst + len` is writable, `src..src + len` is readable, and the two ranges do not overlap.
/// - Caller has verified `avx2` is available on the running x86-64 CPU.
#[cfg(all(feature = "spell-inline-long", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_bl64(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 64 {
        if len >= 16 {
            // 61.3% of Wikidata LONG words fall in 16..=64 B.
            // Four overlapping 16 B loads issued before four stores: zero branches, zero STLF.
            // Proof of coverage: a = min(len - 16, 16) in [0, 16] satisfies a <= len - 16 and
            // 2*a + 32 >= len (for len <= 32: 2*len >= len; for 32 < len <= 64: 64 >= len),
            // so [0, a+16) and [len-16-a, len) meet/overlap and stay within [0, len).
            let a = (len - 16).min(16);
            let b = len - 16 - a;
            let c = len - 16;
            let v0 = _mm_loadu_si128(src as *const __m128i);
            let v1 = _mm_loadu_si128(src.add(a) as *const __m128i);
            let v2 = _mm_loadu_si128(src.add(b) as *const __m128i);
            let v3 = _mm_loadu_si128(src.add(c) as *const __m128i);
            _mm_storeu_si128(dst as *mut __m128i, v0);
            _mm_storeu_si128(dst.add(a) as *mut __m128i, v1);
            _mm_storeu_si128(dst.add(b) as *mut __m128i, v2);
            _mm_storeu_si128(dst.add(c) as *mut __m128i, v3);
        } else {
            copy_long_small_cold(dst, src, len);
        }
        return;
    }
    // len > 64: 64 B AVX2 loop + unconditional overlapping 64 B tail (loads before stores).
    let mut i = 0usize;
    while i + 64 <= len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
        i += 64;
    }
    let t0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
    let t1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, t0);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, t1);
}

#[cfg(all(feature = "spell-inline-long", target_arch = "x86_64"))]
#[cold]
#[inline(never)]
unsafe fn copy_long_small_cold(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

/// Portable non-AVX2 inline LONG copy (no PLT `memcpy` clobber on the `len >= 16` path).
///
/// # Safety (B5)
/// - `dst..dst + len` is writable, `src..src + len` is readable, and the two ranges do not overlap.
#[cfg(feature = "spell-inline-long")]
#[inline(always)]
unsafe fn copy_long_portable(dst: *mut u8, src: *const u8, len: usize) {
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
        std::ptr::copy_nonoverlapping(src, dst, len);
    }
}

/// Unified spill-minimal 2x in-loop `LONG` spelling body (Rank 4a: `P6`/`T5` + `bl64`).
/// Stops with `ChunkHit::Long` only when `end > end_max` or `end + (cnt - wi - 1) * INLINE > limit`,
/// preserving every caller's evacuation, clamping, RLE1 ceiling, and malformed-input path identically.
///
/// # Safety (B5)
/// - `start_wi <= cnt` and `page_bytes.len() == cnt * 2`.
/// - `out_ptr` points to a writable buffer of at least `limit` bytes, disjoint from `page_bytes`,
///   `slots`, `widths`, and `long`.
/// - `d + (cnt - start_wi) * INLINE <= limit`.
/// - `slots.len() == widths.len()`, every `u16` code `w` in `page_bytes` satisfies
///   `(w as usize) < widths.len()`, and every non-`LONG` entry `widths[w]` satisfies
///   `usize::from(widths[w]) <= INLINE` (hence `(len & 0x80) == 0`).
/// - If `AVX2` is `true`, the running x86-64 CPU supports `avx2`.
#[cfg(feature = "spell-inline-long")]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_inline_long_body<const AVX2: bool>(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    debug_assert!(start_wi <= cnt);
    debug_assert_eq!(page_bytes.len(), cnt * 2);
    debug_assert_eq!(slots.len(), widths.len());
    debug_assert!(d + (cnt - start_wi) * INLINE <= limit);
    let p_base = page_bytes.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let w_ptr = widths.as_ptr();
    let s_ptr = slots.as_ptr();
    let mut dst = out_ptr.add(d);

    // Fix hot-loop alignment to 64 B (per #3747 placement-sensitivity diagnosis) so surrounding
    // code layout changes cannot shift the loop header across DSB / 32 B fetch boundaries.
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        debug_assert!(w < widths.len());
        let len = *w_ptr.add(w);
        if len != LONG {
            debug_assert!(usize::from(len) <= INLINE);
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
            p_cur = p_cur.add(2);
            continue;
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        let value = long_word(&*s_ptr.add(w), long);
        let end = ld + value.len();
        if end > end_max || end + (cnt - wi - 1) * INLINE > limit {
            return ChunkHit::Long { wi, w, d: ld };
        }
        if AVX2 {
            #[cfg(target_arch = "x86_64")]
            copy_long_avx2_bl64(dst, value.as_ptr(), value.len());
        } else {
            copy_long_portable(dst, value.as_ptr(), value.len());
        }
        dst = out_ptr.add(end);
        p_cur = p_cur.add(2);
    }
    ChunkHit::Done(dst.offset_from(out_ptr) as usize)
}

/// Outlined AVX2 leaf for `spell-inline-long` (Rank 4a).
#[cfg(all(feature = "spell-inline-long", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_inline_long_avx2(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    spell_inline_long_body::<true>(
        page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
    )
}

/// Outlined portable leaf for `spell-inline-long` (Rank 4a fallback).
#[cfg(feature = "spell-inline-long")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_inline_long_portable(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    spell_inline_long_body::<false>(
        page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
    )
}

/// Rank 4b (`spell-literal-prefix`): 4-code SWAR all-literal fast-skip layered on `spell-inline-long`
/// (`copy_long_avx2_bl64` + 64 B loop alignment).
///
/// Loads 4 `u16` codes in one 64-bit GPR read (`q`). When all 4 codes are `< 256` (`(q & 0xFF00_...) == 0`,
/// ~45% of 4-code groups on Wikidata with mean streak 8.81 literals), packs all 4 literal bytes in
/// 3 ALU ops with a single 4-byte store and constant `p_cur += 8` (zero `widths[]` loads, zero `slots[]`
/// loads, zero XMM/YMM domain crossing, zero `vpmovmskb`/`tzcnt` serial address dependency chain).
/// Otherwise spells the low pair `(w0, w1)` directly from `q` using the 2x inline-LONG fast path.
///
/// # Safety (B5)
/// All preconditions of `spell_inline_long_body`, plus:
/// - `widths.len() >= 256` and for every `c in 0..256`, `widths[c] == 1 && slots[c][0] == c as u8`
///   (guaranteed by `begin_inline_reset` and preserved by `interval_rle::edited_length`).
/// - Caller has verified `avx2` is available on the running x86-64 CPU.
#[cfg(all(feature = "spell-literal-prefix", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_literal_prefix_avx2(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    debug_assert!(start_wi <= cnt);
    debug_assert_eq!(page_bytes.len(), cnt * 2);
    debug_assert_eq!(slots.len(), widths.len());
    debug_assert!(widths.len() >= 256);
    debug_assert!((0..256).all(|c| widths[c] == 1 && slots[c][0] == c as u8));
    debug_assert!(d + (cnt - start_wi) * INLINE <= limit);

    let p_base = page_bytes.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let w_ptr = widths.as_ptr();
    let s_ptr = slots.as_ptr();
    let mut dst = out_ptr.add(d);

    #[cfg(not(miri))]
    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

    while (p_end.offset_from(p_cur) as usize) >= 8 {
        // SAFETY: `p_end - p_cur >= 8`, so 4 `u16` codes are readable at `p_cur`, and remaining
        // codes `rem >= 4` guarantees `cur_d + 4 <= cur_d + 4 * INLINE <= limit`.
        let q = u64::from_le((p_cur as *const u64).read_unaligned());
        if (q & 0xFF00_FF00_FF00_FF00) == 0 {
            let a = q | (q >> 8);
            let packed = (a as u16 as u32) | (((a >> 32) as u16 as u32) << 16);
            (dst as *mut u32).write_unaligned(packed.to_le());
            dst = dst.add(4);
            p_cur = p_cur.add(8);
            continue;
        }
        // Spell the first pair `(w0, w1)` directly from `q` (zero reload from `p_cur`).
        let w0 = (q & 0xFFFF) as usize;
        let w1 = ((q >> 16) & 0xFFFF) as usize;
        debug_assert!(w0 < widths.len() && w1 < widths.len());
        let l0 = *w_ptr.add(w0);
        let l1 = *w_ptr.add(w1);
        if ((l0 | l1) & 0x80) == 0 {
            debug_assert!(usize::from(l0) <= INLINE && usize::from(l1) <= INLINE);
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l0));
            std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l1));
            p_cur = p_cur.add(4);
            continue;
        }
        let w = if l0 != LONG {
            debug_assert!(usize::from(l0) <= INLINE);
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(l0));
            p_cur = p_cur.add(2);
            w1
        } else {
            w0
        };
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        let value = long_word(&*s_ptr.add(w), long);
        let end = ld + value.len();
        if end > end_max || end + (cnt - wi - 1) * INLINE > limit {
            return ChunkHit::Long { wi, w, d: ld };
        }
        copy_long_avx2_bl64(dst, value.as_ptr(), value.len());
        dst = out_ptr.add(end);
        p_cur = p_cur.add(2);
    }

    // Tail (< 4 codes remaining): reuse the exact in-loop LONG 2x/1x body.
    let tail_wi = (p_cur.offset_from(p_base) as usize) >> 1;
    let tail_d = dst.offset_from(out_ptr) as usize;
    spell_inline_long_body::<true>(
        page_bytes, tail_wi, cnt, out_ptr, tail_d, slots, widths, long, end_max, limit,
    )
}

/// Outlined SSE2+AVX2 leaf for `spell-xmm8` (`C1_spell8_xmm`, merged into `spell-inline-long`
/// `P6`): compacts 8 consecutive `u16` codes via `_mm_packus_epi16` + `_mm_storel_epi64`,
/// skipping all-literal octets (`mask == 0`) and immediately handling the first non-literal
/// code (including `LONG` words via `copy_long_avx2_bl64` and exact `ChunkHit::Long` overflow).
///
/// # Safety (B5)
/// - Same preconditions as `spell_inline_long_body`, plus `widths.len() >= 256` with `0..256`
///   unedited 1-byte literals (`begin_inline_reset`).
/// - Caller has verified `avx2` (which implies SSE2) on the running x86-64 CPU.
/// - Inside the `p_end.offset_from(p_cur) >= 16` loop, at least 8 codes remain, so
///   `d + (cnt - wi) * INLINE <= limit` implies `dst + 8 <= out_ptr + limit` (at least 128 B
///   remain) before `_mm_storel_epi64`; after advancing `k in 0..8` literals (1 B each),
///   `cnt - (wi + k) >= 1`, so the 16-byte non-`LONG` overstore and `LONG` bounds check remain
///   strictly in-bounds identically to `spell_inline_long_body`.
#[cfg(all(
    feature = "spell-inline-long",
    feature = "spell-xmm8",
    target_arch = "x86_64",
    not(miri)
))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_inline_long_xmm8_avx2(
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    use std::arch::x86_64::*;
    debug_assert!(start_wi <= cnt);
    debug_assert_eq!(page_bytes.len(), cnt * 2);
    debug_assert_eq!(slots.len(), widths.len());
    debug_assert!(widths.len() >= 256);
    debug_assert!(d + (cnt - start_wi) * INLINE <= limit);
    let p_base = page_bytes.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let w_ptr = widths.as_ptr();
    let s_ptr = slots.as_ptr();
    let mut dst = out_ptr.add(d);
    let hi_mask = _mm_set1_epi16(0xFF00u16 as i16);
    let lo_mask = _mm_set1_epi16(0x00FF);
    let zero = _mm_setzero_si128();

    core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

    while (p_end.offset_from(p_cur) as usize) >= 16 {
        let v = _mm_loadu_si128(p_cur as *const __m128i);
        let is_lit = _mm_cmpeq_epi16(_mm_and_si128(v, hi_mask), zero);
        let mask = (!_mm_movemask_epi8(is_lit)) & 0xFFFF;
        let packed = _mm_packus_epi16(_mm_and_si128(v, lo_mask), zero);
        _mm_storel_epi64(dst as *mut __m128i, packed);
        if mask == 0 {
            dst = dst.add(8);
            p_cur = p_cur.add(16);
            continue;
        }
        let k = (mask.trailing_zeros() >> 1) as usize;
        dst = dst.add(k);
        p_cur = p_cur.add(k * 2);
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        debug_assert!(w < widths.len());
        let len = *w_ptr.add(w);
        if len != LONG {
            debug_assert!(usize::from(len) <= INLINE);
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
            p_cur = p_cur.add(2);
            continue;
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        let value = long_word(&*s_ptr.add(w), long);
        let end = ld + value.len();
        if end > end_max || end + (cnt - wi - 1) * INLINE > limit {
            return ChunkHit::Long { wi, w, d: ld };
        }
        copy_long_avx2_bl64(dst, value.as_ptr(), value.len());
        dst = out_ptr.add(end);
        p_cur = p_cur.add(2);
    }
    let tail_wi = (p_cur.offset_from(p_base) as usize) >> 1;
    let tail_d = dst.offset_from(out_ptr) as usize;
    spell_inline_long_body::<true>(
        page_bytes, tail_wi, cnt, out_ptr, tail_d, slots, widths, long, end_max, limit,
    )
}

/// Runtime-dispatched spelling leaf for `spell-inline-long` / `spell-literal-prefix` / `spell-xmm8`.
///
/// # Safety (B5)
/// Same preconditions as `spell_inline_long_body` (plus `widths.len() >= 256` literal table when
/// `spell-literal-prefix` or `spell-xmm8` is enabled; falls back to `spell_inline_long_avx2` if
/// `widths.len() < 256`).
#[cfg(feature = "spell-inline-long")]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn spell_codes_fast(
    avx2: bool,
    page_bytes: &[u8],
    start_wi: usize,
    cnt: usize,
    out_ptr: *mut u8,
    d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    end_max: usize,
    limit: usize,
) -> ChunkHit {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        #[cfg(all(feature = "spell-xmm8", not(miri)))]
        if widths.len() >= 256 {
            return spell_inline_long_xmm8_avx2(
                page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
            );
        }
        #[cfg(feature = "spell-literal-prefix")]
        if widths.len() >= 256 {
            return spell_literal_prefix_avx2(
                page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
            );
        }
        return spell_inline_long_avx2(
            page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
        );
    }
    let _ = avx2;
    spell_inline_long_portable(
        page_bytes, start_wi, cnt, out_ptr, d, slots, widths, long, end_max, limit,
    )
}

/// Safe entry point for `Program::spell` (`program.rs` keeps `#![forbid(unsafe_code)]`) when
/// `spell-inline-long` is active.
///
/// Precondition upheld by `Program::capture`: every `u16` code in `page` came from `o.edges`
/// (`< widths.len()`) and every non-`LONG` width satisfies `widths[w] <= INLINE` (with `0..256`
/// unedited 1-byte literals).
#[cfg(feature = "spell-inline-long")]
#[inline]
pub(super) fn spell_program_page(
    page: &[u8],
    dst: &mut [u8],
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    avx2: bool,
) -> Option<usize> {
    if page.len() % 2 != 0 || slots.len() != widths.len() {
        return None;
    }
    let cnt = page.len() / 2;
    let mut d = 0usize;
    let mut wi = 0usize;
    let dst_len = dst.len();
    if cnt * INLINE <= dst_len {
        while wi < cnt {
            // SAFETY: `d + (cnt - wi) * INLINE <= dst_len == dst.len()`, `page` and `dst` are
            // disjoint borrows, `slots.len() == widths.len()`, and `Program::capture` verified
            // every code in `page` is `< widths.len()` with non-LONG widths `<= INLINE`.
            let hit = unsafe {
                spell_codes_fast(
                    avx2,
                    page,
                    wi,
                    cnt,
                    dst.as_mut_ptr(),
                    d,
                    slots,
                    widths,
                    long,
                    dst_len,
                    dst_len,
                )
            };
            match hit {
                ChunkHit::Done(new_d) => return Some(new_d),
                ChunkHit::Long { wi: lwi, w, d: ld } => {
                    let bytes = long_word(&slots[w], long);
                    dst.get_mut(ld..ld + bytes.len())?.copy_from_slice(bytes);
                    d = ld + bytes.len();
                    wi = lwi + 1;
                    if d + (cnt - wi) * INLINE > dst_len {
                        break;
                    }
                }
            }
        }
    }
    for pair in page[wi * 2..].chunks_exact(2) {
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

impl Arena {
    /// Walk the block through the out-tail tour into `out`; `false` if it does not apply (the
    /// caller then walks it the stock way, rewriting `out`).
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        eligible && self.try_walk_direct(links, root, bits, slots, widths, long, size, out)
    }

    /// Combined walk + local 8 KiB RLE1 expansion + CRC-32 computation.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_settle(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
    ) -> SettleOutcome {
        if !eligible {
            kernel_hit!(WalkSettleIneligible);
            return SettleOutcome::NotApplied;
        }
        kernel_hit!(WalkSettle);
        self.try_walk_direct_settle::<true>(
            links, root, bits, slots, widths, long, size, out, rle_runs, k,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn phase1_setup(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> Option<Phase1Setup> {
        let m = links.len();
        if !(N..=900_000).contains(&m)
            || root as usize >= m
            || !(1..=20).contains(&bits)
            || slots.len() != widths.len()
        {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return None;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return None;
        }
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        self.chase_pages(links, root, bits, stop, max_pages, &mut Back { out, n })
    }

    /// Safe single-pass in-place u32 down-only lit-lit contraction (Lever 1 Arm L1-A).
    /// Runs after the `N` anchor sentinels (`stop >= 256`) are installed in `links`, so
    /// `cx < 256 && cy < 256` automatically protects all `N` anchors and prevents double-merging
    /// with zero bitmaps, zero extra passes, and zero new `unsafe`.
    #[cfg(feature = "c4-l1a")]
    #[inline(never)]
    fn contract_down_lit_const<const BITS: u32>(
        links: &mut [u32],
        stop: u32,
        slots: &mut Vec<[u8; INLINE]>,
        widths: &mut Vec<u8>,
        map: &mut Vec<u16>,
        used: &mut Vec<u16>,
    ) -> usize {
        let m = links.len();
        if widths.len() < 256 || widths.len() >= stop as usize || m <= 1 {
            return 0;
        }
        if map.len() != 65_536 {
            map.resize(65_536, 0);
        }
        used.clear();
        let mask = (1u32 << BITS) - 1;
        let stop_u = stop as usize;
        let mut removed = 0usize;
        for x in 1..m {
            let e = links[x];
            let y = (e & mask) as usize;
            if y < x {
                let cx = e >> BITS;
                if cx < 256 {
                    let ey = links[y];
                    let cy = ey >> BITS;
                    if cy < 256 {
                        let key = ((cx as usize) << 8) | (cy as usize);
                        let mut code = map[key];
                        if code == 0 {
                            let next_code = widths.len();
                            if next_code >= stop_u {
                                continue;
                            }
                            code = next_code as u16;
                            let mut slot = [0u8; INLINE];
                            slot[0] = cx as u8;
                            slot[1] = cy as u8;
                            slots.push(slot);
                            widths.push(2);
                            map[key] = code;
                            used.push(key as u16);
                        }
                        links[x] = (u32::from(code) << BITS) | (ey & mask);
                        removed += 1;
                    }
                }
            }
        }
        for &k in used.iter() {
            map[usize::from(k)] = 0;
        }
        used.clear();
        removed
    }

    #[cfg(feature = "c4-l1a")]
    #[inline(never)]
    fn contract_down_lit_var(
        links: &mut [u32],
        bits: u32,
        stop: u32,
        slots: &mut Vec<[u8; INLINE]>,
        widths: &mut Vec<u8>,
        map: &mut Vec<u16>,
        used: &mut Vec<u16>,
    ) -> usize {
        match bits {
            17 => Self::contract_down_lit_const::<17>(links, stop, slots, widths, map, used),
            18 => Self::contract_down_lit_const::<18>(links, stop, slots, widths, map, used),
            _ => 0,
        }
    }

    /// Phase 1: chase the `N` anchored segments of `links` and write their codes as pages of
    /// `out`, indexed backwards from `n`. `links` is restored before returning.
    ///
    /// Shared by the shipped walk (`phase1_setup`) and a deferred `Program`
    /// (`program::Program::record`), which supplies its own page tape.
    #[allow(clippy::too_many_arguments)]
    fn chase_pages<T: Tape>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        out: &mut T,
    ) -> Option<Phase1Setup> {
        self.chase_pages_inner(
            links,
            root,
            bits,
            stop,
            max_pages,
            out,
            #[cfg(feature = "c4-l1a")]
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn chase_pages_inner<T: Tape>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        out: &mut T,
        #[cfg(feature = "c4-l1a")]
        contract: Option<(
            &mut Vec<[u8; INLINE]>,
            &mut Vec<u8>,
            &mut Vec<u16>,
            &mut Vec<u16>,
        )>,
    ) -> Option<Phase1Setup> {
        let m = links.len();
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        #[cfg(feature = "c4-l1a")]
        let expected_taken = if let Some((slots, widths, map, used)) = contract {
            let rem = Self::contract_down_lit_var(links, bits, stop, slots, widths, map, used);
            m - rem
        } else {
            m
        };
        #[cfg(not(feature = "c4-l1a"))]
        let expected_taken = m;
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        // SAFETY: `Kernel::finish` wired all `m` entries of `links` with target ranks in
        // `0..m` from `OutQ16`, and the `N` anchor sentinels placed above have target `a < m`.
        // Thus every `(e & mask) < m` in `links` and `initial`. A deferred program's dictionary
        // edits (`interval_rle::edited_length`) change only the code half `e >> bits` of a link,
        // never `e & mask`, so the same holds there; every caller has checked `1 <= bits <= 20`
        // and `m <= 1 << bits`. Contraction (under `c4-l1a`) only copies an existing valid target
        // `(ey & mask) < m` from `links[y]`.
        let phase1 = unsafe {
            #[cfg(feature = "chase-wide-const-bits")]
            {
                match bits {
                    17 => self.run_out_u16_const_bits::<17, CONST_LANES, T>(
                        links,
                        &initial,
                        root,
                        stop,
                        expected_taken,
                        max_pages,
                        out,
                        &mut seg_head,
                        &mut seg_tail,
                        &mut seg_tail_len,
                    ),
                    18 => self.run_out_u16_const_bits::<18, CONST_LANES, T>(
                        links,
                        &initial,
                        root,
                        stop,
                        expected_taken,
                        max_pages,
                        out,
                        &mut seg_head,
                        &mut seg_tail,
                        &mut seg_tail_len,
                    ),
                    _ => self.run_out_u16_v2_fast(
                        links,
                        &initial,
                        root,
                        bits,
                        stop,
                        expected_taken,
                        max_pages,
                        out,
                        &mut seg_head,
                        &mut seg_tail,
                        &mut seg_tail_len,
                    ),
                }
            }
            #[cfg(not(feature = "chase-wide-const-bits"))]
            {
                self.run_out_u16_v2_fast(
                    links,
                    &initial,
                    root,
                    bits,
                    stop,
                    expected_taken,
                    max_pages,
                    out,
                    &mut seg_head,
                    &mut seg_tail,
                    &mut seg_tail_len,
                )
            }
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let (path, num_pages) = phase1?;
        Some((path, num_pages, seg_head, seg_tail, seg_tail_len))
    }

    /// Mode 1: Direct zero-copy hoisted spelling + packed-`u16` evacuation (no local RLE1).
    #[allow(clippy::too_many_arguments)]
    fn try_walk_direct(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        else {
            return false;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        self.spell_direct_no_settle(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        )
    }

    /// Modes 2 & 3: Direct zero-copy hoisted spelling + packed-`u16` evac + local 8 KiB settlement.
    #[allow(clippy::too_many_arguments)]
    fn try_walk_direct_settle<const FUSED: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
    ) -> SettleOutcome {
        let Some((path, num_pages, seg_head, seg_tail, seg_tail_len)) =
            self.phase1_setup(links, root, bits, slots, widths, n, out)
        else {
            return SettleOutcome::NotApplied;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        let mut st = PageSettlement::<FUSED>::new(k, rle_runs);
        match self.spell_direct_settle(
            &mut st,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        ) {
            Some(crc) => SettleOutcome::Finished(crc),
            None => SettleOutcome::RetryFromRuns,
        }
    }

    /// Packed-`u16` zero-widen evacuation into dead `links` (half the bytes of `u32` evac,
    /// bulk page `copy_from_slice`, zero scalar widening). Returns evacuated code count.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_to_edges_u16(
        &self,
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
        self.evacuate_to_edges_u16_with::<PAGE_CODES>(
            cur_rem_bytes,
            path,
            cur_idx,
            next_in_cur,
            seg_head,
            seg_tail,
            seg_tail_len,
            n,
            out,
            edges_buf,
        )
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_to_edges_u16_with<const CODES: usize>(
        &self,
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
        let page_bytes = CODES * 2;
        let dst = edges_as_bytes_mut(edges_buf);
        let mut bpos = cur_rem_bytes.len();
        dst[..bpos].copy_from_slice(cur_rem_bytes);
        let mut p = next_in_cur;
        let cur_seg = path[cur_idx];
        while p != NONE_PAGE {
            let cnt = if p == seg_tail[cur_seg] {
                usize::from(seg_tail_len[cur_seg])
            } else {
                CODES
            };
            let base = page_start(n, p, page_bytes);
            let bytes = cnt * 2;
            dst[bpos..bpos + bytes].copy_from_slice(&out[base..base + bytes]);
            bpos += bytes;
            p = self.next_page[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            while q != NONE_PAGE {
                let cnt = if q == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    CODES
                };
                let base = page_start(n, q, page_bytes);
                let bytes = cnt * 2;
                dst[bpos..bpos + bytes].copy_from_slice(&out[base..base + bytes]);
                bpos += bytes;
                q = self.next_page[usize::from(q)];
            }
        }
        bpos / 2
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_direct_no_settle(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> bool {
        #[cfg(feature = "spell-inline-long")]
        let avx2 = Kernels::detect().avx2;
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = self.evacuate_to_edges_u16(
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
                    return spell_evac_u16_no_settle(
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
                        // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, `head` and
                        // `tail` are disjoint, and every code in `page_bytes` is `< widths.len()`.
                        unsafe {
                            #[cfg(feature = "spell-inline-long")]
                            {
                                spell_codes_fast(
                                    avx2,
                                    page_bytes,
                                    wi,
                                    cnt,
                                    head.as_mut_ptr(),
                                    d,
                                    slots,
                                    widths,
                                    long,
                                    n,
                                    safe_top,
                                )
                            }
                            #[cfg(not(feature = "spell-inline-long"))]
                            {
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
                                return finish(n, n, out);
                            }
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = self.evacuate_to_edges_u16(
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
                                return spell_evac_u16_no_settle(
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
        finish(d, n, out)
    }

    /// Whether a block with `m` retained codes and exact post-RLE1 length `end` can run the
    /// direct 512-code out-tail tour inside its claimed `dst` slice (zero `Frames` / `st.pending`).
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[inline]
    pub(in crate::open) fn can_direct_into(m: usize, end: usize) -> bool {
        let pages = m / DIRECT_CODES + N + 2;
        #[cfg(any(feature = "c4-l3b", feature = "c4-l3c"))]
        {
            let _ = end;
            pages < usize::from(NONE_PAGE)
        }
        #[cfg(not(any(feature = "c4-l3b", feature = "c4-l3c")))]
        {
            pages < usize::from(NONE_PAGE) && pages.saturating_mul(DIRECT_PAGE_BYTES) <= end
        }
    }

    /// Shelf-pooled L2-hot direct chase (`c4-l3c`): writes codes into a pooled reusable `tape`
    /// so `links` (`self.open.edges`) can be returned to `shelf.links` BEFORE spelling `dst`,
    /// eliminating both `dst`-tail double-touching and evacuation.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64", feature = "c4-l3c"))]
    #[inline(never)]
    pub(in crate::open) fn chase_direct_tape(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        tape: &mut Vec<u8>,
    ) -> Option<(Phase1Setup, usize)> {
        let m = links.len();
        let max_pages = m / DIRECT_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) {
            return None;
        }
        let tape_bytes = max_pages.checked_mul(DIRECT_PAGE_BYTES)?;
        if tape.len() < tape_bytes {
            tape.resize(tape_bytes, 0);
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        let setup = self.chase_pages(
            links,
            root,
            bits,
            stop,
            max_pages,
            &mut BackDirect {
                out: tape,
                n: tape_bytes,
            },
        )?;
        Some((setup, tape_bytes))
    }

    /// Spell a pooled direct tape into `dst` (chunked by `U16_PAGE_BYTES` = 256 codes so
    /// `spell_program_page` stays on the AVX2 inline-LONG fast path until the final 4 KiB).
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64", feature = "c4-l3c"))]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn spell_direct_tape(
        &self,
        setup: &Phase1Setup,
        tape_bytes: usize,
        tape: &[u8],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        dst: &mut [u8],
        k: crate::Kernels,
    ) -> Option<u32> {
        if slots.len() != widths.len() {
            return None;
        }
        let (path, _, seg_head, seg_tail, seg_tail_len) = setup;
        const CRC_TILE: usize = 16 << 10;
        let end = dst.len();
        let mut d = 0usize;
        let mut at = 0usize;
        let mut sum = !0u32;
        for &seg in path {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    DIRECT_CODES
                };
                let base = page_start(tape_bytes, p, DIRECT_PAGE_BYTES);
                for raw in tape[base..base + cnt * 2].chunks(U16_PAGE_BYTES) {
                    #[cfg(feature = "spell-inline-long")]
                    {
                        d += spell_program_page(raw, dst.get_mut(d..)?, slots, widths, long, k.avx2)?;
                    }
                    #[cfg(not(feature = "spell-inline-long"))]
                    {
                        for pair in raw.chunks_exact(2) {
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
                    }
                }
                if d - at >= CRC_TILE {
                    sum = crate::crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                p = self.next_page[usize::from(p)];
            }
        }
        if d != end {
            return None;
        }
        sum = crate::crc::update_with(sum, &dst[at..d], k);
        Some(!sum)
    }

    /// Direct-claim out-tail tour into an already-claimed `dst` slice (length `end` from
    /// `Program::edit`), using 512-code (1 KiB) pages and folding CRC over L1d-resident 16 KiB
    /// tiles on the same core.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[cfg_attr(feature = "c4-l3c", allow(dead_code))]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn try_direct_crc(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &mut Vec<[u8; INLINE]>,
        widths: &mut Vec<u8>,
        long: &[u8],
        dst: &mut [u8],
        k: crate::Kernels,
    ) -> Option<u32> {
        let end = dst.len();
        let m = links.len();
        let max_pages = m / DIRECT_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        #[cfg(feature = "c4-l3b")]
        {
            if max_pages >= usize::from(NONE_PAGE) || slots.len() != widths.len() {
                return None;
            }
            let tape_bytes = max_pages.checked_mul(DIRECT_PAGE_BYTES)?;
            let mut tape = std::mem::take(&mut self.direct_tape);
            if tape.len() < tape_bytes {
                tape.resize(tape_bytes, 0);
            }
            #[cfg(feature = "c4-l1a")]
            let chased = {
                let mut map = std::mem::take(&mut self.digram_map);
                let mut used = std::mem::take(&mut self.digram_used);
                let res = self.chase_pages_inner(
                    links,
                    root,
                    bits,
                    stop,
                    max_pages,
                    &mut BackDirect {
                        out: &mut tape,
                        n: tape_bytes,
                    },
                    Some((slots, widths, &mut map, &mut used)),
                );
                self.digram_map = map;
                self.digram_used = used;
                res
            };
            #[cfg(not(feature = "c4-l1a"))]
            let chased = self.chase_pages(
                links,
                root,
                bits,
                stop,
                max_pages,
                &mut BackDirect {
                    out: &mut tape,
                    n: tape_bytes,
                },
            );
            let Some((path, _num_pages, seg_head, seg_tail, seg_tail_len)) = chased else {
                self.direct_tape = tape;
                return None;
            };
            const CRC_TILE: usize = 16 << 10;
            let mut d = 0usize;
            let mut at = 0usize;
            let mut sum = !0u32;
            let mut ok = true;
            'segments: for &seg in &path {
                let mut p = seg_head[seg];
                while p != NONE_PAGE {
                    let cnt = if p == seg_tail[seg] {
                        usize::from(seg_tail_len[seg])
                    } else {
                        DIRECT_CODES
                    };
                    let base = page_start(tape_bytes, p, DIRECT_PAGE_BYTES);
                    let page_bytes = &tape[base..base + cnt * 2];
                    let Some(dst_tail) = dst.get_mut(d..) else {
                        ok = false;
                        break 'segments;
                    };
                    #[cfg(feature = "spell-inline-long")]
                    let wrote = spell_program_page(page_bytes, dst_tail, slots, widths, long, k.avx2);
                    #[cfg(not(feature = "spell-inline-long"))]
                    let wrote: Option<usize> = {
                        let mut ld = 0usize;
                        for pair in page_bytes.chunks_exact(2) {
                            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                            let len = widths[w];
                            let bytes = if len == LONG {
                                long_word(&slots[w], long)
                            } else {
                                &slots[w][..usize::from(len)]
                            };
                            let Some(out_s) = dst_tail.get_mut(ld..ld + bytes.len()) else {
                                ok = false;
                                break 'segments;
                            };
                            out_s.copy_from_slice(bytes);
                            ld += bytes.len();
                        }
                        Some(ld)
                    };
                    let Some(wrote) = wrote else {
                        ok = false;
                        break 'segments;
                    };
                    d += wrote;
                    if d - at >= CRC_TILE {
                        sum = crate::crc::update_with(sum, &dst[at..d], k);
                        at = d;
                    }
                    p = self.next_page[usize::from(p)];
                }
            }
            self.direct_tape = tape;
            if !ok || d != end {
                return None;
            }
            sum = crate::crc::update_with(sum, &dst[at..d], k);
            return Some(!sum);
        }
        #[cfg(not(feature = "c4-l3b"))]
        {
            if max_pages >= usize::from(NONE_PAGE)
                || max_pages.checked_mul(DIRECT_PAGE_BYTES)? > end
                || slots.len() != widths.len()
            {
                return None;
            }
            #[cfg(feature = "c4-l1a")]
            let (path, num_pages, seg_head, seg_tail, seg_tail_len) = {
                let mut map = std::mem::take(&mut self.digram_map);
                let mut used = std::mem::take(&mut self.digram_used);
                let res = self.chase_pages_inner(
                    links,
                    root,
                    bits,
                    stop,
                    max_pages,
                    &mut BackDirect { out: dst, n: end },
                    Some((slots, widths, &mut map, &mut used)),
                );
                self.digram_map = map;
                self.digram_used = used;
                res?
            };
            #[cfg(not(feature = "c4-l1a"))]
            let (path, num_pages, seg_head, seg_tail, seg_tail_len) = self.chase_pages(
                links,
                root,
                bits,
                stop,
                max_pages,
                &mut BackDirect { out: dst, n: end },
            )?;
            let safe_top = end.checked_sub(num_pages * DIRECT_PAGE_BYTES)?;
            self.spell_direct_crc(
                &path,
                &seg_head,
                &seg_tail,
                &seg_tail_len,
                safe_top,
                slots,
                widths,
                long,
                dst,
                links,
                k,
            )
        }
    }

    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[cfg_attr(any(feature = "c4-l3b", feature = "c4-l3c"), allow(dead_code))]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_direct_crc(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        dst: &mut [u8],
        links: &mut [u32],
        k: crate::Kernels,
    ) -> Option<u32> {
        const CRC_TILE: usize = 16 << 10;
        let end = dst.len();
        let mut d = 0usize;
        let mut at = 0usize;
        let mut sum = !0u32;

        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    DIRECT_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(end, p, DIRECT_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = self.evacuate_to_edges_u16_with::<DIRECT_CODES>(
                        &dst[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        end,
                        dst,
                        links,
                    );
                    return spell_evac_u16_crc(
                        &edges_as_bytes_mut(links)[..evac_codes * 2],
                        d,
                        at,
                        sum,
                        slots,
                        widths,
                        long,
                        dst,
                        k,
                    );
                }
                let mut wi = 0usize;
                while wi < cnt {
                    let hit = {
                        let (head, tail) = dst.split_at_mut(safe_top);
                        let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                        // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, `head` and
                        // `tail` are disjoint, `slots.len() == widths.len()`, and `Program::edit`
                        // verified every code in `links` is `< widths.len()` with non-LONG widths
                        // `<= INLINE` (and `0..256` unedited 1-byte literals).
                        unsafe {
                            #[cfg(feature = "spell-inline-long")]
                            {
                                spell_codes_fast(
                                    k.avx2,
                                    page_bytes,
                                    wi,
                                    cnt,
                                    head.as_mut_ptr(),
                                    d,
                                    slots,
                                    widths,
                                    long,
                                    end,
                                    safe_top,
                                )
                            }
                            #[cfg(not(feature = "spell-inline-long"))]
                            {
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
                        }
                    };
                    match hit {
                        ChunkHit::Done(new_d) => {
                            d = new_d;
                            break;
                        }
                        ChunkHit::Long { wi: lwi, w, d: ld } => {
                            let value = long_word(&slots[w], long);
                            let next_d = ld.checked_add(value.len())?;
                            if next_d > end {
                                return None;
                            }
                            if next_d + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = self.evacuate_to_edges_u16_with::<DIRECT_CODES>(
                                    &dst[base + (lwi + 1) * 2..base + cnt * 2],
                                    path,
                                    idx,
                                    next_p,
                                    seg_head,
                                    seg_tail,
                                    seg_tail_len,
                                    end,
                                    dst,
                                    links,
                                );
                                copy_long_slice(&mut dst[ld..next_d], value);
                                return spell_evac_u16_crc(
                                    &edges_as_bytes_mut(links)[..evac_codes * 2],
                                    next_d,
                                    at,
                                    sum,
                                    slots,
                                    widths,
                                    long,
                                    dst,
                                    k,
                                );
                            }
                            copy_long_slice(&mut dst[ld..next_d], value);
                            d = next_d;
                            wi = lwi + 1;
                        }
                    }
                }
                if d - at >= CRC_TILE {
                    sum = crate::crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                p = next_p;
            }
        }
        sum = crate::crc::update_with(sum, &dst[at..d], k);
        (d == end).then_some(!sum)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_direct_settle<const FUSED: bool>(
        &self,
        st: &mut PageSettlement<'_, FUSED>,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> Option<u32> {
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES);
                if d + cnt * INLINE > safe_top {
                    let evac_codes = self.evacuate_to_edges_u16(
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
                    return spell_evac_u16_settle(
                        st,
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
                        // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, `head` and
                        // `tail` are disjoint, and every code in `page_bytes` is `< widths.len()`.
                        unsafe {
                            #[cfg(feature = "spell-inline-long")]
                            {
                                spell_codes_fast(
                                    st.k.avx2,
                                    page_bytes,
                                    wi,
                                    cnt,
                                    head.as_mut_ptr(),
                                    d,
                                    slots,
                                    widths,
                                    long,
                                    st.ceiling(n),
                                    safe_top,
                                )
                            }
                            #[cfg(not(feature = "spell-inline-long"))]
                            {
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
                            let ceiling = st.ceiling(n);
                            if end > ceiling {
                                return None;
                            }
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = self.evacuate_to_edges_u16(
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
                                if out.len() < end + INLINE {
                                    let need = end + INLINE - out.len();
                                    out.reserve_exact(need);
                                    out.resize(end + INLINE, 0);
                                }
                                copy_long_slice(&mut out[ld..end], value);
                                return spell_evac_u16_settle(
                                    st,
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
                if !st.page(out, &mut d, Some(safe_top), n) {
                    return None;
                }
                p = next_p;
            }
        }
        st.complete(out, d, n)
    }

    /// Phase-1 8-lane chase with verified link bounds (`(e & mask) < m`) and direct 64B
    /// quantum writes (`write_u16_quantum32_fast`).
    ///
    /// # Safety (B5)
    /// Every entry `e` in `links` and `initial` must satisfy `((e & ((1 << bits) - 1)) as usize) < links.len()`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_out_u16_v2_fast<T: Tape>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        expected_taken: usize,
        max_pages: usize,
        out: &mut T,
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
        debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));
        let links_ptr = links.as_ptr();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

        while complete < N {
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let idx = (x & mask) as usize;
                    debug_assert!(idx < m);
                    state[lane] = *links_ptr.add(idx);
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > expected_taken || len == 0 {
                    return None;
                }
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == T::CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let to = out.codes(tpage, tlen, len);
                if len == QUANTUM {
                    write_u16_quantum32_fast(to.try_into().unwrap(), &batch[lane]);
                } else {
                    write_u16_slice_le(to, &batch[lane][..len]);
                }
                seg_tail_len[part] = (tlen + len) as u16;

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        if taken != expected_taken {
            return None;
        }
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }

    /// Rank 7b (`chase-wide-const-bits`): `const BITS`-specialized (`17`/`18`, 99.6% of Open
    /// Wikidata blocks) `L`-lane scalar chase (`L = 12`, dividing `N = 96` evenly).
    ///
    /// Specializing `BITS` at compile time turns `shr reg, cl` (3 uops on Skylake + 2 GPRs for
    /// `bits`/`cl`) and `and reg, mask` (1 GPR for `mask`) into 1-uop immediate shifts/masks,
    /// freeing 3 GPRs (+ unused `r12` = 4 GPRs) to hold 12 scalar lane states in registers
    /// (saturating all 12 Skylake/Comet Lake Line Fill Buffers) without `vpgatherdd` micro-ops.
    ///
    /// # Safety (B5)
    /// Same preconditions as `run_out_u16_v2_fast`: every entry `e` in `links` and `initial` must
    /// satisfy `((e & ((1 << BITS) - 1)) as usize) < links.len()`, and `L <= N`.
    #[cfg(feature = "chase-wide-const-bits")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_out_u16_const_bits<const BITS: u32, const L: usize, T: Tape>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        stop: u32,
        expected_taken: usize,
        max_pages: usize,
        out: &mut T,
        seg_head: &mut [u16; N],
        seg_tail: &mut [u16; N],
        seg_tail_len: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        const { assert!(L > 0 && L <= N) };
        let mask: u32 = (1u32 << BITS) - 1;
        let m = links.len();
        debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
        debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));
        let links_ptr = links.as_ptr();
        let mut follower = [N; N];
        let mut owner: [usize; L] = std::array::from_fn(|k| k);
        let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; L];
        let mut next = L;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

        #[cfg(feature = "c4-l2drain")]
        {
            while next < N {
                #[cfg(all(target_arch = "x86_64", not(miri)))]
                core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

                #[allow(clippy::needless_range_loop)]
                for step in 0..QUANTUM {
                    for lane in 0..L {
                        let x = state[lane];
                        batch[lane][step] = (x >> BITS) as u16;
                        let idx = (x & mask) as usize;
                        debug_assert!(idx < m);
                        state[lane] = *links_ptr.add(idx);
                    }
                }
                for lane in 0..L {
                    let part = owner[lane];
                    let done = (state[lane] >> BITS) == stop;
                    let len = if done {
                        batch[lane]
                            .iter()
                            .position(|&x| x == stop as u16)
                            .unwrap_or(QUANTUM)
                    } else {
                        QUANTUM
                    };
                    taken += len;
                    if taken > expected_taken || len == 0 {
                        return None;
                    }
                    let mut tpage = seg_tail[part];
                    let mut tlen = usize::from(seg_tail_len[part]);
                    if tpage == NONE_PAGE || tlen == T::CODES {
                        if num_pages >= max_pages {
                            return None;
                        }
                        let p = num_pages as u16;
                        num_pages += 1;
                        self.next_page.push(NONE_PAGE);
                        if tpage == NONE_PAGE {
                            seg_head[part] = p;
                        } else {
                            self.next_page[usize::from(tpage)] = p;
                        }
                        seg_tail[part] = p;
                        tpage = p;
                        tlen = 0;
                    }
                    let to = out.codes(tpage, tlen, len);
                    if len == QUANTUM {
                        write_u16_quantum32_fast(to.try_into().unwrap(), &batch[lane]);
                    } else {
                        write_u16_slice_le(to, &batch[lane][..len]);
                    }
                    seg_tail_len[part] = (tlen + len) as u16;

                    if done {
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * N).div_ceil(m);
                        if id >= N || id * m / N != offset {
                            return None;
                        }
                        follower[part] = id;
                        complete += 1;
                        if next < N {
                            owner[lane] = next;
                            state[lane] = initial[next];
                            next += 1;
                        } else {
                            owner[lane] = N;
                        }
                    }
                }
            }
            // Compact active lanes into 0..live and drain with safe slice indexing.
            let mut live = 0usize;
            for lane in 0..L {
                if owner[lane] != N {
                    owner[live] = owner[lane];
                    state[live] = state[lane];
                    live += 1;
                }
            }
            while live > 0 {
                #[allow(clippy::needless_range_loop)]
                match live {
                    1 => {
                        let mut x = state[0];
                        for step in 0..QUANTUM {
                            batch[0][step] = (x >> BITS) as u16;
                            x = links[(x & mask) as usize];
                        }
                        state[0] = x;
                    }
                    2..=4 => {
                        for step in 0..QUANTUM {
                            for lane in 0..4 {
                                let x = state[lane];
                                batch[lane][step] = (x >> BITS) as u16;
                                state[lane] = links[(x & mask) as usize];
                            }
                        }
                    }
                    5..=8 => {
                        for step in 0..QUANTUM {
                            for lane in 0..8 {
                                let x = state[lane];
                                batch[lane][step] = (x >> BITS) as u16;
                                state[lane] = links[(x & mask) as usize];
                            }
                        }
                    }
                    _ => {
                        for step in 0..QUANTUM {
                            for lane in 0..L {
                                let x = state[lane];
                                batch[lane][step] = (x >> BITS) as u16;
                                state[lane] = links[(x & mask) as usize];
                            }
                        }
                    }
                }
                for lane in (0..live).rev() {
                    let part = owner[lane];
                    let done = (state[lane] >> BITS) == stop;
                    let len = if done {
                        batch[lane]
                            .iter()
                            .position(|&x| x == stop as u16)
                            .unwrap_or(QUANTUM)
                    } else {
                        QUANTUM
                    };
                    taken += len;
                    if taken > expected_taken || len == 0 {
                        return None;
                    }
                    let mut tpage = seg_tail[part];
                    let mut tlen = usize::from(seg_tail_len[part]);
                    if tpage == NONE_PAGE || tlen == T::CODES {
                        if num_pages >= max_pages {
                            return None;
                        }
                        let p = num_pages as u16;
                        num_pages += 1;
                        self.next_page.push(NONE_PAGE);
                        if tpage == NONE_PAGE {
                            seg_head[part] = p;
                        } else {
                            self.next_page[usize::from(tpage)] = p;
                        }
                        seg_tail[part] = p;
                        tpage = p;
                        tlen = 0;
                    }
                    let to = out.codes(tpage, tlen, len);
                    if len == QUANTUM {
                        write_u16_quantum32_fast(to.try_into().unwrap(), &batch[lane]);
                    } else {
                        write_u16_slice_le(to, &batch[lane][..len]);
                    }
                    seg_tail_len[part] = (tlen + len) as u16;

                    if done {
                        let x = (state[lane] & mask) as usize;
                        let offset = (x + m - root as usize) % m;
                        let id = (offset * N).div_ceil(m);
                        if id >= N || id * m / N != offset {
                            return None;
                        }
                        follower[part] = id;
                        complete += 1;
                        live -= 1;
                        owner[lane] = owner[live];
                        state[lane] = state[live];
                    }
                }
            }
            debug_assert_eq!(complete, N);
        }

        #[cfg(not(feature = "c4-l2drain"))]
        while complete < N {
            #[cfg(all(target_arch = "x86_64", not(miri)))]
            core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags));

            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..L {
                    let x = state[lane];
                    batch[lane][step] = (x >> BITS) as u16;
                    let idx = (x & mask) as usize;
                    debug_assert!(idx < m);
                    state[lane] = *links_ptr.add(idx);
                }
            }
            for lane in 0..L {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> BITS) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > expected_taken || len == 0 {
                    return None;
                }
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == T::CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if tpage == NONE_PAGE {
                        seg_head[part] = p;
                    } else {
                        self.next_page[usize::from(tpage)] = p;
                    }
                    seg_tail[part] = p;
                    tpage = p;
                    tlen = 0;
                }
                let to = out.codes(tpage, tlen, len);
                if len == QUANTUM {
                    write_u16_quantum32_fast(to.try_into().unwrap(), &batch[lane]);
                } else {
                    write_u16_slice_le(to, &batch[lane][..len]);
                }
                seg_tail_len[part] = (tlen + len) as u16;

                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        if taken != expected_taken {
            return None;
        }
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }
}

/// `spell_evac_u16_no_settle` for a claimed destination: 512 codes at a time, with the checksum
/// taken as it goes. `None` unless the codes spell exactly `dst`.
#[inline(never)]
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
#[cfg_attr(any(feature = "c4-l3b", feature = "c4-l3c"), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
fn spell_evac_u16_crc(
    evac_bytes: &[u8],
    mut d: usize,
    mut at: usize,
    mut sum: u32,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    dst: &mut [u8],
    k: crate::Kernels,
) -> Option<u32> {
    const CRC_TILE: usize = 16 << 10;
    let end = dst.len();
    for chunk in evac_bytes.chunks(DIRECT_PAGE_BYTES) {
        #[cfg(feature = "spell-inline-long")]
        {
            d += spell_program_page(chunk, dst.get_mut(d..)?, slots, widths, long, k.avx2)?;
        }
        #[cfg(not(feature = "spell-inline-long"))]
        {
            for pair in chunk.chunks_exact(2) {
                let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let len = *widths.get(w)?;
                let bytes = if len == LONG {
                    long_word(&slots[w], long)
                } else {
                    &slots[w][..usize::from(len)]
                };
                dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                d += bytes.len();
            }
        }
        if d - at >= CRC_TILE {
            sum = crate::crc::update_with(sum, &dst[at..d], k);
            at = d;
        }
    }
    sum = crate::crc::update_with(sum, &dst[at..d], k);
    (d == end).then_some(!sum)
}

/// Evacuated packed-`u16` speller (Mode 1, no local RLE1): uses the hoisted zero-check loop
/// for every 256-code chunk where `d + cnt * INLINE <= n`, falling back to per-code checking
/// only on the final chunk(s) near `n`.
#[allow(clippy::too_many_arguments)]
fn spell_evac_u16_no_settle(
    evac_bytes: &[u8],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    n: usize,
    out: &mut Vec<u8>,
) -> bool {
    #[cfg(feature = "spell-inline-long")]
    let avx2 = Kernels::detect().avx2;
    for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
        let cnt = chunk.len() / 2;
        if d + cnt * INLINE <= n {
            let mut wi = 0usize;
            while wi < cnt {
                // SAFETY: `d + (cnt - wi) * INLINE <= n < out.len()`, `evac_bytes` lives in
                // `edges` (disjoint from `out`), and every code is `< widths.len()`.
                let hit = unsafe {
                    #[cfg(feature = "spell-inline-long")]
                    {
                        spell_codes_fast(
                            avx2,
                            chunk,
                            wi,
                            cnt,
                            out.as_mut_ptr(),
                            d,
                            slots,
                            widths,
                            long,
                            n,
                            n,
                        )
                    }
                    #[cfg(not(feature = "spell-inline-long"))]
                    {
                        spell_codes_until_long(chunk, wi, cnt, out.as_mut_ptr(), d, slots, widths)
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
                            return finish(n, n, out);
                        }
                        copy_long_slice(&mut out[ld..end], value);
                        d = end;
                        wi = lwi + 1;
                        if d + (cnt - wi) * INLINE > n {
                            // Remaining codes in this chunk could approach `n`: finish checked.
                            for pair in chunk[wi * 2..].chunks_exact(2) {
                                if d >= n {
                                    return finish(d, n, out);
                                }
                                let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                let len = widths[cw];
                                if len == LONG {
                                    let val = long_word(&slots[cw], long);
                                    if d + val.len() > n {
                                        out[d..n].copy_from_slice(&val[..n - d]);
                                        return finish(n, n, out);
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
                    return finish(d, n, out);
                }
                let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > n {
                        out[d..n].copy_from_slice(&value[..n - d]);
                        return finish(n, n, out);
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
    finish(d, n, out)
}

/// Evacuated packed-`u16` speller with local 8 KiB RLE1+CRC settlement (Modes 2..=5).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_evac_u16_settle<const FUSED: bool>(
    st: &mut PageSettlement<'_, FUSED>,
    evac_bytes: &[u8],
    mut d: usize,
    slots: &[[u8; INLINE]],
    widths: &[u8],
    long: &[u8],
    raw_n: usize,
    out: &mut Vec<u8>,
) -> Option<u32> {
    // Settle any deferred pre-evac pages immediately now that `top` is `None`.
    if !st.page(out, &mut d, None, raw_n) {
        return None;
    }
    for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
        let ceiling = st.ceiling(raw_n);
        if out.len() < ceiling + INLINE {
            let need = ceiling + INLINE - out.len();
            out.reserve_exact(need);
            out.resize(ceiling + INLINE, 0);
        }
        let cnt = chunk.len() / 2;
        if d + cnt * INLINE <= ceiling {
            let mut wi = 0usize;
            while wi < cnt {
                // SAFETY: `d + (cnt - wi) * INLINE <= ceiling < out.len()`, `evac_bytes` lives in
                // `edges` (disjoint from `out`), and every code is `< widths.len()`.
                let hit = unsafe {
                    #[cfg(feature = "spell-inline-long")]
                    {
                        spell_codes_fast(
                            st.k.avx2,
                            chunk,
                            wi,
                            cnt,
                            out.as_mut_ptr(),
                            d,
                            slots,
                            widths,
                            long,
                            ceiling,
                            ceiling,
                        )
                    }
                    #[cfg(not(feature = "spell-inline-long"))]
                    {
                        spell_codes_until_long(chunk, wi, cnt, out.as_mut_ptr(), d, slots, widths)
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
                        if end > ceiling {
                            return None;
                        }
                        copy_long_slice(&mut out[ld..end], value);
                        d = end;
                        wi = lwi + 1;
                        if d + (cnt - wi) * INLINE > ceiling {
                            for pair in chunk[wi * 2..].chunks_exact(2) {
                                if d >= ceiling {
                                    return None;
                                }
                                let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                let len = widths[cw];
                                if len == LONG {
                                    let val = long_word(&slots[cw], long);
                                    if d + val.len() > ceiling {
                                        return None;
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
                if d >= ceiling {
                    return None;
                }
                let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    if d + value.len() > ceiling {
                        return None;
                    }
                    copy_long_slice(&mut out[d..d + value.len()], value);
                    d += value.len();
                } else {
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
            }
        }
        if !st.page(out, &mut d, None, raw_n) {
            return None;
        }
    }
    st.complete(out, d, raw_n)
}

#[inline]
fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

pub(crate) mod program;

#[cfg(all(
    test,
    feature = "spell-inline-long",
    feature = "spell-xmm8",
    target_arch = "x86_64",
    not(miri)
))]
mod spell_xmm8_tests {
    use super::*;

    fn ref_spell(
        codes: &[u16],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        end_max: usize,
        limit: usize,
    ) -> (Vec<u8>, ChunkHit) {
        let page: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
        let mut out = vec![0xAAu8; limit + 32];
        let hit = unsafe {
            spell_inline_long_portable(
                &page,
                0,
                codes.len(),
                out.as_mut_ptr(),
                0,
                slots,
                widths,
                long,
                end_max,
                limit,
            )
        };
        let n = match hit {
            ChunkHit::Done(d) => d,
            ChunkHit::Long { d, .. } => d,
        };
        (out[..n].to_vec(), hit)
    }

    #[test]
    fn spell_xmm8_matches_portable_all_cases() {
        if !crate::Kernels::detect().avx2() {
            return;
        }
        // Build dictionary: 0..256 literals, 256..260 inline (len 2, 5, 15, 16), 260..262 LONG (len 24, 70).
        let mut slots = vec![[0u8; INLINE]; 262];
        let mut widths = vec![1u8; 262];
        for (b, slot) in slots.iter_mut().enumerate().take(256) {
            slot[0] = b as u8;
        }
        for (idx, len) in [(256usize, 2usize), (257, 5), (258, 15), (259, 16)] {
            for (j, byte) in slots[idx].iter_mut().enumerate().take(len) {
                *byte = (0x41 + (idx + j) % 26) as u8;
            }
            widths[idx] = len as u8;
        }
        let mut long = Vec::new();
        for (idx, len) in [(260usize, 24usize), (261, 70usize)] {
            let start = long.len() as u32;
            for j in 0..len {
                long.push((0x61 + (idx + j) % 26) as u8);
            }
            let end = long.len() as u32;
            slots[idx][0..4].copy_from_slice(&start.to_le_bytes());
            slots[idx][4..8].copy_from_slice(&end.to_le_bytes());
            widths[idx] = LONG;
        }

        let cases: Vec<Vec<u16>> = vec![
            vec![],
            (0..7u16).collect(),
            (0..8u16).collect(),
            (0..24u16).collect(),
            vec![1, 2, 3, 256, 4, 5, 257, 6, 7, 258, 259, 8, 9, 10, 11, 12],
            vec![
                260, 0, 1, 2, 3, 4, 5, 6, 7, 261, 8, 9, 10, 11, 12, 13, 14, 15,
            ],
            vec![0, 1, 2, 3, 4, 5, 6, 261, 1, 2, 3, 260, 259, 258],
        ];
        for (ci, codes) in cases.iter().enumerate() {
            let limit = codes.len() * INLINE + 256;
            for end_max in [limit, 10, 32] {
                let (want_bytes, want_hit) =
                    ref_spell(codes, &slots, &widths, &long, end_max, limit);
                let page: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
                let mut out = vec![0x55u8; limit + 32];
                let got_hit = unsafe {
                    spell_codes_fast(
                        true,
                        &page,
                        0,
                        codes.len(),
                        out.as_mut_ptr(),
                        0,
                        &slots,
                        &widths,
                        &long,
                        end_max,
                        limit,
                    )
                };
                assert_eq!(got_hit, want_hit, "case {ci} end_max {end_max}");
                let n = match got_hit {
                    ChunkHit::Done(d) => d,
                    ChunkHit::Long { d, .. } => d,
                };
                assert_eq!(
                    &out[..n],
                    &want_bytes[..],
                    "bytes case {ci} end_max {end_max}"
                );
            }
        }
        // Fallback when widths.len() < 256 must not panic and must match portable.
        let short_slots = &slots[..16];
        let short_widths = &widths[..16];
        let codes: Vec<u16> = (0..12u16).collect();
        let limit = codes.len() * INLINE + 32;
        let (want_bytes, want_hit) =
            ref_spell(&codes, short_slots, short_widths, &[], limit, limit);
        let page: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
        let mut out = vec![0u8; limit + 32];
        let got_hit = unsafe {
            spell_codes_fast(
                true,
                &page,
                0,
                codes.len(),
                out.as_mut_ptr(),
                0,
                short_slots,
                short_widths,
                &[],
                limit,
                limit,
            )
        };
        assert_eq!(got_hit, want_hit);
        let ChunkHit::Done(d) = got_hit else {
            panic!("expected Done")
        };
        assert_eq!(&out[..d], &want_bytes[..]);
    }
}

/// B5 differential for `chase-wide-const-bits` (release 0.5.35 review): the 12-lane
/// `run_out_u16_const_bits::<17 | 18, 12>` against the 8-lane `run_out_u16_v2_fast` on the same
/// links, comparing the accepted path and each segment's logical code sequence (page layout
/// differs legitimately). Before this, no library test reached the const-bits chase.
#[cfg(all(test, feature = "chase-wide-const-bits"))]
mod const_bits_chase_tests {
    use super::*;
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn run(links0: &[u32], root: u32, bits: u32, konst: bool) -> R {
        let mut links = links0.to_vec();
        let m = links.len();
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        let max_pages = m / PAGE_CODES + N + 2;
        let n = max_pages * U16_PAGE_BYTES + 64;
        let mut out = vec![0u8; n];
        let mut arena = Arena::default();
        arena.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            std::mem::replace(&mut links[at[i]], (stop << bits) | at[i] as u32)
        });
        let (mut sh, mut st, mut sl) = ([NONE_PAGE; N], [NONE_PAGE; N], [0u16; N]);
        let r = unsafe {
            if konst {
                match bits {
                    17 => arena.run_out_u16_const_bits::<17, 12, _>(
                        &links,
                        &initial,
                        root,
                        stop,
                        m,
                        max_pages,
                        &mut Back { out: &mut out, n },
                        &mut sh,
                        &mut st,
                        &mut sl,
                    ),
                    18 => arena.run_out_u16_const_bits::<18, 12, _>(
                        &links,
                        &initial,
                        root,
                        stop,
                        m,
                        max_pages,
                        &mut Back { out: &mut out, n },
                        &mut sh,
                        &mut st,
                        &mut sl,
                    ),
                    _ => unreachable!(),
                }
            } else {
                arena.run_out_u16_v2_fast(
                    &links,
                    &initial,
                    root,
                    bits,
                    stop,
                    m,
                    max_pages,
                    &mut Back { out: &mut out, n },
                    &mut sh,
                    &mut st,
                    &mut sl,
                )
            }
        };
        (r, out, arena.next_page.clone(), sh, st, sl)
    }

    type R = (
        Option<([usize; N], usize)>,
        Vec<u8>,
        Vec<u16>,
        [u16; N],
        [u16; N],
        [u16; N],
    );
    fn logical(r: &R) -> Vec<Vec<u16>> {
        let (path, _) = r.0.unwrap();
        let n = r.1.len();
        let mut v = Vec::new();
        for &seg in &path {
            let mut codes = Vec::new();
            let mut p = r.3[seg];
            while p != NONE_PAGE {
                let cnt = if p == r.4[seg] {
                    usize::from(r.5[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, p, U16_PAGE_BYTES);
                for i in 0..cnt {
                    codes.push(u16::from_le_bytes([
                        r.1[base + 2 * i],
                        r.1[base + 2 * i + 1],
                    ]));
                }
                p = r.2[usize::from(p)];
            }
            v.push(codes);
        }
        v
    }
    #[test]
    fn miri_const_bits_chase_matches_v2_fast() {
        let mut rng = Rng(0xfeed_beef_1234_5678);
        let mut some = 0;
        let ms: &[usize] = if cfg!(miri) {
            &[65_537, 131_073]
        } else {
            &[65_537, 70_001, 100_003, 131_072, 131_073, 200_000, 262_144]
        };
        for &m in ms {
            let bits = (u32::BITS - ((m as u32) - 1).leading_zeros()).max(1);
            assert!(bits == 17 || bits == 18);
            let stop = (u32::MAX >> bits).min(u16::MAX as u32);
            for shape in 0..(if cfg!(miri) { 1 } else { 4 }) {
                // permutation
                let mut perm: Vec<u32> = (0..m as u32).collect();
                for i in (1..m).rev() {
                    let j = (rng.next() % (i as u64 + 1)) as usize;
                    perm.swap(i, j);
                }
                let mut links = vec![0u32; m];
                let ncycles = match shape {
                    0 | 1 => 1,
                    2 => 2,
                    _ => 7,
                };
                let seg = m / ncycles;
                for c in 0..ncycles {
                    let lo = c * seg;
                    let hi = if c + 1 == ncycles { m } else { (c + 1) * seg };
                    for i in lo..hi {
                        let nxt = if i + 1 == hi { perm[lo] } else { perm[i + 1] };
                        let mut code = (rng.next() % u64::from(stop)) as u32;
                        if shape == 1 && rng.next() % 50 == 0 {
                            code = stop;
                        } // embedded sentinel code
                        links[perm[i] as usize] = (code << bits) | nxt;
                    }
                }
                let root = (rng.next() % m as u64) as u32;
                let a = run(&links, root, bits, false);
                let b = run(&links, root, bits, true);
                assert_eq!(a.0, b.0, "m {m} shape {shape}");
                if a.0.is_some() {
                    some += 1;
                    assert_eq!(logical(&a), logical(&b), "m {m} shape {shape}");
                }
            }
        }
        eprintln!("const-bits differential: {some} accepted cases");
        assert!(some > 0);
    }
}
