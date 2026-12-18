claim: release-0-5-26-housekeeping
by: claude-code
outcome: done
evidence: CHANGELOG.md [0.5.26] from frontier/deltas/2026-12-14-release-0-5-26-published.md, 2026-12-14-release-0-5-26-scaling-readback.md and decisions.md (#3336); bench/composition-transfer/driver builds `cargo build --release --locked` at 0.5.26 (local, 30.5 s); #3318 merged 701811de after independent review at 9ef3b907

**The changelog.** 0.5.26 shipped with no CHANGELOG section. None of its commits carried a `Changelog-<Category>:` trailer, so release-plz wrote nothing (#3309's opt-in). The v0.5.26 GitHub Release body was a copy of 0.5.25's notes. CHANGELOG.md now has a curated [0.5.26] section built only from recorded evidence. It covers whole-output first-touch in `decode_parallel` (#3294): Wikidata wall 0.77–0.78 of 0.5.25's at 8–20 threads, at most +3.1 MiB. It covers the four-core lazy plan for the streaming reader (#3312): Wikidata 0.670 wall at 0.49 peak RSS, and 2.42 against 1.62 GB/s in the scaling run. Each entry states its owner-admitted text loss. After merge, Release Notes (`release-notes.yml`, version 0.5.26, sha 1aa84807) replaces the Release body with that section.

**The crossover driver lock.** `bench/composition-transfer/driver/Cargo.lock` still pinned mibz2 0.5.23. The §5a architecture panel's `--locked` build therefore failed at 0.5.25 and 0.5.26. `cargo update -p mibz2` moves only that line, and the driver now builds `--locked`. Both release recipes in `.just/ship.just` now update this lock with the bump, so the failure cannot recur. The ship recipe also gains bench/moonshot's update, which #3309 had added to `release` only.

**#3318's review.** I am not its producer. I took the integration at 9ef3b907, read the diff against master and merged it with current master, which includes #3339's workload-weighted changes to the same file. The merge was clean, and tests/test_performance_tradeoff.py with tests/test_pressure_relief.py gave 157 passed on the merged tree. The cooperative adapter's interval is the same arithmetic as coop_decoder.geo_ci. A grid that fails to verify is INCOMPLETE. Bound kinds are declared rather than inferred, and a guard on a primary corpus fails closed. CI was green apart from a macOS job cancelled before any project step. I merged it as 701811de and released the reservation with finish-review. pressure-convergence-refinement stays at `review` with its later seams.

**Not done here:** the next crossover is the panel's real test.
**Utility:** 2 | 0.5.26's users can now read what changed, and the next release's crossover keeps its architecture panel.
**Incidents:** none
