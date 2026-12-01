# Low-thread occupancy reporting repair

The low-thread candidate in PR #1940 failed the existing occupancy ledger because
`OpenCellsOf` inherited an empty `InverseBwt::buffers`. On the merged oracle base
`cc2dfab6bcea4dea8fcfea4856980b979f5ba907`, the native regression reproduced five
`missing_tt` violations. The failing run is archived in `occupancy-before.txt`.

The repair delegates the existing Segmented fallback inventory and tracks whether
the latest run used OpenCells. This distinction matters: an open block must not
increase the ledger's fallback T-vector requirement. Both the route flag and the
reporting methods are compiled only for tests or `trace`; no new unsafe code or
production-default field is introduced. The optional fused path updates the same
flag from its actual outcome.

`occupancy-after.txt` records the unchanged native regression passing on one worker,
two workers and a cooperative team, with byte/CRC checks intact. `allocation-test.txt`
records the new alternating open/fallback test: output matches Segmented, open blocks
do not grow the fallback table, and retained buffers stay visible after a route switch.
The footprint ledger still covers its established fallback structures; this is not
a complete inventory of the internal OpenCells arrays.

The recipe control is repinned to the merged oracle base. Its permitted source diff
now includes the test/trace-only `src/open.rs` repair beside the same three production
routing files. All five frozen adoption criteria and the correctness, disassembly,
source-build and quota gates are unchanged. No hardware result has been collected.
An independent review of the exact repaired head and its four-file source gate,
followed by green CI, is still required before queueing the i9 recipe. Adoption still
requires the registered hardware PASS.

Validation also passed all five occupancy-example tests, the existing dense-band
differential test, the default-feature library check, and `cargo clippy --lib
--features trace,mtf-fold -- -D warnings`. The archived logs name the commands' Rust
profiles; the toolchain was the repository-pinned 1.99.1. The 19 Python recipe tests
passed, including their synthetic PASS/STOP/VOID fixtures; these are test data,
not hardware evidence. `rustfmt --check` and `git diff --check` passed. Frontier
validation reported zero errors and the release-due warning after the experimental
oracle merge.
