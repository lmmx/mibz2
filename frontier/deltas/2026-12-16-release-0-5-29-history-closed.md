claim: release-0-5-29-history
by: claude-code
outcome: done
evidence: live check of https://lmmx.github.io/mibz2/ after the Documentation site run for dbb9c51d (#3546); #3545; 2026-12-16-release-0-5-29-history-runs.md; #3525, #3532, #3538

**Live site, 16 December.** After #3545 and #3546 deployed, the check on the published History page (fresh and returning profiles, the returning profile holding stale remembered run ids) found one regression that the data checks could not: ordered by recorded date first, the 0.5.29 runs (dated the 16th, recovered after 0.5.30's on the 15th) displaced 0.5.30 as the default in the Release scaling and Whole-output decode_parallel views. #3546 orders runs by the release measured as a version, then by date, in all three views, with a regression test that fails on the old order.

After that deploy, in both profiles: every view defaults to 0.5.30, lists the 0.5.29 and 0.5.30 runs, a stale remembered run falls back to the newest, and each view keeps its own selected run when switching among the three views. No console errors. The in-memory 0.5.29 record is shown (dated 15 December, retained unchanged).

This also settles the published-site check that `release-0-5-30-history` still carried; its crossover disposition is in 2026-12-15-release-0-5-30-crossover.md and its four runs were recorded in #3522. Both History claims are closed.

**Downstream.** `lmmx/wikidata-pq` still pins mibz2 0.5.7 in `reshape/Cargo.toml`. Its #239 (0.5.28) and #238 (0.5.14) are open and merge under that repository's own bench rules, which #239 names as the authority. No third bump was opened for 0.5.29 or 0.5.30: it would queue behind the same benchmark and be superseded by the next release's. The exact remaining step is the §6.2 bump to the latest published release (0.5.31 once published, superseding #239) and that repository's bench.
**Incidents:** none filed.
