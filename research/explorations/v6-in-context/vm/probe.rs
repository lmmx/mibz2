//! VM-only diagnostic probe (scratch, never committed to src): TSC brackets in Open's
//! out-scratch flat induction (construction, elimination) for in-context attribution.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub static T: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
#[inline(always)]
pub fn now() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}
#[inline(always)]
pub fn add(i: usize, d: u64) {
    T[i].fetch_add(d, Relaxed);
}
pub fn take() -> [u64; 6] {
    core::array::from_fn(|i| T[i].swap(0, Relaxed))
}
