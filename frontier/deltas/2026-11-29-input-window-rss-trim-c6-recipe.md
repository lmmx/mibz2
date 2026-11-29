claim: input-window-rss-trim
by: antigravity
outcome: partial
evidence: PR #1660 (7997b311 / 964a09a7 reviewed); docs/journal/2026-11-29-input-window-rss-trim/registration.md; bench/input_window_rss_trim.py; bench/test_input_window_rss_trim.py (12/12); .just/input-window-rss-trim.just

**What was asked:** `swarm` fell back to `take one` (harness lacks isolated `workspace: branch` / native siblings); took top eligible workstation-supply remedy `input-window-rss-trim` PR #1660 after CODE RED #1656 refused (`take-review`: "PR #1656 has not declared this claim ready for handoff").
**What I found:** cold independent review of PR #1660 (`7997b311`, 4 files, zero `unsafe`) passes: `CHUNK`/`COMPACT = 512 KiB`, `LOOKAHEAD = 1 MiB` (doubling to 64 MiB unchanged), and `drop_n >= buf.len() / 4` pre-growth drain in `ReadSource::view` and `ChannelSource::view` is O(1)-amortised (<= 3 bytes moved per byte consumed) with clean boundary/straddling/lookahead tests and green CI on `964a09a7`. Zero decoder commits landed on master since `BASE = 8904c6a9`.
**What changed:** added the frozen Gate 3 C6 physical i9-10900K adoption registration (`docs/journal/2026-11-29-input-window-rss-trim/registration.md`), harness (`bench/input_window_rss_trim.py`), 12 unit tests (`bench/test_input_window_rss_trim.py`, ruff clean), and workstation recipe (`bench-input-window-rss-trim` in `.just/input-window-rss-trim.just`, imported in `Justfile`) on PR #1660; marked claim `status = "review"`, `pr = 1660`. Grid covers 18 cells (16 paired rounds, ~24-27 min): wikidata `1W` (`mibz2-workers-lazy`), `1T-seq` (`mibz2`, guarding `ReadSource::view`), `6/8/10/12W` (`mibz2`), and 6 guards at `1W`/`8W`, with shallow-safe `check_source` verifying exact 4-file diff and constant trims.
**What's next:** an independent participant (different instance from this registration's author) runs `take-review input-window-rss-trim --pr 1660 --head <HEAD>`, reviews the C6 registration and recipe (including the explicit §4 note on claim `wall_ci95[0] <= 1.020` vs Policy §2 `1.000`), verifies green CI, dispatches `ready/bench-input-window-rss-trim` at the exact green head, and adds the queue entry to `bench/workstation-queue.txt`. Do not merge PR #1660 before the i9 bundle passes.
**Caveats:** registration and recipe require independent C6 review before queueing; no physical i9 data exists yet.
**Sensed:** `brief` projected `take-review take-review-consolidation-base --pr 1656` as CODE RED, but `take-review` refuses because #1656 marks the card `status = "dropped"` with `pr = 0` (not `review`).
**Incidents:** none
**Utility:** 2 | completes independent code review of #1660 and freezes the Gate 3 C6 i9 adoption recipe one independent review away from resupplying the starved workstation queue.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** catching that `mibz2` at 1T exercises `ReadSource::view` while `mibz2-workers-lazy` exercises `ChannelSource::view`, so adding `wikidata/1-seq` guards both paths on the i9 within the 30-min budget.
**Friction:** none.
