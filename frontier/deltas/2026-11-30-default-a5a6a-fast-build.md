claim: default-a5a6a-fast-build
by: antigravity
outcome: done
evidence: master 99d2c426 (build check on 05675afc); origin/build/default-a5a6a-fast f451359d & b1299350 (base a5b51da2); origin/build/promote-forward-anchor-lanes a79d3b88; docs/notebook/2026-11-28-default-a5a6a-dissection.md; docs/notebook/2026-11-28-vm-i9-transfer-ledger.md; docs/notebook/2026-11-28-rss-bound-calibration.md; docs/notebook/2026-11-30-synthesis-forty-third-pass/README.md; frontier/deltas/2026-11-30-explore-lanes-rss-mode-timing.md

**What was asked:** consolidation of `default-a5a6a-fast-build` (idea, P2): check premises, rebase status, `owned_paths`, and the preserved C6 i9 recipe against current master and 29-30 Nov calibration evidence.
**What I found:**
- *Code is clean and zero-conflict:* zero bytes changed on `origin/master` since `a5b51da2` in `src/open.rs`, `src/open/checks.rs`, `src/open/outq.rs`, or `src/runs.rs`. `f451359d` merges with 0 conflicts onto both `origin/master` and `origin/build/promote-forward-anchor-lanes` (`a79d3b88`); applied to `05675afc`, `cargo test --lib open::` passes 46/46, `--features forward-anchor-lanes` passes 51/51, and `cargo clippy --lib --features forward-anchor-lanes -- -D warnings` has 0 warnings. `b1299350` has only one 1-line `Justfile` import conflict. `src/open/checks.rs` (209 insertions in `f451359d`) was missing from `owned_paths`.
- *Four false-STOP traps in `b1299350`'s unreviewed C6 registration (`registration.md` §4 / `bench/default_a5a6a_i9.py`):*
  1. `WIKIDATA_1W_HI_MAX = 0.960` copies the VM bar (`stop_test` clause 3) onto the i9, where `vm-i9-transfer-ledger.md` (`0.45x` compute prior) prices this lever at `-2.6%..-3.8%` (`~-3.9%` post-lanes 1W). Gate i9 primary gain on `wall_ci95_hi < 1.000` (or `<= 0.985`).
  2. `WIKIDATA_8W_HI_MAX = 1.000` assumes pre-lanes worker-bound 8W; once `forward-emission-promote-decision` promotes lanes to default, 8W Wikidata becomes scanner-bound (`1950f77f`). Gate primary i9 wall on worker-bound `wikidata/1` (`workers-lazy`) and shipped 8T `wikidata/6`, keeping `8/10` as no-loss guards (`CI_lo <= 1.000`).
  3. `RSS_1W_GM_MAX = 1.005` / `+256 KiB` applies eager `mibz2/1` bands to multi-threaded `mibz2-workers-lazy/1`, which has bimodal buffer-count scheduling jitter (`#1328` `+510 KiB`, lanes `+868 KiB`, `2026-11-30-explore-lanes-rss-mode-timing.md`). Judge `lazy/1` RSS on its floor (minimum) or `<= 1.030` paired GM plus `k * delta_w` monotonicity (`<= 1.100` ceiling).
  4. `GUARD_CI_LO_MAX = 1.020` sits inside cross-binary layout offsets (~2% sd, Synthesis 43). Drop it on secondary guards in favour of `PERFORMANCE-POLICY.md` §2 rule 3 (`<= 1.050` point listed; same-binary switch if attributing `(1.050, 1.100]`), and re-pin `BASE` to post-lanes `origin/master`.
**Decision:** retain and narrow at `idea`, P2 (`stop_test` untouched). Not admitted now because `open` is `13/12` (`max_open_claims = 12`) and `forward-emission-promote-decision` holds `src/open.rs`.
**What changed:** `frontier/claims/default-a5a6a-fast-build.toml` (added `src/open/checks.rs` to `owned_paths`, dated narrowing note in `question`, links); this delta.
**What's next:** admit as soon as `open < 12` and `src/open.rs` is free; rebase `f451359d` onto post-lanes `master`, apply the four pre-data C6 registration fixes on `b1299350`, obtain independent C6 review, and queue `bench-default-a5a6a-i9`.
**Caveats:** unit tests and clippy ran in debug profile (no new timing, Miri, or i9 evidence); `b1299350`'s `pytest` suite was not re-run.
**Incidents:** none
**Retain obligations:** 9deb41057b9c | open cap 13/12 and src/open.rs held by forward-emission-promote-decision; f451359d builds/tests cleanly; 4 pre-data C6 i9 registration fixes recorded
**Utility:** 2 | verifies zero-conflict build/tests on current master, fixes `owned_paths`, and catches four calibrated false-STOP defects in the preserved C6 i9 recipe before queueing.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** catching that the preserved C6 i9 registration copied the VM 0.960 bar and eager-1T RSS bar onto post-lanes i9 `workers-lazy`. **Friction:** bare `git clone` and `frontier.py brief`'s full un-shallow fetch of `origin/evidence` each hit 10-minute timeouts under 20-peer concurrency until seeded with `--single-branch --depth 50` and `git fetch --depth 1` on `origin/evidence`.
