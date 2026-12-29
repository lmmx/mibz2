//! Arm A: verbatim copies of `src/huff.rs` and `src/bits.rs` at a3dff72abe (fields made
//! `pub(crate)` so the harness can rebuild captured tables; nothing else changed).
#![allow(dead_code)]
pub mod bits;
pub mod huff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    BadHuffmanCode,
    Truncated,
    SelectorOverrun,
}
