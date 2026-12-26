//! What one call allocates, by a counting allocator, and the most memory the process held.
//! meter_bytes ROUTE FILE WORKERS   ROUTE `direct`: the contiguous attempt with that many workers;
//! `public`: decode_parallel with that many threads where the machine is ten cores of two threads
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

struct Counting;
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
/// The same without allocations of 32 MiB and more: the destination
static LIVE_SMALL: AtomicU64 = AtomicU64::new(0);
static PEAK_SMALL: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static BYTES_SMALL: AtomicU64 = AtomicU64::new(0);
static CALLS: AtomicU64 = AtomicU64::new(0);
const BIG: u64 = 32 << 20;

fn more(n: u64) {
    CALLS.fetch_add(1, Relaxed);
    BYTES.fetch_add(n, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(n, Relaxed) + n, Relaxed);
    if n < BIG {
        BYTES_SMALL.fetch_add(n, Relaxed);
        PEAK_SMALL.fetch_max(LIVE_SMALL.fetch_add(n, Relaxed) + n, Relaxed);
    }
}
fn less(n: u64) {
    LIVE.fetch_sub(n, Relaxed);
    if n < BIG {
        LIVE_SMALL.fetch_sub(n, Relaxed);
    }
}
// SAFETY: every call goes to the system's allocator as it came
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        more(l.size() as u64);
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        more(l.size() as u64);
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        less(l.size() as u64);
        System.dealloc(p, l)
    }
    // (the old piece counts until the new one is there, as it does where the bytes are moved)
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        more(n as u64);
        less(l.size() as u64);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn held() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let l = s.lines().find(|l| l.starts_with("VmHWM")).unwrap();
    l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() << 10
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let data = std::fs::read(&a[1]).unwrap();
    let workers: usize = a[2].parse().unwrap();
    let before = held();
    for x in [&LIVE, &PEAK, &LIVE_SMALL, &PEAK_SMALL, &BYTES, &BYTES_SMALL, &CALLS] {
        x.store(0, Relaxed);
    }
    let n = match a[0].as_str() {
        "direct" => {
            let (out, fell) = mibz2::placed::contiguous::decode_direct_within(&data, workers, usize::MAX, usize::MAX).unwrap();
            assert!(!fell, "the attempt refused");
            out.len()
        }
        "public" => mibz2::parallel::with_machine(mibz2::parallel::Machine::of(10, 2, 20 << 20), || {
            mibz2::decode_parallel(&data, workers).unwrap().len()
        }),
        _ => panic!("direct or public"),
    };
    let v = |x: &AtomicU64| x.load(Relaxed);
    println!("{}\t{}\t{}\t{}\t{}\t{}\t{n}", v(&PEAK), v(&PEAK_SMALL), v(&BYTES), v(&BYTES_SMALL), v(&CALLS), held() - before);
}
