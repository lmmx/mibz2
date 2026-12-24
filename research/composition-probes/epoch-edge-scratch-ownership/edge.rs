//! Staged only: the release arm of this process, and time stamps at a call's edges (ns).
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Instant;

pub static ARM: AtomicU8 = AtomicU8::new(0); // 0 base, 1 leak, 2 own
pub static BUFFERS: AtomicUsize = AtomicUsize::new(0);
/// scan done, set up, joined, state dropped, output trimmed, scratch dropped
pub static AT: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// first and last worker out of work, and the last done releasing
pub static FIRST_IDLE: AtomicU64 = AtomicU64::new(u64::MAX);
pub static LAST_IDLE: AtomicU64 = AtomicU64::new(0);
pub static RELEASED: AtomicU64 = AtomicU64::new(0);
static ZERO: OnceLock<Instant> = OnceLock::new();

pub fn now() -> u64 {
    ZERO.get_or_init(Instant::now).elapsed().as_nanos() as u64
}
pub fn at(i: usize) {
    AT[i].store(now(), Relaxed);
}
pub fn idle() {
    let t = now();
    FIRST_IDLE.fetch_min(t, Relaxed);
    LAST_IDLE.fetch_max(t, Relaxed);
}
pub fn released() {
    RELEASED.fetch_max(now(), Relaxed);
}
pub fn leak() -> bool {
    ARM.load(Relaxed) == 1
}
pub fn own() -> bool {
    ARM.load(Relaxed) == 2
}
