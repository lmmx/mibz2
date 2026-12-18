//! Runtime / compile-time arm configuration for the `packed-quantum-uninit-spell` composition probe.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU32, Ordering};

pub const F_UNINIT: u32 = 1 << 0; // U: MaybeUninit<u8> zero-init output lifetime (OutQ16 + FlatUninit + Tour)
pub const F_PQ_AVX2: u32 = 1 << 1; // P: PackedQuantumV4 (AVX2 PSHUFB + FAST_P2 + zero-copy evac)
pub const F_PQ_SAFE: u32 = 1 << 2; // P_SAFE: PackedQuantumV4 pure-safe SWAR fallback
pub const F_SELFDESC: u32 = 1 << 3; // S: SelfDesc16 (slot[15] = len, no short dedup) + InlineLong
pub const F_SLOT_DEDUP: u32 = 1 << 4; // SD: 2048-entry short-word dedup table in dead header (paired with F_SELFDESC)
pub const F_WIDE_SPELL: u32 = 1 << 5; // W: W_SPELL_V4 16-code register-packed wide-bitmask collective spelling
pub const F_ORD_INDUCE: u32 = 1 << 6; // O: ord_regw_pre (ordered_lists_narrow + regword + put_short + long_hash_plus)

static MODE: AtomicU32 = AtomicU32::new(0);

#[inline(always)]
pub fn set_mode(bits: u32) {
    MODE.store(bits, Ordering::Relaxed);
}

#[inline(always)]
pub fn mode() -> u32 {
    MODE.load(Ordering::Relaxed)
}

#[inline(always)]
pub fn has(flag: u32) -> bool {
    (MODE.load(Ordering::Relaxed) & flag) != 0
}

pub fn parse_arm(name: &str) -> u32 {
    match name {
        "stock" | "base" => 0,
        "u" => F_UNINIT,
        "p" => F_PQ_AVX2,
        "p_safe" => F_PQ_SAFE,
        "s" => F_SELFDESC,
        "sd" => F_SELFDESC | F_SLOT_DEDUP,
        "w" => F_WIDE_SPELL,
        "o" => F_ORD_INDUCE,
        "u_o" => F_UNINIT | F_ORD_INDUCE,
        "u_s" => F_UNINIT | F_SELFDESC,
        "u_sd" => F_UNINIT | F_SELFDESC | F_SLOT_DEDUP,
        "p_s" => F_PQ_AVX2 | F_SELFDESC,
        "p_sd" => F_PQ_AVX2 | F_SELFDESC | F_SLOT_DEDUP,
        "p_u" => F_PQ_AVX2 | F_UNINIT,
        "p_safe_u_s" => F_PQ_SAFE | F_UNINIT | F_SELFDESC,
        "w_s" => F_WIDE_SPELL | F_SELFDESC,
        "w_u_s" => F_WIDE_SPELL | F_UNINIT | F_SELFDESC,
        "w_u_sd" => F_WIDE_SPELL | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP,
        "w_u_s_o" => F_WIDE_SPELL | F_UNINIT | F_SELFDESC | F_ORD_INDUCE,
        "p_u_s" => F_PQ_AVX2 | F_UNINIT | F_SELFDESC,
        "p_u_sd" => F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP,
        "p_u_s_o" => F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_ORD_INDUCE,
        "p_u_sd_o" => F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP | F_ORD_INDUCE,
        other => panic!("unknown probe arm: {other}"),
    }
}
