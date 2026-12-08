#![forbid(unsafe_code)]

//! Standalone `#![forbid(unsafe_code)]` composition probe comparing:
//! - Shipped forward `OpenCells` (`Ctrl_Shipped`),
//! - State-of-the-art forward `Slot4 + OverlaidAos6 + Decoupled K=8` (`Ctrl_Fwd_Sota`),
//! - Backward `OpenLF + OverlaidAos6 + Coupled 4-lane` (`Arm_LF_C4`),
//! - Backward `OpenLF + OverlaidAos6 + DecoupledLfWalk` (`BackRa` and `RevFwd_L1Buf`,
//!   `K ∈ {4, 8, 10, 12}`, `S ∈ {16, 32, 48}`, `B ∈ {64, 128}`, `LIMIT ∈ {16, 24, 32}`),
//! - Dense real-text crossover against `mibz2::bwt::Segmented`.

pub mod endpoint_overlay;
pub mod lanes_fwd_decoupled;
pub mod lanes_lf_decoupled;
pub mod open_fwd;
pub mod open_lf;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
pub mod outq_slot4;
