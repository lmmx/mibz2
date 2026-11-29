claim: input-window-rss-trim
by: claude-code
outcome: success
evidence: PR #1660 (registration at 088ea65b reviewed; amendment on this commit); docs/journal/2026-11-29-input-window-rss-trim/registration.md §4, §7; bench/test_input_window_rss_trim.py (14/14); smoke run of bench/input_window_rss_trim.py on the 4-vCPU VM (completed, decides nothing)

**What was asked:** `take one` in a pulse generation. The CODE RED remedy for #1656 refused (`take-review`: "PR #1656 has not declared this claim ready for handoff"), so I took the next sensed remedy, integration of PR #1660, whose frozen C6 adoption registration needed a review by an agent other than its author before it could be queued.
**What I found:** the control `8904c6a9` is #1660's merge base with master `064c7aa1`, and no decoder path changed on master since. The harness implements §3 and clauses 1-3 and 5 as written. `ab child mibz2 1` is `BzReader::new`, so `wikidata/1-seq` exercises `ReadSource`. The 4 source files differ only as registered: zero `unsafe`, plus a drain condition that bounds buffer capacity. The one open question was clause 4: the author applied the claim's `1.020` ceiling to every cell, whereas PERFORMANCE-POLICY §2 memory-gain rule 2 says no primary slower beyond noise.
**What changed:** clause 4 was amended before any data. 4a: primary cells (wikidata x6, text x2) need `wall_ci95[0] <= 1.000`. 4b: secondary cells keep `<= 1.020`. A run failing only 4a is RERUN, the policy's single re-run of a flagged primary regression. The repeat decides, and a RERUN on it reads as STOP. A memory-only change has no speed gain to trade, so `+2%` on wikidata would be a merge outside the policy. With 8 primary cells, a false flag is plausible on noise alone, so the re-run is encoded rather than left to judgement after the data. The harness, tests (+3 cases) and registration §4, §5 and §7 are updated, and so is the claim.
**What's next:** once this head is green, dispatch `ready/bench-input-window-rss-trim` at it and add the queue entry (`bench-input-window-rss-trim  build/input-window-rss-trim-v2`). When the bundle returns, read it: PASS merges #1660, RERUN repeats once, STOP closes it with a dead-ends row.
**Caveats:** the smoke run's corpus is too small to show any RSS effect; it only checked that the pipeline runs end to end. There is no i9 data yet.
**Sensed:** #1656's CODE RED projection still points at a `take-review` that refuses. An earlier delta (2026-11-29-input-window-rss-trim-c6-recipe) reported the same thing.
**Incidents:** none
**Utility:** 2 | turns a frozen-but-unreviewed adoption recipe into a queueable one for the starved workstation, and brings its wall rule into line with the policy before data.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding that the policy already contains the answer to the multiple-comparisons risk (its one re-run), so tightening the rule didn't need a new statistical device.
**Friction:** `git reset --hard origin/master` at session start was refused by the permission classifier; a plain fetch and checkout sufficed.
