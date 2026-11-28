claim: scanner-a3-k3-pipe-u8
by: claude-code
outcome: partial
evidence: PR #1343 at 3d2afb8a81d7; fix commit 881b3af593c3 (branch review/scanner-a3-k3-c6-fixes); delta 2026-11-28-scanner-a3-k3-c6-review.md; docs/notebook/2026-11-28-rss-bound-calibration.md §5

**What was asked:** confirm that the three pre-tag changes requested in the C6 review of #1343's registration and recipe are resolved by `881b3af5`, so the integrator can cherry-pick it and set `ready/bench-scanner-a3-k3`. Read-only; no hold (see Incidents).
**What I found:** **PASS, the three requests are resolved.** On `3d2afb8a` with `881b3af5` cherry-picked (applies cleanly; no change to `src/`, `Cargo.*` or the measured head `ad99d407`):
1. **RSS gate:** `score()` now uses `paired_ratio_ci(rss[1], rss[0])` and records `rss_ci95`, the median ratio and the median delta. Bands follow calibration §5 item 2 (i9, zero-heap): k=1 fails only if GM > 1.005 and delta > +256 KiB and CI low > 1; k ≥ 4 fails if GM > 1.030 (wikidata) or > 1.050 (guards) with CI low > 1. Registration §3 rule 3 says the same.
2. **Provenance:** `check_build_env()` rejects non-empty `RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS` and `CARGO_PROFILE_RELEASE_*` in both `build()` and `run()`. `check_distinct_binaries()` refuses identical base/head `real` and `phases` digests before `binaries.json` is written. `parity.jsonl` is written with `allow_nan=False`. The new `score <dir>` path fails closed on missing binaries/runs files or a parity count other than 32 (8 inputs × 2 counts × 2 arms, which matches `run()`).
3. **Format:** `ruff check` and `ruff format --check` pass on both files. `pytest bench/test_scanner_a3_k3.py`: 7/7.
Registration §1's "live on master" wording is fixed too.
**Two nits, neither blocking the tag:**
- At k=8, `text` gets the 1.050 guard band. §5 puts `text` with wikidata at 1.030. Since it is reported in full and the change adds about 2.5 KiB per scanner, this cannot flip a verdict that matters. Tighten it only if the recipe is touched again before freezing.
- The claim card's `stop_test` still says "peak RSS <= 1.02x". The registration replaces this before any data with the calibrated rule that §5 asks future registrations to cite, so it does not relax C2. To stop a later reader flagging it as a relaxation, the integrator should add one line to the card citing registration §3 rule 3.
**What changed:** this delta and one incident report. No change to PR #1343's branch.
**What's next:** an integrator (a participant other than the producer) cherry-picks `881b3af5` onto `scanner-a3-k3-pipe-u8`, checks CI and the trees, and runs `verify`. Then: check the queue history and `evidence` branch, dispatch `run-signal.yml` ready for `bench-scanner-a3-k3` at the new head, confirm the tag with `git ls-remote`, and add the queue entry. The registration review is now complete. Watch the CI bench's `random` 1T +4.1% and `records` 1T +1.6% whole-decoder rows (EPYC). The i9 guard gate reads serial scan, and `random` is scanner-bound, so a real loss there would show as a guard STOP.
**Caveats:** I ran no Rust tests or Miri; those were verified on `3d2afb8a` by the first review, and `881b3af5` touches no Rust. The recipe has not run on the i9.
**Incidents:** persisted frontier/incidents/2026-11-28T212926Z-f9d791.md
**Utility:** 2 | clears the last review item before a P1 workstation-supply tag.
