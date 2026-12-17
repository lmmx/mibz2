/// Lightweight component-stage attribution (compiled only under `--cfg stage_diag`).
#[cfg(stage_diag)]
pub mod stage_diag {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    pub static OPEN_PASS1_NS: AtomicU64 = AtomicU64::new(0);
    pub static STRIP_ORDER_NS: AtomicU64 = AtomicU64::new(0);
    pub static DISCOVER_BUILD_NS: AtomicU64 = AtomicU64::new(0);
    pub static ELIM_NS: AtomicU64 = AtomicU64::new(0);
    pub static RELEASE_NS: AtomicU64 = AtomicU64::new(0);
    pub static SEAL_NS: AtomicU64 = AtomicU64::new(0);
    pub static WIRE_NS: AtomicU64 = AtomicU64::new(0);
    pub static RLE_LEN_NS: AtomicU64 = AtomicU64::new(0);
    pub static CHASE_NS: AtomicU64 = AtomicU64::new(0);
    pub static FALLBACKS: AtomicU64 = AtomicU64::new(0);
    pub static BLOCKS: AtomicU64 = AtomicU64::new(0);
    pub static NODES_TOTAL: AtomicU64 = AtomicU64::new(0);
    pub static STEPS_TOTAL: AtomicU64 = AtomicU64::new(0);

    pub fn reset() {
        OPEN_PASS1_NS.store(0, Relaxed);
        STRIP_ORDER_NS.store(0, Relaxed);
        DISCOVER_BUILD_NS.store(0, Relaxed);
        ELIM_NS.store(0, Relaxed);
        RELEASE_NS.store(0, Relaxed);
        SEAL_NS.store(0, Relaxed);
        WIRE_NS.store(0, Relaxed);
        RLE_LEN_NS.store(0, Relaxed);
        CHASE_NS.store(0, Relaxed);
        FALLBACKS.store(0, Relaxed);
        BLOCKS.store(0, Relaxed);
        NODES_TOTAL.store(0, Relaxed);
        STEPS_TOTAL.store(0, Relaxed);
    }

    pub fn summary_json() -> String {
        let ms = |a: &AtomicU64| a.load(Relaxed) as f64 / 1e6;
        let discover = ms(&DISCOVER_BUILD_NS);
        let elim = ms(&ELIM_NS);
        let release = ms(&RELEASE_NS);
        let seal = ms(&SEAL_NS);
        let ind_total = discover + elim + release + seal;
        format!(
            "{{\"pass1_ms\":{:.3},\"order_ms\":{:.3},\"discover_build_ms\":{:.3},\"elim_ms\":{:.3},\"release_ms\":{:.3},\"seal_ms\":{:.3},\"induce_total_ms\":{:.3},\"wire_ms\":{:.3},\"rle_len_ms\":{:.3},\"chase_ms\":{:.3},\"blocks\":{},\"fallbacks\":{},\"nodes\":{},\"steps\":{}}}",
            ms(&OPEN_PASS1_NS),
            ms(&STRIP_ORDER_NS),
            discover,
            elim,
            release,
            seal,
            ind_total,
            ms(&WIRE_NS),
            ms(&RLE_LEN_NS),
            ms(&CHASE_NS),
            BLOCKS.load(Relaxed),
            FALLBACKS.load(Relaxed),
            NODES_TOTAL.load(Relaxed),
            STEPS_TOTAL.load(Relaxed),
        )
    }
}
