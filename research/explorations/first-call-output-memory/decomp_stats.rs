//! Research-only telemetry and mode flags for `decomp_probe`.
//! Lives outside `src/placed*` and `src/open*` (zero unsafe code).
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};

/// Arm mode:
/// 0 = D0_fresh (unmodified direct route)
/// 1 = D1_prefault_cold (pre-allocated & filled destination before timer)
/// 2 = D2_scratch_sink (per-worker recycled L2/L3-hot sink instead of contiguous dst)
/// 3 = D3_timed_fresh (D0 + phase timers/counters)
/// 4 = D3_timed_prefault (D1 + phase timers/counters)
/// 5 = D4_reuse (caller-owned destination reused across passes, no shrink)
pub static MODE: AtomicU8 = AtomicU8::new(0);
pub static STATS_ON: AtomicBool = AtomicBool::new(false);

// Serial main-thread phases (nanoseconds)
pub static NS_CANDIDATES: AtomicU64 = AtomicU64::new(0);
pub static NS_DECODE_NEW: AtomicU64 = AtomicU64::new(0);
pub static NS_BUDGET: AtomicU64 = AtomicU64::new(0);
pub static NS_TRY_ZEROED: AtomicU64 = AtomicU64::new(0);
pub static NS_RESIZE_DECODERS: AtomicU64 = AtomicU64::new(0);
pub static NS_EPOCH_WALL: AtomicU64 = AtomicU64::new(0);
pub static NS_VALID: AtomicU64 = AtomicU64::new(0);
pub static NS_SHRINK: AtomicU64 = AtomicU64::new(0);

// Summed across workers (nanoseconds)
pub static NS_PLAN: AtomicU64 = AtomicU64::new(0);
pub static NS_FINISH_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static NS_FINISH_PROGRAM: AtomicU64 = AtomicU64::new(0);
pub static NS_PROG_SPELL: AtomicU64 = AtomicU64::new(0);
pub static NS_PROG_CRC: AtomicU64 = AtomicU64::new(0);
pub static NS_FINISH_SETTLED_COPY: AtomicU64 = AtomicU64::new(0);
pub static NS_FINISH_RLE_PLAN: AtomicU64 = AtomicU64::new(0);
pub static NS_FINISH_LITERAL_COPY: AtomicU64 = AtomicU64::new(0);
pub static NS_POOL_WAIT: AtomicU64 = AtomicU64::new(0);

// Route and handoff census
pub static BLOCKS_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static N_PROGRAM: AtomicU64 = AtomicU64::new(0);
pub static BYTES_PROGRAM: AtomicU64 = AtomicU64::new(0);
pub static N_SETTLED_COPY: AtomicU64 = AtomicU64::new(0);
pub static BYTES_SETTLED_COPY: AtomicU64 = AtomicU64::new(0);
pub static N_RLE_PLAN: AtomicU64 = AtomicU64::new(0);
pub static BYTES_RLE_PLAN: AtomicU64 = AtomicU64::new(0);
pub static N_LITERAL_COPY: AtomicU64 = AtomicU64::new(0);
pub static BYTES_LITERAL_COPY: AtomicU64 = AtomicU64::new(0);
pub static CROSS_WORKER_HANDOFFS: AtomicU64 = AtomicU64::new(0);
pub static SAME_WORKER_FINISHES: AtomicU64 = AtomicU64::new(0);
pub static SHAPE_CAPACITY: AtomicU64 = AtomicU64::new(0);
pub static OUT_LEN: AtomicU64 = AtomicU64::new(0);
pub static WORKERS_USED: AtomicU64 = AtomicU64::new(0);
pub static SINK_MAX_LEN: AtomicU64 = AtomicU64::new(0);
pub static PLAN_FALLBACK_UNHANDLED: AtomicU64 = AtomicU64::new(0);

#[inline]
pub fn active() -> bool {
    STATS_ON.load(Relaxed)
}

#[inline]
pub fn mode() -> u8 {
    MODE.load(Relaxed)
}

pub fn reset() {
    for x in [
        &NS_CANDIDATES,
        &NS_DECODE_NEW,
        &NS_BUDGET,
        &NS_TRY_ZEROED,
        &NS_RESIZE_DECODERS,
        &NS_EPOCH_WALL,
        &NS_VALID,
        &NS_SHRINK,
        &NS_PLAN,
        &NS_FINISH_TOTAL,
        &NS_FINISH_PROGRAM,
        &NS_PROG_SPELL,
        &NS_PROG_CRC,
        &NS_FINISH_SETTLED_COPY,
        &NS_FINISH_RLE_PLAN,
        &NS_FINISH_LITERAL_COPY,
        &NS_POOL_WAIT,
        &BLOCKS_TOTAL,
        &N_PROGRAM,
        &BYTES_PROGRAM,
        &N_SETTLED_COPY,
        &BYTES_SETTLED_COPY,
        &N_RLE_PLAN,
        &BYTES_RLE_PLAN,
        &N_LITERAL_COPY,
        &BYTES_LITERAL_COPY,
        &CROSS_WORKER_HANDOFFS,
        &SAME_WORKER_FINISHES,
        &SHAPE_CAPACITY,
        &OUT_LEN,
        &WORKERS_USED,
        &SINK_MAX_LEN,
        &PLAN_FALLBACK_UNHANDLED,
    ] {
        x.store(0, Relaxed);
    }
}

pub fn json() -> String {
    let ms = |x: &AtomicU64| x.load(Relaxed) as f64 * 1e-6;
    let c = |x: &AtomicU64| x.load(Relaxed);
    format!(
        concat!(
            "\"candidates_ms\":{:.3},\"decode_new_ms\":{:.3},\"budget_ms\":{:.3},",
            "\"try_zeroed_ms\":{:.3},\"resize_decoders_ms\":{:.3},\"epoch_wall_ms\":{:.3},",
            "\"valid_ms\":{:.3},\"shrink_ms\":{:.3},",
            "\"plan_ms\":{:.3},\"finish_total_ms\":{:.3},\"finish_program_ms\":{:.3},",
            "\"prog_spell_ms\":{:.3},\"prog_crc_ms\":{:.3},",
            "\"finish_settled_copy_ms\":{:.3},\"finish_rle_plan_ms\":{:.3},",
            "\"finish_literal_copy_ms\":{:.3},\"pool_wait_ms\":{:.3},",
            "\"blocks_total\":{},\"n_program\":{},\"bytes_program\":{},",
            "\"n_settled_copy\":{},\"bytes_settled_copy\":{},",
            "\"n_rle_plan\":{},\"bytes_rle_plan\":{},",
            "\"n_literal_copy\":{},\"bytes_literal_copy\":{},",
            "\"cross_worker_handoffs\":{},\"same_worker_finishes\":{},",
            "\"shape_capacity\":{},\"out_len\":{},\"workers_used\":{},\"sink_max_len\":{}"
        ),
        ms(&NS_CANDIDATES),
        ms(&NS_DECODE_NEW),
        ms(&NS_BUDGET),
        ms(&NS_TRY_ZEROED),
        ms(&NS_RESIZE_DECODERS),
        ms(&NS_EPOCH_WALL),
        ms(&NS_VALID),
        ms(&NS_SHRINK),
        ms(&NS_PLAN),
        ms(&NS_FINISH_TOTAL),
        ms(&NS_FINISH_PROGRAM),
        ms(&NS_PROG_SPELL),
        ms(&NS_PROG_CRC),
        ms(&NS_FINISH_SETTLED_COPY),
        ms(&NS_FINISH_RLE_PLAN),
        ms(&NS_FINISH_LITERAL_COPY),
        ms(&NS_POOL_WAIT),
        c(&BLOCKS_TOTAL),
        c(&N_PROGRAM),
        c(&BYTES_PROGRAM),
        c(&N_SETTLED_COPY),
        c(&BYTES_SETTLED_COPY),
        c(&N_RLE_PLAN),
        c(&BYTES_RLE_PLAN),
        c(&N_LITERAL_COPY),
        c(&BYTES_LITERAL_COPY),
        c(&CROSS_WORKER_HANDOFFS),
        c(&SAME_WORKER_FINISHES),
        c(&SHAPE_CAPACITY),
        c(&OUT_LEN),
        c(&WORKERS_USED),
        c(&SINK_MAX_LEN),
    )
}
