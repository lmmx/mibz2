//! Which allocations hold the pages beyond the output? Every allocation of at least 32 KiB is followed to its free, where
//! mincore says how many of its pages were touched. `al FILE WORKERS`
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
extern "C" { fn mincore(p: *mut u8, n: usize, v: *mut u8) -> i32; }
struct A;
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! { static IN: Cell<bool> = const { Cell::new(false) }; }
struct Rec { site: std::backtrace::Backtrace, max: usize, grows: u32 }
static LIVE: Mutex<BTreeMap<usize, Rec>> = Mutex::new(BTreeMap::new());
static DONE: Mutex<Vec<(std::backtrace::Backtrace, usize, usize, u32, usize)>> = Mutex::new(Vec::new());
const T: usize = 32 << 10;
fn site() -> std::backtrace::Backtrace { std::backtrace::Backtrace::force_capture() }
fn name(b: &std::backtrace::Backtrace) -> String {
    let b = b.to_string();
    let v: Vec<&str> = b.lines().map(|l| l.trim()).filter(|l| l.starts_with("at ") && l.contains("mibz2/src/")).map(|l| l.split_once("mibz2/src/").unwrap().1).take(3).collect();
    v.join(" < ")
}
fn guard(f: impl FnOnce()) {
    if !ON.load(std::sync::atomic::Ordering::Relaxed) { return; }
    let _ = IN.try_with(|c| if !c.replace(true) { f(); c.set(false); });
}
fn born(p: *mut u8, n: usize) { if n >= T { guard(|| { let s = site(); LIVE.lock().unwrap().insert(p as usize, Rec { site: s, max: n, grows: 0 }); }) } }
fn touched(p: *mut u8, n: usize) -> usize {
    let a = p as usize & !4095; let e = (p as usize + n + 4095) & !4095; let mut v = vec![0u8; (e - a) >> 12];
    unsafe { mincore(a as *mut u8, e - a, v.as_mut_ptr()) }; v.iter().filter(|&&x| x & 1 == 1).count()
}
fn dies(p: *mut u8, n: usize) { if n >= T { guard(|| { let r = LIVE.lock().unwrap().remove(&(p as usize)); if let Some(r) = r { let t = touched(p, n); DONE.lock().unwrap().push((r.site, r.max, t, r.grows, n)); } }) } }
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let p = System.alloc(l); born(p, l.size()); p }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { let p = System.alloc_zeroed(l); born(p, l.size()); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { dies(p, l.size()); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let mut old = None; if l.size() >= T { guard(|| old = LIVE.lock().unwrap().remove(&(p as usize))); }
        let q = System.realloc(p, l, n);
        if n >= T { if let Some(mut r) = old { r.max = r.max.max(n); r.grows += 1; guard(|| { LIVE.lock().unwrap().insert(q as usize, r); }) } else { born(q, n) } }
        q
    }
}
#[global_allocator] static G: A = A;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap(); let t: usize = a[2].parse().unwrap();
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let v = mibz2::placed::contiguous::decode_direct_within(&data, t, usize::MAX, usize::MAX).unwrap();
    ON.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut m: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();
    eprintln!("{} records", DONE.lock().unwrap().len()); for (s, mx, t, g, _) in DONE.lock().unwrap().iter() { let e = m.entry(name(s)).or_default(); e.0 += 1; e.1 += t; e.2 += mx; e.3 += *g as usize; }
    let mut r: Vec<_> = m.into_iter().collect(); r.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
    println!("output {} bytes; allocations of 32 KiB or more freed in the call\ncount\tpages touched\tMiB reserved\tgrowths\tsite", v.0.len());
    let mut tot = 0; for (s, (n, t, mx, g)) in r { tot += t; if t >= 20 { println!("{n}\t{t}\t{:.1}\t{g}\t{}", mx as f64 / 1048576.0, s.replace("mibz2::", "").chars().take(230).collect::<String>()); } }
    println!("total pages {tot}");
}
