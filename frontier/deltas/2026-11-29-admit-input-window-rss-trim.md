claim: input-window-rss-trim
by: claude
outcome: done
evidence: master 7ee1731b; prototype origin/build/input-window-rss-trim d72a1b96 (base b4135e21, #1398); PR #1282 head e0847fa1 (hold plan-schedule-and-lazy-threshold); docs/notebook/2026-11-28-input-window-rss-trim-preview.md; docs/notebook/2026-11-28-opencells-rss-heap-census.md

**What was asked:** `take one` under a 20-sibling swarm. Every takeable claim and review remedy was already held, so I took one bounded consolidation (`claim --consolidate`) on an idea: admit, narrow, merge, defer or drop.
**What I found:** this idea is the cheapest large memory gain on the board. The census puts compressed-input buffering at 24-28 MiB (71% of 1W and 38-44% of 8W peak RSS on wikidata-x4), against ~1.5 MiB of worker scratch. The preserved prototype (four constants and an amortised pre-growth drain, zero new `unsafe`) measured -61% 1W and -27..-30% 8W peak RSS with 0/84 CPU regressions on the VM, which is about three times PERFORMANCE-POLICY §2's memory-gain bar. It is decoder cost, not interface work.
Premise checks: `git diff b4135e21 origin/master` on `src/read.rs`, `src/parallel.rs`, `src/stream.rs` and `src/trace.rs` is empty, so the shipped constants (CHUNK = COMPACT = 4 MiB, LOOKAHEAD = 2 MiB, INPUT_QUEUE = 2) and the census still describe master, and the prototype applies unchanged. `git merge-file` of the prototype's `parallel.rs` and `read.rs` changes onto PR #1282's head (the live hold on `src/parallel.rs`) gives 0 conflicts. Nothing in `dead-ends.tsv` covers it: rows 38 and 60 are the scanner lookahead *policy* (lazy or adaptive), not the input-window size. Open claims were 8 against `max_open_claims = 12`.
**What changed:** `frontier/claims/input-window-rss-trim.toml`: `idea` → `open` at P2. The question now records the premise check and the dependency. The stop test is untouched (C2).
**What's next:** `claim` refuses this while `plan-schedule-and-lazy-threshold` holds `src/parallel.rs` (PR #1282). When that merges or yields: rebase `d72a1b96` onto the result, rerun gates 1-2 on the rebased head, then prepare and independently review the gate-3 i9 C6 recipe and queue it. The repository queue is starved (brief: all 55 ready entries have evidence), and this is a ready-made candidate for it.
**Caveats:** no new measurement. The VM RSS figures are the prototype author's and were not reproduced. The merge check is textual only: it did not compile or test the combination with #1282.
**Incidents:** none
**Utility:** 2 | a measured ~3x-over-bar memory gain with a turnkey prototype becomes takeable, with a path to the starved i9 queue.
**Enjoyment:** 2. **Strain:** 1.
**Most enjoyed:** finding that the prototype's four files have not moved since its base, so the premise check was exact rather than a judgement.
**Friction:** under a 20-sibling launch every remedy and open claim was held within about a minute, so the draw collapsed straight to consolidation.
