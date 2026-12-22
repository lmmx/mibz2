//! Isolated Linux `mmap`/`munmap`/`madvise` slab backing and process-local reclaimable
//! huge-page slab pool (Neon #9 prototype, strictly outside `src/`).
//!
//! Safety / B5 invariants for the single isolated `unsafe` FFI surface:
//! 1. Every `SlabBacking` uniquely owns a non-null, page-aligned anonymous private `mmap`
//!    mapping of `cap > 0` bytes (`PROT_READ | PROT_WRITE`, `MAP_PRIVATE | MAP_ANONYMOUS`).
//! 2. When `hugepage == true`, the mapping is over-allocated by `HUGE_PAGE` (2 MiB) and
//!    trimmed with `munmap` on both ends so `ptr` is strictly 2 MiB-aligned and `cap` is a
//!    non-zero multiple of 2 MiB, enabling `madvise(MADV_HUGEPAGE)` on 100% of the range.
//! 3. All bytes in `0..cap` are kernel-initialized (fresh zero pages on first touch, or
//!    valid bytes / fresh zero pages after `MADV_FREE`), never Rust `MaybeUninit` undef.
//! 4. `as_slice` / `as_mut_slice` borrow `&self` / `&mut self`, upholding Rust aliasing.
//! 5. `Drop` calls `munmap(ptr, cap)` exactly once when the slab is not recycled.
//! 6. `DecodedBuf` exposes strictly `&self[..valid_len]` where `valid_len <= cap` is set
//!    ONLY after full bzip2 decode, every block CRC, every stream combined CRC, and exact
//!    EOF verification succeed. On any error, the slab is scrubbed before recycling and no
//!    `DecodedBuf` is ever returned.

use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::{Arc, Mutex};

const PAGE_SIZE: usize = 4096;
const HUGE_PAGE: usize = 2 << 20;

const PROT_READ: i32 = 1;
const PROT_WRITE: i32 = 2;
const MAP_PRIVATE: i32 = 0x02;
const MAP_ANONYMOUS: i32 = 0x20;
const MADV_FREE: i32 = 8;
const MADV_HUGEPAGE: i32 = 14;

extern "C" {
    fn mmap(
        addr: *mut u8,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: isize,
    ) -> *mut u8;
    fn munmap(addr: *mut u8, length: usize) -> i32;
    fn madvise(addr: *mut u8, length: usize, advice: i32) -> i32;
}

#[inline]
fn round_up(n: usize, align: usize) -> Option<usize> {
    let rem = n % align;
    if rem == 0 {
        Some(n)
    } else {
        n.checked_add(align - rem)
    }
}

/// An exclusively owned anonymous `mmap` region (4 KiB or 2 MiB-aligned THP).
pub struct SlabBacking {
    ptr: NonNull<u8>,
    cap: usize,
    hugepage: bool,
}

// SAFETY: `SlabBacking` uniquely owns its anonymous `mmap` region with no thread affinity,
// identical to `Box<[u8]>` / `Vec<u8>`.
unsafe impl Send for SlabBacking {}
unsafe impl Sync for SlabBacking {}

impl SlabBacking {
    /// Allocate a fresh anonymous `mmap` slab of at least `min_cap` bytes.
    pub fn alloc(min_cap: usize, hugepage: bool) -> Option<Self> {
        let align = if hugepage { HUGE_PAGE } else { PAGE_SIZE };
        let cap = round_up(min_cap.max(align), align)?;
        if cap > isize::MAX as usize {
            return None;
        }
        let map_failed = (!0usize) as *mut u8;

        if !hugepage {
            // SAFETY: Anonymous private mapping with valid length > 0 and fd = -1.
            let raw = unsafe {
                mmap(
                    ptr::null_mut(),
                    cap,
                    PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS,
                    -1,
                    0,
                )
            };
            if raw.is_null() || raw == map_failed {
                return None;
            }
            return Some(Self {
                ptr: NonNull::new(raw)?,
                cap,
                hugepage: false,
            });
        }

        // Over-allocate by HUGE_PAGE so we can trim to a guaranteed 2 MiB boundary.
        let total = cap.checked_add(HUGE_PAGE)?;
        if total > isize::MAX as usize {
            return None;
        }
        // SAFETY: Anonymous private mapping with valid length > 0 and fd = -1.
        let raw = unsafe {
            mmap(
                ptr::null_mut(),
                total,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if raw.is_null() || raw == map_failed {
            return None;
        }

        let raw_addr = raw as usize;
        let aligned_addr = (raw_addr + HUGE_PAGE - 1) & !(HUGE_PAGE - 1);
        let prefix = aligned_addr - raw_addr;
        let suffix = (raw_addr + total) - (aligned_addr + cap);

        // SAFETY: `prefix` and `suffix` are page-aligned non-overlapping edge subranges
        // strictly outside `[aligned_addr, aligned_addr + cap)`.
        unsafe {
            if prefix > 0 {
                let _ = munmap(raw, prefix);
            }
            if suffix > 0 {
                let _ = munmap((aligned_addr + cap) as *mut u8, suffix);
            }
            // Best-effort transparent huge page hint on the 2 MiB-aligned region.
            let _ = madvise(aligned_addr as *mut u8, cap, MADV_HUGEPAGE);
        }

        Some(Self {
            ptr: NonNull::new(aligned_addr as *mut u8)?,
            cap,
            hugepage: true,
        })
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.cap
    }

    #[inline]
    pub fn is_hugepage(&self) -> bool {
        self.hugepage
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `self.ptr` points to `self.cap` valid initialized bytes for `&self`'s lifetime.
        unsafe { slice::from_raw_parts(self.ptr.as_ptr(), self.cap) }
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `self.ptr` is uniquely owned and points to `self.cap` valid bytes.
        unsafe { slice::from_raw_parts_mut(self.ptr.as_ptr(), self.cap) }
    }

    /// Advise the kernel that pages in `0..len` (rounded up) may be lazily reclaimed
    /// under memory pressure without unmapping or zeroing on fast reuse (`MADV_FREE`).
    /// Returns `true` if the kernel accepted `MADV_FREE` (`ret == 0`).
    pub fn advise_free(&mut self, used_len: usize) -> bool {
        let len = round_up(used_len.min(self.cap), PAGE_SIZE)
            .unwrap_or(self.cap)
            .min(self.cap);
        if len == 0 {
            return true;
        }
        // SAFETY: `[ptr, ptr + len)` is a page-aligned subrange of our exclusively owned mapping.
        unsafe { madvise(self.ptr.as_ptr(), len, MADV_FREE) == 0 }
    }
}

impl Drop for SlabBacking {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` and `self.cap` match the active `mmap` region uniquely owned here.
        unsafe {
            let _ = munmap(self.ptr.as_ptr(), self.cap);
        }
    }
}

/// Configuration and storage for a process-local (or explicit) reclaimable output slab pool.
pub struct SlabPool {
    hugepage: bool,
    madv_free_on_drop: bool,
    max_pooled_bytes: usize,
    slabs: Mutex<Vec<SlabBacking>>,
}

impl SlabPool {
    pub fn new(hugepage: bool, madv_free_on_drop: bool, max_pooled_bytes: usize) -> Arc<Self> {
        Arc::new(Self {
            hugepage,
            madv_free_on_drop,
            max_pooled_bytes,
            slabs: Mutex::new(Vec::new()),
        })
    }

    /// Check out a slab with at least `min_cap` bytes (reusing a warm pooled slab if one fits).
    pub fn checkout(&self, min_cap: usize) -> Option<SlabBacking> {
        {
            let mut guard = self.slabs.lock().unwrap_or_else(|e| e.into_inner());
            // Pick the smallest pooled slab that satisfies `min_cap`.
            let mut best_idx: Option<usize> = None;
            for (i, s) in guard.iter().enumerate() {
                if s.capacity() >= min_cap {
                    match best_idx {
                        None => best_idx = Some(i),
                        Some(b) if s.capacity() < guard[b].capacity() => best_idx = Some(i),
                        _ => {}
                    }
                }
            }
            if let Some(i) = best_idx {
                return Some(guard.swap_remove(i));
            }
        }
        SlabBacking::alloc(min_cap, self.hugepage)
    }

    /// Return a slab to the pool. If `scrub_len > 0` (e.g. after an error), zero that prefix
    /// before recycling so unverified bytes never survive. If `madv_free_on_drop` is set, mark
    /// `used_len` pages `MADV_FREE` for zero-syscall reuse and lazy OS reclaim.
    pub fn checkin(&self, mut slab: SlabBacking, used_len: usize, scrub_len: usize) {
        if scrub_len > 0 {
            let n = scrub_len.min(slab.capacity());
            slab.as_mut_slice()[..n].fill(0);
        }
        if slab.capacity() > self.max_pooled_bytes {
            drop(slab);
            return;
        }
        if self.madv_free_on_drop {
            let advise_len = used_len.max(scrub_len);
            slab.advise_free(advise_len);
        }
        let mut guard = self.slabs.lock().unwrap_or_else(|e| e.into_inner());
        let pooled: usize = guard.iter().map(SlabBacking::capacity).sum();
        if pooled.saturating_add(slab.capacity()) <= self.max_pooled_bytes {
            guard.push(slab);
        } else {
            drop(slab);
        }
    }

    /// Unmap all currently pooled idle slabs immediately.
    pub fn shrink_to_fit(&self) {
        let mut guard = self.slabs.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    pub fn pooled_count(&self) -> usize {
        self.slabs.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

enum DecodedInner {
    Slab {
        slab: ManuallyDrop<SlabBacking>,
        len: usize,
        pool: Arc<SlabPool>,
    },
    Vec(Vec<u8>),
}

/// Contiguous decoded output buffer returned by a slab-pooled decode.
///
/// Implements `Deref<Target = [u8]>`. Dropping a slab-backed `DecodedBuf` returns its
/// mapping to the `SlabPool` (marked `MADV_FREE` when enabled), avoiding `munmap` and
/// kernel page zeroing on subsequent decodes while staying OS-reclaimable under pressure.
pub struct DecodedBuf {
    inner: DecodedInner,
}

impl DecodedBuf {
    pub(crate) fn from_slab(slab: SlabBacking, len: usize, pool: Arc<SlabPool>) -> Self {
        debug_assert!(len <= slab.capacity());
        Self {
            inner: DecodedInner::Slab {
                slab: ManuallyDrop::new(slab),
                len,
                pool,
            },
        }
    }

    pub(crate) fn from_vec(v: Vec<u8>) -> Self {
        Self {
            inner: DecodedInner::Vec(v),
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        match &self.inner {
            DecodedInner::Slab { slab, len, .. } => &slab.as_slice()[..*len],
            DecodedInner::Vec(v) => v.as_slice(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn is_slab_backed(&self) -> bool {
        matches!(self.inner, DecodedInner::Slab { .. })
    }

    /// Copy or move into an owned `Vec<u8>`.
    pub fn into_vec(self) -> Vec<u8> {
        let mut me = ManuallyDrop::new(self);
        match &mut me.inner {
            DecodedInner::Vec(v) => std::mem::take(v),
            DecodedInner::Slab { slab, len, pool } => {
                let out = slab.as_slice()[..*len].to_vec();
                // SAFETY: `me` is `ManuallyDrop`, so `slab` and `pool` are taken once here.
                let slab = unsafe { ManuallyDrop::take(slab) };
                let pool = unsafe { ptr::read(pool) };
                pool.checkin(slab, *len, 0);
                out
            }
        }
    }
}

impl Deref for DecodedBuf {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl AsRef<[u8]> for DecodedBuf {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl Drop for DecodedBuf {
    fn drop(&mut self) {
        if let DecodedInner::Slab { slab, len, pool } = &mut self.inner {
            // SAFETY: `Drop::drop` runs at most once; `slab` is not accessed again.
            let taken = unsafe { ManuallyDrop::take(slab) };
            pool.checkin(taken, *len, 0);
        }
    }
}
