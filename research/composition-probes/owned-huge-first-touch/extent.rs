//! Research arms for the fresh output's page constructor. `P` keeps 4 KiB faults, `H` advises the
//! 2 MiB-aligned interior and lets any worker fault, `O` also gives each extent one first-toucher.
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
use std::sync::OnceLock;
pub const EXTENT: usize = 2 << 20;
pub static ARM: AtomicU8 = AtomicU8::new(0);
pub static WAITS: AtomicU64 = AtomicU64::new(0);
pub static WAIT_NS: AtomicU64 = AtomicU64::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);
static STATE: OnceLock<Vec<AtomicU8>> = OnceLock::new();
extern "C" {
    fn madvise(p: *mut u8, n: usize, advice: i32) -> i32;
}
/// One call a process: advise the interior and make its extent table.
pub fn advise(dst: &mut [u8]) {
    if ARM.load(Relaxed) == 0 {
        return;
    }
    let skip = dst.as_ptr().align_offset(EXTENT).min(dst.len());
    let inner = &mut dst[skip..];
    let n = inner.len() / EXTENT * EXTENT;
    // SAFETY: a page-aligned range inside one live, exclusively borrowed allocation. This advice
    // changes neither its contents nor its validity.
    assert_eq!(unsafe { madvise(inner.as_mut_ptr(), n, 14) }, 0);
    if ARM.load(Relaxed) == 2 {
        STATE.set((0..n / EXTENT).map(|_| AtomicU8::new(0)).collect()).unwrap();
        BASE.store(inner.as_ptr() as usize, Release);
    }
}
/// Before a block writes its interval: touch each extent nobody has claimed, wait for one being
/// zeroed. The claimant writes one byte of its own interval, so no other block's bytes are touched.
pub fn own(dst: &mut [u8]) {
    let base = BASE.load(Acquire);
    if base == 0 || dst.is_empty() {
        return;
    }
    let state = STATE.get().unwrap();
    let start = dst.as_ptr() as usize;
    let mut at = 0;
    while at < dst.len() {
        let addr = start + at;
        if addr < base {
            at = base - start;
            continue;
        }
        let e = (addr - base) / EXTENT;
        let Some(s) = state.get(e) else { return };
        if s.load(Acquire) != 2 {
            if s.compare_exchange(0, 1, Acquire, Acquire).is_ok() {
                *std::hint::black_box(&mut dst[at]) = 0;
                s.store(2, Release);
            } else {
                let t = std::time::Instant::now();
                while s.load(Acquire) != 2 {
                    std::hint::spin_loop();
                }
                WAITS.fetch_add(1, Relaxed);
                WAIT_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
            }
        }
        at = base + (e + 1) * EXTENT - start;
    }
}
