//! The out-tail paged tour with direct-page hoisted spelling, packed-`u16` zero-widen
//! evacuation, and fused single-pass PCLMULQDQ+RLE1 local 8 KiB page settlement.
//!
//! Safety: all unsafe blocks are confined to `spell_page_direct` and `edges_as_u16_mut`,
//! documented with explicit B5 preconditions verified by `Kernel` invariants and debug assertions.

use crate::crc;
use crate::rle::{find_runs, Run};
use crate::Kernels;

use super::{long_word, INLINE, LONG};

const N: usize = 96;
#[cfg(feature = "big-leap-chase10")]
const LANES: usize = 10;
#[cfg(not(feature = "big-leap-chase10"))]
const LANES: usize = 8;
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

/// The tour's only retained state: the page list
#[derive(Default)]
pub(super) struct Arena {
    next_page: Vec<u16>,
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

        if FUSED {
            // Check <=7-byte commit/carry seam first, then run single-pass early-break AVX2+PCLMULQDQ.
            // On run-free 8 KiB chunks (~65%), both RLE1 verification and CRC-32 finish in one pass;
            // on chunks with a quartet, early-break exits on the first 64B hit with minimal work.
            let commit_len = data.len() - carry_default;
            let seam_start = commit_len.saturating_sub(3);
            if !crc::has_rle1_quartet(&data[seam_start..]) {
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
            return SettleOutcome::NotApplied;
        }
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
        self.chase_pages(links, root, bits, stop, n, max_pages, out)
    }

    #[cfg(feature = "big-leap-capture")]
    #[allow(clippy::too_many_arguments)]
    fn capture_block(
        links: &[u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
    ) {
        if let Ok(path) = std::env::var("MIBZ2_BIG_LEAP_CAPTURE") {
            use std::io::Write;
            static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _guard = LOCK.lock().unwrap();
            let stop = (u32::MAX >> bits).min(u16::MAX as u32);
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let mut hdr = Vec::with_capacity(52);
                hdr.extend_from_slice(&(links.len() as u64).to_le_bytes());
                hdr.extend_from_slice(&root.to_le_bytes());
                hdr.extend_from_slice(&bits.to_le_bytes());
                hdr.extend_from_slice(&stop.to_le_bytes());
                hdr.extend_from_slice(&(n as u64).to_le_bytes());
                hdr.extend_from_slice(&(slots.len() as u64).to_le_bytes());
                hdr.extend_from_slice(&(widths.len() as u64).to_le_bytes());
                hdr.extend_from_slice(&(long.len() as u64).to_le_bytes());
                let _ = f.write_all(&hdr);
                for &x in links.iter() {
                    let _ = f.write_all(&x.to_le_bytes());
                }
                for s in slots.iter() {
                    let _ = f.write_all(s);
                }
                let _ = f.write_all(widths);
                let _ = f.write_all(long);
            }
        }
    }

    /// Phase 1: chase the `N` anchored segments of `links` and write their codes as pages of
    /// `out`, indexed backwards from `n`. `links` is restored before returning.
    ///
    /// Shared by the shipped walk (`phase1_setup`) and a deferred `Program`
    /// (`program::Program::record`), which supplies its own page tape.
    #[allow(clippy::too_many_arguments)]
    fn chase_pages(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
    ) -> Option<Phase1Setup> {
        let m = links.len();
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        // SAFETY: `Kernel::finish` wired all `m` entries of `links` with target ranks in
        // `0..m` from `OutQ16`, and the `N` anchor sentinels placed above have target `a < m`.
        // Thus every `(e & mask) < m` in `links` and `initial`. A deferred program's dictionary
        // edits (`interval_rle::edited_length`) change only the code half `e >> bits` of a link,
        // never `e & mask`, so the same holds there; every caller has checked `1 <= bits <= 20`
        // and `m <= 1 << bits`.
        let phase1 = unsafe {
            self.run_out_u16_v2_fast(
                links,
                &initial,
                root,
                bits,
                stop,
                n,
                max_pages,
                out,
                &mut seg_head,
                &mut seg_tail,
                &mut seg_tail_len,
            )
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
        #[cfg(feature = "big-leap-capture")]
        Self::capture_block(links, root, bits, slots, widths, long, n);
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
        #[cfg(feature = "big-leap-capture")]
        Self::capture_block(links, root, bits, slots, widths, long, n);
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
            p = self.next_page[usize::from(p)];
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
                #[cfg(feature = "big-leap-spell")]
                {
                    #[cfg(target_arch = "x86_64")]
                    let avx2 = std::is_x86_feature_detected!("avx2");
                    #[cfg(not(target_arch = "x86_64"))]
                    let avx2 = false;
                    let (nd, consumed) = {
                        let (head, tail) = out.split_at_mut(safe_top);
                        let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                        // SAFETY: `d + cnt * INLINE <= safe_top == head.len()`, `head` and `tail`
                        // are disjoint, every code in `page_bytes` is `< widths.len() == slots.len()`,
                        // and every LONG word lies in `long`.
                        unsafe {
                            big_leap_spell::t5_spell_page(
                                avx2,
                                page_bytes.as_ptr(),
                                page_bytes.len(),
                                head.as_mut_ptr(),
                                d,
                                safe_top,
                                n,
                                slots.as_ptr(),
                                widths.as_ptr(),
                                long.as_ptr(),
                            )
                        }
                    };
                    if consumed == cnt * 2 {
                        d = nd;
                    } else {
                        let lwi = consumed / 2;
                        let w = usize::from(u16::from_le_bytes([
                            out[base + consumed],
                            out[base + consumed + 1],
                        ]));
                        let value = long_word(&slots[w], long);
                        let end = nd + value.len();
                        if end > n {
                            out[nd..n].copy_from_slice(&value[..n - nd]);
                            return finish(n, n, out);
                        }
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
                        copy_long_slice(&mut out[nd..end], value);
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
                }
                #[cfg(not(feature = "big-leap-spell"))]
                {
                    let mut wi = 0usize;
                    while wi < cnt {
                        let hit = {
                            let (head, tail) = out.split_at_mut(safe_top);
                            let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                            // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, `head` and
                            // `tail` are disjoint, and every code in `page_bytes` is `< widths.len()`.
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
                }
                p = next_p;
            }
        }
        finish(d, n, out)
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
                #[cfg(feature = "big-leap-spell")]
                {
                    let ceiling = st.ceiling(n);
                    let (nd, consumed) = {
                        let (head, tail) = out.split_at_mut(safe_top);
                        let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                        // SAFETY: `d + cnt * INLINE <= safe_top == head.len()`, `head` and `tail`
                        // are disjoint, every code in `page_bytes` is `< widths.len() == slots.len()`,
                        // and every LONG word lies in `long`.
                        unsafe {
                            big_leap_spell::t5_spell_page(
                                st.k.avx2,
                                page_bytes.as_ptr(),
                                page_bytes.len(),
                                head.as_mut_ptr(),
                                d,
                                safe_top,
                                ceiling,
                                slots.as_ptr(),
                                widths.as_ptr(),
                                long.as_ptr(),
                            )
                        }
                    };
                    if consumed == cnt * 2 {
                        d = nd;
                    } else {
                        let lwi = consumed / 2;
                        let w = usize::from(u16::from_le_bytes([
                            out[base + consumed],
                            out[base + consumed + 1],
                        ]));
                        let value = long_word(&slots[w], long);
                        let end = nd + value.len();
                        if end > ceiling {
                            return None;
                        }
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
                        copy_long_slice(&mut out[nd..end], value);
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
                }
                #[cfg(not(feature = "big-leap-spell"))]
                {
                    let mut wi = 0usize;
                    while wi < cnt {
                        let hit = {
                            let (head, tail) = out.split_at_mut(safe_top);
                            let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                            // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, `head` and
                            // `tail` are disjoint, and every code in `page_bytes` is `< widths.len()`.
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
    unsafe fn run_out_u16_v2_fast(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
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
                if taken > m || len == 0 {
                    return None;
                }
                let mut tpage = seg_tail[part];
                let mut tlen = usize::from(seg_tail_len[part]);
                if tpage == NONE_PAGE || tlen == PAGE_CODES {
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
                let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
                if len == QUANTUM {
                    write_u16_quantum32_fast(
                        (&mut out[base..base + 64]).try_into().unwrap(),
                        &batch[lane],
                    );
                } else {
                    write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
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
        if taken != m {
            return None;
        }
        let path = trace_cycle(&follower)?;
        Some((path, num_pages))
    }
}

/// Evacuated packed-`u16` speller (Mode 1, no local RLE1): uses the hoisted zero-check loop
/// for every 256-code chunk where `d + cnt * INLINE <= n`, falling back to per-code checking
/// only on the final chunk(s) near `n`.
#[inline(never)]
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
    for chunk in evac_bytes.chunks(U16_PAGE_BYTES) {
        let cnt = chunk.len() / 2;
        if d + cnt * INLINE <= n {
            #[cfg(feature = "big-leap-spell")]
            {
                #[cfg(target_arch = "x86_64")]
                let avx2 = std::is_x86_feature_detected!("avx2");
                #[cfg(not(target_arch = "x86_64"))]
                let avx2 = false;
                let (nd, consumed) = unsafe {
                    big_leap_spell::t5_spell_page(
                        avx2,
                        chunk.as_ptr(),
                        chunk.len(),
                        out.as_mut_ptr(),
                        d,
                        n,
                        n,
                        slots.as_ptr(),
                        widths.as_ptr(),
                        long.as_ptr(),
                    )
                };
                d = nd;
                if consumed < chunk.len() {
                    for pair in chunk[consumed..].chunks_exact(2) {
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
                }
            }
            #[cfg(not(feature = "big-leap-spell"))]
            {
                let mut wi = 0usize;
                while wi < cnt {
                    // SAFETY: `d + (cnt - wi) * INLINE <= n < out.len()`, `evac_bytes` lives in
                    // `edges` (disjoint from `out`), and every code is `< widths.len()`.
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
            #[cfg(feature = "big-leap-spell")]
            {
                let (nd, consumed) = unsafe {
                    big_leap_spell::t5_spell_page(
                        st.k.avx2,
                        chunk.as_ptr(),
                        chunk.len(),
                        out.as_mut_ptr(),
                        d,
                        ceiling,
                        ceiling,
                        slots.as_ptr(),
                        widths.as_ptr(),
                        long.as_ptr(),
                    )
                };
                d = nd;
                if consumed < chunk.len() {
                    for pair in chunk[consumed..].chunks_exact(2) {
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
                }
            }
            #[cfg(not(feature = "big-leap-spell"))]
            {
                let mut wi = 0usize;
                while wi < cnt {
                    // SAFETY: `d + (cnt - wi) * INLINE <= ceiling < out.len()`, `evac_bytes` lives in
                    // `edges` (disjoint from `out`), and every code is `< widths.len()`.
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

#[cfg(feature = "big-leap-spell")]
pub(super) mod big_leap_spell {
    use super::{long_word, INLINE, LONG};

    #[inline(always)]
    unsafe fn long_word_unchecked(slot: *const [u8; INLINE], long: *const u8) -> (*const u8, usize) {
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
            copy_small_cold(dst, src, len);
        }
    }

    #[cfg(target_arch = "x86_64")]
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

    pub(crate) fn p6_spell_page_dispatch(
        avx2: bool,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        #[cfg(target_arch = "x86_64")]
        if avx2 {
            // SAFETY: runtime-detected AVX2; caller guarantees codes < widths.len() == slots.len()
            // and LONG word ranges lie in `long`.
            return unsafe { p6_spell_page_avx2(slots, widths, long, page, dst) };
        }
        let _ = avx2;
        p7_spell_page(slots, widths, long, page, dst)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    pub(crate) unsafe fn p6_spell_page_avx2(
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
                copy_long_avx2_inline(dst_p, src, blen);
                dst_p = d_base.add(end);
                p_cur = p_cur.add(2);
                let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                if end + rem_codes * INLINE > dst_len {
                    break;
                }
            }
            d = dst_p.offset_from(d_base) as usize;
        }
        let pos = p_cur.offset_from(p_base) as usize;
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

    #[inline(never)]
    pub(crate) fn p7_spell_page(
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        page: &[u8],
        dst: &mut [u8],
    ) -> Option<usize> {
        let p_base = page.as_ptr();
        let p_len = page.len();
        let d_base = dst.as_mut_ptr();
        let dst_len = dst.len();
        let w_ptr = widths.as_ptr();
        let s_ptr = slots.as_ptr();
        let l_ptr = long.as_ptr();

        let mut p_cur = p_base;
        let mut d = 0usize;

        unsafe {
            let p_end = p_base.add(p_len);
            let pair_end = p_base.add(p_len.saturating_sub(3));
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
                    copy_long_portable(dst_p, src, blen);
                    dst_p = d_base.add(end);
                    p_cur = p_cur.add(2);
                    let rem_codes = (p_end.offset_from(p_cur) as usize) >> 1;
                    if end + rem_codes * INLINE > dst_len {
                        break;
                    }
                }
                d = dst_p.offset_from(d_base) as usize;
            }
        }
        let pos = unsafe { p_cur.offset_from(p_base) as usize };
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

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn t5_spell_page_avx2(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        ceiling: usize,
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
            if end > ceiling || end + rem_codes * INLINE > limit {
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
                if end > ceiling || end > limit {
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
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn t5_spell_page_portable(
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        ceiling: usize,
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
            if end > ceiling || end + rem_codes * INLINE > limit {
                return (ld, p_cur.offset_from(p_base) as usize);
            }
            copy_long_portable(dst, src, blen);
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
                if end > ceiling || end > limit {
                    return (ld, p_cur.offset_from(p_base) as usize);
                }
                copy_long_portable(dst, src, blen);
                dst = out_ptr.add(end);
            } else {
                std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
                dst = dst.add(usize::from(len));
            }
        }
        (dst.offset_from(out_ptr) as usize, p_len)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn t5_spell_page(
        avx2: bool,
        p_base: *const u8,
        p_len: usize,
        out_ptr: *mut u8,
        d: usize,
        limit: usize,
        ceiling: usize,
        s_ptr: *const [u8; INLINE],
        w_ptr: *const u8,
        l_ptr: *const u8,
    ) -> (usize, usize) {
        #[cfg(target_arch = "x86_64")]
        if avx2 {
            return t5_spell_page_avx2(
                p_base, p_len, out_ptr, d, limit, ceiling, s_ptr, w_ptr, l_ptr,
            );
        }
        let _ = avx2;
        t5_spell_page_portable(p_base, p_len, out_ptr, d, limit, ceiling, s_ptr, w_ptr, l_ptr)
    }
}
