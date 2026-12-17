//! Reverse-indexed paged tour for backward-`LF` edges (`edges_lf[j] = (code << bits) | dest`).
//!
//! Mirrors v0.5.33 `src/open/out_tail_tour.rs` (`N = 96`, `LANES = 8`, `QUANTUM = 32`,
//! `PAGE_CODES = 256`), filling each 32-code quantum and 256-code page from back to front,
//! prepending pages, and reversing `path` so the unchanged forward speller (`spell_codes_until_long`,
//! `PageSettlement::<true>`, and `Program::spell`) reads the exact forward `u16` code stream with
//! zero backward byte-spelling math.

use crate::endpoint_fwd::{long_word, INLINE, LONG};
use mibz2::{crc, ErrorKind, Kernels};

pub type Run = (u32, u8, u8);

fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {
    runs.clear();
    #[cfg(target_arch = "x86_64")]
    if k.avx2() && std::is_x86_feature_detected!("bmi1") {
        // SAFETY: AVX2+BMI1 verified; every 32B load is strictly below `i + 35 <= n`.
        return unsafe { find_runs_avx2(rle, runs) };
    }
    let _ = k;
    find_runs_scalar(rle, runs, 0)
}

fn find_runs_scalar(rle: &[u8], runs: &mut Vec<Run>, mut i: usize) -> Result<(), ErrorKind> {
    let n = rle.len();
    while i + 3 < n {
        let b = rle[i];
        if rle[i + 1] == b && rle[i + 2] == b && rle[i + 3] == b {
            let Some(&extra) = rle.get(i + 4) else {
                return Err(ErrorKind::RunUnfinished);
            };
            runs.push((i as u32, b, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn find_runs_avx2(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ErrorKind> {
    use std::arch::x86_64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    while i + 35 <= n {
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let v2 = _mm256_loadu_si256(p.add(i + 2) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 3) as *const __m256i);
        let eq = _mm256_and_si256(
            _mm256_cmpeq_epi8(v0, v1),
            _mm256_and_si256(_mm256_cmpeq_epi8(v0, v2), _mm256_cmpeq_epi8(v0, v3)),
        );
        let m = _mm256_movemask_epi8(eq) as u32;
        if m == 0 {
            i += 32;
            continue;
        }
        let j = i + m.trailing_zeros() as usize;
        let Some(&extra) = rle.get(j + 4) else {
            return Err(ErrorKind::RunUnfinished);
        };
        runs.push((j as u32, rle[j], extra));
        i = j + 5;
    }
    find_runs_scalar(rle, runs, i)
}

pub const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
pub const PAGE_CODES: usize = 256;
pub const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
pub const NONE_PAGE: u16 = u16::MAX;
const SETTLE_TARGET: usize = 8192;

pub enum SettleOutcome {
    NotApplied,
    Finished(u32),
    RetryFromRuns,
}

#[derive(Default)]
pub struct ArenaRev {
    pub next_page: Vec<u16>,
    /// Fallback code buffer only used when `chase_pages_rev` declines (`m < 96` or short cycle).
    pub fallback_codes: Vec<u32>,
}

impl ArenaRev {
    pub fn scratch_bytes(&self) -> usize {
        self.next_page.capacity() * 2 + self.fallback_codes.capacity() * 4
    }
}

#[inline(always)]
pub fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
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
        // `[u8; 64]`, and `src` is disjoint from `dst`.
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst.as_mut_ptr(), 64);
        }
    }
    #[cfg(not(target_endian = "little"))]
    {
        write_u16_slice_le(dst, src);
    }
}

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

#[inline(always)]
fn edges_as_bytes_mut(edges: &mut [u32]) -> &mut [u8] {
    // SAFETY: `u32` has no padding bytes, alignment 4 >= 1, and `edges.len() * 4` is exact byte len.
    unsafe { std::slice::from_raw_parts_mut(edges.as_mut_ptr() as *mut u8, edges.len() * 4) }
}

/// Exact mirror of v0.5.33 `PageSettlement`.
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
                return true;
            }
            if end + (raw_n - raw) > 2 * raw_n {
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

enum ChunkHit {
    Done(usize),
    Long { wi: usize, w: usize, d: usize },
}

/// Exact mirror of v0.5.33 `spell_codes_until_long` (100% forward spelling!).
///
/// # Safety (B5)
/// - `start_wi <= cnt` and `page_bytes.len() == cnt * 2`.
/// - `out_ptr` points to a writable buffer of at least `d + (cnt - start_wi) * INLINE` bytes,
///   disjoint from `page_bytes`.
/// - `slots.len() == widths.len()`, every `u16` code `w` in `page_bytes` satisfies
///   `(w as usize) < widths.len()`, and every non-`LONG` entry `widths[w] <= INLINE`.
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
            return ChunkHit::Long { wi, w: w1, d: cur_d };
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let cur_d = dst.offset_from(out_ptr) as usize;
        return ChunkHit::Long { wi, w: w0, d: cur_d };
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

pub type RevPhase1 = ([usize; N], usize, [u16; N], [u16; N]);

impl ArenaRev {
    /// Phase 1 (reverse-indexed): chase `N` anchored segments of backward-`LF` `links`, filling
    /// each 32-code quantum and 256-code page from back to front, prepending pages, and reversing
    /// `path` so forward iteration produces the exact forward code stream.
    #[allow(clippy::too_many_arguments)]
    pub fn chase_pages_rev(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
    ) -> Option<RevPhase1> {
        let m = links.len();
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_head_len = [0u16; N];
        // SAFETY: all `m` entries of `links` have target ranks `< m` (verified by `wire_lf`),
        // and the `N` sentinels have target `a < m`.
        let phase1 = unsafe {
            self.run_out_u16_rev_fast(
                links,
                &initial,
                root,
                bits,
                stop,
                n,
                max_pages,
                out,
                &mut seg_head,
                &mut seg_head_len,
            )
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let (mut path, num_pages) = phase1?;
        // Reverse `path` so segment 0 (which walked backward from `root`) comes LAST,
        // and the segment ending at `root` comes FIRST!
        path.reverse();
        Some((path, num_pages, seg_head, seg_head_len))
    }

    /// Exact v0.5.33 forward `chase_pages` (for A4 head-to-head `chase_fwd` vs `chase_rev` audit).
    #[allow(clippy::too_many_arguments)]
    pub fn chase_pages_fwd(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        out: &mut [u8],
    ) -> Option<usize> {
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
        let phase1 = unsafe {
            let mask = (1u32 << bits) - 1;
            let links_ptr = links.as_ptr();
            let mut follower = [N; N];
            let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
            let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
            let mut batch = [[0u16; QUANTUM]; LANES];
            let mut next = LANES;
            let mut complete = 0;
            let mut taken = 0;
            let mut num_pages = 0usize;
            let mut ok = true;
            while complete < N {
                for step in 0..QUANTUM {
                    for lane in 0..LANES {
                        let x = state[lane];
                        batch[lane][step] = (x >> bits) as u16;
                        let idx = (x & mask) as usize;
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
                        ok = false;
                        break;
                    }
                    let mut tpage = seg_tail[part];
                    let mut tlen = usize::from(seg_tail_len[part]);
                    if tpage == NONE_PAGE || tlen == PAGE_CODES {
                        if num_pages >= max_pages {
                            ok = false;
                            break;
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
                            ok = false;
                            break;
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
                if !ok {
                    break;
                }
            }
            if ok && taken == m && trace_cycle(&follower).is_some() {
                Some(num_pages)
            } else {
                None
            }
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        phase1
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn run_out_u16_rev_fast(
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
        seg_head_len: &mut [u16; N],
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
            for step in (0..QUANTUM).rev() {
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
                        .rposition(|&x| x == stop as u16)
                        .map_or(QUANTUM, |pos| QUANTUM - 1 - pos)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                let mut hpage = seg_head[part];
                let mut hlen = usize::from(seg_head_len[part]);
                if hpage == NONE_PAGE || hlen == PAGE_CODES {
                    if num_pages >= max_pages {
                        return None;
                    }
                    let p = num_pages as u16;
                    num_pages += 1;
                    // Prepend new page `p` ahead of previous head `hpage`.
                    self.next_page.push(hpage);
                    seg_head[part] = p;
                    hpage = p;
                    hlen = 0;
                }
                let new_hlen = hlen + len;
                debug_assert!(new_hlen <= PAGE_CODES);
                let base = page_start(n, hpage, U16_PAGE_BYTES) + (PAGE_CODES - new_hlen) * 2;
                if len == QUANTUM {
                    write_u16_quantum32_fast(
                        (&mut out[base..base + 64]).try_into().unwrap(),
                        &batch[lane],
                    );
                } else {
                    write_u16_slice_le(
                        &mut out[base..base + len * 2],
                        &batch[lane][QUANTUM - len..QUANTUM],
                    );
                }
                seg_head_len[part] = new_hlen as u16;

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

    #[allow(clippy::too_many_arguments)]
    fn phase1_setup_rev(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> Option<RevPhase1> {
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
        self.chase_pages_rev(links, root, bits, stop, n, max_pages, out)
    }

    /// Direct reverse-page chase + forward hoisted spelling + local 8 KiB RLE1+CRC settlement.
    #[allow(clippy::too_many_arguments)]
    pub fn try_walk_settle_rev(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
        t_chase_ns: Option<&mut u64>,
        t_spell_ns: Option<&mut u64>,
    ) -> SettleOutcome {
        if !eligible {
            return SettleOutcome::NotApplied;
        }
        let t0 = t_chase_ns.as_ref().map(|_| std::time::Instant::now());
        let Some((path, num_pages, seg_head, seg_head_len)) =
            self.phase1_setup_rev(links, root, bits, slots, widths, n, out)
        else {
            return SettleOutcome::NotApplied;
        };
        if let (Some(slot), Some(start)) = (t_chase_ns, t0) {
            *slot += start.elapsed().as_nanos() as u64;
        }
        let t1 = t_spell_ns.as_ref().map(|_| std::time::Instant::now());
        let back_top = n - num_pages * U16_PAGE_BYTES;
        let mut st = PageSettlement::<true>::new(k, rle_runs);
        let res = self.spell_direct_settle_rev(
            &mut st,
            &path,
            &seg_head,
            &seg_head_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        );
        if let (Some(slot), Some(start)) = (t_spell_ns, t1) {
            *slot += start.elapsed().as_nanos() as u64;
        }
        match res {
            Some(crc) => SettleOutcome::Finished(crc),
            None => SettleOutcome::RetryFromRuns,
        }
    }

    /// Direct reverse-page chase + forward hoisted spelling (no RLE1; for pure BWT verification).
    #[allow(clippy::too_many_arguments)]
    pub fn try_walk_direct_rev(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let Some((path, num_pages, seg_head, seg_head_len)) =
            self.phase1_setup_rev(links, root, bits, slots, widths, n, out)
        else {
            return false;
        };
        let back_top = n - num_pages * U16_PAGE_BYTES;
        self.spell_direct_no_settle_rev(
            &path,
            &seg_head,
            &seg_head_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        )
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn evacuate_to_edges_u16_rev(
        &self,
        cur_rem_bytes: &[u8],
        path: &[usize; N],
        cur_idx: usize,
        next_in_cur: u16,
        seg_head: &[u16; N],
        seg_head_len: &[u16; N],
        n: usize,
        out: &[u8],
        edges_buf: &mut [u32],
    ) -> usize {
        let dst = edges_as_bytes_mut(edges_buf);
        let mut bpos = cur_rem_bytes.len();
        dst[..bpos].copy_from_slice(cur_rem_bytes);
        let mut p = next_in_cur;
        while p != NONE_PAGE {
            let base = page_start(n, p, U16_PAGE_BYTES);
            dst[bpos..bpos + U16_PAGE_BYTES].copy_from_slice(&out[base..base + U16_PAGE_BYTES]);
            bpos += U16_PAGE_BYTES;
            p = self.next_page[usize::from(p)];
        }
        for &seg in &path[cur_idx + 1..] {
            let mut q = seg_head[seg];
            let mut first = true;
            while q != NONE_PAGE {
                let cnt = if first {
                    first = false;
                    usize::from(seg_head_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, q, U16_PAGE_BYTES) + (PAGE_CODES - cnt) * 2;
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
    fn spell_direct_settle_rev<const FUSED: bool>(
        &self,
        st: &mut PageSettlement<'_, FUSED>,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_head_len: &[u16; N],
        safe_top: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        raw_n: usize,
        out: &mut Vec<u8>,
        links: &mut [u32],
    ) -> Option<u32> {
        let mut d = 0usize;
        for (idx, &seg) in path.iter().enumerate() {
            let mut p = seg_head[seg];
            let mut is_head = true;
            while p != NONE_PAGE {
                let cnt = if is_head {
                    is_head = false;
                    usize::from(seg_head_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(raw_n, p, U16_PAGE_BYTES) + (PAGE_CODES - cnt) * 2;
                if d + cnt * INLINE > safe_top {
                    let evac_codes = self.evacuate_to_edges_u16_rev(
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_head_len,
                        raw_n,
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
                        raw_n,
                        out,
                    );
                }
                let mut wi = 0usize;
                while wi < cnt {
                    let hit = {
                        let (head, tail) = out.split_at_mut(safe_top);
                        let page_bytes = &tail[base - safe_top..base - safe_top + cnt * 2];
                        // SAFETY: `d + (cnt - wi) * INLINE <= safe_top == head.len()`, disjoint.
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
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = self.evacuate_to_edges_u16_rev(
                                    &out[base + (lwi + 1) * 2..base + cnt * 2],
                                    path,
                                    idx,
                                    next_p,
                                    seg_head,
                                    seg_head_len,
                                    raw_n,
                                    out,
                                    links,
                                );
                                let ceiling = st.ceiling(raw_n);
                                if end > ceiling {
                                    return None;
                                }
                                if out.len() < ceiling + INLINE {
                                    let need = ceiling + INLINE - out.len();
                                    out.reserve_exact(need);
                                    out.resize(ceiling + INLINE, 0);
                                }
                                copy_long_slice(&mut out[ld..end], value);
                                return spell_evac_u16_settle(
                                    st,
                                    &edges_as_bytes_mut(links)[..evac_codes * 2],
                                    end,
                                    slots,
                                    widths,
                                    long,
                                    raw_n,
                                    out,
                                );
                            }
                            copy_long_slice(&mut out[ld..end], value);
                            d = end;
                            wi = lwi + 1;
                        }
                    }
                }
                if !st.page(out, &mut d, Some(safe_top), raw_n) {
                    return None;
                }
                p = next_p;
            }
        }
        st.complete(out, d, raw_n)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_direct_no_settle_rev(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_head_len: &[u16; N],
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
            let mut is_head = true;
            while p != NONE_PAGE {
                let cnt = if is_head {
                    is_head = false;
                    usize::from(seg_head_len[seg])
                } else {
                    PAGE_CODES
                };
                let next_p = self.next_page[usize::from(p)];
                let base = page_start(n, p, U16_PAGE_BYTES) + (PAGE_CODES - cnt) * 2;
                if d + cnt * INLINE > safe_top {
                    let evac_codes = self.evacuate_to_edges_u16_rev(
                        &out[base..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_head_len,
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
                                return finish_bwt(n, n, out);
                            }
                            if end + (cnt - lwi - 1) * INLINE > safe_top {
                                let evac_codes = self.evacuate_to_edges_u16_rev(
                                    &out[base + (lwi + 1) * 2..base + cnt * 2],
                                    path,
                                    idx,
                                    next_p,
                                    seg_head,
                                    seg_head_len,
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
        finish_bwt(d, n, out)
    }

    /// 1-lane safe fallback when `chase_pages_rev` declines (`m < 96`, wide codes, or short cycle).
    #[allow(clippy::too_many_arguments)]
    pub fn emit_lf_fallback(
        &mut self,
        links: &[u32],
        extra: &[u32],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        root: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        let mask = (1u32 << bits) - 1;
        let wide = !extra.is_empty();
        self.fallback_codes.clear();
        let mut cur = root as usize;
        loop {
            let e = links[cur];
            let code = if wide { extra[cur] } else { e >> bits };
            self.fallback_codes.push(code);
            cur = (e & mask) as usize;
            if cur == root as usize {
                break;
            }
        }
        out.clear();
        if out.capacity() < n {
            out.reserve(n - out.capacity());
        }
        for &code in self.fallback_codes.iter().rev() {
            let w = code as usize;
            let len = widths[w];
            let bytes = if len == LONG {
                long_word(&slots[w], long)
            } else {
                &slots[w][..usize::from(len)]
            };
            let take = bytes.len().min(n - out.len());
            out.extend_from_slice(&bytes[..take]);
            if out.len() == n {
                break;
            }
        }
        // Periodic short cycle: repeat period to `n` bytes.
        let period = out.len();
        if period > 0 && period < n {
            let mut have = period;
            while have < n {
                let take = have.min(n - have);
                out.extend_from_within(..take);
                have += take;
            }
        }
    }
}

#[inline]
fn finish_bwt(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    let period = out.len();
    if period > 0 && period < n {
        let mut have = period;
        while have < n {
            let take = have.min(n - have);
            out.extend_from_within(..take);
            have += take;
        }
    }
    true
}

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
                            return finish_bwt(n, n, out);
                        }
                        copy_long_slice(&mut out[ld..end], value);
                        d = end;
                        wi = lwi + 1;
                        if d + (cnt - wi) * INLINE > n {
                            for pair in chunk[wi * 2..].chunks_exact(2) {
                                if d >= n {
                                    return finish_bwt(d, n, out);
                                }
                                let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                let len = widths[cw];
                                if len == LONG {
                                    let val = long_word(&slots[cw], long);
                                    let take = val.len().min(n - d);
                                    out[d..d + take].copy_from_slice(&val[..take]);
                                    d += take;
                                } else {
                                    let l = usize::from(len).min(n - d);
                                    out[d..d + l].copy_from_slice(&slots[cw][..l]);
                                    d += l;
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
                    return finish_bwt(d, n, out);
                }
                let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let len = widths[w];
                if len == LONG {
                    let val = long_word(&slots[w], long);
                    let take = val.len().min(n - d);
                    out[d..d + take].copy_from_slice(&val[..take]);
                    d += take;
                } else {
                    let l = usize::from(len).min(n - d);
                    out[d..d + l].copy_from_slice(&slots[w][..l]);
                    d += l;
                }
            }
        }
    }
    finish_bwt(d, n, out)
}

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
