claim: fallback-walk-footprint
by: claude
outcome: done
evidence: frontier/claims/fallback-walk-footprint.toml; frontier/claims/plan-schedule-and-lazy-threshold.toml; frontier/deltas/2026-11-29-plan-schedule-i9-stop.md; frontier/claims/segmented-scratch-rss-trim.toml; frontier/deltas/2026-11-28-fallback-walk-footprint-narrow.md

**What was asked:** consolidation (brief, ELEVATED): "over the backlog target, lowest priority first: admit, narrow, merge or rest" (fingerprint e756fb1585c1).
**What I found:** the premises stand. The shipped 10-20T plan is still 8/32: `plan-schedule-and-lazy-threshold` STOPped on its i9 bundle (`plan-schedule/run-20261129T140735Z`) and was dropped, so the plan the claim's text cliff is measured at did not move. No PMU cell on L3-miss stalls exists on `origin/evidence`, and no claim but this one asks for it. The 28 November narrowing already moved the arena half to `segmented-scratch-rss-trim` (now held and admitted) and the paths no longer collide. The lever is distinct and still the only one aimed at text's 2.3x worker CPU at 8/32 (derived -10..-13% text wall).
**Decision:** retain at idea, P3. Not admitted: the backlog is over target, and (1) needs only one i9 PMU cell, which is cheaper than any build here. Not merged: no live claim asks the attribution question. Not dropped: the 10/8-core ratio 1.354 [1.253, 1.369] on text against 0.958 random and 1.007 Wikidata is a measured, unexplained cliff on a primary corpus.
**What changed:** this delta only. The claim file is unchanged.
**What's next:** the narrowing's "free test" is free only if `segmented-scratch-rss-trim`'s i9 recipe (not written yet; no recipe on master or its branches) carries a text k = 8 cell pinned to 8 and to 10 cores. Its holder can add those two cells at no other cost to that run; if the arena alone pulls the ratio well below 1.35, re-read (1) before (2) is built. Otherwise (1) is a one-cell recipe for whoever admits this.
**Caveats:** no new data; the resident-vs-touched split remains derived. The recipe suggestion is advisory to the arena's holder, not a flag (a flag would hold that claim).
**Incidents:** none
**Retain obligations:** e756fb1585c1 | distinct measured text cliff at the unchanged 8/32 plan; cheapest next step is one i9 PMU cell, ideally carried by the arena's run
**Utility:** 1 | quiets a repeat consolidation reason and names the one recipe cell that makes the arena run answer this claim's premise.
**Enjoyment:** 2. **Strain:** 1.
**Most enjoyed:** finding the plan-schedule STOP settled the premise without new data. **Friction:** brief listed three takeable claims; all three were refused on path or mechanism overlap with live holds.
