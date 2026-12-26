//! Diagnostic only (feature `kernel-hits`; never a default, never on a production build): one
//! relaxed process-wide counter per kernel choice, so a test can show which construction,
//! elimination, settle and magic-scan kernels a public decode API actually executed
//! (release-0-5-35: the S* default promotion's routing check, tests/kernel_routes.rs). With the
//! feature off, `kernel_hit!` expands to nothing.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

macro_rules! sites {
    ($($name:ident: $doc:literal,)*) => {
        /// A kernel choice point
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        pub enum Site { $(#[doc = $doc] $name,)* }
        /// Every site, in order
        pub const SITES: &[(Site, &str)] = &[$((Site::$name, stringify!($name)),)*];
    };
}

sites! {
    OpenConstruct: "an Open construction with induction (construct_capped/record, INDUCE)",
    RankSkipProgram: "retained-ranks not tried: a program capture (rle_meta.enabled)",
    RankSkipWide: "retained-ranks not tried: wide links",
    RankBuilt: "retained-ranks (R) built the construction",
    RankFallback: "retained-ranks tried and refused: induced_inline_short (stock Elim)",
    ElimBm8: "atlas-elim-bm8 (B): eliminate_narrow_bm8_avx2",
    ElimNarrow: "Narrow register-chain elimination without bm8",
    ElimGeneral: "the general elimination loop (non-Narrow links)",
    ElimSpiral: "elimination with spirals (eliminate::<true>)",
    WalkSettle: "the fused walk + RLE1 + CRC settle entered (eligible block)",
    WalkSettleIneligible: "walk settle not applied (predecessor or wide codes)",
    SettleV6Avx2: "atlas-settle-v6 (S): AVX2+CLMUL clean-RLE1 CRC chunk",
    SettleV6Scalar: "atlas-settle-v6 portable chunk (short or no AVX2/CLMUL)",
    ForwardFallback: "forward-fallback: a block inverted through the two-byte forward table",
    ProgramCaptured: "a run block captured as a Program (direct route)",
    MagicAvx2: "atlas-magic-avx2 (M): find_blocks_stride2 stripe",
    MagicScalar: "scalar find_blocks stripe",
}

static HITS: [AtomicU64; SITES.len()] = [const { AtomicU64::new(0) }; SITES.len()];

/// Count one hit
#[inline(always)]
pub fn hit(s: Site) {
    HITS[s as usize].fetch_add(1, Relaxed);
}

/// Zero every counter
pub fn reset() {
    for h in &HITS {
        h.store(0, Relaxed);
    }
}

/// Every counter, by site name
pub fn snapshot() -> Vec<(&'static str, u64)> {
    SITES
        .iter()
        .map(|&(s, n)| (n, HITS[s as usize].load(Relaxed)))
        .collect()
}

/// One site's count
pub fn get(s: Site) -> u64 {
    HITS[s as usize].load(Relaxed)
}
