//! A price for a kernel on the i9-10900K's core, from the instructions it really executes.
//!
//! `trace` steps a program through its marked regions and stores each instruction with the
//! addresses it touches. `model` replays that through an out-of-order core with the measured
//! ports, slots and latencies of uops.info's Coffee Lake (the i9-10900K's core), its caches and a
//! history-based branch predictor.
pub mod model;
pub mod cycle;
pub mod predict;
pub mod table;
pub mod trace;
