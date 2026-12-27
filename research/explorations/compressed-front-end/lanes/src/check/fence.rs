//! Memory with a closed page beside it, so that one byte too far is a fault: inputs (`Fence`), and every large buffer of a program (`Guarded`)
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

unsafe extern "C" {
    fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut u8, n: usize) -> i32;
}

const PAGE: usize = 4096;

fn pages(n: usize) -> usize {
    n.max(1).div_ceil(PAGE) * PAGE
}

/// `n` bytes and more, whole pages, a closed page before them and one after; the first open byte
fn open(n: usize) -> *mut u8 {
    // SAFETY: a private anonymous mapping of our own, two pages more than asked for
    unsafe {
        let at = mmap(std::ptr::null_mut(), pages(n) + 2 * PAGE, 3, 0x22, -1, 0);
        if at.is_null() || at as isize == -1 || mprotect(at, PAGE, 0) != 0 || mprotect(at.add(PAGE + pages(n)), PAGE, 0) != 0 {
            std::process::abort();
        }
        at.add(PAGE)
    }
}

/// Undoes `open(n)`
///
/// # Safety
/// `at` came from there, and nothing uses it any more.
unsafe fn close(at: *mut u8, n: usize) {
    // SAFETY: the whole mapping
    unsafe { munmap(at.sub(PAGE), pages(n) + 2 * PAGE) };
}

/// An input whose last byte lies against a closed page, or its first
pub struct Fence {
    at: *mut u8,
    from: usize,
    len: usize,
}

impl Fence {
    pub fn new(b: &[u8]) -> Fence {
        Fence::at(b, false)
    }
    pub fn at(b: &[u8], front: bool) -> Fence {
        let (at, from) = (open(b.len()), if front { 0 } else { pages(b.len()) - b.len() });
        // SAFETY: inside the open pages
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), at.add(from), b.len()) };
        Fence { at, from, len: b.len() }
    }
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: written by `at`, mapped until drop
        unsafe { std::slice::from_raw_parts(self.at.add(self.from), self.len) }
    }
}

impl Drop for Fence {
    fn drop(&mut self) {
        // SAFETY: `open(len)` made it
        unsafe { close(self.at, self.len) };
    }
}

/// Whether an allocation is guarded: those of a page or more, and of whatever size those of 8-byte words, as a lane's list of runs is
fn large(l: Layout) -> bool {
    l.size() >= PAGE || l.align() == 8
}

/// Every such allocation in pages of its own, against the closed page after it or before it (`BEFORE`), and full of junk
pub struct Guarded;
pub static BEFORE: AtomicBool = AtomicBool::new(false);

// SAFETY: small ones are `System`'s; a large one has open pages of its own, at least `size` bytes from the place returned, which is a multiple of `align`
// (at most a page, else abort)
unsafe impl GlobalAlloc for Guarded {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !large(l) {
            // SAFETY: the caller's
            return unsafe { System.alloc(l) };
        }
        if l.align() > PAGE {
            std::process::abort();
        }
        let at = open(l.size());
        // SAFETY: all in the open pages
        unsafe {
            std::ptr::write_bytes(at, 0xA7, pages(l.size()));
            if BEFORE.load(Relaxed) { at } else { at.add((pages(l.size()) - l.size()) / l.align() * l.align()) }
        }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        // SAFETY: the caller's; `alloc` gave `size` bytes
        unsafe {
            let p = self.alloc(l);
            if !p.is_null() {
                std::ptr::write_bytes(p, 0, l.size());
            }
            p
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's; a large one begins in the first of its open pages
        unsafe {
            if !large(l) {
                return System.dealloc(p, l);
            }
            close(p.sub(p as usize % PAGE), l.size());
        }
    }
}
