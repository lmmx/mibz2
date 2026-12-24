claim: explore--huffman-round-ceilings
by: claude-code
outcome: done
evidence: docs/journal/2026-12-24-huffman-ceilings-reconciled.md, which pins the head read for each of #3971, #3974, #3976, #3977, #3978, #3983, #3984, #3986, #3988, #3990 and #3991

**What was asked:** consolidate the 24 December Huffman round's findings and measured ceilings, and reconcile the ones that overlap or disagree.
**What I found:** nothing in the round makes a Wikidata decode measurably faster. A selector-run boundary costs about 30 ns on these VMs, 14-19% of Wikidata Huffman time (#3976's control). The fitted prices, 43-59 ns and #3983's 12-24 ns, are not budgets: the same kind of regression gives anything from -102 to +97 ns a run. Recovering most of the 30 ns needs each run's batch count before the run is decoded. The ceilings overlap and must not be added. Priced by the cost map, every boundary free is 1.4-1.9% of `decode_parallel` at ten threads and 4.2% of the streaming reader, where the model's workers bind once Huffman is about 4.4% cheaper.
**What changed:** the journal entry above; the Huffman stage page and its data (boundary price, five levers, first open question); a dated pointer on the 19 December entry. No new timing, no `src/` change, no verdict altered.
**What's next:** #3988 is separately claimable, for an independent safety review and its registered i9 run; no production merge before the physical results. The open evidence-only PRs keep their own dead-ends rows and merge separately.
**Caveats:** VM ratios translated by a model, not i9 measurements. The streaming figure rests on worker prices the planner marks provisional.
**Incidents:** none
**Utility:** 2 | gives the next Huffman proposal one boundary price and one ceiling table by route
