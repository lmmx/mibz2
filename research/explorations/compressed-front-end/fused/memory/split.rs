//! split WORKERS RUNS FILE.. : as `peaks`, but of each run `the attempt's peak/bytes held when it was refused/the fallback's peak` (`-` where it was not)
//! `peaks`: : for each file a line with the peaks, in bytes, of what `decode_direct_within` has allocated at once beside the input. Damaged
//! files too. OVERLAP=ms in the environment: a thread sleeps so long behind every request for 100,000 bytes or more and before it gives such a one
//! back, so that all the workers that a file can keep busy hold what they hold at the same time: then the peak is the schedule's worst and not its chance.
use mibz2::placed::contiguous::{decode_direct_within, REFUSED};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
struct C;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static SLEEP: AtomicU64 = AtomicU64::new(0);
fn more(n: usize) { MOST.fetch_max(NOW.fetch_add(n, Relaxed) + n, Relaxed); }
fn wait(n: usize) { let t = SLEEP.load(Relaxed); if t > 0 && n >= 100_000 { std::thread::sleep(std::time::Duration::from_millis(t)) } }
unsafe impl GlobalAlloc for C {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { more(l.size()); let p = System.alloc(l); wait(l.size()); p }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { more(l.size()); let p = System.alloc_zeroed(l); wait(l.size()); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { wait(l.size()); NOW.fetch_sub(l.size(), Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if n > l.size() { more(n - l.size()) } else { NOW.fetch_sub(l.size() - n, Relaxed); }
        let q = System.realloc(p, l, n); wait(n); q
    }
}
#[global_allocator]
static A: C = C;
static FIRST: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);
fn refused() { FIRST.store(MOST.load(SeqCst), SeqCst); let n = NOW.load(SeqCst); HELD.store(n, SeqCst); MOST.store(n, SeqCst); SLEEP.store(0, SeqCst) }
fn main() {
    REFUSED.set(refused).unwrap();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (w, runs): (usize, usize) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let ms = std::env::var("OVERLAP").map_or(0, |x| x.parse().unwrap());
    for f in &a[2..] {
        let d = std::fs::read(f).unwrap();
        let mut all = String::new();
        for _ in 0..runs {
            // (a thread of its own each time: so that what a thread keeps is made anew)
            let d = &d;
            let m = std::thread::scope(|s| s.spawn(move || {
                let before = NOW.load(SeqCst);
                MOST.store(before, SeqCst);
                FIRST.store(0, SeqCst);
                SLEEP.store(ms, SeqCst);
                let r = decode_direct_within(d, w, usize::MAX, usize::MAX);
                SLEEP.store(0, SeqCst);
                let (m, a) = (MOST.load(SeqCst) - before, FIRST.load(SeqCst));
                drop(r);
                if a == 0 { format!("{m}/-/-") } else { format!("{}/{}/{m}", a - before, HELD.load(SeqCst) - before) }
            }).join().unwrap());
            all += &format!(" {m}");
        }
        println!("{}{all}", f.rsplit('/').next().unwrap());
    }
}
