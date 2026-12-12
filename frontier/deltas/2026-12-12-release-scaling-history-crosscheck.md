claim: release-0-5-24-history
by: codex
outcome: done
evidence: origin/evidence 0d6dd48b4b4f0f7a5c19ef0bc8ba91ba1b71b5f2 release-scaling/run-20261209T093633Z.tar.gz sha256 380918af63ac678dadbd4e6c8e06160d2cb2fb41fd8943c1c5a15a82941e1d29 at a165d1b870450321854e31687d9bd93eb3f3e896, receipts/bench-release-scaling/20261209T093628Z-a165d1b87045, #2975

**What changed:** Cross-check of the completed [release import](2026-12-09-release-0-5-24-history-recorded.md) and [deployed result](2026-12-09-release-0-5-24-history-done.md). The first names the bundle with outcome partial and verdict verified-imported. The latter records completion without the run name. Neither alone satisfies cited_runs. Preserve both.

**Verification:** The i9 receipts span 09:36:28–09:46:54 UTC on 9 December, exit 0. Exact harness pin, py-0.5.24 and v0.5.23 commits match. The 33,270-byte archive matches receipt and sidecar. All three recorded files match the imported copies byte for byte. All 240 cells are unique and successful with 209,700,196 bytes and hash a8830caee5c511a6. The release verdict is unchanged.

**Next:** With ordinary queue ownership, check the exact row and pin again before removal and guarded retirement. No repeat, release action or change to the outstanding crate decision.
