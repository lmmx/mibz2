//! `trace FILE BYTES [bare]`: one worker of the shipped direct route over FILE, for `lackey --trace-mem`. Prints the
//! destination's address range, then every allocation of at least 32 KiB alive at the end of the call, with the source line
//! that made it, so that a replay can say which buffer a line belongs to.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Mutex;

struct A;
thread_local! { static IN: Cell<bool> = const { Cell::new(false) }; }
#[allow(clippy::type_complexity)]
static LOG: Mutex<Vec<(usize, usize, std::backtrace::Backtrace)>> = Mutex::new(Vec::new());
fn born(p: *mut u8, n: usize) {
    if n >= 32 << 10 {
        IN.with(|c| {
            if !c.replace(true) {
                LOG.lock().unwrap().push((p as usize, n, std::backtrace::Backtrace::force_capture()));
                c.set(false);
            }
        })
    }
}
// SAFETY: every call goes to `System` unchanged; the log only reads the pointer's value.
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let p = System.alloc(l); born(p, l.size()); p }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { let p = System.alloc_zeroed(l); born(p, l.size()); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { let q = System.realloc(p, l, n); born(q, n); q }
}
#[global_allocator]
static G: A = A;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let len: usize = a[2].parse().unwrap();
    let mut dst = vec![0u8; len + (4 << 20)];
    println!("DST {:x} {:x}", dst.as_ptr() as usize, dst.as_ptr() as usize + dst.len());
    // Naming the lines is slow under a tracer: `trace FILE BYTES bare` prints addresses alone, in the same order.
    let bare = a.len() > 3;
    let n = mibz2::placed::contiguous::try_decode_into(&data, &mut dst, 1).expect("direct route");
    assert_eq!(n, len);
    IN.with(|c| c.set(true));
    for (p, n, b) in LOG.lock().unwrap().iter() {
        if bare { println!("REG {p:x} {:x}", p + n); continue; }
        let s = b.to_string();
        let at: Vec<&str> = s.lines().map(str::trim).filter(|l| l.starts_with("at ")).filter_map(|l| l.split_once("mibz2/src/")).map(|x| x.1).take(2).collect();
        println!("REG {p:x} {:x} {}", p + n, at.join("<"));
    }
}
