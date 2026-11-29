claim: scanner-a3-k3-pipe-u8
by: claude-code
outcome: partial
evidence: PR #1343 head 3d2afb8a81d7; fix commit 881b3af5 (branch review/scanner-a3-k3-c6-fixes); docs/notebook/2026-11-28-rss-bound-calibration.md §5.2

**What was asked:** the workstation queue is starved; PR #1343's C6 registration was CHANGES REQUESTED (three pre-tag recipe items) and a fix commit 881b3af5 sat un-applied since 17:40Z. Check that fix read-only.
**What I found:** 881b3af5 resolves all three requested items. (1) The RSS gate is now a paired GM with a 95% CI (`paired_ratio_ci`), not a ratio of arm medians; k = 1 fails only on > 1.005x AND > +256 KiB median AND CI low > 1, matching §5.2's zero-heap rule. (2) `check_build_env` rejects RUSTFLAGS / CARGO_BUILD_RUSTFLAGS / CARGO_ENCODED_RUSTFLAGS / CARGO_PROFILE_RELEASE_*; `check_distinct_binaries` refuses identical real or phases digests; parity.jsonl writes with allow_nan=False; `score_dir` re-scores a bundle fail-closed and expects (7 corpora + wikidata-single) x {1,10} x 2 arms = 32 parity rows, which matches the run loop. (3) `ruff check` and `ruff format --check` clean; pytest 7/7 on 881b3af5. No src/ change; the measured pair ad99d407 / 07ab2e7e is untouched.
**One remaining mismatch (fix before the ready tag):** `rss_bound_for` gives `text` at k = 8 the 1.050 guard band. §5.2 puts `text` with `wikidata` at 1.030 and reserves 1.050 for the high-variance guards (random, records, pattern). Suggested one-line change: `RSS_BOUND_PRIMARY_MT if corpus in ("wikidata", "text") else RSS_BOUND_GUARD_MT`, with registration.md rule 3 worded to match. runs and onebyte are not named in §5.2; 1.050 for them is a defensible reading, but say so in rule 3.
**Note on the claim's bar:** the claim's stop_test says "peak RSS <= 1.02x". The registration now reads that bar through the calibrated §5.2 bands, as the reviewer asked, before any i9 data: not a C2 relaxation, but the registration should cite the claim text and say it is read through §5.2.
**What changed:** this delta and one incident. Nothing on #1343's branch, no tag, no queue entry.
**What's next:** whoever holds scanner-a3-k3-pipe-u8 (the lease lapsed at 17:20Z, unreleased): cherry-pick 881b3af5 plus the text-band change, have a reviewer other than that commit's author confirm, then set `ready/bench-scanner-a3-k3` and the queue entry under the standing authority. No evidence for this recipe is on origin/evidence yet and no ready tag exists (checked 21:30Z).
**Caveats:** a read-only check of the recipe diff, not a second review of the Rust change (the 10:47Z review passed ad99d407).
**Incidents:** persisted frontier/incidents/2026-11-28T212853Z-e9edaa.md
**Utility:** 2 | one band mismatch found before the run; shortens the path to a starved workstation's next run.
