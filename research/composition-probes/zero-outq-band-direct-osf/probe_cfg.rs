//! Runtime arm selector for `zero-outq-band-direct-osf` (100% safe Rust).
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU32, Ordering};

/// Bitmask of enabled mechanisms:
/// - bit 0 (1):   M1a — Strip-only Pass 1 + Direct Interval-Cursor Band Wiring (Zero OutQ16)
/// - bit 1 (2):   M1d — Branchless 4-wide SSE2 Direct Interval-Cursor Band Wiring (Zero w-branches!)
/// - bit 2 (4):   M1c — Anti-aliased narrow-store OutQ16 control (keeps OutQ16 + wire)
/// - bit 3 (8):   M3a — Exact Phase-1 segment offsets + 4-lane parallel disjoint spelling + u16 evac
/// - bit 4 (16):  M3b — Compact L1d short-word dedup + single-load Slot16 dictionary (zero-spill ref)
/// - bit 5 (32):  M3e — Zero-PLT inline LONG copy (`copy_long_inline`) + short-word dedup (stock widths)
/// - bit 6 (64):  M2a — Audited `MaybeUninit<u8>` zero-zero-fill output lifetime (no 900 KiB memset!)
/// - bit 7 (128): M3f — Lean 2-lane register-resident exact-offset spelling + inline LONG copy
static MODE: AtomicU32 = AtomicU32::new(0);

pub const M1A_DIRECT_WIRE: u32 = 1 << 0;
pub const M1D_DIRECT_SIMD4: u32 = 1 << 1;
pub const M1C_OUTQ_NARROW: u32 = 1 << 2;
pub const M3A_SEG_OFF_4LANE: u32 = 1 << 3;
pub const M3B_COMPACT_DICT: u32 = 1 << 4;
pub const M3E_INLINE_LONG: u32 = 1 << 5;
pub const M2A_UNINIT_OUT: u32 = 1 << 6;
pub const M3F_2LANE_LEAN: u32 = 1 << 7;
pub const M2B_UNINIT_OUTQ: u32 = 1 << 8;

pub fn set_mode(bits: u32) {
    MODE.store(bits, Ordering::Relaxed);
}

#[inline(always)]
pub fn mode() -> u32 {
    #[cfg(test)]
    {
        static ENV_INIT: std::sync::Once = std::sync::Once::new();
        ENV_INIT.call_once(|| {
            if let Ok(arm) = std::env::var("MIBZ2_PROBE_ARM") {
                MODE.store(parse_arm(&arm), Ordering::Relaxed);
            }
        });
    }
    MODE.load(Ordering::Relaxed)
}

#[inline(always)]
pub fn has(flag: u32) -> bool {
    (mode() & flag) != 0
}

pub fn parse_arm(name: &str) -> u32 {
    match name {
        "stock" | "base" => 0,
        "m1a" => M1A_DIRECT_WIRE,
        "m1d" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4,
        "m1c" => M1C_OUTQ_NARROW,
        "m2a" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M2A_UNINIT_OUT,
        "m2b" => M2B_UNINIT_OUTQ,
        "m3a" => M3A_SEG_OFF_4LANE,
        "m3b" => M3B_COMPACT_DICT,
        "m3e" => M3E_INLINE_LONG,
        "m3be" => M3B_COMPACT_DICT | M3E_INLINE_LONG,
        "m3f" => M3F_2LANE_LEAN | M3E_INLINE_LONG,
        "u1_safe" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M3E_INLINE_LONG,
        "u1_dedup" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M3B_COMPACT_DICT | M3E_INLINE_LONG,
        "u1_2lane" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M3F_2LANE_LEAN | M3E_INLINE_LONG,
        "u2_uninit" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M3E_INLINE_LONG | M2A_UNINIT_OUT,
        "u2_full" => M1A_DIRECT_WIRE | M1D_DIRECT_SIMD4 | M3B_COMPACT_DICT | M3E_INLINE_LONG | M2A_UNINIT_OUT,
        "u3_outq" => M2B_UNINIT_OUTQ | M3E_INLINE_LONG,
        "u3_full" => M2B_UNINIT_OUTQ | M3B_COMPACT_DICT | M3E_INLINE_LONG,
        other => panic!("unknown probe arm: {other}"),
    }
}
