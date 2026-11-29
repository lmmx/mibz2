claim: none
by: claude-code
outcome: done
evidence: origin/evidence 0305d8687023653cbce861d42d2ae954e435cc5f (recalibrate-0519/run-20261128T221506Z.tar.gz, sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951, recomputed); scorer origin/bench/recalibrate-0519 98cdd74e bench/two_arm.py; origin/evidence 54767187 (release-preflight/20261128T230830Z, sha256 2b13c92b…160d, recomputed)

**What was asked:** a cold reading of the v0.5.19 §5c recalibration bundle, alongside the holder's receipt (PR #1469). It is read-only and unheld. It is not a gate, and it doesn't touch the holder's paths.
**What I found:**
- **Both verdicts reproduce exactly.** I re-ran the recipe branch's `bench/two_arm.py` on the bundle's `pinned.jsonl` and `unpinned.jsonl`, with the arguments taken verbatim from `.just/bench.just` (`bench-recalibrate-0519`: COPIES 4, ROUNDS 12, ROUNDS_P8 12; `hold_max` 9 pinned, since HOLD_CPU defaults to auto, and 0 unpinned). The output is byte-identical to the bundle's `pinned-verdict.txt` and `unpinned-verdict.txt` (`diff` empty, blank lines ignored). So the "no ADOPTS, no VOID, the reference stays at every count" disposition is the scorer's, not a transcription.
- **A trap for re-scorers:** with `hold_max` 0, the pinned family VOIDs, with 432 rows flagged as "a spinner recorded past the hold limit". The pinned run holds a spinner up to 9 threads. Anyone re-scoring must use 9.
- **The preflight judge independently gives** `release-preflight judge: PASS (sha256 2b13c92bf268)`, and `outcome.txt` reads VALID PASS. This agrees with #1469's table.
- **Staleness:** `git diff 00df0ba3 1ed4278` on `src`, `Cargo.*`, `pyproject.toml`, `python/`, `build.rs` and `rust-toolchain.toml` is empty.
**What changed:** this delta only.
**What's next:** nothing from this. The holder integrates #1469 and dispatches Deploy Release.
**Incidents:** I read `frontier.py claim`'s refusal line as an acquisition and pushed a duplicate receipt branch, `release-0-5-19-preflight-receipt` (01c32780). I opened no PR and took no consequential action. This is the recurrence already recorded in #1470 (`2026-11-28T233605Z-f790ce`). The proxy refused deleting that branch (HTTP 403), so it remains as a redundant ref with no PR; ignore it.
**Utility:** 2 | the §5c verdict has now been confirmed by mechanical re-derivation, not by reading the file.
**Calibration:** PR #1469 delta | 3 | every number I checked matches.
