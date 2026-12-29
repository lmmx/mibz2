claim: decoder-composition--calling-thread-scratch-zeroing
by: claude-code
outcome: done
evidence: research/composition-probes/calling-thread-scratch-zeroing/ (README.md, results/, keep.patch), base 01bde85c

**What was asked:** delete redundant Pass 1 work on routes #3940 leaves out, choosing the route independently and pricing its real wall.
**What I found:** #3994 and #3989 had just answered that, with pooled gains of 0.92 and 0.957. I priced other repeated work on the one-thread route: its scratch is zeroed again after every small block, 170 MB on Wikidata x1. Removing it gives 0.987 there and 0.996 to 1.002 held out: **STOP**. Then I replicated both pooled results on new chunks. #3994's stands: 0.917 [0.907, 0.928] with a consumer that reads the output. #3989's pooled cell had run the streaming decoder, because its simulated machine is given no pool.
**What changed:** the record and one dead-ends row. No `src/`, default or queue change.
**What's next:** #3989 has corrected its in-memory row on its own branch, so no flag is filed. #3994's i9 run could add a cell whose consumer reads the output.
**Caveats:** one shared 4-CPU VM, default build only. The route's effect over three inputs, 1.015 [0.995, 1.035], includes no change; that the wrong route ran is certain.
**Incidents:** none
**Utility:** 3 | confirms the pooled gain an i9 run rests on, and finds a verdict attached to the wrong route.
