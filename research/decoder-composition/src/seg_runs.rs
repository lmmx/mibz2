#![deny(unsafe_op_in_unsafe_fn)]
//! Zero-`syms`, zero-`ll`, zero-cap-127-split run-route Segmented inverse BWT:
//! consumes packed `(c << 24) | width` maximal runs from `ChunkMtf`, builds `tt: Vec<u32>`
//! directly via 8-wide AVX2 stores (`fill_packed_runs_avx2`), and runs production's 32-lane
//! `room_segments` backward walk + AVX2 reverse assembly.

use crate::chunk_mtf::ChunkTarget;
use crate::huff::SinkStop;
use mibz2::Kernels;

const START: u32 = 1 << 31;
const LINK: u32 = !START;
const FLAGGED_LANES: usize = 32;
const FLAGGED_SEGMENTS: usize = 512;
const MIN_SEGMENTED: usize = 1 << 16;
const TILE: usize = 256;

/// Target receiving packed `(c << 24) | width` maximal runs directly from `ChunkMtf` (no cap-127
/// splitting, no `syms: Vec<u16>`, no `ll: Vec<u8>`).
pub struct PackedRunsTarget<'a> {
    pub runs: &'a mut Vec<u32>,
    pub counts: &'a mut [u32; 256],
}

impl<'a> PackedRunsTarget<'a> {
    pub fn new(runs: &'a mut Vec<u32>, counts: &'a mut [u32; 256]) -> Self {
        runs.clear();
        counts.fill(0);
        Self { runs, counts }
    }
}

impl ChunkTarget for PackedRunsTarget<'_> {
    #[inline(always)]
    fn run(&mut self, c: u8, width: u32) {
        self.counts[usize::from(c)] += width;
        self.runs.push(((c as u32) << 24) | width);
    }

    #[inline(never)]
    fn batch(&mut self, runs: &[u32], _injective: bool) {
        self.runs.extend_from_slice(runs);
        for &packed in runs {
            let c = (packed >> 24) as usize;
            let w = packed & 0x00FF_FFFF;
            self.counts[c] += w;
        }
    }

    #[inline(always)]
    fn after_chunk(&mut self, _n: u64, _recs: usize, _chunks_seen: usize) -> Result<(), SinkStop> {
        Ok(())
    }
}

#[derive(Default)]
pub struct LocalSegScratch {
    pub tt: Vec<u32>,
    pub starts: Vec<u32>,
    pub bufs: Vec<Vec<u8>>,
    pub next: Vec<usize>,
    pub seg_chain: Vec<usize>,
    pub rev_tmp: Vec<u8>,
    pub first: usize,
    pub n: usize,
}

impl LocalSegScratch {
    pub fn scratch_bytes(&self) -> usize {
        self.tt.capacity() * 4
            + self.starts.capacity() * 4
            + self.bufs.iter().map(Vec::capacity).sum::<usize>()
            + self.next.capacity() * std::mem::size_of::<usize>()
            + self.seg_chain.capacity() * std::mem::size_of::<usize>()
            + self.rev_tmp.capacity()
    }
}

/// Fill LF table `tt` directly from packed `(c << 24) | width` maximal runs using 8-wide AVX2 stores.
pub fn fill_and_walk_packed_runs(
    runs: &[u32],
    counts: &[u32; 256],
    n: usize,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut LocalSegScratch,
    k: Kernels,
) {
    debug_assert!(n < (1 << 24) && (orig_ptr as usize) < n);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    debug_assert_eq!(cum as usize, n);

    s.tt.clear();
    #[cfg(target_arch = "x86_64")]
    if k.avx2() {
        // SAFETY: `k.avx2()` guarantees AVX2; `runs` tiles `[0, n)` with `counts` exact.
        unsafe { fill_packed_avx2(runs, n, next, &mut s.tt) };
    } else {
        fill_packed_scalar(runs, n, next, &mut s.tt);
    }
    #[cfg(not(target_arch = "x86_64"))]
    fill_packed_scalar(runs, n, next, &mut s.tt);

    if n < MIN_SEGMENTED {
        walk_back_plain(&s.tt, orig_ptr, out);
    } else {
        room_segments_back::<FLAGGED_LANES>(orig_ptr, s, FLAGGED_SEGMENTS);
        assemble_reversed(s, out, k);
    }
}

fn fill_packed_scalar(runs: &[u32], n: usize, mut next: [u32; 256], tt: &mut Vec<u32>) {
    tt.reserve(n);
    for &packed in runs {
        let c = (packed >> 24) as usize;
        let len = packed & 0x00FF_FFFF;
        let e = (c as u32) | (next[c] << 8);
        tt.extend((0..len).map(|j| e + (j << 8)));
        next[c] += len;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fill_packed_avx2(runs: &[u32], n: usize, mut next: [u32; 256], tt: &mut Vec<u32>) {
    use std::arch::x86_64::*;
    tt.reserve(n + 8);
    assert!(tt.capacity() >= n + 8);
    let out = tt.as_mut_ptr();
    let lanes = _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792);
    let step = _mm256_set1_epi32(2048);
    let mut q = 0usize;
    for &packed in runs {
        let c = (packed >> 24) as usize;
        let len = (packed & 0x00FF_FFFF) as usize;
        if len == 0 {
            continue;
        }
        let e = (c as u32) | (next[c] << 8);
        let mut v = _mm256_add_epi32(_mm256_set1_epi32(e as i32), lanes);
        let mut w = q;
        let end = q + len;
        loop {
            // SAFETY: w < end <= n, so w + 8 <= n + 7 < n + 8 reserved capacity.
            unsafe { _mm256_storeu_si256(out.add(w) as *mut __m256i, v) };
            w += 8;
            if w >= end {
                break;
            }
            v = _mm256_add_epi32(v, step);
        }
        next[c] += len as u32;
        q = end;
    }
    debug_assert_eq!(q, n);
    // SAFETY: all `n` entries in `0..n` were initialized above.
    unsafe { tt.set_len(n) };
}

fn repeat_cycle<T: Copy>(out: &mut [T], m: usize) {
    let n = out.len();
    if m == 0 || m >= n {
        return;
    }
    out.copy_within(n - m.., 0);
    let mut have = m;
    while have < n {
        let take = have.min(n - have);
        out.copy_within(..take, have);
        have += take;
    }
}

fn walk_back_plain(t: &[u32], orig_ptr: u32, out: &mut Vec<u8>) {
    let n = t.len();
    out.clear();
    out.resize(n, 0);
    let mut i = orig_ptr as usize;
    let mut m = n;
    for k in 0..n {
        let e = t[i];
        out[n - 1 - k] = e as u8;
        i = (e >> 8) as usize;
        if i == orig_ptr as usize {
            m = k + 1;
            break;
        }
    }
    repeat_cycle(out, m);
}

#[derive(Clone, Copy)]
struct Lane {
    row: u32,
    seg: usize,
    p: *mut u8,
    end: *mut u8,
}

fn random_rows(n: usize, m: usize, rows: &mut Vec<u32>) {
    rows.clear();
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    rows.extend((0..m).map(|_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as u32
    }));
}

#[inline(always)]
fn prefetch_t0(t: *const u32, row: u32) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
        _mm_prefetch::<_MM_HINT_T0>(t.wrapping_add(row as usize) as *const i8);
    }
}

#[inline(never)]
fn room_segments_back<const L: usize>(orig_ptr: u32, s: &mut LocalSegScratch, segments: usize) {
    let n = s.tt.len();
    assert!(n <= 1 << 23 && (orig_ptr as usize) < n);
    let r0 = orig_ptr;
    random_rows(n, segments - 1, &mut s.starts);
    s.starts.push(r0);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        s.tt[r as usize] |= START;
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let starts = &s.starts;
    let seg_of = move |row: u32| starts.binary_search(&row).unwrap_or(usize::MAX);
    let t = s.tt.as_ptr();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = move |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { *t.add(starts[seg] as usize) } & LINK;
        unsafe { *base = q as u8 };
        Lane {
            row: q >> 8,
            seg,
            p: unsafe { base.add(1) },
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = move |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        unsafe { b.set_len(l.p.offset_from(b.as_ptr()) as usize) };
        next[l.seg] = seg_of(l.row);
    };
    let grow = |l: &mut Lane, bufs: &mut Vec<Vec<u8>>| {
        let b = &mut bufs[l.seg];
        let len = unsafe { l.p.offset_from(b.as_ptr()) } as usize;
        unsafe { b.set_len(len) };
        b.reserve(b.capacity());
        l.p = unsafe { b.as_mut_ptr().add(len) };
        l.end = unsafe { b.as_mut_ptr().add(b.capacity()) };
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    let mut active = 0;
    while active < L && queued < ns {
        lanes[active] = take(queued, bufs);
        prefetch_t0(t, lanes[active].row);
        queued += 1;
        active += 1;
    }

    if active == L {
        let mut rows = [0u32; L];
        for (k, l) in lanes.iter().enumerate() {
            rows[k] = l.row;
        }
        let mut tile = [[0u8; TILE]; L];
        let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
            let len = to - from;
            unsafe {
                std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
                l.p = l.p.add(len);
            }
        };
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
                let w = (room - done).min(TILE);
                let mut st = [0usize; L];
                for j in 0..w {
                    let rs = &mut rows;
                    let mut marked: u64 = 0;
                    let tp = tile.as_mut_ptr().cast::<u8>();
                    macro_rules! sstep {
                        ($k:expr) => {{
                            let k = $k;
                            unsafe {
                                let r = rs.get_unchecked_mut(k);
                                let q = *t.add(*r as usize);
                                if q & START != 0 {
                                    marked |= 1 << k;
                                } else {
                                    *tp.add(k * TILE + j) = q as u8;
                                    *r = q >> 8;
                                    prefetch_t0(t, q >> 8);
                                }
                            }
                        }};
                    }
                    let mut c = 0;
                    while c + 8 <= L {
                        sstep!(c);
                        sstep!(c + 1);
                        sstep!(c + 2);
                        sstep!(c + 3);
                        sstep!(c + 4);
                        sstep!(c + 5);
                        sstep!(c + 6);
                        sstep!(c + 7);
                        c += 8;
                    }
                    while c < L {
                        sstep!(c);
                        c += 1;
                    }
                    while marked != 0 {
                        let k = marked.trailing_zeros() as usize;
                        marked &= marked - 1;
                        let l = &mut lanes[k];
                        l.row = rs[k];
                        flush(l, &tile[k], st[k], j);
                        finish(l, bufs, next);
                        if queued == ns {
                            for (i, li) in lanes.iter_mut().enumerate() {
                                li.row = rs[i];
                                if i != k {
                                    let waiting = marked >> i & 1 != 0;
                                    flush(li, &tile[i], st[i], j + usize::from(!waiting));
                                }
                            }
                            break 'full;
                        }
                        *l = take(queued, bufs);
                        rs[k] = l.row;
                        prefetch_t0(t, l.row);
                        queued += 1;
                        st[k] = j + 1;
                    }
                }
                for (k, l) in lanes.iter_mut().enumerate() {
                    flush(l, &tile[k], st[k], w);
                }
                done += w;
            }
        }
    }

    let mut live: Vec<Lane> = lanes[..active]
        .iter()
        .copied()
        .filter(|l| l.seg != usize::MAX && next[l.seg] == usize::MAX)
        .collect();
    for l in live.iter_mut() {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { *t.add(l.row as usize) };
            if q & START != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            l.row = q >> 8;
            prefetch_t0(t, l.row);
            unsafe {
                *l.p = q as u8;
                l.p = l.p.add(1);
            }
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &r in starts {
        s.tt[r as usize] &= LINK;
    }
    s.first = seg_of(r0);
    s.n = n;
}

#[inline(always)]
unsafe fn reverse_copy_scalar(src: *const u8, dst: *mut u8, len: usize) {
    let mut i = 0usize;
    while i + 8 <= len {
        unsafe {
            let w = (src.add(i) as *const u64).read_unaligned().swap_bytes();
            (dst.add(len - i - 8) as *mut u64).write_unaligned(w);
        }
        i += 8;
    }
    while i < len {
        unsafe { *dst.add(len - 1 - i) = *src.add(i) };
        i += 1;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn reverse_copy_avx2(src: *const u8, dst: *mut u8, len: usize) {
    use core::arch::x86_64::*;
    let rev = _mm256_setr_epi8(
        15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6,
        5, 4, 3, 2, 1, 0,
    );
    let mut i = 0usize;
    while i + 32 <= len {
        unsafe {
            let v = _mm256_loadu_si256(src.add(i) as *const __m256i);
            let s = _mm256_shuffle_epi8(v, rev);
            let r = _mm256_permute2x128_si256::<0x01>(s, s);
            _mm256_storeu_si256(dst.add(len - i - 32) as *mut __m256i, r);
        }
        i += 32;
    }
    if i < len {
        unsafe { reverse_copy_scalar(src.add(i), dst, len - i) };
    }
}

fn assemble_reversed(s: &LocalSegScratch, out: &mut Vec<u8>, k: Kernels) {
    let n = s.n;
    out.clear();
    out.reserve(n);
    let dst = &mut out.spare_capacity_mut()[..n];
    let mut at = n;
    let mut seg = s.first;
    while at > 0 {
        let b = &s.bufs[seg];
        let len = b.len().min(at);
        at -= len;
        let d = dst[at..at + len].as_mut_ptr().cast::<u8>();
        #[cfg(target_arch = "x86_64")]
        if k.avx2() && len >= 32 {
            unsafe { reverse_copy_avx2(b.as_ptr(), d, len) };
        } else {
            unsafe { reverse_copy_scalar(b.as_ptr(), d, len) };
        }
        #[cfg(not(target_arch = "x86_64"))]
        unsafe {
            reverse_copy_scalar(b.as_ptr(), d, len);
        }
        seg = s.next[seg];
        if seg == s.first {
            break;
        }
    }
    assert!(at < n || n == 0);
    repeat_cycle(dst, n - at);
    unsafe { out.set_len(n) };
}

/// Fused V7b Segmented post-walk: reverses each segment in forward block order (`seg_chain.rev()`)
/// into a reused L1d-hot `s.rev_tmp` buffer and streams directly into `RleCrcStream`, eliminating
/// `900 KiB` `ws.buf` materialisation and cold L2/L3 CRC32 reads. Falls back to `assemble_reversed`
/// on periodic cycles (`total_len < n`).
fn assemble_to_rle_crc(
    s: &mut LocalSegScratch,
    fallback_buf: &mut Vec<u8>,
    final_out: &mut Vec<u8>,
    k: Kernels,
) -> Result<u32, mibz2::ErrorKind> {
    let n = s.n;
    s.seg_chain.clear();
    let mut rem = n;
    let mut seg = s.first;
    while rem > 0 {
        let len = s.bufs[seg].len().min(rem);
        s.seg_chain.push(seg);
        rem -= len;
        seg = s.next[seg];
        if seg == s.first {
            break;
        }
    }
    if rem > 0 {
        // Rare periodic cycle (`m < n`): exact fallback through `assemble_reversed`.
        assemble_reversed(s, fallback_buf, k);
        let from = final_out.len();
        mibz2::rle::unrle(&fallback_buf[..n], final_out, k)?;
        return Ok(mibz2::crc::crc32(&final_out[from..], k));
    }

    final_out.reserve(n);
    let mut rle = crate::rle_crc::RleCrcStream::new(k);
    let mut written = 0usize;
    let chain_len = s.seg_chain.len();
    for idx in (0..chain_len).rev() {
        let seg_id = s.seg_chain[idx];
        let b = &s.bufs[seg_id];
        let len = b.len().min(n - written);
        if len == 0 {
            continue;
        }
        if s.rev_tmp.capacity() < len {
            s.rev_tmp.reserve(len - s.rev_tmp.len());
        }
        let d = s.rev_tmp.as_mut_ptr();
        #[cfg(target_arch = "x86_64")]
        if k.avx2() && len >= 32 {
            // SAFETY: `k.avx2()` verified; `b` has >= `len` bytes and `rev_tmp` has >= `len` cap.
            unsafe { reverse_copy_avx2(b.as_ptr(), d, len) };
        } else {
            // SAFETY: `b` has >= `len` bytes and `rev_tmp` has >= `len` cap.
            unsafe { reverse_copy_scalar(b.as_ptr(), d, len) };
        }
        #[cfg(not(target_arch = "x86_64"))]
        unsafe {
            reverse_copy_scalar(b.as_ptr(), d, len);
        }
        // SAFETY: `0..len` was just initialized above.
        unsafe { s.rev_tmp.set_len(len) };
        rle.push(&s.rev_tmp[..len], final_out)?;
        written += len;
    }
    debug_assert_eq!(written, n);
    rle.finish()
}

fn fill_u16_scalar(runs: &[u16], n: usize, mut next: [u32; 256], tt: &mut Vec<u32>) {
    tt.reserve(n);
    for &x in runs {
        let c = (x >> 8) as usize;
        let len = (x & 0xff) as u32;
        let e = (c as u32) | (next[c] << 8);
        tt.extend((0..len).map(|j| e + (j << 8)));
        next[c] += len;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fill_u16_avx2(runs: &[u16], n: usize, mut next: [u32; 256], tt: &mut Vec<u32>) {
    use std::arch::x86_64::*;
    tt.reserve(n + 8);
    assert!(tt.capacity() >= n + 8);
    let out = tt.as_mut_ptr();
    let lanes = _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792);
    let step = _mm256_set1_epi32(2048);
    let mut q = 0usize;
    for &x in runs {
        let c = (x >> 8) as usize;
        let len = (x & 0xff) as usize;
        let cur = next[c];
        next[c] = cur + len as u32;
        let e = (c as u32) | (cur << 8);
        let mut v = _mm256_add_epi32(_mm256_set1_epi32(e as i32), lanes);
        let mut w = q;
        let end = q + len;
        loop {
            // SAFETY: `1 <= len` and `end <= n`, so `w + 8 <= n + 7 < n + 8` reserved capacity.
            unsafe { _mm256_storeu_si256(out.add(w) as *mut __m256i, v) };
            w += 8;
            if w >= end {
                break;
            }
            v = _mm256_add_epi32(v, step);
        }
        q = end;
    }
    debug_assert_eq!(q, n);
    // SAFETY: all `n` entries in `0..n` were initialized above.
    unsafe { tt.set_len(n) };
}

fn fill_tt_from_u16_runs(runs: &[u16], counts: &[u32; 256], n: usize, s: &mut LocalSegScratch, k: Kernels) {
    debug_assert!(n < (1 << 24));
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    debug_assert_eq!(cum as usize, n);
    s.tt.clear();
    #[cfg(target_arch = "x86_64")]
    if k.avx2() {
        // SAFETY: `k.avx2()` guarantees AVX2; `runs` tiles `[0, n)` with `1 <= len <= 127`.
        unsafe { fill_u16_avx2(runs, n, next, &mut s.tt) };
    } else {
        fill_u16_scalar(runs, n, next, &mut s.tt);
    }
    #[cfg(not(target_arch = "x86_64"))]
    fill_u16_scalar(runs, n, next, &mut s.tt);
}

/// V7a: trusted `u16` run fill + 32-lane Segmented walk into `out` (`ws.buf`).
pub fn fill_and_walk_u16_runs(
    runs: &[u16],
    counts: &[u32; 256],
    n: usize,
    orig_ptr: u32,
    out: &mut Vec<u8>,
    s: &mut LocalSegScratch,
    k: Kernels,
) {
    debug_assert!((orig_ptr as usize) < n);
    fill_tt_from_u16_runs(runs, counts, n, s, k);
    if n < MIN_SEGMENTED {
        walk_back_plain(&s.tt, orig_ptr, out);
    } else {
        room_segments_back::<FLAGGED_LANES>(orig_ptr, s, FLAGGED_SEGMENTS);
        assemble_reversed(s, out, k);
    }
}

/// V7b: trusted `u16` run fill + 32-lane Segmented walk directly into streaming RLE1 + L1d-hot CRC32.
pub fn fill_and_walk_u16_runs_to_rle_crc(
    runs: &[u16],
    counts: &[u32; 256],
    n: usize,
    orig_ptr: u32,
    fallback_buf: &mut Vec<u8>,
    final_out: &mut Vec<u8>,
    s: &mut LocalSegScratch,
    k: Kernels,
) -> Result<u32, mibz2::ErrorKind> {
    debug_assert!((orig_ptr as usize) < n);
    fill_tt_from_u16_runs(runs, counts, n, s, k);
    if n < MIN_SEGMENTED {
        walk_back_plain(&s.tt, orig_ptr, fallback_buf);
        let from = final_out.len();
        mibz2::rle::unrle(&fallback_buf[..n], final_out, k)?;
        Ok(mibz2::crc::crc32(&final_out[from..], k))
    } else {
        room_segments_back::<FLAGGED_LANES>(orig_ptr, s, FLAGGED_SEGMENTS);
        assemble_to_rle_crc(s, fallback_buf, final_out, k)
    }
}

fn build_lf_from_column(ll: &[u8], counts: &[u32; 256], s: &mut LocalSegScratch) {
    let n = ll.len();
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    debug_assert_eq!(cum as usize, n);
    s.tt.clear();
    s.tt.reserve(n);
    let dst = s.tt.as_mut_ptr();
    for (i, &c) in ll.iter().enumerate() {
        let cur = next[c as usize];
        next[c as usize] = cur + 1;
        // SAFETY: `i < n` and `s.tt` reserved `>= n`.
        unsafe { *dst.add(i) = (c as u32) | (cur << 8) };
    }
    // SAFETY: all `n` entries initialized above.
    unsafe { s.tt.set_len(n) };
}

/// V7a unified column Segmented walk using `LocalSegScratch` (eliminates duplicate `ws.seg_inv`).
pub fn build_lf_and_walk_column(
    ll: &mut Vec<u8>,
    counts: &[u32; 256],
    orig_ptr: u32,
    s: &mut LocalSegScratch,
    k: Kernels,
) {
    let n = ll.len();
    debug_assert!((orig_ptr as usize) < n);
    build_lf_from_column(ll, counts, s);
    if n < MIN_SEGMENTED {
        walk_back_plain(&s.tt, orig_ptr, ll);
    } else {
        room_segments_back::<FLAGGED_LANES>(orig_ptr, s, FLAGGED_SEGMENTS);
        assemble_reversed(s, ll, k);
    }
}

/// V7b unified column Segmented walk directly into streaming RLE1 + L1d-hot CRC32.
pub fn build_lf_and_walk_column_to_rle_crc(
    ll: &mut Vec<u8>,
    counts: &[u32; 256],
    orig_ptr: u32,
    final_out: &mut Vec<u8>,
    s: &mut LocalSegScratch,
    k: Kernels,
) -> Result<u32, mibz2::ErrorKind> {
    let n = ll.len();
    debug_assert!((orig_ptr as usize) < n);
    build_lf_from_column(ll, counts, s);
    if n < MIN_SEGMENTED {
        walk_back_plain(&s.tt, orig_ptr, ll);
        let from = final_out.len();
        mibz2::rle::unrle(&ll[..n], final_out, k)?;
        Ok(mibz2::crc::crc32(&final_out[from..], k))
    } else {
        room_segments_back::<FLAGGED_LANES>(orig_ptr, s, FLAGGED_SEGMENTS);
        assemble_to_rle_crc(s, ll, final_out, k)
    }
}
