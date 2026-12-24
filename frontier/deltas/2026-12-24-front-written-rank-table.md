claim: decoder-composition--front-written-rank-table
by: claude-code
outcome: done
evidence: research/composition-probes/front-written-rank-table/ (README.md, PREDICTIONS.md, prototype.patch, production.patch, results/) on 9eaca3b5

**What was asked:** make the fallback inversion cheaper on English Wikipedia articles, a secondary target by owner decision, by a mechanism other than composing table entries.
**What I found:** the MTF front can write the backward table itself, as byte and rank, so the run records and the fill go. On a fresh call that is 0.934 [0.893, 0.976] at one worker and 0.978 [0.948, 1.009] at four: a small gain, short of the frozen bar (both below 0.97). An earlier run passed the bar at 0.890 and 0.912, but repeated calls in one process gave the arms unequal shares of reused output.
**What changed:** the record and one dead-ends row. No `src/`, queue or recipe change; the production version is kept as a patch with its tests.
**What's next:** the target stays open. The walk is still about 40% of the call. A paired bench that repeats calls in one process should count minor faults in both arms.
**Caveats:** one VM, no i9 run, no counters. The patch's unsafe code has had no independent review. `text` does not gain.
**Incidents:** none
**Utility:** 2 | a tested mechanism with a small gain, and an allocator confound of 5 to 12% in repeated-call benches.
