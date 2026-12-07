//! Single-base co-located `[f_lut: 3072 B | tt_u24]` compact LF table (`PAGE_SHIFT = 10`,
//! `B = 1024`, `START_PAGE = 3`, `BASE_OFF = 3072`) with zero-`CAP=127` AVX2/hybrid `MaxRuns`
//! builders and zero-spill 32-lane `_mm_prefetch` flat-arena walk, plus matched `C1_ref_u24_2ptr`.

use crate::safe_ref::{BASE_OFF, PAGE_BYTES, PAGE_SHIFT, START_PAGE, U24_OFF_MASK, U24_START_BIT};
use crate::seg_arena::{
    assemble_flat_reversed, random_rows, FlatLane, SegArena, LANES, SEGS, TILE,
};

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};

/// Layout metadata for single-base co-located `[f_lut: 3072 B | tt_u24]`.
#[derive(Clone)]
pub struct ColocU24Layout {
    pub pbyte: [u32; 256],
    pub total_bytes: usize,
}

impl ColocU24Layout {
    /// Compute page-aligned bucket offsets starting at `BASE_OFF = 3072` (`page 3`), resize `buf`
    /// to `total_bytes + 32` without zero-filling existing capacity, and populate `f_lut` directly
    /// inside `buf[0..BASE_OFF]`.
    #[inline]
    pub fn build_into(counts: &[u32; 256], buf: &mut Vec<u8>) -> Self {
        let mut pbyte = [0u32; 256];
        let mut cur_page = START_PAGE;
        for c in 0..256 {
            let cnt = counts[c] as usize;
            if cnt == 0 {
                continue;
            }
            pbyte[c] = (cur_page * PAGE_BYTES) as u32;
            cur_page += (3 * cnt).div_ceil(PAGE_BYTES);
        }
        let total_bytes = cur_page * PAGE_BYTES;
        debug_assert!(total_bytes < (1 << 22));
        debug_assert!((total_bytes >> PAGE_SHIFT) <= BASE_OFF);
        let need = total_bytes + 32;
        if buf.len() < need {
            buf.resize(need, 0);
        }
        // Populate f_lut inside buf[START_PAGE..cur_page].
        let mut p = START_PAGE;
        for (c, &cnt_u32) in counts.iter().enumerate() {
            let cnt = cnt_u32 as usize;
            if cnt == 0 {
                continue;
            }
            let pages = (3 * cnt).div_ceil(PAGE_BYTES);
            buf[p..p + pages].fill(c as u8);
            p += pages;
        }
        Self { pbyte, total_bytes }
    }

    #[inline]
    pub fn map_row(&self, counts: &[u32; 256], row: u32) -> u32 {
        let mut rem = row;
        for (c, &cnt) in counts.iter().enumerate() {
            if rem < cnt {
                return self.pbyte[c] + 3 * rem;
            }
            rem -= cnt;
        }
        unreachable!("row out of bounds")
    }
}

/// Column-route builder into single-base co-located `[f_lut: 3072 B | tt_u24]`.
#[inline(never)]
pub fn build_u24_coloc_col(ll: &[u8], counts: &[u32; 256], buf: &mut Vec<u8>) -> ColocU24Layout {
    let layout = ColocU24Layout::build_into(counts, buf);
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();
    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return layout;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;
    for &c in ll {
        if dst_off == b_end {
            cur_b += 1;
            while cur_b < 256 && counts[cur_b] == 0 {
                cur_b += 1;
            }
            dst_off = layout.pbyte[cur_b] as usize;
            b_end = dst_off + 3 * counts[cur_b] as usize;
        }
        let lf = next[c as usize];
        next[c as usize] = lf + 3;
        // SAFETY: `dst_off < b_end <= layout.total_bytes`, and `buf.len() >= total_bytes + 32`,
        // so writing 4 bytes at `dst_off` stays in bounds; the 4th byte is overwritten by the
        // next entry or lies inside page padding / tail slack.
        unsafe { (dst.add(dst_off) as *mut u32).write_unaligned(lf) };
        dst_off += 3;
    }
    layout
}

/// Pure AVX2 `v8_1store` `MaxRuns` (`(c << 24) | w`) builder into `[f_lut: 3072 B | tt_u24]`.
///
/// # Safety
/// Caller guarantees AVX2 support and that `maxruns` tiles `counts` with total rows `<= 900_000`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_coloc_maxruns_v8(
    maxruns: &[u32],
    counts: &[u32; 256],
    buf: &mut Vec<u8>,
) -> ColocU24Layout {
    use std::arch::x86_64::*;
    let layout = ColocU24Layout::build_into(counts, buf);
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return layout;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;

    let step8 = _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21);
    let inc24 = _mm256_set1_epi32(24);
    let pack12_128 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);
    let pack12_256 = _mm256_broadcastsi128_si256(pack12_128);
    let perm_idx = _mm256_setr_epi32(0, 1, 2, 4, 5, 6, 3, 7);

    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let len = (rec & 0x00ff_ffff) as usize;
        let mut lf_off = next[c];
        let step_bytes = 3 * len;
        next[c] = lf_off + step_bytes as u32;

        let end = dst_off + step_bytes;
        if end <= b_end {
            let mut v = _mm256_add_epi32(_mm256_set1_epi32(lf_off as i32), step8);
            let mut off = dst_off;
            loop {
                let packed = _mm256_shuffle_epi8(v, pack12_256);
                let compact = _mm256_permutevar8x32_epi32(packed, perm_idx);
                // SAFETY: `off < end <= b_end <= total_bytes` and `buf.len() >= total_bytes + 32`.
                _mm256_storeu_si256(dst.add(off) as *mut __m256i, compact);
                off += 24;
                if off >= end {
                    break;
                }
                v = _mm256_add_epi32(v, inc24);
            }
            dst_off = end;
        } else {
            let mut rem_bytes = step_bytes;
            while rem_bytes > 0 {
                if dst_off == b_end {
                    cur_b += 1;
                    while cur_b < 256 && counts[cur_b] == 0 {
                        cur_b += 1;
                    }
                    dst_off = layout.pbyte[cur_b] as usize;
                    b_end = dst_off + 3 * counts[cur_b] as usize;
                }
                let take_bytes = rem_bytes.min(b_end - dst_off);
                let take = take_bytes / 3;
                for _ in 0..take {
                    (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
                    dst_off += 3;
                    lf_off += 3;
                }
                rem_bytes -= take_bytes;
            }
        }
    }
    layout
}

/// Hybrid short-run + AVX2 `MaxRuns` builder into `[f_lut: 3072 B | tt_u24]`:
/// avoids 32-byte AVX2 `vpshufb + vpermd + store` on `len == 1` (single 4B store) and `len == 2`
/// (single 8B `u64` store), engaging 8-wide AVX2 `v8_1store` for `len >= 3`.
///
/// # Safety
/// Caller guarantees AVX2 support and that `maxruns` tiles `counts` with total rows `<= 900_000`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_coloc_maxruns_hyb(
    maxruns: &[u32],
    counts: &[u32; 256],
    buf: &mut Vec<u8>,
) -> ColocU24Layout {
    use std::arch::x86_64::*;
    let layout = ColocU24Layout::build_into(counts, buf);
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return layout;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;

    let step8 = _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21);
    let inc24 = _mm256_set1_epi32(24);
    let pack12_128 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);
    let pack12_256 = _mm256_broadcastsi128_si256(pack12_128);
    let perm_idx = _mm256_setr_epi32(0, 1, 2, 4, 5, 6, 3, 7);

    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let len = (rec & 0x00ff_ffff) as usize;
        let mut lf_off = next[c];
        let step_bytes = 3 * len;
        next[c] = lf_off + step_bytes as u32;

        let end = dst_off + step_bytes;
        if end <= b_end {
            if len == 1 {
                // SAFETY: `dst_off < b_end <= total_bytes` and `buf.len() >= total_bytes + 32`.
                (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
            } else if len == 2 {
                // Pack two 24-bit offsets into bytes 0..6 of a single 8-byte store.
                let w = (lf_off as u64) | (((lf_off + 3) as u64) << 24);
                (dst.add(dst_off) as *mut u64).write_unaligned(w);
            } else {
                let mut v = _mm256_add_epi32(_mm256_set1_epi32(lf_off as i32), step8);
                let mut off = dst_off;
                loop {
                    let packed = _mm256_shuffle_epi8(v, pack12_256);
                    let compact = _mm256_permutevar8x32_epi32(packed, perm_idx);
                    _mm256_storeu_si256(dst.add(off) as *mut __m256i, compact);
                    off += 24;
                    if off >= end {
                        break;
                    }
                    v = _mm256_add_epi32(v, inc24);
                }
            }
            dst_off = end;
        } else {
            let mut rem_bytes = step_bytes;
            while rem_bytes > 0 {
                if dst_off == b_end {
                    cur_b += 1;
                    while cur_b < 256 && counts[cur_b] == 0 {
                        cur_b += 1;
                    }
                    dst_off = layout.pbyte[cur_b] as usize;
                    b_end = dst_off + 3 * counts[cur_b] as usize;
                }
                let take_bytes = rem_bytes.min(b_end - dst_off);
                let take = take_bytes / 3;
                for _ in 0..take {
                    (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
                    dst_off += 3;
                    lf_off += 3;
                }
                rem_bytes -= take_bytes;
            }
        }
    }
    layout
}

/// Dispatch `MaxRuns` co-located `u24` builder (`hybrid = true` uses scalar short-run fast path).
#[inline]
pub fn build_u24_coloc_maxruns(
    maxruns: &[u32],
    counts: &[u32; 256],
    hybrid: bool,
    buf: &mut Vec<u8>,
) -> ColocU24Layout {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: `avx2` runtime feature verified above.
        return unsafe {
            if hybrid {
                build_u24_coloc_maxruns_hyb(maxruns, counts, buf)
            } else {
                build_u24_coloc_maxruns_v8(maxruns, counts, buf)
            }
        };
    }
    let _ = hybrid;
    let safe_l = crate::safe_ref::build_u24_coloc_maxruns_safe(maxruns, counts, buf);
    ColocU24Layout {
        pbyte: safe_l.pbyte,
        total_bytes: safe_l.total_bytes,
    }
}

#[cold]
#[inline(always)]
fn cold_mark() {}

/// Single-base co-located zero-spill 32-lane `_mm_prefetch` `u24` walk into `SegArena`
/// (`SEG_CHUNK = 512`, `TILE = 256`).
///
/// One single base pointer `base = buf.as_ptr()` addresses BOTH `f_lut[cur >> 10]` (`[0..3072)`)
/// AND `tt_u24[cur]` (`[3072..total_bytes)`) AND `_mm_prefetch(base + nr)`.
#[inline(never)]
pub fn walk_u24_coloc_flat<const UNROLL: usize>(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &ColocU24Layout,
    s: &mut SegArena,
    out: &mut Vec<u8>,
) {
    const { assert!(UNROLL == 4 || UNROLL == 8) };
    let orig_off = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        let base = buf.as_ptr();
        let mut off = orig_off;
        let mut m = n;
        for k in 0..n {
            // SAFETY: `off` is a valid byte offset in `[BASE_OFF, total_bytes)` and
            // `buf.len() >= total_bytes + 32`.
            let q = unsafe { (base.add(off as usize) as *const u32).read_unaligned() };
            let nr = q & U24_OFF_MASK;
            // SAFETY: `nr >> PAGE_SHIFT < BASE_OFF < buf.len()`.
            out[n - 1 - k] = unsafe { *base.add((nr >> PAGE_SHIFT) as usize) };
            off = nr;
            if off == orig_off {
                m = k + 1;
                break;
            }
        }
        crate::seg_arena::repeat_cycle_front(out, m);
        return;
    }

    let raw_starts = random_rows(n, SEGS - 1);
    s.starts.clear();
    s.starts.reserve(SEGS);
    for r in raw_starts {
        s.starts.push(layout.map_row(counts, r));
    }
    s.starts.push(orig_off);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &off in &s.starts {
        buf[off as usize + 2] |= 0x80;
    }
    s.reset_for(n, ns);

    let base = buf.as_ptr();
    let mut queued = 0usize;
    let mut lanes = [FlatLane::EMPTY; LANES];
    let mut rows = [0u32; LANES];

    // 1-step shifted take: read `nr_0 = tt[start_off]` without emitting yet; the loop emits
    // `base[cur >> 10]` unconditionally on every step, including the terminal marked step.
    let take = |seg: usize, s: &mut SegArena| -> FlatLane {
        let c = s.alloc_chunk(u32::MAX);
        s.head_chunk[seg] = c;
        let start_off = s.starts[seg] as usize;
        // SAFETY: `start_off` is in `[BASE_OFF, total_bytes)` and `buf.len() >= total_bytes + 32`.
        let q = unsafe { (base.add(start_off) as *const u32).read_unaligned() };
        FlatLane {
            row: q & U24_OFF_MASK,
            seg,
            chunk: c,
            off: 0,
            len: 0,
        }
    };

    for k in 0..LANES {
        lanes[k] = take(queued, s);
        rows[k] = lanes[k].row;
        #[cfg(target_arch = "x86_64")]
        // SAFETY: `rows[k]` is a valid byte offset inside `buf`.
        unsafe {
            _mm_prefetch::<_MM_HINT_T0>(base.add(rows[k] as usize) as *const i8);
        }
        queued += 1;
    }

    let mut tile = [[0u8; TILE]; LANES];
    let mut active_mask = u32::MAX;

    'full: loop {
        let mut st = [0usize; LANES];
        for j in 0..TILE {
            let mut marked = 0u32;
            let tp = tile.as_mut_ptr().cast::<u8>();
            let rp = rows.as_mut_ptr();
            macro_rules! step24 {
                ($k:expr) => {{
                    let k = $k;
                    // SAFETY: `k < LANES == 32`, `j < TILE`, `cur` is a valid byte offset in
                    // `[BASE_OFF, total_bytes)`, `cur >> PAGE_SHIFT < BASE_OFF`, and
                    // `buf.len() >= total_bytes + 32`.
                    unsafe {
                        let r = rp.add(k);
                        let cur = *r;
                        // Single `base` register: zero extra GPR, zero subtract, zero stack spill!
                        *tp.add(k * TILE + j) = *base.add((cur >> PAGE_SHIFT) as usize);
                        let q = (base.add(cur as usize) as *const u32).read_unaligned();
                        if q & U24_START_BIT != 0 {
                            cold_mark();
                            marked |= 1u32 << k;
                        } else {
                            let nr = q & U24_OFF_MASK;
                            *r = nr;
                            #[cfg(target_arch = "x86_64")]
                            _mm_prefetch::<_MM_HINT_T0>(base.add(nr as usize) as *const i8);
                        }
                    }
                }};
            }
            if UNROLL == 8 {
                let mut c = 0;
                while c < LANES {
                    step24!(c);
                    step24!(c + 1);
                    step24!(c + 2);
                    step24!(c + 3);
                    step24!(c + 4);
                    step24!(c + 5);
                    step24!(c + 6);
                    step24!(c + 7);
                    c += 8;
                }
            } else {
                let mut c = 0;
                while c < LANES {
                    step24!(c);
                    step24!(c + 1);
                    step24!(c + 2);
                    step24!(c + 3);
                    c += 4;
                }
            }
            while marked != 0 {
                let k = marked.trailing_zeros() as usize;
                marked &= marked - 1;
                // Include `j`: `tile[k][j]` holds `F[cur]` for the terminal marked step.
                lanes[k].flush_slice(s, &tile[k][st[k]..=j]);
                let end_off = rows[k];
                let seg = lanes[k].seg;
                s.seg_len[seg] = lanes[k].len;
                s.seg_next[seg] = s.starts.binary_search(&end_off).unwrap();
                if queued == ns {
                    active_mask &= !(1u32 << k);
                    for i in 0..LANES {
                        if i == k {
                            continue;
                        }
                        if (marked >> i) & 1 != 0 {
                            lanes[i].flush_slice(s, &tile[i][st[i]..=j]);
                            let seg_i = lanes[i].seg;
                            s.seg_len[seg_i] = lanes[i].len;
                            s.seg_next[seg_i] = s.starts.binary_search(&rows[i]).unwrap();
                            active_mask &= !(1u32 << i);
                        } else {
                            lanes[i].flush_slice(s, &tile[i][st[i]..=j]);
                            lanes[i].row = rows[i];
                        }
                    }
                    break 'full;
                }
                lanes[k] = take(queued, s);
                rows[k] = lanes[k].row;
                #[cfg(target_arch = "x86_64")]
                // SAFETY: `rows[k]` is a valid byte offset inside `buf`.
                unsafe {
                    _mm_prefetch::<_MM_HINT_T0>(base.add(rows[k] as usize) as *const i8);
                }
                queued += 1;
                st[k] = j + 1;
            }
        }
        for k in 0..LANES {
            lanes[k].flush_slice(s, &tile[k][st[k]..TILE]);
        }
    }

    // Parallel swap-remove tail drain for remaining active lanes.
    let mut live = [FlatLane::EMPTY; LANES];
    let mut live_len = 0usize;
    let mut m = active_mask;
    while m != 0 {
        let k = m.trailing_zeros() as usize;
        m &= m - 1;
        live[live_len] = lanes[k];
        live_len += 1;
    }
    while live_len > 0 {
        let mut i = 0;
        while i < live_len {
            let cur = live[i].row;
            // SAFETY: `cur` is in `[BASE_OFF, total_bytes)`, `cur >> PAGE_SHIFT < BASE_OFF`.
            let byte = unsafe { *base.add((cur >> PAGE_SHIFT) as usize) };
            let q = unsafe { (base.add(cur as usize) as *const u32).read_unaligned() };
            live[i].push_byte(s, byte);
            if q & U24_START_BIT != 0 {
                let seg = live[i].seg;
                s.seg_len[seg] = live[i].len;
                s.seg_next[seg] = s.starts.binary_search(&cur).unwrap();
                live_len -= 1;
                live[i] = live[live_len];
            } else {
                let nr = q & U24_OFF_MASK;
                live[i].row = nr;
                #[cfg(target_arch = "x86_64")]
                // SAFETY: `nr` is in `[BASE_OFF, total_bytes)`.
                unsafe {
                    _mm_prefetch::<_MM_HINT_T0>(base.add(nr as usize) as *const i8);
                }
                i += 1;
            }
        }
    }

    let first = s.starts.binary_search(&orig_off).unwrap();
    assemble_flat_reversed(s, first, n, out);
}

// ============================================================================
// Matched `C1_ref_u24_2ptr` control (reproducing `compact-lf-capability` 2-ptr TILE=64 Vec<Vec>)
// ============================================================================

#[derive(Default)]
pub struct RefVecScratch {
    pub starts: Vec<u32>,
    pub bufs: Vec<Vec<u8>>,
    pub next: Vec<usize>,
    pub f_lut: Vec<u8>,
}

impl RefVecScratch {
    pub fn allocated_bytes(&self) -> usize {
        self.starts.capacity() * 4
            + self.next.capacity() * std::mem::size_of::<usize>()
            + self.f_lut.capacity()
            + self.bufs.capacity() * std::mem::size_of::<Vec<u8>>()
            + self.bufs.iter().map(|b| b.capacity()).sum::<usize>()
    }
}

#[derive(Clone, Copy)]
struct RefLane {
    row: u32,
    seg: usize,
    p: *mut u8,
    end: *mut u8,
}

/// Matched 2-pointer `u24_p1024` reference (`TILE = 64`, separate `f_lut` slice, `Vec<Vec<u8>>`).
#[inline(never)]
pub fn walk_u24_ref_2ptr(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &ColocU24Layout,
    s: &mut RefVecScratch,
    out: &mut Vec<u8>,
) {
    const REF_TILE: usize = 64;
    // Copy f_lut into separate Vec to reproduce the 2-pointer register layout of compact-lf.
    s.f_lut.clear();
    s.f_lut.extend_from_slice(&buf[..BASE_OFF]);

    let orig_off = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        let t = buf.as_ptr();
        let mut off = orig_off;
        let mut m = n;
        for k in 0..n {
            let q = unsafe { (t.add(off as usize) as *const u32).read_unaligned() };
            let nr = q & U24_OFF_MASK;
            out[n - 1 - k] = s.f_lut[(nr >> PAGE_SHIFT) as usize];
            off = nr;
            if off == orig_off {
                m = k + 1;
                break;
            }
        }
        crate::seg_arena::repeat_cycle_front(out, m);
        return;
    }

    let raw_starts = random_rows(n, SEGS - 1);
    s.starts.clear();
    s.starts.reserve(SEGS);
    for r in raw_starts {
        s.starts.push(layout.map_row(counts, r));
    }
    s.starts.push(orig_off);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &off in &s.starts {
        buf[off as usize + 2] |= 0x80;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);

    let t = buf.as_ptr();
    let flut = s.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |off: u32| starts.binary_search(&off).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> RefLane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(starts[seg] as usize) as *const u32).read_unaligned() };
        RefLane {
            row: q & U24_OFF_MASK,
            seg,
            p: base,
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &RefLane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut RefLane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };
    let flush = |l: &mut RefLane, row: &[u8; REF_TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [RefLane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; LANES];
    let mut rows = [0u32; LANES];
    for k in 0..LANES {
        lanes[k] = take(queued, bufs);
        rows[k] = lanes[k].row;
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch::<_MM_HINT_T0>(t.add(rows[k] as usize) as *const i8);
        }
        queued += 1;
    }
    let mut tile = [[0u8; REF_TILE]; LANES];
    'full: loop {
        let mut room = cap - 1;
        for l in lanes.iter_mut() {
            if l.p == l.end {
                grow(l, bufs);
            }
            room = room.min(unsafe { l.end.offset_from(l.p) } as usize);
        }
        let mut done = 0;
        while done < room {
            let w = (room - done).min(REF_TILE);
            let mut st = [0usize; LANES];
            for j in 0..w {
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                macro_rules! sstep24 {
                    ($k:expr) => {{
                        let k = $k;
                        unsafe {
                            let r = rows.get_unchecked_mut(k);
                            let cur = *r;
                            *tp.add(k * REF_TILE + j) = *flut.add((cur >> PAGE_SHIFT) as usize);
                            let q = (t.add(cur as usize) as *const u32).read_unaligned();
                            if q & U24_START_BIT != 0 {
                                marked |= 1 << k;
                            } else {
                                let nr = q & U24_OFF_MASK;
                                *r = nr;
                                #[cfg(target_arch = "x86_64")]
                                _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                            }
                        }
                    }};
                }
                let mut c = 0;
                while c + 8 <= LANES {
                    sstep24!(c);
                    sstep24!(c + 1);
                    sstep24!(c + 2);
                    sstep24!(c + 3);
                    sstep24!(c + 4);
                    sstep24!(c + 5);
                    sstep24!(c + 6);
                    sstep24!(c + 7);
                    c += 8;
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j + 1);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..LANES {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    #[cfg(target_arch = "x86_64")]
                    unsafe {
                        _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8);
                    }
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..LANES {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    for l in lanes.iter_mut() {
        if next[l.seg] != usize::MAX {
            continue;
        }
        loop {
            if l.p == l.end {
                grow(l, bufs);
            }
            let cur = l.row;
            let byte = unsafe { *flut.add((cur >> PAGE_SHIFT) as usize) };
            let q = unsafe { (t.add(cur as usize) as *const u32).read_unaligned() };
            unsafe {
                *l.p = byte;
                l.p = l.p.add(1);
            }
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                break;
            }
            l.row = q & U24_OFF_MASK;
        }
    }

    // Reverse-assemble from Vec<Vec<u8>> with exact short-cycle forward repeat.
    out.clear();
    out.reserve(n);
    let dst_base = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
    let first = seg_of(orig_off);
    let mut cycle_len = 0usize;
    let mut c_it = first;
    loop {
        cycle_len += bufs[c_it].len();
        c_it = next[c_it];
        if c_it == first || cycle_len >= n {
            break;
        }
    }
    let m = cycle_len.min(n);
    let mut pos = m;
    let mut cur = first;
    while pos > 0 {
        let b = &bufs[cur];
        let len = b.len().min(pos);
        pos -= len;
        // SAFETY: `pos + len <= m <= n <= out.capacity()`.
        unsafe { crate::seg_arena::reverse_copy_fast(&b[..len], dst_base.add(pos)) };
        cur = next[cur];
        if cur == first {
            break;
        }
    }
    // SAFETY: `out[0..m]` was initialized above.
    unsafe { out.set_len(m) };
    if m < n {
        out.resize(n, 0);
        let mut filled = m;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}
