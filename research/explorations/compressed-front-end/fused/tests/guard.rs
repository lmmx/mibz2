//! guard AT FILL WORKERS SEED COPIES FILE.. : every file, and COPIES damaged ones of each, by `decode_direct_within`, with every buffer of 512 bytes or more on pages of its
//! own between two that nobody may touch: its last byte before the second (AT end), as near as its alignment lets it, or its first behind the first (AT start). The input
//! lies so too. New memory is full of FILL, so that what is read before it is written changes with it. A line for each: the bytes' hash, or the error.
use mibz2::placed::contiguous::decode_direct_within;
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::*};
extern "C" {
    fn mmap(a: *mut c_void, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
    fn mprotect(a: *mut c_void, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut c_void, n: usize) -> i32;
}
const PAGE: usize = 4096;
static END: AtomicBool = AtomicBool::new(true);
static FILL: AtomicU8 = AtomicU8::new(0);
struct G;
fn pages(n: usize) -> usize { n.div_ceil(PAGE) * PAGE }
unsafe fn take(l: Layout) -> *mut u8 {
    let n = pages(l.size());
    let a = mmap(std::ptr::null_mut(), n + 2 * PAGE, 0, 0x22, -1, 0) as *mut u8;
    assert!(a as isize != -1, "no pages");
    assert_eq!(mprotect(a.add(PAGE).cast(), n, 3), 0);
    let at = if END.load(Relaxed) { (n - l.size()) / l.align() * l.align() } else { 0 };
    a.add(PAGE + at)
}
unsafe impl GlobalAlloc for G {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() < 512 || l.align() > PAGE { return System.alloc(l) }
        let p = take(l);
        p.write_bytes(FILL.load(Relaxed), l.size());
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if l.size() < 512 || l.align() > PAGE { System.alloc_zeroed(l) } else { take(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if l.size() < 512 || l.align() > PAGE { return System.dealloc(p, l) }
        let a = (p as usize / PAGE * PAGE - PAGE) as *mut c_void;
        assert_eq!(munmap(a, pages(l.size()) + 2 * PAGE), 0);
    }
}
#[global_allocator]
static A: G = G;
fn said(d: &[u8], w: usize) -> String {
    match decode_direct_within(d, w, usize::MAX, usize::MAX) {
        Ok((v, _)) => format!("{} {:016x}", v.len(), v.chunks(8).fold(7u64, |h, c| (h.rotate_left(5) ^ c.iter().fold(0, |x, &b| x << 8 | u64::from(b))).wrapping_mul(0x9E37_79B9_7F4A_7C15))),
        Err(e) => format!("{e:?}"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    END.store(a[0] == "end", SeqCst);
    FILL.store(a[1].parse().unwrap(), SeqCst);
    let (w, mut x, copies): (usize, u64, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut rng = |n: usize| { x = x.wrapping_mul(0xD129_1123_4567_89AD).wrapping_add(0x1234_5678_9ABC_DEF1); ((x >> 32) as usize * n) >> 32 };
    for f in &a[5..] {
        let whole = std::fs::read(f).unwrap().into_boxed_slice();
        let name = f.rsplit('/').next().unwrap();
        println!("{name} {}", said(&whole, w));
        for i in 0..copies {
            let mut d = whole.to_vec();
            if i % 4 == 3 { d.truncate(rng(d.len()) + 1) } else { for _ in 0..=rng(3) { let k = if i % 4 == 0 { rng(d.len().min(400)) } else { rng(d.len()) }; d[k] ^= 1 << rng(8); } }
            println!("{name} {i} {}", said(&d.into_boxed_slice(), w));
        }
    }
}
