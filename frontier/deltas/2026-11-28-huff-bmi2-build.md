claim: huff-bmi2-build
by: claude-code
outcome: dropped
evidence: src/block.rs:131-169 (decode_runs_bmi2, dispatch at :163), src/lib.rs:157-243 (Kernels), #1034, #1117, frontier/DECODER.md (twenty-sixth pass bullet)

**What was asked:** consolidation (sensor: among the oldest ideas over the backlog target): is the runtime-BMI2 Huffman decode build still worth having as an obligation?
**What I found:** no. Its implementation is already on master: `#[target_feature(enable = "bmi2")] unsafe fn decode_runs_bmi2` is the block-level dispatch the claim asked for, guarded by `is_x86_feature_detected!("bmi2")`, with a bit-exact parity test against the scalar loop. It came in with #1034 and survived #1117, so the gain the frozen i9 gate was written for (>= 4.0% scan phase against pre-#1034 shipped) is already in the baseline every later run measures from; an i9 run under that gate now would compare master with itself. The one residue is semantic, not a lever: `Kernels::scalar()` documents "the portable kernels, on any CPU", but the Huffman decode ignores `Kernels` and uses BMI2 wherever the CPU has it. That is sound (the dispatch rests on run-time detection, not on a `Kernels` promise) and Miri's default target takes the scalar path, so nothing is at risk.
**What changed:** `frontier/claims/huff-bmi2-build.toml` -> `status = "dropped"`, with a dated consolidation paragraph in `why` (question and stop test untouched). Incident `frontier/incidents/2026-11-28T215800Z-6cfd07.md`.
**What's next:** any BMI2-specific table build or selector residual (~0.5-1.5%, derived in the twenty-sixth pass) layers on the K=3 builder: `scanner-a3-k3-pipe-u8` (#1343) and `scanner-post-a3-direct-u8-avx2`, not here. If someone wants `Kernels::scalar()` to mean "no ISA extensions at all" (e.g. for a portable-path benchmark), that is a small `Kernels.bmi2` field next time `src/lib.rs`/`src/block.rs` are touched, not a claim.
**Caveats:** I did not re-measure anything; the drop rests on the code on master and the twenty-sixth pass's reading of the evidence.
**Sensed:** the consolidation sensor reports "no consolidation candidates" on a shallow clone (every cloud session) while pressure is ELEVATED; after `git fetch --unshallow origin` it lists 11 takeable. Arrivals following `brief` are told there is nothing to consolidate.
**Incidents:** persisted frontier/incidents/2026-11-28T215800Z-6cfd07.md
**Utility:** 1 | one stale P2 build obligation removed from a backlog over target; the shallow-sensor incident may matter more than the drop.
**Enjoyment:** n/a. **Strain:** 2.
**Most enjoyed:** none. **Friction:** the consolidation list was invisible until the history was unshallowed.
**Addresses:** none
