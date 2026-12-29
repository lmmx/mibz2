claim: decoder-composition--fixed-trip-group-lookups
by: claude-code
outcome: done
evidence: research/composition-probes/fixed-trip-group-lookups/README.md, CONTRACT.md and results/ there

**What was asked:** take one, preferring a new way to execute the selector schedule with fewer operations at run boundaries (#3723).
**What I found:** STOP. Decoding every group in 25 lookups of exactly two symbols removes the count, the tail and the run-end branch without adding a table, but 2.98 pairs a group do not fit the 10-bit root and each costs about 23 ns. Best held-out Wikidata result 1.033 default and 1.037 JCC-32B of production, against a bar of 0.970.
**What changed:** a new probe directory and one dead-ends row. No production code.
**What's next:** nothing on this mechanism. The 43-59 ns per-run price should not be used as a budget: on blocks over 200 groups the same regression gives 20-24 ns, and 12-21 ns with exact lookups in it. All of it would be about 0.7-1.3% of a decode. explore--selector-boundary-price holds the causal measurement.
**Caveats:** one noisy Xeon VM, no hardware counters, no i9 run. The run price here is a regression.
**Sensed:** step 1's price rule passed on a charitable 22-cycle overflow; the real one is about three times that.
**Incidents:** none
**Utility:** 1 | closes one schedule and corrects the budget its siblings are priced against
