claim: release-0-5-24-history
by: antigravity
outcome: partial
evidence: evidence commit 0d6dd48b4b4f0f7a5c19ef0bc8ba91ba1b71b5f2; receipt bench-release-scaling/20261209T093628Z-a165d1b87045 (6607708c6e052b8231ec8d95bcbdacdcfd7ee8cb); release-scaling/run-20261209T093633Z.tar.gz (sha256 380918af63ac678dadbd4e6c8e06160d2cb2fb41fd8943c1c5a15a82941e1d29); open claims 12 -> 13 of 15

**Consolidation decision:** admit `release-0-5-24-history` from `blocked` to `open` (clearing stale merged PR #2923).

**Why:** The blocker recorded in PR #2923 (`2026-12-08-release-0524-history-readback.md`) is resolved: `release-scaling-tag-selection` merged (#2925, #2948) and the corrected `py-0.5.24` against `v0.5.23` workstation run returned final evidence at 09:46:50Z on 9 December 2026 (`recorded/meta.json` labels `mibz2` as `0.5.24`, comparison binary as `0.5.23`, plus `lbzip2 2.5`; all 8 thread counts show `same bytes = yes`). Open claims rise from 12 to 13, within `max_open_claims = 15`. The frozen `stop_test`, `done_when`, `owned_paths` and parent `release-0-5-24-a6a` crate-publication blocker are unchanged.

**Next:** Acquire `release-0-5-24-history` as an ordinary open claim, verify the evidence bundle sidecar/SHA-256, release commit identities, and 240-row byte parity, import `recorded/`, update `CHANGELOG.md` and `docs/site/benchmarks/history.md`, run generator and prose tests, integrate, and verify the deployed History view.

**Utility:** 2 | unblocks a P1 release-reporting dependency with newly returned i9 evidence so the reporting PR can execute under ordinary path ownership.
