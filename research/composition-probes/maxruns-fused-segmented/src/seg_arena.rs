//! Post-#2341 `512 B` flat chunk arena with decoupled `TILE = 256` flush and AVX2 reverse-assemble
//! for 32-lane software-prefetched `Segmented` inverse-BWT walks.

pub const SEGS: usize = 512;
pub const LANES: usize = 32;
pub const TILE: usize = 256;
pub const SEG_CHUNK: usize = 512;
pub const MAX_BZIP2_BLOCK: usize = 900_000;

const _: () = assert!(TILE <= SEG_CHUNK);
const _: () = assert!(LANES == 32);

/// Deterministic pseudo-random segment start generator (matches `src/bwt.rs` & `compact-lf`).
#[inline]
pub fn random_rows(n: usize, m: usize) -> Vec<u32> {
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

/// Exact upper bound on `SEG_CHUNK`-byte chunks needed for `n` rows partitioned into `ns` segments.
#[inline]
pub const fn seg_arena_chunks(n: usize, ns: usize) -> usize {
    ns + n / SEG_CHUNK + 1
}

/// Flat-arena reusable scratch for 32-lane `Segmented` walks (`~1.11 MiB` for `n = 900,000`).
#[derive(Default)]
pub struct SegArena {
    pub starts: Vec<u32>,
    pub arena: Vec<u8>,
    pub next_chunk: Vec<u32>,
    pub head_chunk: Vec<u32>,
    pub seg_len: Vec<usize>,
    pub seg_next: Vec<usize>,
    pub used_chunks: u32,
}

impl SegArena {
    /// Prepare arena capacity for `n` output bytes and `ns` segments without zero-filling `arena`.
    pub fn reset_for(&mut self, n: usize, ns: usize) {
        let chunks = seg_arena_chunks(n, ns);
        let need_bytes = chunks * SEG_CHUNK;
        if self.arena.len() < need_bytes {
            self.arena.resize(need_bytes, 0);
        }
        if self.next_chunk.len() < chunks {
            self.next_chunk.resize(chunks, u32::MAX);
        }
        self.head_chunk.clear();
        self.head_chunk.resize(ns, u32::MAX);
        self.seg_len.clear();
        self.seg_len.resize(ns, 0);
        self.seg_next.clear();
        self.seg_next.resize(ns, usize::MAX);
        self.used_chunks = 0;
    }

    /// Peak allocated bytes across arena + metadata.
    pub fn allocated_bytes(&self) -> usize {
        self.arena.capacity()
            + self.next_chunk.capacity() * 4
            + self.head_chunk.capacity() * 4
            + self.seg_len.capacity() * std::mem::size_of::<usize>()
            + self.seg_next.capacity() * std::mem::size_of::<usize>()
            + self.starts.capacity() * 4
    }

    /// Allocate one fresh `SEG_CHUNK`-byte chunk, linking it after `prev` (if `prev != u32::MAX`).
    #[inline(always)]
    pub fn alloc_chunk(&mut self, prev: u32) -> u32 {
        let c = self.used_chunks;
        self.used_chunks = c + 1;
        let idx = c as usize;
        if idx >= self.next_chunk.len() {
            // Cold growth guard for degenerate/corrupt inputs exceeding normal bijection bound.
            let new_chunks = (idx + 64).max(self.next_chunk.len() * 2);
            self.next_chunk.resize(new_chunks, u32::MAX);
            self.arena.resize(new_chunks * SEG_CHUNK, 0);
        }
        self.next_chunk[idx] = u32::MAX;
        if prev != u32::MAX {
            self.next_chunk[prev as usize] = c;
        }
        c
    }
}

/// Active lane state for decoupled `TILE = 256` flush into `SEG_CHUNK = 512` flat arena.
#[derive(Clone, Copy)]
pub struct FlatLane {
    pub row: u32,
    pub seg: usize,
    pub chunk: u32,
    pub off: usize,
    pub len: usize,
}

impl FlatLane {
    pub const EMPTY: Self = Self {
        row: 0,
        seg: usize::MAX,
        chunk: u32::MAX,
        off: 0,
        len: 0,
    };

    /// Append `slice` (length `<= TILE <= SEG_CHUNK`) onto this lane's chunk chain.
    #[inline(always)]
    pub fn flush_slice(&mut self, arena: &mut SegArena, slice: &[u8]) {
        let len = slice.len();
        if len == 0 {
            return;
        }
        debug_assert!(len <= SEG_CHUNK);
        debug_assert!(self.off <= SEG_CHUNK);
        let fit = SEG_CHUNK - self.off;
        if len <= fit {
            let base = self.chunk as usize * SEG_CHUNK + self.off;
            // SAFETY: `self.chunk` was allocated by `arena.alloc_chunk`, so
            // `(self.chunk + 1) * SEG_CHUNK <= arena.arena.len()`, and `self.off + len <= SEG_CHUNK`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    slice.as_ptr(),
                    arena.arena.as_mut_ptr().add(base),
                    len,
                );
            }
            self.off += len;
        } else {
            if fit > 0 {
                let base = self.chunk as usize * SEG_CHUNK + self.off;
                // SAFETY: `self.off + fit == SEG_CHUNK`, strictly inside chunk `self.chunk`.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        slice.as_ptr(),
                        arena.arena.as_mut_ptr().add(base),
                        fit,
                    );
                }
            }
            let next_c = arena.alloc_chunk(self.chunk);
            let rem = len - fit;
            let base = next_c as usize * SEG_CHUNK;
            // SAFETY: `next_c` was just allocated and `rem < len <= SEG_CHUNK`.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    slice.as_ptr().add(fit),
                    arena.arena.as_mut_ptr().add(base),
                    rem,
                );
            }
            self.chunk = next_c;
            self.off = rem;
        }
        self.len += len;
    }

    /// Append one single byte (used for tail drain).
    #[inline(always)]
    pub fn push_byte(&mut self, arena: &mut SegArena, byte: u8) {
        if self.off == SEG_CHUNK {
            self.chunk = arena.alloc_chunk(self.chunk);
            self.off = 0;
        }
        let idx = self.chunk as usize * SEG_CHUNK + self.off;
        // SAFETY: `self.chunk` is a valid allocated chunk and `self.off < SEG_CHUNK`.
        unsafe { *arena.arena.as_mut_ptr().add(idx) = byte };
        self.off += 1;
        self.len += 1;
    }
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

/// Fast AVX2/scalar reverse-copy of `src` into `dst[0..src.len()]`.
///
/// # Safety
/// Caller guarantees `dst` is valid for `src.len()` writable bytes non-overlapping with `src`.
#[inline]
pub unsafe fn reverse_copy_fast(src: &[u8], dst: *mut u8) {
    let len = src.len();
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") && len >= 32 {
        reverse_copy_avx2(src.as_ptr(), dst, len);
        return;
    }
    reverse_copy_scalar(src.as_ptr(), dst, len);
}

/// Repeat a short cycle of length `m` sitting at `out[n - m .. n]` forward from `out[0]`
/// to fill `out[0..n]`, matching `libbzip2` and `mibz2::bwt::Segmented::invert` on non-BWT
/// multi-cycle permutations where `m` does not divide `n`.
#[inline]
pub fn repeat_cycle_front(out: &mut [u8], m: usize) {
    let n = out.len();
    if m == 0 || m >= n {
        return;
    }
    out.copy_within(n - m..n, 0);
    let mut filled = m;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

/// Reverse-assemble segment chains from `SegArena` into `out[0..n]`.
#[inline(never)]
pub fn assemble_flat_reversed(s: &SegArena, first: usize, n: usize, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(n);
    let dst_base = out.spare_capacity_mut().as_mut_ptr().cast::<u8>();
    let arena_ptr = s.arena.as_ptr();
    #[cfg(target_arch = "x86_64")]
    let has_avx2 = std::is_x86_feature_detected!("avx2");

    // Compute cycle length once (1 loop over <= 512 segments, < 200 ns) so short non-dividing
    // cycles repeat forward from out[0] just like libbzip2 / Segmented::invert.
    let mut cycle_len = 0usize;
    let mut c_it = first;
    loop {
        cycle_len += s.seg_len[c_it];
        c_it = s.seg_next[c_it];
        if c_it == first || cycle_len >= n {
            break;
        }
    }
    let m = cycle_len.min(n);
    let mut pos = m;
    let mut cur = first;
    while pos > 0 {
        let mut rem = s.seg_len[cur].min(pos);
        let mut c = s.head_chunk[cur];
        while rem > 0 {
            let take = rem.min(SEG_CHUNK);
            pos -= take;
            let src_off = c as usize * SEG_CHUNK;
            // SAFETY: `c` is a valid chunk in `s.arena`, `take <= SEG_CHUNK`,
            // and `pos + take <= m <= n <= out.capacity()`.
            unsafe {
                let src = arena_ptr.add(src_off);
                let dst = dst_base.add(pos);
                #[cfg(target_arch = "x86_64")]
                if has_avx2 && take >= 32 {
                    reverse_copy_avx2(src, dst, take);
                } else {
                    reverse_copy_scalar(src, dst, take);
                }
                #[cfg(not(target_arch = "x86_64"))]
                reverse_copy_scalar(src, dst, take);
            }
            rem -= take;
            c = s.next_chunk[c as usize];
        }
        cur = s.seg_next[cur];
        if cur == first {
            break;
        }
    }
    // SAFETY: `out[0..m]` was initialized above.
    unsafe { out.set_len(m) };
    if m < n {
        // SAFETY: `out.capacity() >= n`, and we repeat `out[0..m]` forward to fill `out[0..n]`.
        out.resize(n, 0);
        let mut filled = m;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}
