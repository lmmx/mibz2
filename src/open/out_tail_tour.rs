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
/// Research (wide-lane-chase): build-time lane count, quantum and kernel. Defaults are the
/// shipped 8 lanes at quantum 32 on the scalar kernel.
const fn env_usize(v: Option<&str>, default: usize) -> usize {
    match v {
        None => default,
        Some(s) => {
            let b = s.as_bytes();
            let mut i = 0;
            let mut x = 0usize;
            while i < b.len() {
                x = x * 10 + (b[i] - b'0') as usize;
                i += 1;
            }
            x
        }
    }
}
const LANES: usize = env_usize(option_env!("MIBZ2_CHASE_LANES"), 8);
const QUANTUM: usize = env_usize(option_env!("MIBZ2_CHASE_QUANTUM"), 32);
const GATHER: bool = env_usize(option_env!("MIBZ2_CHASE_GATHER"), 0) == 1;
const _: () = assert!(PAGE_CODES % QUANTUM == 0 && LANES >= 1 && LANES <= N);
const _: () = assert!(!GATHER || LANES == 16);
pub(crate) fn wlc_config() -> (usize, usize, bool) {
    (LANES, QUANTUM, GATHER)
}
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
fn write_u16_quantum32_fast(dst: &mut [u8; 2 * QUANTUM], src: &[u16; QUANTUM]) {
    #[cfg(target_endian = "little")]
    {
        // SAFETY: `src` is 32 initialized `u16`s (64 bytes) in little-endian layout, `dst` is
        // `[u8; 64]`, and `src` (`&`) is disjoint from `dst` (`&mut`).
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst.as_mut_ptr(), 2 * QUANTUM);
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
        let t0 = std::time::Instant::now();
        let r = self.try_walk_direct_settle::<true>(
            links, root, bits, slots, widths, long, size, out, rle_runs, k,
        );
        crate::wlc_stats::add_walk(t0.elapsed().as_nanos() as u64);
        r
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
        let t0 = std::time::Instant::now();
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
        #[cfg(target_arch = "x86_64")]
        let use_gather = GATHER && std::is_x86_feature_detected!("avx2");
        #[cfg(not(target_arch = "x86_64"))]
        let use_gather = false;
        let phase1 = if use_gather {
            #[cfg(target_arch = "x86_64")]
            // SAFETY: as below, and AVX2 was detected.
            unsafe {
                self.run_out_u16_gather16(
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
            }
            #[cfg(not(target_arch = "x86_64"))]
            unreachable!()
        } else {
            unsafe {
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
            }
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        crate::wlc_stats::add(t0.elapsed().as_nanos() as u64, m as u64);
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
                        (&mut out[base..base + 2 * QUANTUM]).try_into().unwrap(),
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


    /// Research (wide-lane-chase): Phase-1 16-lane chase with lane state in two YMM registers
    /// and AVX2 gathers, so no lane state lives in a general-purpose register. Otherwise as
    /// `run_out_u16_v2_fast`.
    ///
    /// Phase-1 chase with verified link bounds (`(e & mask) < m`) and direct 64B
    /// quantum writes (`write_u16_quantum32_fast`).
    ///
    /// # Safety (B5)
    /// Every entry `e` in `links` and `initial` must satisfy `((e & ((1 << bits) - 1)) as usize) < links.len()`.
    #[inline(never)]
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_out_u16_gather16(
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
        if LANES != 16 {
            return None;
        }
        let mask = (1u32 << bits) - 1;
        let m = links.len();
        debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
        debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));
        let links_ptr = links.as_ptr();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut stepbuf = [[0u16; LANES]; QUANTUM];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        let mut num_pages = 0usize;

        while complete < N {
            {
                use std::arch::x86_64::*;
                let vmask = _mm256_set1_epi32(mask as i32);
                let low16 = _mm256_set1_epi32(0xffff);
                let shift = _mm_cvtsi32_si128(bits as i32);
                let mut s0 = _mm256_loadu_si256(state.as_ptr() as *const __m256i);
                let mut s1 = _mm256_loadu_si256(state.as_ptr().add(8) as *const __m256i);
                for row in stepbuf.iter_mut() {
                    let c0 = _mm256_and_si256(_mm256_srl_epi32(s0, shift), low16);
                    let c1 = _mm256_and_si256(_mm256_srl_epi32(s1, shift), low16);
                    let p = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_packus_epi32(c0, c1));
                    _mm256_storeu_si256(row.as_mut_ptr() as *mut __m256i, p);
                    let i0 = _mm256_and_si256(s0, vmask);
                    let i1 = _mm256_and_si256(s1, vmask);
                    // SAFETY (B5): every index is `(e & mask) < m` (the function's precondition),
                    // non-negative as an i32 because `bits <= 20`, so each gathered `u32` is in
                    // `links`.
                    s0 = _mm256_i32gather_epi32::<4>(links_ptr as *const i32, i0);
                    s1 = _mm256_i32gather_epi32::<4>(links_ptr as *const i32, i1);
                }
                _mm256_storeu_si256(state.as_mut_ptr() as *mut __m256i, s0);
                _mm256_storeu_si256(state.as_mut_ptr().add(8) as *mut __m256i, s1);
                for lane in 0..LANES {
                    for step in 0..QUANTUM {
                        batch[lane][step] = stepbuf[step][lane];
                    }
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
                        (&mut out[base..base + 2 * QUANTUM]).try_into().unwrap(),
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
