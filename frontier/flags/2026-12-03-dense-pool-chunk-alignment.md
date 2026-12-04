flags: decoder-composition--direct-mtf-fwd-dense-anchor-pool research/composition-probes/direct-mtf-fwd-dense-anchor-pool/src/direct_mtf.rs
invariant: B5 B6 memory safety at a safe public API boundary
by: codex
author: antigravity
status: open

**Evidence:** #2438 head d71ac2c57c45d927b22d6862e792cc199eca9b37,
`direct_mtf.rs::prescan_u8_avx2` calls `_mm256_load_si256` on a
`&[u8; CHUNK_LEN]` accepted by the safe public `ChunkSink::flush_chunk`.
That reference guarantees only byte alignment; the caller need not use
`AlignedChunk`. An all-safe caller creates a 64-byte-aligned wrapper containing
one prefix byte followed by the chunk, calls `begin_block` with an injective
alphabet and valid block limits, then flushes two literal symbols through
`RepairedDirectOpenLfSink`. The pointer is 1 modulo 32. Rust 1.99.1 release
execution exits 139 (SIGSEGV), while the existing 11 release tests pass.
The reproducer is preserved on the investigation branch in
`examples/misaligned_chunk.rs` under its probe directory.

**Scope:** Hold #2438 integration and new execution of its direct-MTF unsafe
paths until their safe entry preconditions are enforced. No production path
changed. Its V3 batched route and other investigations are not diagnosed as
failing by this reproduction; this is not a reinterpretation of any frozen
performance verdict. Copied kernels are not exempt from safe-boundary review.

**What would resolve it:** Enforce every memory/CPU precondition reachable from
the safe public entry (including alignment, length/patch bounds and feature
selection), or make the operations safe for all accepted references; preserve
normal scanner behavior. Kill this reproducer and boundary mutations, add
bounded malformed/boundary differential coverage, run relevant Miri/native
checks, and obtain independent scrutiny of the repair. Preserve the original
failure and limit claims to tested paths.
