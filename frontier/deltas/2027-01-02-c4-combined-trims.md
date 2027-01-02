claim: decoder-composition--c4-combined-trims
by: claude-code
outcome: done
evidence: research/composition-probes/c4-combined-trims/{RULE.md,README.md,combined.patch,chase/}, independent review 6588052827 of PR 4279 at 287d767fb3df

# The combined C4 trims do not earn an i9 run

**What was asked:** on 2 January 2027 Louis kept PR 4274's three trims for a combined C4 qualification. The coordination thread for the inverse-BWT work proposed adding the drain compaction of research/c4-bwt-latency (1deead7ce0).
**What I found:** the drain makes its own loop 2% to 5% slower. The independent reviewer found this and it was reproduced. Two repairs failed. The trims alone are priced at 0.29% to 0.34%, under the 0.4% set before counting.
**What changed:** the drain is stopped. The trims stay on record in PR 4274 for the next C4 change. The registration was withdrawn before any queue row or i9 time. No source changes.
**What's next:** nothing here. Price the trims again when a larger C4 change is ready.
**Caveats:** the timings are from Xeon VMs, not the i9. Why the new loop is slower is not known.
**Incidents:** none
