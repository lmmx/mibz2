//! CFAR-style projectors over recorded memory-access logs (`dstl 1`, FORMAT.md). Each answers
//! one question about any log and knows nothing about the code that produced it.
pub mod cache;
pub mod footprint;
pub mod latency;
pub mod log;
