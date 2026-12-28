//! every buffer of 256 bytes or more between closed pages, at the end (MODE 0) or the start (MODE 1) of its pages; new memory full of FILL
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::*};
extern "C" {
    fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(a: *mut u8, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut u8, n: usize) -> i32;
}
pub static MODE: AtomicUsize = AtomicUsize::new(2);
pub static FILL: AtomicU8 = AtomicU8::new(1);
const P: usize = 4096;
pub struct G;
fn big(l: Layout) -> bool { l.size() >= 256 && l.align() <= P }
unsafe impl GlobalAlloc for G {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !big(l) || MODE.load(Relaxed) == 2 { return System.alloc(l) }
        let n = l.size().next_multiple_of(P);
        let a = mmap(std::ptr::null_mut(), n + 2 * P, 0, 0x22, -1, 0);
        if a as isize == -1 || mprotect(a.add(P), n, 3) != 0 { return std::ptr::null_mut() }
        let at = if MODE.load(Relaxed) == 0 { (n - l.size()) / l.align() * l.align() } else { 0 };
        let p = a.add(P + at);
        p.write_bytes(FILL.load(Relaxed), l.size());
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !big(l) || MODE.load(Relaxed) == 2 { return System.alloc_zeroed(l) }
        let p = self.alloc(l);
        if !p.is_null() { p.write_bytes(0, l.size()) }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if !big(l) || MODE.load(Relaxed) == 2 { return System.dealloc(p, l) }
        let a = ((p as usize) / P * P - P) as *mut u8;
        assert_eq!(munmap(a, l.size().next_multiple_of(P) + 2 * P), 0);
    }
}
pub struct Rnd(pub u64);
impl Rnd {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        ((self.0 >> 9) % n.max(1) as u64) as usize
    }
    pub fn of<T: Copy>(&mut self, v: &[T]) -> T { v[self.below(v.len())] }
}
