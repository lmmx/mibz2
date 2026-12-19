//! Isolated low-level OS/pointer helpers for `whole-output-provisioning` staged probe.
//! Kept outside `src/placed/` so `src/placed.rs` retains `#![forbid(unsafe_code)]`.

use core::ffi::c_void;

pub(crate) const PAGE: usize = 4096;

#[cfg(target_os = "linux")]
pub(crate) const MADV_HUGEPAGE: i32 = 14;
#[cfg(target_os = "linux")]
pub(crate) const MADV_POPULATE_WRITE: i32 = 23;
#[cfg(not(target_os = "linux"))]
pub(crate) const MADV_HUGEPAGE: i32 = 0;
#[cfg(not(target_os = "linux"))]
pub(crate) const MADV_POPULATE_WRITE: i32 = 0;

#[cfg(target_os = "linux")]
const PROT_READ_WRITE: i32 = 0x3;
#[cfg(target_os = "linux")]
const MAP_PRIVATE_ANON_HUGETLB: i32 = 0x02 | 0x20 | 0x40000;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn madvise(addr: *mut c_void, length: usize, advice: i32) -> i32;
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: isize,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> i32;
    fn __errno_location() -> *mut i32;
}

#[inline]
pub(crate) fn align_up(x: usize, align: usize) -> usize {
    (x + align - 1) & !(align - 1)
}

#[inline]
pub(crate) fn align_down(x: usize, align: usize) -> usize {
    x & !(align - 1)
}

/// Apply `madvise` strictly to the `align`-aligned interior of `slice`.
#[cfg(target_os = "linux")]
#[inline]
pub(crate) fn madvise_interior(slice: &[u8], align: usize, advice: i32) -> i32 {
    let start = slice.as_ptr() as usize;
    let end = start + slice.len();
    let lo = align_up(start, align);
    let hi = align_down(end, align);
    if hi <= lo {
        return 0;
    }
    // SAFETY: `[lo, hi)` is strictly inside `slice`'s live allocation and aligned to `align`.
    // `MADV_HUGEPAGE` and `MADV_POPULATE_WRITE` preserve contents and do not unmap memory.
    unsafe { madvise(lo as *mut c_void, hi - lo, advice) }
}

#[cfg(not(target_os = "linux"))]
#[inline]
pub(crate) fn madvise_interior(_slice: &[u8], _align: usize, _advice: i32) -> i32 {
    0
}

/// Probe explicit `mmap(MAP_HUGETLB)` (2 MiB kernel hugetlb pool). Returns `(ok, errno)`.
#[cfg(target_os = "linux")]
pub(crate) fn probe_map_hugetlb(bytes: usize) -> (bool, i32) {
    let len = align_up(bytes.max(2 << 20), 2 << 20);
    // SAFETY: anonymous mapping with fd = -1 and offset = 0; immediately unmapped on success.
    let p = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            PROT_READ_WRITE,
            MAP_PRIVATE_ANON_HUGETLB,
            -1,
            0,
        )
    };
    if p == (-1isize) as *mut c_void {
        // SAFETY: thread-local errno pointer from glibc.
        let err = unsafe { *__errno_location() };
        (false, err)
    } else {
        // SAFETY: `p` was returned by `mmap` with length `len`.
        unsafe { munmap(p, len) };
        (true, 0)
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn probe_map_hugetlb(_bytes: usize) -> (bool, i32) {
    (false, 0)
}

/// Disjoint-slice view over a live mutable destination buffer for bounded-horizon async prefaulting.
/// Callers uphold disjointness between every active `(lo, hi)` helper chunk and every `Finish` range
/// via `AsyncPool`'s mutex-guarded `assigned`/`prefault_next`/`in_flight` invariant.
pub(crate) struct DisjointBuf {
    base: usize,
    cap: usize,
}

impl DisjointBuf {
    pub(crate) fn new(dst: &mut [u8]) -> Self {
        Self {
            base: dst.as_mut_ptr() as usize,
            cap: dst.len(),
        }
    }

    pub(crate) fn base_addr(&self) -> usize {
        self.base
    }

    /// Run `f` on the disjoint subslice `[start, start + len)`.
    pub(crate) fn with_mut_slice<R>(
        &self,
        start: usize,
        len: usize,
        f: impl FnOnce(&mut [u8]) -> R,
    ) -> R {
        assert!(start.checked_add(len).is_some_and(|e| e <= self.cap));
        // SAFETY: caller guarantees `[start, start + len)` is exclusively held by this worker
        // (disjoint from every other worker and every helper's `in_flight` / future `prefault_next`).
        let slice = unsafe { std::slice::from_raw_parts_mut((self.base + start) as *mut u8, len) };
        f(slice)
    }

    /// Prefault `[lo, hi)` via `MADV_POPULATE_WRITE`.
    pub(crate) fn prefault_mpw(&self, lo: usize, hi: usize) {
        assert!(lo <= hi && hi <= self.cap);
        #[cfg(target_os = "linux")]
        if hi > lo {
            let ptr = (self.base + lo) as *mut c_void;
            // SAFETY: `[base + lo, base + hi)` is page-aligned, inside `dst`, and disjoint from
            // all active workers and other helpers while listed in `in_flight`.
            unsafe {
                let _ = madvise(ptr, hi - lo, MADV_POPULATE_WRITE);
            }
        }
    }

    /// Prefault `[lo, hi)` via portable 4 KiB-stride zero writes.
    pub(crate) fn prefault_touch4k(&self, lo: usize, hi: usize) {
        assert!(lo <= hi && hi <= self.cap);
        let ptr = (self.base + lo) as *mut u8;
        let len = hi - lo;
        let mut off = 0;
        while off < len {
            // SAFETY: `[lo, hi)` is exclusively owned by this helper while listed in `in_flight`,
            // and `dst` is already zero-initialized `u8` memory.
            unsafe {
                std::ptr::write_volatile(ptr.add(off), 0u8);
            }
            off += PAGE;
        }
    }
}
