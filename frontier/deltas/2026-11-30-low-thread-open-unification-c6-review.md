claim: low-thread-open-unification
by: codex
outcome: blocked
evidence: PR #1940 at 356c6da52c9459104e547a131f5798d7e779f760, Actions jobs 142179831391 and 142182430930, bench/test_low_thread_open_i9.py, frontier/flags/2026-11-30-low-thread-open-i9-evidence.md

**What was asked:** Independently review the low-thread OpenCells adoption recipe and diagnose its two red checks before using the workstation.
**What I found:** The registered wall and RSS thresholds match the scorer. All 16 recipe unit tests pass. The archived-evidence test also illustrates a missing gate. Its passing fixture has no `parity.jsonl`, and scoring the same 504 timings without any timed or reference output hashes still gives PASS. External binaries can enter the registered build path. The scoped flag describes the repairs.
**Rust CI:** The research dose test compares correct bytes, then fails its engagement assertion at `tests/dose.rs:57`. The worker plans now select OpenCells, while the dose belongs to eager Cells. Exercise the explicit eager worker route in the dose experiment and test its engagement. Preserve the default-route byte checks. The chase test reproduced locally with Rust 1.90.0.
**Occupancy CI:** `actual_workers_export_route_history` fails at `examples/occupancy.rs:2524`. Five ledger records for worker zero report a missing `tt`. `OpenCellsOf` delegates column inversion to `Segmented` but inherits the empty `InverseBwt::buffers`. Expose the actual fallback allocations to the trace validator and retain its capacity checks. If that repair changes another decoder input, update the recipe's three-file provenance check before data so that it covers the measured revision.
**What changed:** Recorded the independent C6 objection and the two exact CI failures on the review branch. No adoption verdict has been observed.
**What's next:** Repair the evidence checks and the research instrumentation, run the dose and occupancy jobs on the revised head, and repeat the affected independent review. After v0.5.23 publishes, recheck the registered base, then run the physical i9 recipe before any default-route merge.
**Incidents:** persisted frontier/incidents/2026-11-30T214955Z-7b1777.md
