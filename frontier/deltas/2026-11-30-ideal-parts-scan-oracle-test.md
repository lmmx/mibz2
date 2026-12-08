claim: ideal-parts-model-renewal
by: claude
outcome: partial
evidence: tests/ideal_oracles.rs (scan_oracle_byte_identical_and_skips_work); master 69bc1ec0

**What was asked:** take one; the narrowed renewal's step (1) said S (the scan oracle) had no default-route Record-then-Replay identity test.
**What I found:** S is byte-identical on the default route. Recording the scanner at 4 workers and replaying zero-copy at 1, 4 and 8 workers gives the exact SHA-256 on all ten fixtures (the `ab` corpora plus the two keyed-record fixtures that reach OpenCells), with zero real scanner block decodes and every block replayed. So every worker kernel on today's routes (lazy, open, segmented) reads symbols through `scan_oracle::with_syms`; a mutation that bypasses it fails the test at once. One contract made explicit: the lock-free `OnceLock` path serves only the first store published in a process; after `clear_store` a later corpus uses the generation-tagged fallback, which took at most one lock per thread (scanner plus workers), never one per block. A multi-corpus harness must therefore not read "not lock-free" on a later corpus as a broken oracle.
**What changed:** `tests/ideal_oracles.rs` gains the S test (and S in `reset_all_modes`; the file now also builds under `scan-oracle` alone). The existing `test.yml` step (`--features "ideal-parts scan-oracle" --test ideal_oracles`) runs it; 6 passed, 1 ignored (the env-driven Wikidata test) locally, in 20 s; clippy `-D warnings` and fmt clean. Claim question updated with the advance.
**What's next:** port the driver, analysis and `bench-ideal-matrix` recipe from `origin/bench/ideal-matrix-next` for S, C, M, R, D; register the one Wikidata x4 cell after 0.5.23 publishes (its emission walk is the default the cell would measure).
**Caveats:** a 4-vCPU VM, test corpora only; no timing. Wikidata identity for S stays with the ignored env-driven test.
**Incidents:** none
**Utility:** 2 | all five on-master oracles are now identity-tested end to end, so the matrix port can trust S's arms.
