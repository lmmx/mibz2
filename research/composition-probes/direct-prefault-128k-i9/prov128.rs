//! Research-only output-page provisioning module for `bench-direct-prefault-128k-i9`.
//! Lives outside `src/placed*` and `src/open*` (those keep `#![forbid(unsafe_code)]`).
//!
//! Three matched arms on `v0.5.35` `decode_parallel`'s direct route:
//! - `0` = `direct-plain`: unmodified first-touch demand-zero faulting (zero `madvise`).
//! - `1` = `direct-mpw-block`: whole-block `MADV_POPULATE_WRITE` once per `Work::Finish` (#3871).
//! - `2` = `direct-mpw-128k`: 128 KiB chunked `MADV_POPULATE_WRITE` (16 KiB lookahead) in
//!   `Program::emit_chunked` and `Buffer::finish`.
//!
//! Reusable-buffer exclusion is structural, not global: `Decode::provision_mode` defaults to `0`
//! in `Decode::new` and is only set inside `placed::contiguous::budget::attempt_budget` on fresh
//! `demand_zero::try_zeroed` allocations with `capacity >= MIN_CAP`. `try_decode_into` always runs
//! with `provision_mode == 0` and can never invoke `madvise`, even concurrently.
//!
//! NOT production code; independent B5 review is required before any future promotion.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::OnceLock;

/// Selected arm mode: `0` plain, `1` whole-block, `2` 128 KiB chunked.
pub static ARM: AtomicU8 = AtomicU8::new(0);
/// Whether the most recent `decode_parallel_direct` attempt succeeded on the direct route.
pub static DIRECT: AtomicBool = AtomicBool::new(false);
/// Sticky flag tripped on `EINVAL` (22) or `ENOSYS` (38) so older kernels (<5.14) stop calling.
pub static UNSUPPORTED: AtomicBool = AtomicBool::new(false);

pub static CALLS: AtomicU64 = AtomicU64::new(0);
pub static BYTES: AtomicU64 = AtomicU64::new(0);
pub static FAILED: AtomicU64 = AtomicU64::new(0);
pub static ERRNO: AtomicI32 = AtomicI32::new(0);

/// Reservations below 16 MiB keep ordinary first-touch faulting (matches #3871 / #3709).
pub const MIN_CAP: usize = 16 << 20;
/// Fixed x86-64 base page size used for inward rounding (larger pages can only cause a refusal).
pub const PAGE: usize = 4096;
/// Chunk size for `direct-mpw-128k` (128 KiB stays inside i9-10900K's 256 KiB private L2).
pub const MPW_CHUNK: usize = 128 << 10;
/// Trigger the next chunk when within 16 KiB of `prov_end`.
pub const MPW_AHEAD: usize = 16 << 10;

/// Linux `madvise(2)` advice constant (Linux >= 5.14).
#[cfg(target_os = "linux")]
const MADV_POPULATE_WRITE: i32 = 23;
#[cfg(target_os = "linux")]
const EINVAL: i32 = 22;
#[cfg(target_os = "linux")]
const ENOSYS: i32 = 38;

/// VM validation hook only: a workstation row with `forced_workers != null` is void.
pub fn forced() -> Option<usize> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    *F.get_or_init(|| std::env::var("PROV128_FORCE_WORKERS").ok()?.parse().ok())
}

/// Reset per-call telemetry and sticky unsupported state (called between benchmark/test runs).
pub fn reset_counters() {
    DIRECT.store(false, Relaxed);
    UNSUPPORTED.store(false, Relaxed);
    CALLS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    FAILED.store(0, Relaxed);
    ERRNO.store(0, Relaxed);
}

/// Mode to store on a fresh `attempt_budget` `Decode` instance. Returns `0` below `MIN_CAP`.
#[inline]
pub fn mode_for_fresh(capacity: usize) -> u8 {
    if capacity < MIN_CAP {
        return 0;
    }
    let m = ARM.load(Relaxed);
    if m == 1 || m == 2 {
        m
    } else {
        0
    }
}

/// Inward 4 KiB page-aligned range `(lo, len)` wholly contained in `[base, base + len)`.
/// Returns `None` on overflow or when no whole page lies inside the slice.
#[inline]
pub fn aligned_block_range(base: usize, slice_len: usize) -> Option<(usize, usize)> {
    let end = base.checked_add(slice_len)?;
    let rem = base & (PAGE - 1);
    let lo = if rem == 0 {
        base
    } else {
        base.checked_add(PAGE - rem)?
    };
    let hi = end & !(PAGE - 1);
    if hi > lo {
        Some((lo, hi - lo))
    } else {
        None
    }
}

/// Next inward page-aligned 128 KiB window `(lo, len, new_prov_end)` strictly inside
/// `[base, base + slice_len)`, starting at or after `prov_end.max(cur)`.
/// Returns `None` when no syscall should be issued yet (still ahead) or at/past end.
#[inline]
pub fn next_chunk_range(
    base: usize,
    slice_len: usize,
    cur: usize,
    prov_end: usize,
) -> Option<(usize, usize, usize)> {
    if prov_end != 0 && cur.saturating_add(MPW_AHEAD) < prov_end {
        return None;
    }
    if prov_end >= slice_len {
        return None;
    }
    let dst_end = base.checked_add(slice_len)?;
    let dst_hi = dst_end & !(PAGE - 1);
    let start_off = prov_end.max(cur);
    let win_start = base.checked_add(start_off)?;
    let rem = win_start & (PAGE - 1);
    let lo = if rem == 0 {
        win_start
    } else {
        win_start.checked_add(PAGE - rem)?
    };
    if lo >= dst_hi {
        return None;
    }
    let hi = lo.saturating_add(MPW_CHUNK).min(dst_hi);
    if hi <= lo {
        return None;
    }
    let new_end = (hi - base).min(slice_len);
    Some((lo, hi - lo, new_end))
}

#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(addr: *mut core::ffi::c_void, len: usize, advice: i32) -> i32;
}

/// Single `unsafe` FFI boundary: populate existing anonymous pages `[lo, lo + len)` for writing.
///
/// # Safety
/// Callers must guarantee:
/// 1. `lo` and `len` are non-zero multiples of `PAGE` (4096) with no address overflow.
/// 2. `[lo, lo + len)` lies wholly inside a live, writable, exclusively borrowed `&mut [u8]`.
#[cfg(target_os = "linux")]
#[inline]
unsafe fn call_madvise(lo: usize, len: usize) -> bool {
    if UNSUPPORTED.load(Relaxed) {
        return false;
    }
    // SAFETY (B5):
    // 1. Preconditions enforced by `aligned_block_range` / `next_chunk_range`: `lo` and `len` are
    //    4 KiB page-aligned, `len > 0`, and `[lo, lo + len)` lies strictly inside the caller's
    //    live, writable, exclusively borrowed `dst: &mut [u8]` for the duration of the syscall.
    // 2. `MADV_POPULATE_WRITE` (23) only populates/faults existing anonymous pages in the VMA. It
    //    never unmaps, changes permissions, or modifies initialized page contents.
    // 3. Return code is checked immediately; any failure is counted and handled by falling back
    //    to ordinary demand-zero stores. `EINVAL`/`ENOSYS` latch `UNSUPPORTED` so older kernels
    //    (< 5.14) incur at most one failed syscall per run.
    let r = unsafe { madvise(lo as *mut core::ffi::c_void, len, MADV_POPULATE_WRITE) };
    CALLS.fetch_add(1, Relaxed);
    if r == 0 {
        BYTES.fetch_add(len as u64, Relaxed);
        true
    } else {
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
        FAILED.fetch_add(1, Relaxed);
        ERRNO.store(e, Relaxed);
        if e == EINVAL || e == ENOSYS {
            UNSUPPORTED.store(true, Relaxed);
        }
        false
    }
}

/// Whole-block provisioning (`direct-mpw-block`, arm 1, matching #3871).
#[inline]
pub fn provision_block(dst: &mut [u8]) {
    #[cfg(target_os = "linux")]
    {
        if UNSUPPORTED.load(Relaxed) {
            return;
        }
        if let Some((lo, len)) = aligned_block_range(dst.as_mut_ptr() as usize, dst.len()) {
            // SAFETY: `aligned_block_range` guarantees `[lo, lo + len)` is page-aligned and
            // wholly inside the live exclusive borrow `dst`.
            let _ = unsafe { call_madvise(lo, len) };
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = dst;
    }
}

/// 128 KiB chunked provisioning (`direct-mpw-128k`, arm 2).
/// On any failure (`ENOMEM`, `EINVAL`, `EFAULT`, etc.), sets `*prov_end = dst.len()` so the rest
/// of the block falls back cleanly to normal demand-zero faulting without repeated failed syscalls.
#[inline]
pub fn provision_chunk(dst: &mut [u8], cur: usize, prov_end: &mut usize) {
    #[cfg(target_os = "linux")]
    {
        if UNSUPPORTED.load(Relaxed) {
            *prov_end = dst.len();
            return;
        }
        let base = dst.as_mut_ptr() as usize;
        let dlen = dst.len();
        if let Some((lo, len, new_end)) = next_chunk_range(base, dlen, cur, *prov_end) {
            // SAFETY: `next_chunk_range` guarantees `[lo, lo + len)` is page-aligned and wholly
            // inside the live exclusive borrow `dst`.
            if unsafe { call_madvise(lo, len) } {
                *prov_end = new_end;
            } else {
                *prov_end = dlen;
            }
        } else if *prov_end < dlen && (cur.saturating_add(MPW_AHEAD) >= *prov_end || *prov_end == 0) {
            // Tail smaller than one aligned page (or overflow): no more aligned calls remain.
            *prov_end = dlen;
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dst, cur, prov_end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_range_edge_cases() {
        assert_eq!(aligned_block_range(0x1000, 0), None);
        assert_eq!(aligned_block_range(0x1001, 4095), None);
        assert_eq!(aligned_block_range(0x1001, 4096), None);
        assert_eq!(aligned_block_range(0x1000, 4096), Some((0x1000, 4096)));
        assert_eq!(aligned_block_range(0x1001, 8192), Some((0x2000, 4096)));
        assert_eq!(aligned_block_range(0x1200, 12000), Some((0x2000, 8192)));
        assert_eq!(aligned_block_range(usize::MAX - 10, 100), None);
        assert_eq!(aligned_block_range(usize::MAX - 4095, 4096), None);
    }

    #[test]
    fn chunk_range_stepping_and_overflow() {
        let base = 0x100_0000;
        let len = (300 << 10) + 123;
        // First call starts at page-aligned base, covers 128 KiB.
        assert_eq!(
            next_chunk_range(base, len, 0, 0),
            Some((base, MPW_CHUNK, MPW_CHUNK))
        );
        // Inside lookahead margin: no call yet.
        assert_eq!(
            next_chunk_range(base, len, MPW_CHUNK - MPW_AHEAD - 1, MPW_CHUNK),
            None
        );
        // At lookahead boundary: next 128 KiB chunk.
        assert_eq!(
            next_chunk_range(base, len, MPW_CHUNK - MPW_AHEAD, MPW_CHUNK),
            Some((base + MPW_CHUNK, MPW_CHUNK, 2 * MPW_CHUNK))
        );
        // Final chunk clamps inward to page boundary.
        let tail_aligned = (base + len) & !(PAGE - 1);
        assert_eq!(
            next_chunk_range(base, len, 2 * MPW_CHUNK, 2 * MPW_CHUNK),
            Some((
                base + 2 * MPW_CHUNK,
                tail_aligned - (base + 2 * MPW_CHUNK),
                tail_aligned - base
            ))
        );
        // After aligned tail, nothing remains.
        assert_eq!(
            next_chunk_range(base, len, tail_aligned - base, tail_aligned - base),
            None
        );
        // Unaligned base rounds inward.
        let ubase = base + 500;
        assert_eq!(
            next_chunk_range(ubase, 200 << 10, 0, 0),
            Some((base + PAGE, MPW_CHUNK, (base + PAGE + MPW_CHUNK) - ubase))
        );
        // Cursor jumps ahead of prov_end: starts from rounded cur, not stale prov_end.
        assert_eq!(
            next_chunk_range(base, 512 << 10, 300 << 10, 128 << 10),
            Some((base + (300 << 10), MPW_CHUNK, 428 << 10))
        );
        // Overflow guards.
        assert_eq!(next_chunk_range(usize::MAX - 10, 100, 0, 0), None);
        assert_eq!(next_chunk_range(usize::MAX - 4096, 8192, 0, 0), None);
        assert_eq!(next_chunk_range(base, 4095, 0, 0), None);
        assert_eq!(next_chunk_range(base, 128 << 10, 128 << 10, 128 << 10), None);
    }

    #[test]
    fn mode_for_fresh_respects_min_cap() {
        ARM.store(2, Relaxed);
        assert_eq!(mode_for_fresh(MIN_CAP - 1), 0);
        assert_eq!(mode_for_fresh(MIN_CAP), 2);
        ARM.store(1, Relaxed);
        assert_eq!(mode_for_fresh(MIN_CAP), 1);
        ARM.store(0, Relaxed);
        assert_eq!(mode_for_fresh(MIN_CAP), 0);
        ARM.store(9, Relaxed);
        assert_eq!(mode_for_fresh(MIN_CAP), 0);
    }

    #[test]
    fn miri_aligned_block_range_provenance() {
        let mut backing = vec![0xAAu8; (300 << 10) + 64];
        let slice = &mut backing[13..13 + (300 << 10)];
        let base = slice.as_mut_ptr() as usize;
        let (lo, len) = aligned_block_range(base, slice.len()).expect("aligned range");
        assert_eq!(lo % PAGE, 0);
        assert_eq!(len % PAGE, 0);
        assert!(lo >= base && lo + len <= base + slice.len());
        let off = lo - base;
        for b in &mut slice[off..off + len] {
            *b = 0x55;
        }
        assert!(slice[off..off + len].iter().all(|&b| b == 0x55));
        assert!(slice[..off].iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn miri_next_chunk_range_provenance_and_step() {
        let mut backing = vec![0u8; (320 << 10) + 123];
        let slice = &mut backing[37..37 + (320 << 10)];
        let base = slice.as_mut_ptr() as usize;
        let mut prov_end = 0usize;
        let mut prev_hi = 0usize;
        let mut total_bytes = 0usize;
        let mut steps = 0usize;
        let mut cur = 0usize;
        while cur < slice.len() {
            if let Some((lo, len, new_end)) = next_chunk_range(base, slice.len(), cur, prov_end) {
                assert_eq!(lo % PAGE, 0);
                assert_eq!(len % PAGE, 0);
                assert!(len > 0 && len <= MPW_CHUNK);
                assert!(lo >= base && lo + len <= base + slice.len());
                if prev_hi != 0 {
                    assert!(lo >= prev_hi, "chunks must be monotonic and non-overlapping");
                }
                let off = lo - base;
                for b in &mut slice[off..off + len] {
                    *b = (steps as u8).wrapping_add(1);
                }
                assert_eq!(new_end, off + len);
                prev_hi = lo + len;
                prov_end = new_end;
                total_bytes += len;
                steps += 1;
            }
            cur = cur.saturating_add(4096);
        }
        assert!(steps >= 2, "expected multiple 128 KiB chunks, got {steps}");
        assert!(total_bytes > 256 << 10 && total_bytes <= slice.len());
    }

    #[test]
    fn miri_mode_and_counters_scoped_threads() {
        reset_counters();
        ARM.store(2, Relaxed);
        assert_eq!(mode_for_fresh(MIN_CAP - 1), 0);
        assert_eq!(mode_for_fresh(MIN_CAP), 2);
        std::thread::scope(|s| {
            for i in 0..4u64 {
                s.spawn(move || {
                    let _ = mode_for_fresh(MIN_CAP);
                    CALLS.fetch_add(1, Relaxed);
                    BYTES.fetch_add((i + 1) * PAGE as u64, Relaxed);
                    if i == 0 {
                        FAILED.fetch_add(1, Relaxed);
                        ERRNO.store(12, Relaxed);
                    }
                });
            }
        });
        assert_eq!(CALLS.load(Relaxed), 4);
        assert_eq!(BYTES.load(Relaxed), 10 * PAGE as u64);
        assert_eq!(FAILED.load(Relaxed), 1);
        assert_eq!(ERRNO.load(Relaxed), 12);
        assert!(!DIRECT.load(Relaxed));
        assert!(!UNSUPPORTED.load(Relaxed));
        reset_counters();
        assert_eq!(CALLS.load(Relaxed), 0);
        assert_eq!(BYTES.load(Relaxed), 0);
        assert_eq!(FAILED.load(Relaxed), 0);
        assert_eq!(ERRNO.load(Relaxed), 0);
    }
}
