//! Research-only memory kernels (`K1_chunked_mpw_128k` and `K2_tile_nt_stream`).
//! Lives outside `src/placed*` and `src/open*` (those keep `#![forbid(unsafe_code)]`).
//! NOT production code; independent B5 review is required before any future promotion.
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicU8, Ordering::Relaxed};

/// Arm selector:
/// 0 = K0_stock (unmodified direct route)
/// 1 = K1_chunked_mpw_128k (128 KiB page-aligned MADV_POPULATE_WRITE inside emit/finish)
/// 2 = K2_tile_nt_stream (64 KiB hot tile -> CRC -> aligned AVX2 NT stream + sfence)
pub static ARM: AtomicU8 = AtomicU8::new(0);
pub static MPW_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static SIMULATE_MPW_FAIL: AtomicBool = AtomicBool::new(false);

pub static MPW_CALLS: AtomicU64 = AtomicU64::new(0);
pub static MPW_BYTES: AtomicU64 = AtomicU64::new(0);
pub static MPW_FAILS: AtomicU64 = AtomicU64::new(0);
pub static MPW_ERRNO: AtomicI32 = AtomicI32::new(0);
pub static NT_BYTES: AtomicU64 = AtomicU64::new(0);
pub static NT_BLOCKS: AtomicU64 = AtomicU64::new(0);

/// Gate matching `#3871` / `#3709`: reservations below 16 MiB skip batched `madvise`.
pub const MIN_CAP: usize = 16 << 20;
const PAGE: usize = 4096;
const MPW_CHUNK: usize = 128 << 10;
const MPW_AHEAD: usize = 16 << 10;

#[inline]
pub fn arm() -> u8 {
    ARM.load(Relaxed)
}

pub fn reset_counters() {
    MPW_CALLS.store(0, Relaxed);
    MPW_BYTES.store(0, Relaxed);
    MPW_FAILS.store(0, Relaxed);
    MPW_ERRNO.store(0, Relaxed);
    NT_BYTES.store(0, Relaxed);
    NT_BLOCKS.store(0, Relaxed);
}

pub fn set_capacity(capacity: usize) {
    let active = arm() == 1 && capacity >= MIN_CAP;
    MPW_ACTIVE.store(active, Relaxed);
}

#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(addr: *mut core::ffi::c_void, len: usize, advice: i32) -> i32;
}

/// Request 4 KiB pages for the next 128 KiB window strictly inside `dst`, starting at or
/// after `(*prov_end).max(cur)` and rounded inward to page boundaries.
///
/// Any failure (older kernel EINVAL, ENOMEM, EFAULT, or simulated failure) is counted and
/// ignored so ordinary stores fall back to standard demand-zero faulting with exact output.
#[inline]
pub fn provision_chunk(dst: &mut [u8], cur: usize, prov_end: &mut usize) {
    if !MPW_ACTIVE.load(Relaxed) {
        return;
    }
    if *prov_end != 0 && cur.saturating_add(MPW_AHEAD) < *prov_end {
        return;
    }
    if *prov_end >= dst.len() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        const MADV_POPULATE_WRITE: i32 = 23;
        let base = dst.as_mut_ptr() as usize;
        let Some(dst_end) = base.checked_add(dst.len()) else {
            *prov_end = dst.len();
            return;
        };
        let dst_hi = dst_end & !(PAGE - 1);
        let win_start = base.saturating_add((*prov_end).max(cur));
        let lo = win_start.next_multiple_of(PAGE);
        if lo >= dst_hi {
            *prov_end = dst.len();
            return;
        }
        let hi = lo.saturating_add(MPW_CHUNK).min(dst_hi);
        let len = hi - lo;
        *prov_end = (hi - base).min(dst.len());
        MPW_CALLS.fetch_add(1, Relaxed);
        if SIMULATE_MPW_FAIL.load(Relaxed) {
            MPW_FAILS.fetch_add(1, Relaxed);
            MPW_ERRNO.store(12, Relaxed); // ENOMEM
            return;
        }
        // SAFETY (B5):
        // 1. `[lo, hi)` is 4 KiB page-aligned (`lo` via `next_multiple_of(PAGE)`, `hi <= dst_hi`).
        // 2. `base <= lo < hi <= dst_end`, so `[lo, hi)` lies wholly within the live, writable,
        //    exclusively borrowed slice `dst` for the entire duration of the syscall.
        // 3. `MADV_POPULATE_WRITE` (23) only populates/faults existing anonymous pages and never
        //    unmaps, changes permissions, or alters initialized contents.
        // 4. Error return is checked and ignored cleanly (ordinary stores then fault normally).
        let r = unsafe { madvise(lo as *mut core::ffi::c_void, len, MADV_POPULATE_WRITE) };
        if r == 0 {
            MPW_BYTES.fetch_add(len as u64, Relaxed);
        } else {
            let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
            MPW_FAILS.fetch_add(1, Relaxed);
            MPW_ERRNO.store(e, Relaxed);
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (cur, prov_end);
    }
}

/// Copy `src` to `dst` using 32-byte-aligned AVX2 non-temporal stores (`_mm256_stream_si256`).
/// Caller MUST invoke [`nt_fence`] before publishing `dst` to any other thread or returning
/// ownership of `dst` to the caller.
#[inline]
pub fn nt_copy_tile(dst: &mut [u8], src: &[u8], avx2: bool) {
    debug_assert_eq!(dst.len(), src.len());
    #[cfg(target_arch = "x86_64")]
    {
        if avx2 && dst.len() >= 128 {
            // SAFETY (B5): `avx2` was verified at runtime by `Kernels::detect()`.
            // `dst` and `src` are disjoint valid slices of identical length `dst.len()`.
            unsafe { nt_copy_avx2(dst.as_mut_ptr(), src.as_ptr(), dst.len()) };
            return;
        }
    }
    let _ = avx2;
    dst.copy_from_slice(src);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn nt_copy_avx2(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    let rem_align = (dst as usize) & 31;
    let head = if rem_align == 0 { 0 } else { 32 - rem_align };
    let head = head.min(len);
    if head > 0 {
        std::ptr::copy_nonoverlapping(src, dst, head);
    }
    let mut off = head;
    let mut streamed = 0usize;
    while off + 128 <= len {
        // SAFETY (B5):
        // - `off` starts aligned to 32 bytes for `dst` and advances only by multiples of 32/128,
        //   so `dst.add(off + {0,32,64,96})` are strictly 32-byte-aligned.
        // - `off + 128 <= len` guarantees all 4 loads and 4 stores stay within `[0, len)`.
        // - `src` and `dst` are distinct Rust slices (`&[u8]` vs `&mut [u8]`), hence non-overlapping.
        // - `avx2` is enabled on this target_feature function and checked by the caller.
        let v0 = _mm256_loadu_si256(src.add(off) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(off + 32) as *const __m256i);
        let v2 = _mm256_loadu_si256(src.add(off + 64) as *const __m256i);
        let v3 = _mm256_loadu_si256(src.add(off + 96) as *const __m256i);
        _mm256_stream_si256(dst.add(off) as *mut __m256i, v0);
        _mm256_stream_si256(dst.add(off + 32) as *mut __m256i, v1);
        _mm256_stream_si256(dst.add(off + 64) as *mut __m256i, v2);
        _mm256_stream_si256(dst.add(off + 96) as *mut __m256i, v3);
        off += 128;
        streamed += 128;
    }
    while off + 32 <= len {
        let v = _mm256_loadu_si256(src.add(off) as *const __m256i);
        _mm256_stream_si256(dst.add(off) as *mut __m256i, v);
        off += 32;
        streamed += 32;
    }
    if off < len {
        std::ptr::copy_nonoverlapping(src.add(off), dst.add(off), len - off);
    }
    if streamed > 0 {
        NT_BYTES.fetch_add(streamed as u64, Relaxed);
    }
}

/// Emit `sfence` once per block after `nt_copy_tile` so weakly-ordered WC stores are globally
/// ordered before the worker returns from `Work::Finish` and before `std::thread::scope` joins.
#[inline]
pub fn nt_fence(avx2: bool) {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        // SAFETY (B5): `_mm_sfence` is SSE2 (always available on x86_64) and takes no pointers.
        unsafe { std::arch::x86_64::_mm_sfence() };
        NT_BLOCKS.fetch_add(1, Relaxed);
    }
    let _ = avx2;
}
