/// Diagnostic-only aggregate, read after all workers have joined.
pub mod meter {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static COUNTERS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

    pub(crate) fn add(values: [u64; 8]) {
        for (counter, v) in COUNTERS.iter().zip(values) {
            counter.fetch_add(v, Relaxed);
        }
    }

    pub fn take() -> [u64; 8] {
        std::array::from_fn(|i| COUNTERS[i].swap(0, Relaxed))
    }
}
