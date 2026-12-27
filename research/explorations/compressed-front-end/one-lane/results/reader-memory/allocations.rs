//! peak FILE WORKERS RUNS  : the peak of allocated bytes beside the input, a figure a run (or 'live' for one run with what is live at the peak)
use mibz2::placed::contiguous::decode_direct_within;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
struct C;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static TRACK: AtomicBool = AtomicBool::new(false);
static LOCK: AtomicBool = AtomicBool::new(false);
const N: usize = 8192;
static mut LIVE: [(usize, usize); N] = [(0, 0); N];
static mut TOP: [(usize, usize); N] = [(0, 0); N];
static mut USED: usize = 0;
static mut TOPN: usize = 0;
static mut TOPSUM: usize = 0;
unsafe fn note(p: usize, n: usize, add: bool) {
    if !TRACK.load(Relaxed) { return }
    while LOCK.swap(true, Acquire) { std::hint::spin_loop() }
    if add {
        if USED < N { LIVE[USED] = (p, n); USED += 1; }
        let s: usize = (0..USED).map(|i| LIVE[i].1).sum();
        if s > TOPSUM { TOPSUM = s; TOPN = USED; for i in 0..USED { TOP[i] = LIVE[i]; } }
    } else {
        for i in 0..USED { if LIVE[i].0 == p { USED -= 1; LIVE[i] = LIVE[USED]; break } }
    }
    LOCK.store(false, Release);
}
fn more(n: usize) { MOST.fetch_max(NOW.fetch_add(n, Relaxed) + n, Relaxed); }
unsafe impl GlobalAlloc for C {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { more(l.size()); let p = System.alloc(l); note(p as usize, l.size(), true); p }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { more(l.size()); let p = System.alloc_zeroed(l); note(p as usize, l.size(), true); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { NOW.fetch_sub(l.size(), Relaxed); note(p as usize, l.size(), false); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if n > l.size() { more(n - l.size()) } else { NOW.fetch_sub(l.size() - n, Relaxed); }
        note(p as usize, l.size(), false);
        let q = System.realloc(p, l, n); note(q as usize, n, true); q
    }
}
#[global_allocator]
static A: C = C;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let w: usize = a[1].parse().unwrap();
    if a[2] == "live" {
        TRACK.store(true, SeqCst);
        let r = decode_direct_within(&d, w, usize::MAX, usize::MAX);
        TRACK.store(false, SeqCst);
        println!("{:?}", r.as_ref().map(|r| (r.0.len(), r.1)).map_err(|e| e.to_string()));
        let mut v: Vec<usize> = unsafe { (0..TOPN).map(|i| TOP[i].1).collect() };
        v.sort_unstable_by(|a, b| b.cmp(a));
        println!("sum {} : {:?}", v.iter().sum::<usize>(), v.iter().filter(|&&x| x >= 9000).collect::<Vec<_>>());
        return;
    }
    let mut out = Vec::with_capacity(1000);
    let mut end = String::new();
    // (a thread of its own each time: so that thread-local scratch is made anew)
    for _ in 0..a[2].parse::<usize>().unwrap() {
        let d = &d;
        let (m, e) = std::thread::scope(|s| s.spawn(move || {
            let before = NOW.load(SeqCst);
            MOST.store(before, SeqCst);
            let r = decode_direct_within(d, w, usize::MAX, usize::MAX);
            let m = MOST.load(SeqCst) - before;
            (m, match r { Ok(o) => format!("{} bytes{}", o.0.len(), if o.1 { " fallback" } else { "" }), Err(e) => e.to_string() })
        }).join().unwrap());
        out.push(m);
        end = e;
    }
    out.sort_unstable();
    println!("{} {} {} {}", out[out.len() / 2], out[0], out[out.len() - 1], end);
}
