//! Research arms for the fresh output's page constructor. `P` keeps 4 KiB faults
//! (`MADV_NOHUGEPAGE`, the i9's setting), `V` leaves the VM's default, `H` advises the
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
    let mut arm = ARM.load(Relaxed);
    if arm == 6 {
        let free = free_blocks().unwrap_or(0).saturating_mul(EXTENT);
        arm = if free >= dst.len() / 4 * 5 { 5 } else { 0 };
        ADMITTED.store(arm, Relaxed);
        ARM.store(arm, Relaxed);
    }
    if arm == 3 {
        return; // this VM's own default: 16 KiB folios, which the i9 does not have
    }
    let skip = dst.as_ptr().align_offset(EXTENT).min(dst.len());
    let inner = &mut dst[skip..];
    let n = inner.len() / EXTENT * EXTENT;
    // SAFETY: a page-aligned range inside one live, exclusively borrowed allocation. This advice
    // changes neither its contents nor its validity.
    assert_eq!(unsafe { madvise(inner.as_mut_ptr(), n, if arm == 0 { 15 } else { 14 }) }, 0);
    if arm == 2 || arm >= 4 {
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
                let t = std::time::Instant::now();
                *std::hint::black_box(&mut dst[at]) = 0;
                let ns = t.elapsed().as_nanos() as u64;
                SLOWEST_NS.fetch_max(ns, Relaxed);
                let over = ns.saturating_sub(500_000);
                if OVER_NS.fetch_add(over, Relaxed) + over > 4_000_000 {
                    SLOW.store(true, Release);
                }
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

/// Arm `R`, called with the pool's lock held. `HIGH` is the first extent no block has been given.
static HIGH: AtomicUsize = AtomicUsize::new(0);
/// Whether the interval starting at `dst` can be written without waiting for another worker.
pub fn ready(dst: &[u8]) -> bool {
    let (base, start) = (BASE.load(Acquire), dst.as_ptr() as usize);
    if ARM.load(Relaxed) < 4 || base == 0 || start < base {
        return true;
    }
    let e = (start - base) / EXTENT;
    e >= HIGH.load(Relaxed) || STATE.get().unwrap().get(e).map_or(true, |s| s.load(Acquire) == 2)
}
/// Gives every new extent of `dst` to the caller, who must call `own` before writing.
pub fn assign(dst: &[u8]) {
    let base = BASE.load(Acquire);
    let end = dst.as_ptr() as usize + dst.len();
    if ARM.load(Relaxed) >= 4 && base != 0 && end > base && !dst.is_empty() {
        HIGH.fetch_max((end - 1 - base) / EXTENT + 1, Relaxed);
    }
}

static OVER_NS: AtomicU64 = AtomicU64::new(0);
pub static SLOWEST_NS: AtomicU64 = AtomicU64::new(0);
static SLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static GAVE_UP: AtomicUsize = AtomicUsize::new(usize::MAX);
/// Arm `G`, called with the pool's lock held and the unassigned tail: once slow first touches have cost 4 ms, every
/// whole extent nobody has been given goes back to 4 KiB pages.
pub fn guard(tail: &mut [u8]) {
    let base = BASE.load(Acquire);
    if ARM.load(Relaxed) != 5 || base == 0 || !SLOW.load(Acquire) || GAVE_UP.load(Relaxed) != usize::MAX {
        return;
    }
    let state = STATE.get().unwrap();
    let from = HIGH.load(Relaxed).min(state.len());
    GAVE_UP.store(from, Relaxed);
    let skip = (base + from * EXTENT).saturating_sub(tail.as_ptr() as usize);
    let n = (state.len() - from) * EXTENT;
    if n != 0 && skip <= tail.len() && n <= tail.len() - skip {
        // SAFETY: as in `advise`, over the part of the allocation no worker has been lent.
        unsafe { madvise(tail[skip..].as_mut_ptr(), n, 15) };
        // Nothing to wait for on 4 KiB pages.
        state[from..].iter().for_each(|s| s.store(2, Release));
    }
}

pub static ADMITTED: AtomicU8 = AtomicU8::new(0);
/// Free 2 MiB blocks in every zone: a huge page taken from these needs no compaction.
fn free_blocks() -> Option<usize> {
    let text = std::fs::read_to_string("/proc/buddyinfo").ok()?;
    let mut sum = 0usize;
    for line in text.lines() {
        let counts = line.split_once("zone")?.1.split_whitespace().skip(1);
        for (order, n) in counts.enumerate().skip(9) {
            sum = sum.saturating_add(n.parse::<usize>().ok()?.checked_shl(order as u32 - 9)?);
        }
    }
    Some(sum)
}
