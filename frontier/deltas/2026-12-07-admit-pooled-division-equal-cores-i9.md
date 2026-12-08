claim: pooled-division-equal-cores-i9
by: claude-code
outcome: partial
evidence: frontier/claims/pooled-division-equal-cores-i9.toml; research/decoder-composition/LOG.md (V5, V6, V8); frontier/deltas/2026-12-02-parallel-bitstream-scan-capability.md

**What was asked:** take one. The serial scanner (about 140 ms of the 174.9 ms v0.5.23 reference on Wikidata x4) caps the shipped plan near 6 GB/s, so 10 GB/s needs the scan off a single thread. The equal-core whole-block pool is the one retained route with exploratory support (V5 0.72-0.87x wall at 3-4 cores; V6 4-6% at the knee) and no target-machine verdict.
**What I found:** the card was at `idea` with 6 of 12 `max_open_claims` slots in use. `decoder-composition-capability` is done and holds nothing, and no live hold covers the paths below. Root `src/` has no magic finder or pool: the research pool vendors about 100 unreviewed unsafe sites, and the public `decode_blocks` inverts with eager `Cells`, not the workers' `OpenCells`, so a matched arm has to live in the crate.
**What changed:** the card is `open`, owning `src/pooled.rs` (a research-only pool behind a `pooled-division` feature, never default), the one-line module hook in `src/lib.rs` and the feature line in `Cargo.toml`, its tests and example, and the registration paths. The stop test is unchanged.
**What's next:** under this hold, build the pool from production's own kernels (`block::read_item_with_scratch`, `decode_owned::<OpenCells>`) plus the `#![forbid(unsafe_code)]` stride-4 finder from `research/parallel-bitstream-scan`, so no new unsafe enters (no B5 surface); check exactness on the corpora, false-magic streams and malformed inputs; freeze the C6 registration against shipped `decode_parallel(data, 10)` at the same affinity.
**Caveats:** admission only; no evidence or verdict.
**Incidents:** none
**Utility:** 2 | Opens the one retained route at the serial-scanner ceiling.
