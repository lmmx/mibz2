//! The room on 64-bit Linux: an anonymous mapping that `mremap` extends. All of `crate::into`'s
//! `unsafe` is in this file.
#![cfg_attr(mibz2_plain_room, allow(dead_code))]
use super::Room;

pub(crate) type Best = Map;

mod sys {
    use core::ffi::{c_int, c_long, c_void};
    // On 64-bit Linux `off_t` is `long`. The flag values are those of the architectures in the
    // parent's allow-list; MIPS, for one, has others.
    extern "C" {
        pub fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            off: c_long,
        ) -> *mut c_void;
        pub fn mremap(addr: *mut c_void, old: usize, new: usize, flags: c_int, ...) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, len: usize) -> c_int;
    }
    pub const PROT_READ_WRITE: c_int = 1 | 2;
    pub const MAP_PRIVATE_ANONYMOUS: c_int = 0x02 | 0x20;
    pub const MREMAP_MAYMOVE: c_int = 1;
}

/// A private anonymous mapping of `len` bytes at `ptr`, owned by this value alone; no mapping, and
/// a dangling pointer, while `len` is 0.
pub(crate) struct Map {
    ptr: core::ptr::NonNull<u8>,
    len: usize,
}

// SAFETY: the mapping is ordinary memory, reachable only through this value, with no tie to the
// thread that made it. Shared access gives nothing out (`bytes` needs `&mut`).
unsafe impl Send for Map {}
// SAFETY: as above.
unsafe impl Sync for Map {}

impl Default for Map {
    fn default() -> Self {
        Map {
            ptr: core::ptr::NonNull::dangling(),
            len: 0,
        }
    }
}

impl Map {
    /// Lengths are asked for in whole units of this: a multiple of every Linux page size
    const UNIT: usize = 64 << 10;

    /// At least `len` bytes, the present ones kept and the rest zero.
    fn extend(&mut self, len: usize) -> Option<()> {
        if len <= self.len {
            return Some(());
        }
        let new = len.checked_next_multiple_of(Self::UNIT)?;
        if new > isize::MAX as usize {
            return None;
        }
        // SAFETY: with `len` 0, a new private anonymous mapping at an address of the kernel's
        // choosing, which overlaps nothing. Otherwise the extension of the mapping this value
        // owns, given at exactly the address and length recorded for it, so no other mapping is
        // touched; `&mut self` proves that no slice of it is alive, so it may move. The kernel
        // fills new pages with zeros. A failure leaves the old mapping as it was.
        let p = unsafe {
            if self.len == 0 {
                sys::mmap(
                    core::ptr::null_mut(),
                    new,
                    sys::PROT_READ_WRITE,
                    sys::MAP_PRIVATE_ANONYMOUS,
                    -1,
                    0,
                )
            } else {
                sys::mremap(self.ptr.as_ptr().cast(), self.len, new, sys::MREMAP_MAYMOVE)
            }
        };
        if p as isize == -1 {
            return None;
        }
        self.ptr = core::ptr::NonNull::new(p.cast())?;
        self.len = new;
        Some(())
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        if self.len != 0 {
            // SAFETY: the mapping this value owns, at its recorded address and length. Every slice
            // of it borrowed this value, so none is alive.
            unsafe { sys::munmap(self.ptr.as_ptr().cast(), self.len) };
        }
    }
}

impl Room for Map {
    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `len` bytes mapped readable and writable and at most `isize::MAX`, each zero from
        // the kernel or written since, borrowed exclusively for as long as `self` is. With `len` 0
        // the pointer is dangling, non-null and aligned, as an empty slice needs.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
    fn fit(&mut self, len: usize) -> Option<()> {
        self.extend(len)
    }
    fn grow(&mut self, _at: usize, want: usize, target: usize) -> Option<()> {
        self.extend(target.max(want)).or_else(|| self.extend(want))
    }
}
