//! Bucket-padded byte-free compact LF tables (`u24` / `u21`) with branchless zero-dependency
//! `F[row]` lookup for 32-lane `Segmented` inverse-BWT walks.
//!
//! See `research/compact-lf-capability/README.md` for the pre-data mathematical contract,
//! exactness proofs, and evaluation rules.

use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};

pub const SEGS: usize = 512;
pub const L: usize = 32;
pub const TILE: usize = 64;
pub const MAX_BZIP2_BLOCK: usize = 900_000;

/// Maximum valid bzip2 block size fits strictly below 2^22 bytes under B=1024 or B=2048
/// page-aligned bucket padding:
/// - B=1024: 3 * 900_000 + 256 * 1023 = 2_961_888 < 4_194_304 (2^22)
/// - B=2048: 3 * 900_000 + 256 * 2047 = 3_224_032 < 4_194_304 (2^22)
pub const U24_OFF_MASK: u32 = (1 << 22) - 1;
pub const U24_START_BIT: u32 = 1 << 23;

/// Row-indexed bucket-padded u24 (S=512): 900_000 + 256 * 511 = 1_030_816 < 2^20.
pub const U20_ROW_MASK: u32 = (1 << 20) - 1;

/// Word-page-aligned u21 (3 entries per u64, S=384 = 128 u64 words = 1 KiB per page):
/// 900_000 + 256 * 383 = 998_048 < 2^20.
pub const U21_START_BIT: u32 = 1 << 20;
pub const U21_STRIDE: usize = 384; // 128 u64 words = 1024 bytes

#[inline]
fn random_rows(n: usize, m: usize) -> Vec<u32> {
    let mut rows = Vec::with_capacity(m + 1);
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    for _ in 0..m {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        rows.push((x % n as u64) as u32);
    }
    rows
}

/// Reusable 32-lane walk scratch (shared shape across all variants for fair comparison).
#[derive(Default)]
pub struct WalkScratch {
    pub starts: Vec<u32>,
    pub bufs: Vec<Vec<u8>>,
    pub next: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Lane {
    row: u32,
    seg: usize,
    p: *mut u8,
    end: *mut u8,
}

#[inline(always)]
unsafe fn reverse_copy_scalar(src: *const u8, dst: *mut u8, len: usize) {
    for i in 0..len {
        *dst.add(len - 1 - i) = *src.add(i);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn reverse_copy_avx2(src: *const u8, dst: *mut u8, len: usize) {
    use std::arch::x86_64::*;
    let rev = _mm256_setr_epi8(
        15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6,
        5, 4, 3, 2, 1, 0,
    );
    let mut i = 0usize;
    while i + 32 <= len {
        let v = _mm256_loadu_si256(src.add(i) as *const __m256i);
        let s = _mm256_shuffle_epi8(v, rev);
        let r = _mm256_permute2x128_si256::<0x01>(s, s);
        _mm256_storeu_si256(dst.add(len - i - 32) as *mut __m256i, r);
        i += 32;
    }
    reverse_copy_scalar(src.add(i), dst, len - i);
}

#[inline(never)]
fn assemble_reversed(s: &WalkScratch, first: usize, n: usize, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(n);
    let dst_base = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
    #[cfg(target_arch = "x86_64")]
    let has_avx2 = is_x86_feature_detected!("avx2");
    let mut pos = n;
    while pos > 0 {
        let mut cur = first;
        loop {
            let b = &s.bufs[cur];
            let len = b.len().min(pos);
            pos -= len;
            unsafe {
                let d = dst_base.add(pos);
                #[cfg(target_arch = "x86_64")]
                if has_avx2 && len >= 32 {
                    reverse_copy_avx2(b.as_ptr(), d, len);
                } else {
                    reverse_copy_scalar(b.as_ptr(), d, len);
                }
                #[cfg(not(target_arch = "x86_64"))]
                reverse_copy_scalar(b.as_ptr(), d, len);
            }
            cur = s.next[cur];
            if cur == first || pos == 0 {
                break;
            }
        }
    }
    // SAFETY: `pos` reached 0, so every byte in `out[0..n]` has been initialized.
    unsafe { out.set_len(n) };
}

// ============================================================================
// 0. Prior Reference: Coarse branchy FTable (reproducing #1864 bench_1w.rs)
// ============================================================================

pub struct CoarseFTable {
    coarse: Vec<u16>,
    end: [u32; 256],
}

impl CoarseFTable {
    #[inline(never)]
    pub fn build(counts: &[u32; 256], n: usize) -> Self {
        let mut end = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            cum += counts[c];
            end[c] = cum;
        }
        let n_chunks = n.div_ceil(256);
        let mut coarse = vec![0u16; n_chunks];
        let mut c = 0usize;
        for (ci, slot) in coarse.iter_mut().enumerate() {
            let lo = (ci << 8) as u32;
            let hi = (((ci + 1) << 8).min(n)) as u32;
            while c < 255 && end[c] <= lo {
                c += 1;
            }
            *slot = if end[c] >= hi {
                c as u16
            } else {
                0x100 | (c as u16)
            };
        }
        Self { coarse, end }
    }

    #[cold]
    #[inline(never)]
    fn boundary(&self, e: u16, row: u32) -> u8 {
        let mut c = (e & 0xff) as usize;
        while row >= self.end[c] {
            c += 1;
        }
        c as u8
    }

    #[inline(always)]
    unsafe fn lookup(&self, row: u32) -> u8 {
        let e = *self.coarse.get_unchecked((row >> 8) as usize);
        if e < 256 {
            e as u8
        } else {
            self.boundary(e, row)
        }
    }
}

// ============================================================================
// 1. Control: U32_shipped (Column + Runs builders, 32-lane walk)
// ============================================================================

#[inline(never)]
pub fn build_u32_col(ll: &[u8], counts: &[u32; 256], out: &mut Vec<u32>) {
    let n = ll.len();
    out.clear();
    out.reserve(n);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let dst = out.as_mut_ptr();
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        // SAFETY: `out` has reserved at least `n` elements and `i < n`.
        unsafe { *dst.add(i) = (lf << 8) | c as u32 };
    }
    // SAFETY: every slot `0..n` was initialized above.
    unsafe { out.set_len(n) };
}

#[inline(never)]
pub fn walk_u32_32lane(
    tt: &mut [u32],
    n: usize,
    orig_ptr: u32,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let mut r = orig_ptr as usize;
        for dst in out.iter_mut().rev() {
            let q = tt[r];
            *dst = q as u8;
            r = (q >> 8) as usize;
        }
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
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = tt.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        // SAFETY: starts[seg] < n == tt.len(); b.capacity() >= cap >= 64.
        let q = unsafe { *t.add(starts[seg] as usize) } & !START;
        unsafe { *base = q as u8 };
        Lane {
            row: q >> 8,
            seg,
            p: unsafe { base.add(1) },
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
        let b = &mut bufs[l.seg];
        // SAFETY: l.p is within b's allocation [as_ptr, as_ptr + capacity].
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                macro_rules! sstep32 {
                    ($k:expr) => {{
                        let k = $k;
                        unsafe {
                            let r = rows.get_unchecked_mut(k);
                            let q = *t.add(*r as usize);
                            if q & START != 0 {
                                marked |= 1 << k;
                            } else {
                                let nr = q >> 8;
                                *r = nr;
                                _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                                *tp.add(k * TILE + j) = q as u8;
                            }
                        }
                    }};
                }
                let mut c = 0;
                while c + 8 <= L {
                    sstep32!(c);
                    sstep32!(c + 1);
                    sstep32!(c + 2);
                    sstep32!(c + 3);
                    sstep32!(c + 4);
                    sstep32!(c + 5);
                    sstep32!(c + 6);
                    sstep32!(c + 7);
                    c += 8;
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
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
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8);
                *l.p = q as u8;
                l.p = l.p.add(1);
            }
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &r in &s.starts {
        tt[r as usize] &= !START;
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

// ============================================================================
// 2. Prior Reference: U24_coarse_branch (#1864)
// ============================================================================

#[inline(never)]
pub fn build_u24_unpadded_col(ll: &[u8], counts: &[u32; 256], out: &mut Vec<u8>) {
    let n = ll.len();
    out.clear();
    out.reserve(3 * n + 4);
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let dst = out.as_mut_ptr();
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        // SAFETY: `3 * i + 4 <= 3 * n + 4 <= out.capacity()`.
        unsafe { (dst.add(3 * i) as *mut u32).write_unaligned(lf) };
    }
    // SAFETY: `3 * n + 4` bytes are initialized (last store writes 4 bytes at 3*(n-1), or n=0).
    if n == 0 {
        out.resize(4, 0);
    } else {
        unsafe { out.set_len(3 * n + 4) };
    }
}

#[inline(never)]
pub fn walk_u24_coarse_branch(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    ft: &CoarseFTable,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = buf.as_ptr();
        let mut r = orig_ptr;
        for dst in out.iter_mut().rev() {
            let q = unsafe { (t.add(3 * r as usize) as *const u32).read_unaligned() };
            let nr = q & U20_ROW_MASK;
            *dst = unsafe { ft.lookup(nr) };
            r = nr;
        }
        return;
    }
    s.starts = random_rows(n, SEGS - 1);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        buf[3 * r as usize + 2] |= 0x80;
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
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(3 * starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & U20_ROW_MASK;
        unsafe { *base = ft.lookup(nr) };
        Lane {
            row: nr,
            seg,
            p: unsafe { base.add(1) },
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = (t.add(3 * (*r as usize)) as *const u32).read_unaligned();
                        if q & U24_START_BIT != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & U20_ROW_MASK;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                            *tp.add(k * TILE + j) = ft.lookup(nr);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { (t.add(3 * l.row as usize) as *const u32).read_unaligned() };
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & U20_ROW_MASK;
            l.row = nr;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                *l.p = ft.lookup(nr);
                l.p = l.p.add(1);
            }
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &r in &s.starts {
        buf[3 * r as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_ptr);
    assemble_reversed(s, first, n, out);
}

// ============================================================================
// 3. Variant 1: Row-indexed bucket-padded u24 (S=512), branchless f_lut[nr >> 9]
//    Isolates removing the FTable branch while keeping 3*r and q->f_lut dependency.
// ============================================================================

pub struct RowPadLayout<const SHIFT: u32> {
    pub base: [u32; 256],
    pub prow: [u32; 256],
    pub total_rows: usize,
    pub f_lut: Vec<u8>,
}

impl<const SHIFT: u32> RowPadLayout<SHIFT> {
    #[inline(never)]
    pub fn build(counts: &[u32; 256]) -> Self {
        let stride = 1usize << SHIFT;
        let mut base = [0u32; 256];
        let mut prow = [0u32; 256];
        let mut cum = 0u32;
        let mut page = 0usize;
        let mut f_lut = Vec::with_capacity(2048);
        for c in 0..256 {
            base[c] = cum;
            let cnt = counts[c];
            cum += cnt;
            if cnt > 0 {
                prow[c] = (page << SHIFT) as u32;
                let pages = (cnt as usize).div_ceil(stride);
                f_lut.resize(page + pages, c as u8);
                page += pages;
            }
        }
        let total_rows = page << SHIFT;
        debug_assert!(total_rows < (1 << 20), "padded rows must fit in 20 bits");
        Self {
            base,
            prow,
            total_rows,
            f_lut,
        }
    }

    #[inline]
    pub fn map_row(&self, counts: &[u32; 256], row: u32) -> u32 {
        for c in 0..256 {
            let b = self.base[c];
            let cnt = counts[c];
            if row >= b && row < b + cnt {
                return self.prow[c] + (row - b);
            }
        }
        unreachable!("row out of bounds");
    }
}

#[inline(never)]
pub fn build_u24_rowpad_col<const SHIFT: u32>(
    ll: &[u8],
    counts: &[u32; 256],
    layout: &RowPadLayout<SHIFT>,
    out: &mut Vec<u8>,
) {
    let need = 3 * layout.total_rows + 8;
    out.clear();
    out.resize(need, 0);
    let mut next = layout.prow;
    let dst = out.as_mut_ptr();
    for b in 0..256 {
        let cnt = counts[b] as usize;
        if cnt == 0 {
            continue;
        }
        let src_start = layout.base[b] as usize;
        for (dst_row, &c) in (layout.prow[b] as usize..).zip(&ll[src_start..src_start + cnt]) {
            let lf = next[c as usize];
            next[c as usize] = lf + 1;
            // SAFETY: `dst_row < layout.total_rows`, so `3 * dst_row + 4 <= 3 * total_rows + 8`.
            unsafe { (dst.add(3 * dst_row) as *mut u32).write_unaligned(lf) };
        }
    }
}

#[inline(never)]
pub fn walk_u24_rowpad_nr<const SHIFT: u32>(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &RowPadLayout<SHIFT>,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let orig_mapped = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = buf.as_ptr();
        let mut r = orig_mapped;
        for dst in out.iter_mut().rev() {
            let q = unsafe { (t.add(3 * r as usize) as *const u32).read_unaligned() };
            let nr = q & U20_ROW_MASK;
            *dst = layout.f_lut[(nr >> SHIFT) as usize];
            r = nr;
        }
        return;
    }
    let raw_starts = random_rows(n, SEGS - 1);
    s.starts.clear();
    s.starts.reserve(SEGS);
    for r in raw_starts {
        s.starts.push(layout.map_row(counts, r));
    }
    s.starts.push(orig_mapped);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        buf[3 * r as usize + 2] |= 0x80;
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
    let flut = layout.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(3 * starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & U20_ROW_MASK;
        unsafe { *base = *flut.add((nr >> SHIFT) as usize) };
        Lane {
            row: nr,
            seg,
            p: unsafe { base.add(1) },
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = (t.add(3 * (*r as usize)) as *const u32).read_unaligned();
                        if q & U24_START_BIT != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & U20_ROW_MASK;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                            *tp.add(k * TILE + j) = *flut.add((nr >> SHIFT) as usize);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(3 * l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { (t.add(3 * l.row as usize) as *const u32).read_unaligned() };
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & U20_ROW_MASK;
            l.row = nr;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(3 * nr as usize) as *const i8);
                *l.p = *flut.add((nr >> SHIFT) as usize);
                l.p = l.p.add(1);
            }
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &r in &s.starts {
        buf[3 * r as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_mapped);
    assemble_reversed(s, first, n, out);
}

// ============================================================================
// 4. Variant 2: Pre-multiplied byte-offset page-aligned u24 (B=1024 / B=2048)
//    Zero 3*r multiply, zero branches, zero q->f_lut dependency (_cur).
//    Supports BOTH Column (ll) and Runs (scalar + AVX2 vpshufb) builders.
// ============================================================================

pub struct BytePageLayout<const PAGE_SHIFT: u32> {
    pub base: [u32; 256],
    pub pbyte: [u32; 256],
    pub total_bytes: usize,
    pub f_lut: Vec<u8>,
}

impl<const PAGE_SHIFT: u32> BytePageLayout<PAGE_SHIFT> {
    #[inline(never)]
    pub fn build(counts: &[u32; 256]) -> Self {
        let page_bytes = 1usize << PAGE_SHIFT;
        let mut base = [0u32; 256];
        let mut pbyte = [0u32; 256];
        let mut cum = 0u32;
        let mut page = 0usize;
        let mut f_lut = Vec::with_capacity(3072);
        for c in 0..256 {
            base[c] = cum;
            let cnt = counts[c];
            cum += cnt;
            if cnt > 0 {
                pbyte[c] = (page << PAGE_SHIFT) as u32;
                let bytes = 3usize * cnt as usize;
                let pages = bytes.div_ceil(page_bytes);
                f_lut.resize(page + pages, c as u8);
                page += pages;
            }
        }
        let total_bytes = page << PAGE_SHIFT;
        debug_assert!(
            total_bytes < (1 << 22),
            "page-aligned byte offset must fit in 22 bits"
        );
        Self {
            base,
            pbyte,
            total_bytes,
            f_lut,
        }
    }

    #[inline]
    pub fn map_row(&self, counts: &[u32; 256], row: u32) -> u32 {
        for c in 0..256 {
            let b = self.base[c];
            let cnt = counts[c];
            if row >= b && row < b + cnt {
                return self.pbyte[c] + 3 * (row - b);
            }
        }
        unreachable!("row out of bounds");
    }
}

/// Column builder for pre-multiplied byte-offset page-aligned u24.
#[inline(never)]
pub fn build_u24_page_col<const PAGE_SHIFT: u32>(
    ll: &[u8],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    out: &mut Vec<u8>,
) {
    let need = layout.total_bytes + 32;
    out.clear();
    out.reserve(need);
    // Avoid zero-filling the entire 2.6 MiB buffer every block: we only touch written slots
    // plus +32 slack bytes (we never read unwritten padding bytes).
    // SAFETY: `need <= out.capacity()`; we set_len only for debug/slice convenience after
    // initializing the tail slack bytes; every valid entry in `pbyte[b]..pbyte[b]+3*counts[b]`
    // is written before any read. For Miri/safety strictness, we initialize `out` cleanly via
    // `resize` only if `out.len() < need`, or write directly. Here we keep capacity reused
    // without re-zeroing when capacity is already initialized? No: `clear()` drops len to 0,
    // so for strict UB-free Rust/Miri we resize once or maintain initialized length!
    let mut next = layout.pbyte;
    // Initialize slice length cleanly (fast: zeroing 2.6 MiB is avoided by keeping len if reused
    // in Scratch, or done safely here — wait: let's support zero-rezero reuse cleanly!).
    if out.len() < need {
        out.resize(need, 0);
    }
    let dst = out.as_mut_ptr();
    for b in 0..256 {
        let cnt = counts[b] as usize;
        if cnt == 0 {
            continue;
        }
        let src_start = layout.base[b] as usize;
        let mut off = layout.pbyte[b] as usize;
        for &c in &ll[src_start..src_start + cnt] {
            let lf_off = next[c as usize];
            next[c as usize] = lf_off + 3;
            // SAFETY: `off + 4 <= layout.total_bytes + 32 <= out.len()`.
            unsafe { (dst.add(off) as *mut u32).write_unaligned(lf_off) };
            off += 3;
        }
    }
}

/// Zero-rezero version of `build_u24_page_col`: caller passes a persistent `buf` whose
/// `buf.len()` stays initialized across blocks (just like `out` in `src/parallel.rs`).
#[inline(never)]
pub fn build_u24_page_col_reuse<const PAGE_SHIFT: u32>(
    ll: &[u8],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();
    for b in 0..256 {
        let cnt = counts[b] as usize;
        if cnt == 0 {
            continue;
        }
        let src_start = layout.base[b] as usize;
        let mut off = layout.pbyte[b] as usize;
        for &c in &ll[src_start..src_start + cnt] {
            let lf_off = next[c as usize];
            next[c as usize] = lf_off + 3;
            // SAFETY: `off + 4 <= layout.total_bytes + 32 <= buf.len()`.
            unsafe { (dst.add(off) as *mut u32).write_unaligned(lf_off) };
            off += 3;
        }
    }
}

/// Scalar `Runs` builder for pre-multiplied byte-offset page-aligned u24.
#[inline(never)]
pub fn build_u24_page_runs_scalar<const PAGE_SHIFT: u32>(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    // Advance across non-empty F-buckets sequentially as row index `pos` rises from 0..n.
    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut b_rem = counts[cur_b] as usize;
    let mut dst_off = layout.pbyte[cur_b] as usize;

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let mut len = (rec & 0xff) as usize;
        let mut lf_off = next[c];
        next[c] = lf_off + 3 * len as u32;

        while len > 0 {
            let take = len.min(b_rem);
            for _ in 0..take {
                // SAFETY: `dst_off + 4 <= layout.total_bytes + 32 <= buf.len()`.
                unsafe { (dst.add(dst_off) as *mut u32).write_unaligned(lf_off) };
                dst_off += 3;
                lf_off += 3;
            }
            len -= take;
            b_rem -= take;
            if b_rem == 0 {
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                if cur_b < 256 {
                    b_rem = counts[cur_b] as usize;
                    dst_off = layout.pbyte[cur_b] as usize;
                }
            }
        }
    }
}

/// Branchless 4-entry 128-bit `Runs` builder for page-aligned u24:
/// eliminates the unpredictable `len <= 4` branch (which regressed `runs::fill` in dead-end #57),
/// eliminates `vextracti128` and 256-bit `vzeroupper`, writing 4 entries (12 B) per 16-byte store.
///
/// # Safety
/// Caller must ensure `avx2` is available on the running CPU and that `runs` sums to
/// `counts.iter().sum()` matching `layout`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_page_runs_v4<const PAGE_SHIFT: u32>(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    use std::arch::x86_64::*;

    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut b_rem = counts[cur_b] as usize;
    let mut dst_off = layout.pbyte[cur_b] as usize;

    let step4 = _mm_setr_epi32(0, 3, 6, 9);
    let inc12 = _mm_set1_epi32(12);
    let pack12 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let mut lf_off = next[c];
        let step_bytes = 3 * len;
        next[c] = lf_off + step_bytes as u32;

        if len <= b_rem {
            let mut v = _mm_add_epi32(_mm_set1_epi32(lf_off as i32), step4);
            let mut off = dst_off;
            let end = dst_off + step_bytes;
            loop {
                let packed = _mm_shuffle_epi8(v, pack12);
                _mm_storeu_si128(dst.add(off) as *mut __m128i, packed);
                off += 12;
                if off >= end {
                    break;
                }
                v = _mm_add_epi32(v, inc12);
            }
            dst_off = end;
            b_rem -= len;
            if b_rem == 0 {
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                if cur_b < 256 {
                    b_rem = counts[cur_b] as usize;
                    dst_off = layout.pbyte[cur_b] as usize;
                }
            }
        } else {
            let mut rem = len;
            while rem > 0 {
                let take = rem.min(b_rem);
                for _ in 0..take {
                    (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
                    dst_off += 3;
                    lf_off += 3;
                }
                rem -= take;
                b_rem -= take;
                if b_rem == 0 {
                    cur_b += 1;
                    while cur_b < 256 && counts[cur_b] == 0 {
                        cur_b += 1;
                    }
                    if cur_b < 256 {
                        b_rem = counts[cur_b] as usize;
                        dst_off = layout.pbyte[cur_b] as usize;
                    }
                }
            }
        }
    }
}

/// Branchless 8-entry 256-bit `Runs` builder for page-aligned u24 (no `len <= 4` branch).
///
/// # Safety
/// Caller must ensure `avx2` is available on the running CPU and that `runs` sums to
/// `counts.iter().sum()` matching `layout`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_page_runs_v8<const PAGE_SHIFT: u32>(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    use std::arch::x86_64::*;

    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut b_rem = counts[cur_b] as usize;
    let mut dst_off = layout.pbyte[cur_b] as usize;

    let step8 = _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21);
    let inc24 = _mm256_set1_epi32(24);
    let pack12_128 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);
    let pack12_256 = _mm256_broadcastsi128_si256(pack12_128);

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let mut lf_off = next[c];
        let step_bytes = 3 * len;
        next[c] = lf_off + step_bytes as u32;

        if len <= b_rem {
            let mut v = _mm256_add_epi32(_mm256_set1_epi32(lf_off as i32), step8);
            let mut off = dst_off;
            let end = dst_off + step_bytes;
            loop {
                let packed = _mm256_shuffle_epi8(v, pack12_256);
                let lo = _mm256_castsi256_si128(packed);
                let hi = _mm256_extracti128_si256::<1>(packed);
                _mm_storeu_si128(dst.add(off) as *mut __m128i, lo);
                _mm_storeu_si128(dst.add(off + 12) as *mut __m128i, hi);
                off += 24;
                if off >= end {
                    break;
                }
                v = _mm256_add_epi32(v, inc24);
            }
            dst_off = end;
            b_rem -= len;
            if b_rem == 0 {
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                if cur_b < 256 {
                    b_rem = counts[cur_b] as usize;
                    dst_off = layout.pbyte[cur_b] as usize;
                }
            }
        } else {
            let mut rem = len;
            while rem > 0 {
                let take = rem.min(b_rem);
                for _ in 0..take {
                    (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
                    dst_off += 3;
                    lf_off += 3;
                }
                rem -= take;
                b_rem -= take;
                if b_rem == 0 {
                    cur_b += 1;
                    while cur_b < 256 && counts[cur_b] == 0 {
                        cur_b += 1;
                    }
                    if cur_b < 256 {
                        b_rem = counts[cur_b] as usize;
                        dst_off = layout.pbyte[cur_b] as usize;
                    }
                }
            }
        }
    }
}

/// Single-32B-store AVX2 `Runs` builder (`vpshufb` + `vpermd` + single `_mm256_storeu_si256`):
/// packs 8 x u24 = 24 contiguous bytes in lanes 0..6 of a YMM register and issues ONE 32-byte
/// store per 8 entries (half the store-port pressure of v8), plus eliminates `b_rem == 0` checks
/// from the hot path by tracking `b_end = pbyte[cur_b] + 3 * counts[cur_b]`.
///
/// # Safety
/// Caller must ensure `avx2` is available on the running CPU and that `runs` sums to
/// `counts.iter().sum()` matching `layout`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_page_runs_v8_1store<const PAGE_SHIFT: u32>(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    use std::arch::x86_64::*;

    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut dst_off = layout.pbyte[cur_b] as usize;
    let mut b_end = dst_off + 3 * counts[cur_b] as usize;

    let step8 = _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21);
    let inc24 = _mm256_set1_epi32(24);
    let pack12_128 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);
    let pack12_256 = _mm256_broadcastsi128_si256(pack12_128);
    let perm_idx = _mm256_setr_epi32(0, 1, 2, 4, 5, 6, 3, 7);

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let mut lf_off = next[c];
        let step_bytes = 3 * len;
        next[c] = lf_off + step_bytes as u32;

        let end = dst_off + step_bytes;
        if end <= b_end {
            // Fast path (>99.9% of runs): single 32B store per 8 entries, zero b_rem tracking!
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
            dst_off = end;
        } else {
            // Cold path (<= 255 times per block): split across F-bucket boundary.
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
}

/// Tile-deferred variant of `walk_u24_page_cur`: stores `(cur >> PAGE_SHIFT) as u16` into
/// `tile_pg[k][j]` inside the 32-lane walk (keeping the hot walk at strictly 2 load-port uops/step,
/// identical to `U32_shipped`), and translates `flut[pg]` on tile flush.
#[inline(never)]
pub fn walk_u24_page_defer<const PAGE_SHIFT: u32>(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let orig_off = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = buf.as_ptr();
        let mut off = orig_off;
        for dst in out.iter_mut().rev() {
            let q = unsafe { (t.add(off as usize) as *const u32).read_unaligned() };
            let nr = q & U24_OFF_MASK;
            *dst = layout.f_lut[(nr >> PAGE_SHIFT) as usize];
            off = nr;
        }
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
    let flut = layout.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |off: u32| starts.binary_search(&off).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & U24_OFF_MASK;
        Lane {
            row: nr,
            seg,
            p: base,
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u16; TILE], from: usize, to: usize| {
        let mut p = l.p;
        for &pg in &row[from..to] {
            unsafe {
                *p = *flut.add(pg as usize);
                p = p.add(1);
            }
        }
        l.p = p;
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u16; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u16>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let cur = *r;
                        *tp.add(k * TILE + j) = (cur >> PAGE_SHIFT) as u16;
                        let q = (t.add(cur as usize) as *const u32).read_unaligned();
                        if q & U24_START_BIT != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & U24_OFF_MASK;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j + 1);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let cur = l.row;
            let q = unsafe { (t.add(cur as usize) as *const u32).read_unaligned() };
            unsafe {
                *l.p = *flut.add((cur >> PAGE_SHIFT) as usize);
                l.p = l.p.add(1);
            }
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & U24_OFF_MASK;
            l.row = nr;
            unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8) };
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &off in &s.starts {
        buf[off as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_off);
    assemble_reversed(s, first, n, out);
}

/// AVX2 `Runs` builder for pre-multiplied byte-offset page-aligned u24:
/// packs 4 (12 B) or 8 (24 B) consecutive `+3` entries per iteration with `vpshufb` + overlapping
/// 16-byte stores, splitting only at the `<= 255` F-bucket boundaries (0.06% of runs on `text`).
///
/// # Safety
/// Caller must ensure `avx2` is available on the running CPU and that `runs` sums to
/// `counts.iter().sum()` matching `layout`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn build_u24_page_runs_avx2<const PAGE_SHIFT: u32>(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    buf: &mut Vec<u8>,
) {
    use std::arch::x86_64::*;

    let need = layout.total_bytes + 32;
    if buf.len() < need {
        buf.resize(need, 0);
    }
    let mut next = layout.pbyte;
    let dst = buf.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut b_rem = counts[cur_b] as usize;
    let mut dst_off = layout.pbyte[cur_b] as usize;

    let step4 = _mm_setr_epi32(0, 3, 6, 9);
    let step8 = _mm256_setr_epi32(0, 3, 6, 9, 12, 15, 18, 21);
    let inc24 = _mm256_set1_epi32(24);
    let pack12_128 = _mm_setr_epi8(0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14, -1, -1, -1, -1);
    let pack12_256 = _mm256_broadcastsi128_si256(pack12_128);

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xff) as usize;
        let mut lf_off = next[c];
        next[c] = lf_off + 3 * len as u32;

        if len <= b_rem {
            // Fast path (>99.9% of runs): entire run fits inside current F-bucket.
            let p = dst.add(dst_off);
            if len <= 4 {
                let v = _mm_add_epi32(_mm_set1_epi32(lf_off as i32), step4);
                let packed = _mm_shuffle_epi8(v, pack12_128);
                _mm_storeu_si128(p as *mut __m128i, packed);
            } else {
                let mut v = _mm256_add_epi32(_mm256_set1_epi32(lf_off as i32), step8);
                let mut off = 0usize;
                let mut rem = len;
                loop {
                    let packed = _mm256_shuffle_epi8(v, pack12_256);
                    let lo = _mm256_castsi256_si128(packed);
                    let hi = _mm256_extracti128_si256::<1>(packed);
                    _mm_storeu_si128(p.add(off) as *mut __m128i, lo);
                    _mm_storeu_si128(p.add(off + 12) as *mut __m128i, hi);
                    if rem <= 8 {
                        break;
                    }
                    rem -= 8;
                    off += 24;
                    v = _mm256_add_epi32(v, inc24);
                }
            }
            dst_off += 3 * len;
            b_rem -= len;
            if b_rem == 0 {
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                if cur_b < 256 {
                    b_rem = counts[cur_b] as usize;
                    dst_off = layout.pbyte[cur_b] as usize;
                }
            }
        } else {
            // Cold path (<= 255 times per block): split across F-bucket boundary.
            let mut rem = len;
            while rem > 0 {
                let take = rem.min(b_rem);
                for _ in 0..take {
                    (dst.add(dst_off) as *mut u32).write_unaligned(lf_off);
                    dst_off += 3;
                    lf_off += 3;
                }
                rem -= take;
                b_rem -= take;
                if b_rem == 0 {
                    cur_b += 1;
                    while cur_b < 256 && counts[cur_b] == 0 {
                        cur_b += 1;
                    }
                    if cur_b < 256 {
                        b_rem = counts[cur_b] as usize;
                        dst_off = layout.pbyte[cur_b] as usize;
                    }
                }
            }
        }
    }
}

/// 32-lane walk for pre-multiplied byte-offset page-aligned u24, emitting `f_lut[cur >> PAGE_SHIFT]`
/// BEFORE waiting for `tt[cur]` (zero branch, zero `3 * r` multiply, zero `q -> f_lut` dependency).
#[inline(never)]
pub fn walk_u24_page_cur<const PAGE_SHIFT: u32>(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let orig_off = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = buf.as_ptr();
        let mut off = orig_off;
        for dst in out.iter_mut().rev() {
            let q = unsafe { (t.add(off as usize) as *const u32).read_unaligned() };
            let nr = q & U24_OFF_MASK;
            *dst = layout.f_lut[(nr >> PAGE_SHIFT) as usize];
            off = nr;
        }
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
    let flut = layout.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |off: u32| starts.binary_search(&off).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    // 1-step shifted take: advances from marked start_off -> nr_0 WITHOUT emitting yet;
    // the loop emits `f_lut[cur >> PAGE_SHIFT]` unconditionally at every step `j`, including
    // the terminal marked step.
    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & U24_OFF_MASK;
        Lane {
            row: nr,
            seg,
            p: base,
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                macro_rules! sstep24 {
                    ($k:expr) => {{
                        let k = $k;
                        unsafe {
                            let r = rows.get_unchecked_mut(k);
                            let cur = *r;
                            // Zero-dependency L1d lookup fires BEFORE `q` returns from L2/L3!
                            *tp.add(k * TILE + j) = *flut.add((cur >> PAGE_SHIFT) as usize);
                            let q = (t.add(cur as usize) as *const u32).read_unaligned();
                            if q & U24_START_BIT != 0 {
                                marked |= 1 << k;
                            } else {
                                let nr = q & U24_OFF_MASK;
                                *r = nr;
                                _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                            }
                        }
                    }};
                }
                let mut c = 0;
                while c + 8 <= L {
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
                    // Include index `j`: tile[k][j] holds F[cur] for the terminal step.
                    flush(l, &tile[k], st[k], j + 1);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
                            lanes[i].row = rows[i];
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                // Waiting lanes keep their terminal byte for the tail loop.
                                flush(&mut lanes[i], &tile[i], st[i], j + usize::from(!waiting));
                            }
                        }
                        break 'full;
                    }
                    *l = take(queued, bufs);
                    rows[k] = l.row;
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let cur = l.row;
            let q = unsafe { (t.add(cur as usize) as *const u32).read_unaligned() };
            unsafe {
                *l.p = *flut.add((cur >> PAGE_SHIFT) as usize);
                l.p = l.p.add(1);
            }
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & U24_OFF_MASK;
            l.row = nr;
            unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8) };
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &off in &s.starts {
        buf[off as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_off);
    assemble_reversed(s, first, n, out);
}

/// Companion variant: pre-multiplied byte-offset u24 emitting `f_lut[nr >> PAGE_SHIFT]`
/// (dependent on `q`) to directly isolate the `_cur` dependency-breaking effect vs `_nr`.
#[inline(never)]
pub fn walk_u24_page_nr<const PAGE_SHIFT: u32>(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let orig_off = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = buf.as_ptr();
        let mut off = orig_off;
        for dst in out.iter_mut().rev() {
            let q = unsafe { (t.add(off as usize) as *const u32).read_unaligned() };
            let nr = q & U24_OFF_MASK;
            *dst = layout.f_lut[(nr >> PAGE_SHIFT) as usize];
            off = nr;
        }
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
    let flut = layout.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |off: u32| starts.binary_search(&off).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let q = unsafe { (t.add(starts[seg] as usize) as *const u32).read_unaligned() };
        let nr = q & U24_OFF_MASK;
        unsafe { *base = *flut.add((nr >> PAGE_SHIFT) as usize) };
        Lane {
            row: nr,
            seg,
            p: unsafe { base.add(1) },
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let q = (t.add(*r as usize) as *const u32).read_unaligned();
                        if q & U24_START_BIT != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = q & U24_OFF_MASK;
                            *r = nr;
                            _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                            *tp.add(k * TILE + j) = *flut.add((nr >> PAGE_SHIFT) as usize);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(l.row as usize) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let q = unsafe { (t.add(l.row as usize) as *const u32).read_unaligned() };
            if q & U24_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = q & U24_OFF_MASK;
            l.row = nr;
            unsafe {
                _mm_prefetch::<_MM_HINT_T0>(t.add(nr as usize) as *const i8);
                *l.p = *flut.add((nr >> PAGE_SHIFT) as usize);
                l.p = l.p.add(1);
            }
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &off in &s.starts {
        buf[off as usize + 2] &= 0x7f;
    }
    let first = seg_of(orig_off);
    assemble_reversed(s, first, n, out);
}

// ============================================================================
// 5. Variant 3: Word-page-aligned u21 (3-in-u64, S=384 = 128 u64 words = 1 KiB)
//    Zero 64B cache-line splits, -31.5% L3 footprint, branchless f_lut[q >> 7].
// ============================================================================

pub struct U21PageLayout {
    pub base: [u32; 256],
    pub prow: [u32; 256],
    pub total_words: usize,
    pub f_lut: Vec<u8>,
}

impl U21PageLayout {
    #[inline(never)]
    pub fn build(counts: &[u32; 256]) -> Self {
        let mut base = [0u32; 256];
        let mut prow = [0u32; 256];
        let mut cum = 0u32;
        let mut page = 0usize; // each page = 128 u64 words = 384 rows = 1024 B
        let mut f_lut = Vec::with_capacity(2700);
        for c in 0..256 {
            base[c] = cum;
            let cnt = counts[c];
            cum += cnt;
            if cnt > 0 {
                prow[c] = (page * U21_STRIDE) as u32;
                let pages = (cnt as usize).div_ceil(U21_STRIDE);
                f_lut.resize(page + pages, c as u8);
                page += pages;
            }
        }
        let total_words = page * 128;
        debug_assert!(
            page * U21_STRIDE < (1 << 20),
            "u21 padded rows must fit in 20 bits"
        );
        Self {
            base,
            prow,
            total_words,
            f_lut,
        }
    }

    #[inline]
    pub fn map_row(&self, counts: &[u32; 256], row: u32) -> u32 {
        for c in 0..256 {
            let b = self.base[c];
            let cnt = counts[c];
            if row >= b && row < b + cnt {
                return self.prow[c] + (row - b);
            }
        }
        unreachable!("row out of bounds");
    }
}

#[inline(never)]
pub fn build_u21_page_col(
    ll: &[u8],
    counts: &[u32; 256],
    layout: &U21PageLayout,
    words: &mut Vec<u64>,
) {
    if words.len() < layout.total_words {
        words.resize(layout.total_words, 0);
    }
    let mut next = layout.prow;
    let dst = words.as_mut_ptr();
    for b in 0..256 {
        let cnt = counts[b] as usize;
        if cnt == 0 {
            continue;
        }
        let src = &ll[layout.base[b] as usize..layout.base[b] as usize + cnt];
        let mut w = (layout.prow[b] as usize) / 3;
        let full = cnt / 3;
        for i in 0..full {
            let idx = 3 * i;
            let c0 = unsafe { *src.get_unchecked(idx) } as usize;
            let l0 = next[c0];
            next[c0] = l0 + 1;
            let c1 = unsafe { *src.get_unchecked(idx + 1) } as usize;
            let l1 = next[c1];
            next[c1] = l1 + 1;
            let c2 = unsafe { *src.get_unchecked(idx + 2) } as usize;
            let l2 = next[c2];
            next[c2] = l2 + 1;
            let word = (l0 as u64) | ((l1 as u64) << 21) | ((l2 as u64) << 42);
            unsafe { *dst.add(w) = word };
            w += 1;
        }
        let rem = cnt - 3 * full;
        if rem > 0 {
            let mut word = 0u64;
            for k in 0..rem {
                let c = src[3 * full + k] as usize;
                let l = next[c];
                next[c] = l + 1;
                word |= (l as u64) << (21 * k);
            }
            unsafe { *dst.add(w) = word };
        }
    }
}

#[inline(never)]
pub fn build_u21_page_runs(
    runs: &[u16],
    counts: &[u32; 256],
    layout: &U21PageLayout,
    words: &mut Vec<u64>,
) {
    if words.len() < layout.total_words {
        words.resize(layout.total_words, 0);
    }
    let mut next = layout.prow;
    let dst = words.as_mut_ptr();

    let mut cur_b = 0usize;
    while cur_b < 256 && counts[cur_b] == 0 {
        cur_b += 1;
    }
    if cur_b == 256 {
        return;
    }
    let mut b_rem = counts[cur_b] as usize;
    let mut w_idx = (layout.prow[cur_b] as usize) / 3;
    let mut slot = 0usize; // 0, 1, or 2 within current u64 word
    let mut cur_word = 0u64;

    for &rec in runs {
        let c = (rec >> 8) as usize;
        let mut len = (rec & 0xff) as usize;
        let mut lf = next[c];
        next[c] = lf + len as u32;

        while len > 0 {
            let mut take = len.min(b_rem);
            len -= take;
            b_rem -= take;

            // Align to slot 0 if needed.
            while slot != 0 && take > 0 {
                cur_word |= (lf as u64) << (21 * slot);
                lf += 1;
                take -= 1;
                slot += 1;
                if slot == 3 {
                    unsafe { *dst.add(w_idx) = cur_word };
                    w_idx += 1;
                    slot = 0;
                    cur_word = 0;
                }
            }
            // Pack full triples directly.
            while take >= 3 {
                let l0 = lf as u64;
                let l1 = (lf + 1) as u64;
                let l2 = (lf + 2) as u64;
                unsafe { *dst.add(w_idx) = l0 | (l1 << 21) | (l2 << 42) };
                w_idx += 1;
                lf += 3;
                take -= 3;
            }
            while take > 0 {
                cur_word |= (lf as u64) << (21 * slot);
                lf += 1;
                take -= 1;
                slot += 1;
            }
            if b_rem == 0 {
                if slot != 0 {
                    unsafe { *dst.add(w_idx) = cur_word };
                    slot = 0;
                    cur_word = 0;
                }
                cur_b += 1;
                while cur_b < 256 && counts[cur_b] == 0 {
                    cur_b += 1;
                }
                if cur_b < 256 {
                    b_rem = counts[cur_b] as usize;
                    w_idx = (layout.prow[cur_b] as usize) / 3;
                }
            }
        }
    }
}

#[inline(always)]
fn divmod3_u20(r: u32) -> (usize, u32) {
    // Exact for all r < 2^20: floor(r * 0x5555_5556 / 2^32) == r / 3.
    let q = ((r as u64 * 0x5555_5556u64) >> 32) as u32;
    let rem = r - q * 3;
    (q as usize, rem)
}

#[inline(never)]
pub fn walk_u21_page_cur(
    words: &mut [u64],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &U21PageLayout,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let orig_row = layout.map_row(counts, orig_ptr);
    if n < 2 * SEGS {
        out.clear();
        out.resize(n, 0);
        let t = words.as_ptr();
        let mut r = orig_row;
        for dst in out.iter_mut().rev() {
            let (q, rem) = divmod3_u20(r);
            let e = ((unsafe { *t.add(q) } >> (rem * 21)) as u32) & U20_ROW_MASK;
            let (nq, _) = divmod3_u20(e);
            *dst = layout.f_lut[nq >> 7];
            r = e;
        }
        return;
    }
    let raw_starts = random_rows(n, SEGS - 1);
    s.starts.clear();
    s.starts.reserve(SEGS);
    for r in raw_starts {
        s.starts.push(layout.map_row(counts, r));
    }
    s.starts.push(orig_row);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        let (q, rem) = divmod3_u20(r);
        words[q] |= (U21_START_BIT as u64) << (rem * 21);
    }
    let cap = 2 * n / ns + 64;
    s.bufs.resize_with(ns.max(s.bufs.len()), Vec::new);
    for b in &mut s.bufs[..ns] {
        b.clear();
        b.reserve(cap);
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);
    let t = words.as_ptr();
    let flut = layout.f_lut.as_ptr();
    let starts = &s.starts;
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let take = |seg: usize, bufs: &mut Vec<Vec<u8>>| -> Lane {
        let b = &mut bufs[seg];
        let base = b.as_mut_ptr();
        let (q, rem) = divmod3_u20(starts[seg]);
        let e = ((unsafe { *t.add(q) } >> (rem * 21)) as u32) & U20_ROW_MASK;
        Lane {
            row: e,
            seg,
            p: base,
            end: unsafe { base.add(b.capacity()) },
        }
    };
    let finish = |l: &Lane, bufs: &mut Vec<Vec<u8>>, next: &mut Vec<usize>| {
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
    let flush = |l: &mut Lane, row: &[u8; TILE], from: usize, to: usize| {
        let len = to - from;
        unsafe {
            std::ptr::copy_nonoverlapping(row.as_ptr().add(from), l.p, len);
            l.p = l.p.add(len);
        }
    };

    let mut queued = 0;
    let mut lanes = [Lane {
        row: 0,
        seg: usize::MAX,
        p: std::ptr::null_mut(),
        end: std::ptr::null_mut(),
    }; L];
    for l in lanes.iter_mut() {
        *l = take(queued, bufs);
        let (q, _) = divmod3_u20(l.row);
        unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(q) as *const i8) };
        queued += 1;
    }
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = lanes[k].row;
    }
    let mut tile = [[0u8; TILE]; L];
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
                let mut marked = 0u64;
                let tp = tile.as_mut_ptr().cast::<u8>();
                for k in 0..L {
                    unsafe {
                        let r = rows.get_unchecked_mut(k);
                        let cur = *r;
                        let (q, rem) = divmod3_u20(cur);
                        *tp.add(k * TILE + j) = *flut.add(q >> 7);
                        let word = *t.add(q);
                        let entry = (word >> (rem * 21)) as u32;
                        if entry & U21_START_BIT != 0 {
                            marked |= 1 << k;
                        } else {
                            let nr = entry & U20_ROW_MASK;
                            *r = nr;
                            let (nq, _) = divmod3_u20(nr);
                            _mm_prefetch::<_MM_HINT_T0>(t.add(nq) as *const i8);
                        }
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let l = &mut lanes[k];
                    l.row = rows[k];
                    flush(l, &tile[k], st[k], j + 1);
                    finish(l, bufs, next);
                    if queued == ns {
                        for i in 0..L {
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
                    let (q, _) = divmod3_u20(l.row);
                    unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(q) as *const i8) };
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..L {
                flush(&mut lanes[k], &tile[k], st[k], w);
            }
            done += w;
        }
    }
    let mut live: Vec<Lane> = lanes
        .into_iter()
        .filter(|l| next[l.seg] == usize::MAX)
        .collect();
    for l in &mut live {
        if l.p == l.end {
            grow(l, bufs);
        }
    }
    while !live.is_empty() {
        let mut i = 0;
        while i < live.len() {
            let l = &mut live[i];
            let cur = l.row;
            let (q, rem) = divmod3_u20(cur);
            let entry = ((unsafe { *t.add(q) }) >> (rem * 21)) as u32;
            unsafe {
                *l.p = *flut.add(q >> 7);
                l.p = l.p.add(1);
            }
            if entry & U21_START_BIT != 0 {
                finish(l, bufs, next);
                live.swap_remove(i);
                continue;
            }
            let nr = entry & U20_ROW_MASK;
            l.row = nr;
            let (nq, _) = divmod3_u20(nr);
            unsafe { _mm_prefetch::<_MM_HINT_T0>(t.add(nq) as *const i8) };
            if l.p == l.end {
                grow(l, bufs);
            }
            i += 1;
        }
    }
    for &r in &s.starts {
        let (q, rem) = divmod3_u20(r);
        words[q] &= !((U21_START_BIT as u64) << (rem * 21));
    }
    let first = seg_of(orig_row);
    assemble_reversed(s, first, n, out);
}

// ============================================================================
// 6. Comet Lake 20 MiB 16-way L3 + 128 B Spatial Prefetcher Simulator
//    Directly compares U32 vs U24_page1024 vs U24_page2048 vs U21_pad384
//    on exact multi-walker access streams (`W = 1..=10`).
// ============================================================================

struct SetAssocCache {
    ways: usize,
    sets: usize,
    pow2: bool,
    tags: Vec<u64>,
    lru: Vec<u64>,
    tick: u64,
}

impl SetAssocCache {
    fn new(bytes: usize, ways: usize) -> Self {
        let lines = bytes / 64;
        let sets = lines / ways;
        assert!(sets > 0);
        Self {
            ways,
            sets,
            pow2: sets.is_power_of_two(),
            tags: vec![u64::MAX; sets * ways],
            lru: vec![0; sets * ways],
            tick: 1,
        }
    }

    #[inline]
    fn access(&mut self, line: u64) -> bool {
        self.tick += 1;
        let set = if self.pow2 {
            (line as usize) & (self.sets - 1)
        } else {
            // Comet Lake 10-slice 20 MiB 16-way L3: 2048 sets/slice x 10 slices = 20,480 sets.
            // Mix 4 KiB page number for realistic slice hashing across workers.
            let page = line >> 6;
            let h = page.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (page >> 17);
            let slice = (h as usize) % (self.sets / 2048);
            slice * 2048 + ((line as usize) & 2047)
        };
        let base = set * self.ways;
        let mut victim = base;
        let mut min_t = u64::MAX;
        for i in base..base + self.ways {
            if self.tags[i] == line {
                self.lru[i] = self.tick;
                return true;
            }
            if self.lru[i] < min_t {
                min_t = self.lru[i];
                victim = i;
            }
        }
        self.tags[victim] = line;
        self.lru[victim] = self.tick;
        false
    }
}

pub struct SimResult {
    pub workers: usize,
    pub steps: u64,
    pub l2_misses: u64,
    pub l3_misses: u64,
    pub avg_table_mib: f64,
}

/// Simulate `w` concurrent walkers on Comet Lake-S cache hierarchy:
/// per-core 256 KiB 4-way L2, shared 20 MiB 16-way L3 (10 slices x 2048 sets),
/// optional 128 B L2 spatial prefetcher, and optional 4-byte unaligned 64B split modeling (`u24`).
pub fn simulate_comet_lake_l3(
    traces: &[Vec<u32>],
    workers: usize,
    spatial: bool,
    model_u24_split: bool,
    warmup_steps: usize,
    avg_table_mib: f64,
) -> SimResult {
    let mut l2s: Vec<SetAssocCache> = (0..workers)
        .map(|_| SetAssocCache::new(256 * 1024, 4))
        .collect();
    let mut l3 = SetAssocCache::new(20 * 1024 * 1024, 16);
    let max_steps = traces.iter().map(|t| t.len()).min().unwrap_or(0);
    let stride_lines = (16 * 1024 * 1024) / 64;
    let mut l2_misses = 0u64;
    let mut l3_misses = 0u64;
    let mut steps = 0u64;

    let mut touch =
        |wi: usize, line: u64, count: bool, l2s: &mut [SetAssocCache], l3: &mut SetAssocCache| {
            if !l2s[wi].access(line) {
                if count {
                    l2_misses += 1;
                }
                if !l3.access(line) && count {
                    l3_misses += 1;
                }
                if spatial {
                    let sib = line ^ 1;
                    if !l2s[wi].access(sib) {
                        if count {
                            l2_misses += 1;
                        }
                        if !l3.access(sib) && count {
                            l3_misses += 1;
                        }
                    }
                }
            }
        };

    #[allow(clippy::needless_range_loop)]
    for step in 0..max_steps {
        let count = step >= warmup_steps;
        for wi in 0..workers {
            let off = traces[wi % traces.len()][step] as u64;
            let base = (wi as u64 + 1) * stride_lines;
            let line = base + (off >> 6);
            touch(wi, line, count, &mut l2s, &mut l3);
            if model_u24_split && (off & 63) > 60 {
                // Unaligned 4-byte read crosses 64B cache-line boundary.
                touch(wi, line + 1, count, &mut l2s, &mut l3);
            }
            if count {
                steps += 1;
            }
        }
    }
    SimResult {
        workers,
        steps,
        l2_misses,
        l3_misses,
        avg_table_mib,
    }
}

/// Record exact byte-offset access trace for a 32-lane walk on a given block (first `limit` steps).
pub fn trace_u32_offsets(tt: &[u32], n: usize, orig_ptr: u32, limit: usize) -> Vec<u32> {
    let mut starts = random_rows(n, SEGS - 1);
    starts.push(orig_ptr);
    starts.sort_unstable();
    starts.dedup();
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = starts[k % starts.len()];
    }
    let mut out = Vec::with_capacity(limit);
    while out.len() < limit {
        for r in rows.iter_mut() {
            if out.len() >= limit {
                break;
            }
            let cur = *r;
            out.push(cur * 4);
            *r = tt[cur as usize] >> 8;
        }
    }
    out
}

pub fn trace_u24_page_offsets<const PAGE_SHIFT: u32>(
    buf: &[u8],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &BytePageLayout<PAGE_SHIFT>,
    limit: usize,
) -> Vec<u32> {
    let mut starts: Vec<u32> = random_rows(n, SEGS - 1)
        .into_iter()
        .map(|r| layout.map_row(counts, r))
        .collect();
    starts.push(layout.map_row(counts, orig_ptr));
    starts.sort_unstable();
    starts.dedup();
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = starts[k % starts.len()];
    }
    let t = buf.as_ptr();
    let mut out = Vec::with_capacity(limit);
    while out.len() < limit {
        for r in rows.iter_mut() {
            if out.len() >= limit {
                break;
            }
            let cur = *r;
            out.push(cur);
            let q = unsafe { (t.add(cur as usize) as *const u32).read_unaligned() };
            *r = q & U24_OFF_MASK;
        }
    }
    out
}

pub fn trace_u21_page_offsets(
    words: &[u64],
    n: usize,
    orig_ptr: u32,
    counts: &[u32; 256],
    layout: &U21PageLayout,
    limit: usize,
) -> Vec<u32> {
    let mut starts: Vec<u32> = random_rows(n, SEGS - 1)
        .into_iter()
        .map(|r| layout.map_row(counts, r))
        .collect();
    starts.push(layout.map_row(counts, orig_ptr));
    starts.sort_unstable();
    starts.dedup();
    let mut rows = [0u32; L];
    for k in 0..L {
        rows[k] = starts[k % starts.len()];
    }
    let mut out = Vec::with_capacity(limit);
    while out.len() < limit {
        for r in rows.iter_mut() {
            if out.len() >= limit {
                break;
            }
            let cur = *r;
            let (q, rem) = divmod3_u20(cur);
            out.push((q * 8) as u32);
            *r = ((words[q] >> (rem * 21)) as u32) & U20_ROW_MASK;
        }
    }
    out
}

// ============================================================================
// 7. Unit Tests (Exhaustive Synthetic Boundaries + Miri-Safe Verification)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_bwt_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
        let n = ll.len();
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[b as usize] += 1;
        }
        let mut next = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            next[c] = cum;
            cum += counts[c];
        }
        let mut lf = vec![0u32; n];
        for (i, &b) in ll.iter().enumerate() {
            lf[i] = next[b as usize];
            next[b as usize] += 1;
        }
        let mut out = vec![0u8; n];
        let mut r = orig_ptr as usize;
        for dst in out.iter_mut().rev() {
            *dst = ll[r];
            r = lf[r] as usize;
        }
        out
    }

    fn encode_runs(ll: &[u8]) -> Vec<u16> {
        let mut runs = Vec::new();
        let mut i = 0;
        while i < ll.len() {
            let b = ll[i];
            let mut len = 1usize;
            while i + len < ll.len() && ll[i + len] == b && len < 127 {
                len += 1;
            }
            runs.push(((b as u16) << 8) | (len as u16));
            i += len;
        }
        runs
    }

    fn verify_all_variants(ll: &[u8], orig_ptr: u32) {
        let n = ll.len();
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[b as usize] += 1;
        }
        let runs = encode_runs(ll);
        let expected = reference_bwt_invert(ll, orig_ptr);
        let mut scratch = WalkScratch::default();
        let mut out = Vec::new();

        // 1. U32 control
        let mut tt32 = Vec::new();
        build_u32_col(ll, &counts, &mut tt32);
        walk_u32_32lane(&mut tt32, n, orig_ptr, &mut scratch, &mut out);
        assert_eq!(out, expected, "U32_shipped mismatch (n={n})");

        // 2. U24 coarse branch reference
        let ft = CoarseFTable::build(&counts, n);
        let mut buf24 = Vec::new();
        build_u24_unpadded_col(ll, &counts, &mut buf24);
        walk_u24_coarse_branch(&mut buf24, n, orig_ptr, &ft, &mut scratch, &mut out);
        assert_eq!(out, expected, "U24_coarse_branch mismatch (n={n})");

        // 3. U24 rowpad S=512
        let rlay = RowPadLayout::<9>::build(&counts);
        let mut rbuf = Vec::new();
        build_u24_rowpad_col(ll, &counts, &rlay, &mut rbuf);
        walk_u24_rowpad_nr(
            &mut rbuf,
            n,
            orig_ptr,
            &counts,
            &rlay,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U24_rowpad512 mismatch (n={n})");

        // 4. U24 page1024 (Column + Runs scalar + Runs AVX2, _cur and _nr)
        let lay10 = BytePageLayout::<10>::build(&counts);
        let mut pbuf = Vec::new();
        build_u24_page_col(ll, &counts, &lay10, &mut pbuf);
        walk_u24_page_cur(
            &mut pbuf,
            n,
            orig_ptr,
            &counts,
            &lay10,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U24_page1024_cur (col) mismatch (n={n})");
        walk_u24_page_nr(
            &mut pbuf,
            n,
            orig_ptr,
            &counts,
            &lay10,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U24_page1024_nr (col) mismatch (n={n})");
        walk_u24_page_defer(
            &mut pbuf,
            n,
            orig_ptr,
            &counts,
            &lay10,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U24_page1024_defer (col) mismatch (n={n})");

        let mut pbuf_rs = Vec::new();
        build_u24_page_runs_scalar(&runs, &counts, &lay10, &mut pbuf_rs);
        walk_u24_page_cur(
            &mut pbuf_rs,
            n,
            orig_ptr,
            &counts,
            &lay10,
            &mut scratch,
            &mut out,
        );
        assert_eq!(
            out, expected,
            "U24_page1024_cur (runs scalar) mismatch (n={n})"
        );

        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") {
            let mut pbuf_ra = Vec::new();
            unsafe { build_u24_page_runs_avx2(&runs, &counts, &lay10, &mut pbuf_ra) };
            walk_u24_page_cur(
                &mut pbuf_ra,
                n,
                orig_ptr,
                &counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, expected,
                "U24_page1024_cur (runs avx2) mismatch (n={n})"
            );

            let mut pbuf_v4 = Vec::new();
            unsafe { build_u24_page_runs_v4(&runs, &counts, &lay10, &mut pbuf_v4) };
            walk_u24_page_cur(
                &mut pbuf_v4,
                n,
                orig_ptr,
                &counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(out, expected, "U24_page1024_cur (runs v4) mismatch (n={n})");

            let mut pbuf_v8 = Vec::new();
            unsafe { build_u24_page_runs_v8(&runs, &counts, &lay10, &mut pbuf_v8) };
            walk_u24_page_cur(
                &mut pbuf_v8,
                n,
                orig_ptr,
                &counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(out, expected, "U24_page1024_cur (runs v8) mismatch (n={n})");

            let mut pbuf_v8s = Vec::new();
            unsafe { build_u24_page_runs_v8_1store(&runs, &counts, &lay10, &mut pbuf_v8s) };
            walk_u24_page_cur(
                &mut pbuf_v8s,
                n,
                orig_ptr,
                &counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, expected,
                "U24_page1024_cur (runs v8_1store) mismatch (n={n})"
            );
        }

        // 5. U24 page2048 (Column + Runs AVX2)
        let lay11 = BytePageLayout::<11>::build(&counts);
        let mut pbuf11 = Vec::new();
        build_u24_page_col(ll, &counts, &lay11, &mut pbuf11);
        walk_u24_page_cur(
            &mut pbuf11,
            n,
            orig_ptr,
            &counts,
            &lay11,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U24_page2048_cur (col) mismatch (n={n})");

        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") {
            let mut pbuf11_ra = Vec::new();
            unsafe { build_u24_page_runs_avx2(&runs, &counts, &lay11, &mut pbuf11_ra) };
            walk_u24_page_cur(
                &mut pbuf11_ra,
                n,
                orig_ptr,
                &counts,
                &lay11,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, expected,
                "U24_page2048_cur (runs avx2) mismatch (n={n})"
            );
        }

        // 6. U21 pad384 (Column + Runs)
        let lay21 = U21PageLayout::build(&counts);
        let mut wbuf = Vec::new();
        build_u21_page_col(ll, &counts, &lay21, &mut wbuf);
        walk_u21_page_cur(
            &mut wbuf,
            n,
            orig_ptr,
            &counts,
            &lay21,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U21_pad384_cur (col) mismatch (n={n})");

        let mut wbuf_r = Vec::new();
        build_u21_page_runs(&runs, &counts, &lay21, &mut wbuf_r);
        walk_u21_page_cur(
            &mut wbuf_r,
            n,
            orig_ptr,
            &counts,
            &lay21,
            &mut scratch,
            &mut out,
        );
        assert_eq!(out, expected, "U21_pad384_cur (runs) mismatch (n={n})");
    }

    fn make_single_cycle_bwt(text: &[u8]) -> (Vec<u8>, u32) {
        let n = text.len();
        let mut rot: Vec<usize> = (0..n).collect();
        rot.sort_by(|&a, &b| {
            for i in 0..n {
                let ca = text[(a + i) % n];
                let cb = text[(b + i) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut ll = Vec::with_capacity(n);
        let mut orig = 0u32;
        for (i, &start) in rot.iter().enumerate() {
            if start == 0 {
                orig = i as u32;
            }
            ll.push(text[(start + n - 1) % n]);
        }
        (ll, orig)
    }

    #[test]
    fn exact_math_worst_case_bounds() {
        // Worst-case padding: 256 buckets, each count chosen to maximize ceiling waste while summing to 900_000.
        // For B=1024, 3*c % 1024 == 1 maximizes waste (1023 bytes). 3*342 = 1026 -> 2, 3*683 = 2049 -> 1!
        let mut counts = [0u32; 256];
        counts.fill(683);
        let rem = MAX_BZIP2_BLOCK - 256 * 683;
        counts[0] += rem as u32;
        assert_eq!(
            counts.iter().map(|&c| c as usize).sum::<usize>(),
            MAX_BZIP2_BLOCK
        );

        let lay10 = BytePageLayout::<10>::build(&counts);
        assert!(
            lay10.total_bytes < (1 << 22),
            "B=1024 overflow: {}",
            lay10.total_bytes
        );
        let lay11 = BytePageLayout::<11>::build(&counts);
        assert!(
            lay11.total_bytes < (1 << 22),
            "B=2048 overflow: {}",
            lay11.total_bytes
        );
        let rlay9 = RowPadLayout::<9>::build(&counts);
        assert!(
            rlay9.total_rows < (1 << 20),
            "S=512 overflow: {}",
            rlay9.total_rows
        );
        let lay21 = U21PageLayout::build(&counts);
        assert!(
            lay21.total_words * 3 < (1 << 20),
            "U21 overflow: {}",
            lay21.total_words * 3
        );

        // Verify divmod3_u20 is exact across the entire 20-bit domain [0, 2^20).
        for r in 0..(1u32 << 20) {
            let (q, rem) = divmod3_u20(r);
            debug_assert_eq!(q as u32, r / 3);
            debug_assert_eq!(rem, r % 3);
        }
    }

    #[test]
    fn synthetic_boundary_sizes_and_alphabets() {
        // Test exact boundary sizes including single-byte, 2-byte, exact page multiples,
        // and above 2*SEGS = 1024 so the 32-lane walk runs on synthetic blocks.
        let sizes = [
            1, 2, 3, 4, 7, 15, 16, 31, 32, 33, 63, 64, 127, 128, 340, 341, 342, 383, 384, 385, 511,
            512, 513, 1023, 1024, 1025, 1536, 2049, 4096,
        ];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        for &n in &sizes {
            // (a) Single-symbol alphabet (sigma = 1)
            let mono = vec![b'A'; n];
            verify_all_variants(&mono, 0);

            // (b) Pseudo-random BWT-like text over small alphabet (sigma = 7, runs-heavy)
            let mut text = Vec::with_capacity(n);
            for _ in 0..n {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let b = if (seed >> 60) < 10 {
                    b'a'
                } else {
                    b'a' + ((seed >> 32) % 7) as u8
                };
                text.push(b);
            }
            if n <= 2049 {
                let (ll, orig) = make_single_cycle_bwt(&text);
                verify_all_variants(&ll, orig);
            } else {
                // Direct BWT on 4096 bytes with high-entropy 256-symbol alphabet
                let mut text256 = Vec::with_capacity(n);
                for i in 0..n {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    text256.push(((seed >> 24) as u8).wrapping_add(i as u8));
                }
                let (ll, orig) = make_single_cycle_bwt(&text256);
                verify_all_variants(&ll, orig);
            }
        }
    }

    #[test]
    fn exact_page_multiple_bucket_boundary_overwrite_safety() {
        // Construct a block where multiple buckets have 3 * count == exact multiple of 1024
        // (impossible since gcd(3,1024)=1, wait: count=1024 has 3*1024 = 3*1024 exact multiple!)
        // Specifically count=1024 -> 3072 bytes = exactly 3 pages of 1024B!
        // Ensures overlapping 4-byte writes and AVX2 16-byte stores at bucket end never corrupt
        // the next bucket.
        let mut text = Vec::with_capacity(3072);
        for _ in 0..1024 {
            text.push(b'A');
            text.push(b'B');
            text.push(b'C');
        }
        // Perturb a few positions to keep a single non-trivial cycle while preserving exact 1024 counts.
        text.swap(0, 1);
        text.swap(17, 19);
        text.swap(500, 502);
        text.swap(2047, 2048);
        let (ll, orig) = make_single_cycle_bwt(&text);
        verify_all_variants(&ll, orig);
    }
}
