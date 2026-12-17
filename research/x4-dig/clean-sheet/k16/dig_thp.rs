//! K16 (x4-dig clean-sheet, research only): the destination's 2 MiB-aligned interior is
//! advised MADV_HUGEPAGE, and its huge pages are provisioned exactly once each, in order,
//! from a shared frontier: a writer about to spell up to address `hi` claims and populates
//! (MADV_POPULATE_WRITE) the next unclaimed huge pages up to `hi + LOOKAHEAD`, and waits only
//! if a page it needs is still being populated by another thread. Concurrent first touches
//! of one huge page (each zeroing its own 2 MiB, all but one discarded) cannot happen on
//! this route. Any failure leaves ordinary demand faults, which stay correct.
use std::sync::atomic::{AtomicUsize, Ordering};

const HUGE: usize = 2 << 20;
const MADV_HUGEPAGE: i32 = 14;
const MADV_POPULATE_WRITE: i32 = 23;
extern "C" {
    fn madvise(addr: *mut std::ffi::c_void, len: usize, advice: i32) -> i32;
}
static START: AtomicUsize = AtomicUsize::new(0);
static END: AtomicUsize = AtomicUsize::new(0);
static CLAIMED: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicUsize = AtomicUsize::new(0);
pub(crate) static POPULATED: AtomicUsize = AtomicUsize::new(0);
pub(crate) static WAITS: AtomicUsize = AtomicUsize::new(0);

thread_local! { static NOWAIT: bool = std::env::var_os("DIG_THP_NOWAIT").is_some(); }

pub(crate) fn lookahead() -> usize {
    std::env::var("DIG_THP_AHEAD").ok().and_then(|v| v.parse().ok()).unwrap_or(2) * HUGE
}

pub(crate) struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        END.store(0, Ordering::Release);
        START.store(0, Ordering::Release);
    }
}

/// Advise the interior and arm the frontier (one destination at a time; None otherwise).
pub(crate) fn arm(dst: &mut [u8], frontier: bool, advise: bool) -> Option<Guard> {
    if std::env::var_os("DIG_THP_OFF").is_some() {
        return None;
    }
    let a = (dst.as_ptr() as usize + HUGE - 1) & !(HUGE - 1);
    let e = (dst.as_ptr() as usize + dst.len()) & !(HUGE - 1);
    if e <= a || END.load(Ordering::Acquire) != 0 {
        return None;
    }
    // SAFETY: advice on whole pages of our own fresh allocation; no contents change
    if advise && unsafe { madvise(a as *mut _, e - a, MADV_HUGEPAGE) } != 0 {
        return None;
    }
    if frontier {
        CLAIMED.store(a, Ordering::Relaxed);
        DONE.store(a, Ordering::Relaxed);
        START.store(a, Ordering::Release);
        END.store(e, Ordering::Release);
    }
    Some(Guard)
}

/// Before storing into [lo, hi): make sure every huge page up to `hi` is provisioned.
pub(crate) fn ensure(lo: usize, hi: usize) {
    let (s, e) = (START.load(Ordering::Acquire), END.load(Ordering::Acquire));
    if e == 0 || hi <= s || lo >= e {
        return;
    }
    let need = hi.min(e);
    let want = (hi + lookahead()).min(e);
    loop {
        if DONE.load(Ordering::Acquire) >= need {
            // claim ahead without waiting, if nobody has
            let c = CLAIMED.load(Ordering::Acquire);
            if c < want && c + HUGE <= e && c == DONE.load(Ordering::Acquire) {
                populate_from(c, e);
            }
            return;
        }
        let c = CLAIMED.load(Ordering::Acquire);
        if c < want && c + HUGE <= e {
            populate_from(c, e);
        } else if NOWAIT.with(|w| *w) {
            // another thread is populating a page we need: store anyway (the kernel
            // serialises the fault on that page) rather than spin
            WAITS.fetch_add(1, Ordering::Relaxed);
            return;
        } else {
            WAITS.fetch_add(1, Ordering::Relaxed);
            std::thread::yield_now();
        }
    }
}

/// Claim [c, c + HUGE) if still unclaimed, populate it, and publish it once every earlier
/// claim is published.
fn populate_from(c: usize, e: usize) {
    if CLAIMED.compare_exchange(c, c + HUGE, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let _ = e;
    // SAFETY: whole pages of our own allocation, populated (zero-filled) only; a page a
    // writer already touched is left as it is.
    unsafe { madvise(c as *mut _, HUGE, MADV_POPULATE_WRITE) };
    POPULATED.fetch_add(1, Ordering::Relaxed);
    while DONE.load(Ordering::Acquire) != c {
        std::hint::spin_loop();
    }
    DONE.store(c + HUGE, Ordering::Release);
}
