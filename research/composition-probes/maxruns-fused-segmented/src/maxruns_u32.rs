//! Zero-`CAP=127` AVX2 monotonic `MaxRuns` (`(c << 24) | w`) `u32` LF table builders and
//! post-#2341 `512 B` flat-arena `TILE = 256` 32-lane software-prefetched `Segmented` walker.

use crate::seg_arena::{
    assemble_flat_reversed, random_rows, FlatLane, SegArena, LANES, SEGS, TILE,
};

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};

/// Compute exclusive prefix sums of `counts`.
#[inline]
pub fn prefix_sums(counts: &[u32; 256]) -> [u32; 256] {
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    next
}

/// Column-route `u32` LF table builder (`tt[i] = (LF(i) << 8) | L[i]`).
#[inline(never)]
pub fn build_u32_col(ll: &[u8], counts: &[u32; 256], tt: &mut Vec<u32>) {
    let n = ll.len();
    tt.clear();
    tt.reserve(n + 8);
    let mut next = prefix_sums(counts);
    let dst = tt.as_mut_ptr();
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        // SAFETY: `tt` reserved `n + 8` elements and `i < n`.
        unsafe { *dst.add(i) = (lf << 8) | c as u32 };
    }
    // SAFETY: all `n` slots `[0..n)` were initialized above.
    unsafe { tt.set_len(n) };
}

/// Scalar portable `MaxRuns` (`(c << 24) | w`) `u32` LF table builder.
#[inline(never)]
pub fn fill_from_maxruns_u32_scalar(
    maxruns: &[u32],
    counts: &[u32; 256],
    n: usize,
    tt: &mut Vec<u32>,
) {
    tt.clear();
    tt.reserve(n + 8);
    let mut next = prefix_sums(counts);
    let dst = tt.as_mut_ptr();
    let mut q = 0usize;
    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let len = (rec & 0x00ff_ffff) as usize;
        let base = next[c];
        next[c] = base + len as u32;
        for cur in (base..).take(len) {
            // SAFETY: valid maxruns tile `[0..n)` and `tt` reserved `n + 8`.
            unsafe { *dst.add(q) = (cur << 8) | c as u32 };
            q += 1;
        }
    }
    debug_assert_eq!(q, n);
    // SAFETY: all `n` slots `[0..n)` were initialized.
    unsafe { tt.set_len(n) };
}

/// Pure AVX2 8-wide monotonic `MaxRuns` (`(c << 24) | w`) `u32` LF table builder (zero `CAP=127`
/// splitting). Mirrors `src/runs.rs::fill_avx2_trusted` over unpacked `u32` maximal runs.
///
/// # Safety
/// Caller guarantees AVX2 support and that `maxruns` tiles `[0..n)` matching `counts`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn fill_from_maxruns_u32_avx2(
    maxruns: &[u32],
    counts: &[u32; 256],
    n: usize,
    tt: &mut Vec<u32>,
) {
    use std::arch::x86_64::*;
    tt.clear();
    tt.reserve(n + 8);
    let mut next = prefix_sums(counts);
    let out = tt.as_mut_ptr();
    let lanes = _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792);
    let step = _mm256_set1_epi32(2048);
    let mut q = 0usize;
    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let len = (rec & 0x00ff_ffff) as usize;
        let cur = next[c];
        next[c] = cur + len as u32;
        let e = (c as u32) | (cur << 8);
        let mut v = _mm256_add_epi32(_mm256_set1_epi32(e as i32), lanes);
        let end = q + len;
        let mut w = q;
        loop {
            // SAFETY: valid maxruns have `len >= 1` and `end <= n`, so `w + 8 <= n + 7 < n + 8`.
            _mm256_storeu_si256(out.add(w) as *mut __m256i, v);
            w += 8;
            if w >= end {
                break;
            }
            v = _mm256_add_epi32(v, step);
        }
        q = end;
    }
    debug_assert_eq!(q, n);
    // SAFETY: every slot in `[0..n)` was initialized (slack past `end` overwritten by later runs
    // or truncated past `n`).
    tt.set_len(n);
}

/// Hybrid short-run + AVX2 `MaxRuns` `u32` LF table builder: single 4B scalar store for `len == 1`
/// (avoiding 32B overlapping stores on singletons), 8B store for `len == 2`, AVX2 8-wide for `>= 3`.
///
/// # Safety
/// Caller guarantees AVX2 support and that `maxruns` tiles `[0..n)` matching `counts`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn fill_from_maxruns_u32_hyb(
    maxruns: &[u32],
    counts: &[u32; 256],
    n: usize,
    tt: &mut Vec<u32>,
) {
    use std::arch::x86_64::*;
    tt.clear();
    tt.reserve(n + 8);
    let mut next = prefix_sums(counts);
    let out = tt.as_mut_ptr();
    let lanes = _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792);
    let step = _mm256_set1_epi32(2048);
    let mut q = 0usize;
    for &rec in maxruns {
        let c = (rec >> 24) as usize;
        let len = (rec & 0x00ff_ffff) as usize;
        let cur = next[c];
        next[c] = cur + len as u32;
        let e = (c as u32) | (cur << 8);
        if len == 1 {
            *out.add(q) = e;
            q += 1;
        } else if len == 2 {
            *out.add(q) = e;
            *out.add(q + 1) = e + 256;
            q += 2;
        } else {
            let mut v = _mm256_add_epi32(_mm256_set1_epi32(e as i32), lanes);
            let end = q + len;
            let mut w = q;
            loop {
                _mm256_storeu_si256(out.add(w) as *mut __m256i, v);
                w += 8;
                if w >= end {
                    break;
                }
                v = _mm256_add_epi32(v, step);
            }
            q = end;
        }
    }
    debug_assert_eq!(q, n);
    tt.set_len(n);
}

/// Dispatch `MaxRuns` `u32` fill using AVX2 when available.
#[inline]
pub fn fill_from_maxruns_u32(
    maxruns: &[u32],
    counts: &[u32; 256],
    n: usize,
    hybrid: bool,
    tt: &mut Vec<u32>,
) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: `avx2` runtime feature verified above; caller guarantees `maxruns` tiles `n`.
        unsafe {
            if hybrid {
                fill_from_maxruns_u32_hyb(maxruns, counts, n, tt);
            } else {
                fill_from_maxruns_u32_avx2(maxruns, counts, n, tt);
            }
        }
        return;
    }
    let _ = hybrid;
    fill_from_maxruns_u32_scalar(maxruns, counts, n, tt);
}

/// 32-lane software-prefetched `u32` LF walk into `SegArena` (`SEG_CHUNK = 512`, `TILE = 256`),
/// followed by AVX2 reverse-assembly into `out`.
#[inline(never)]
pub fn walk_u32_flat(tt: &mut [u32], n: usize, orig_ptr: u32, s: &mut SegArena, out: &mut Vec<u8>) {
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        let start = orig_ptr as usize;
        let mut r = start;
        let mut m = n;
        for k in 0..n {
            let q = tt[r];
            out[n - 1 - k] = q as u8;
            r = (q >> 8) as usize;
            if r == start {
                m = k + 1;
                break;
            }
        }
        crate::seg_arena::repeat_cycle_front(out, m);
        return;
    }

    const START: u32 = 1 << 31;
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        tt[r as usize] |= START;
    }
    s.reset_for(n, ns);

    let t = tt.as_ptr();
    let mut queued = 0usize;
    let mut lanes = [FlatLane::EMPTY; LANES];
    let mut rows = [0u32; LANES];

    let take = |seg: usize, s: &mut SegArena| -> FlatLane {
        let c = s.alloc_chunk(u32::MAX);
        s.head_chunk[seg] = c;
        let start_row = s.starts[seg] as usize;
        // SAFETY: `start_row < n == tt.len()`.
        let q = unsafe { *t.add(start_row) } & !START;
        let base = c as usize * crate::seg_arena::SEG_CHUNK;
        // SAFETY: `c` was just allocated, so `base < s.arena.len()`.
        unsafe { *s.arena.as_mut_ptr().add(base) = q as u8 };
        FlatLane {
            row: q >> 8,
            seg,
            chunk: c,
            off: 1,
            len: 1,
        }
    };

    for k in 0..LANES {
        lanes[k] = take(queued, s);
        rows[k] = lanes[k].row;
        #[cfg(target_arch = "x86_64")]
        // SAFETY: `rows[k] < n == tt.len()`.
        unsafe {
            _mm_prefetch::<_MM_HINT_T0>(t.add(rows[k] as usize) as *const i8);
        }
        queued += 1;
    }

    let mut tile = [[0u8; TILE]; LANES];
    let mut active_mask = u32::MAX; // all 32 lanes active

    'full: loop {
        let mut st = [0usize; LANES];
        for j in 0..TILE {
            let mut marked = 0u32;
            let tp = tile.as_mut_ptr().cast::<u8>();
            let rp = rows.as_mut_ptr();
            macro_rules! step32 {
                ($k:expr) => {{
                    let k = $k;
                    // SAFETY: `k < LANES == 32`, `j < TILE`, `*r < n == tt.len()`.
                    unsafe {
                        let r = rp.add(k);
                        let q = *t.add(*r as usize);
                        if q & START != 0 {
                            marked |= 1u32 << k;
                        } else {
                            *tp.add(k * TILE + j) = q as u8;
                            let nr = q >> 8;
                            *r = nr;
                            #[cfg(target_arch = "x86_64")]
                            _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                        }
                    }
                }};
            }
            let mut c = 0;
            while c < LANES {
                step32!(c);
                step32!(c + 1);
                step32!(c + 2);
                step32!(c + 3);
                step32!(c + 4);
                step32!(c + 5);
                step32!(c + 6);
                step32!(c + 7);
                c += 8;
            }
            while marked != 0 {
                let k = marked.trailing_zeros() as usize;
                marked &= marked - 1;
                lanes[k].flush_slice(s, &tile[k][st[k]..j]);
                let end_row = rows[k];
                let seg = lanes[k].seg;
                s.seg_len[seg] = lanes[k].len;
                s.seg_next[seg] = s.starts.binary_search(&end_row).unwrap();
                if queued == ns {
                    active_mask &= !(1u32 << k);
                    for i in 0..LANES {
                        if i == k {
                            continue;
                        }
                        if (marked >> i) & 1 != 0 {
                            lanes[i].flush_slice(s, &tile[i][st[i]..j]);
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
                // SAFETY: `rows[k] < n`.
                unsafe {
                    _mm_prefetch::<_MM_HINT_T0>(t.add(rows[k] as usize) as *const i8);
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
    let mut live: [FlatLane; LANES] = [FlatLane::EMPTY; LANES];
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
            let r = live[i].row;
            // SAFETY: `r < n == tt.len()`.
            let q = unsafe { *t.add(r as usize) };
            if q & START != 0 {
                let seg = live[i].seg;
                s.seg_len[seg] = live[i].len;
                s.seg_next[seg] = s.starts.binary_search(&r).unwrap();
                live_len -= 1;
                live[i] = live[live_len];
            } else {
                live[i].push_byte(s, q as u8);
                let nr = q >> 8;
                live[i].row = nr;
                #[cfg(target_arch = "x86_64")]
                // SAFETY: `nr < n == tt.len()`.
                unsafe {
                    _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                }
                i += 1;
            }
        }
    }

    let first = s.starts.binary_search(&orig_ptr).unwrap();
    assemble_flat_reversed(s, first, n, out);
}
