claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/competitors/2026-12-31-whole-wikidata-0.5.42

# 0.5.42 beside nine decoders on the i9: whole output, Wikidata, 1 to 20 workers

The first of six runs. mibz2 clearly leads at every worker count: 0.52 GB/s at 1 worker, 4.57 at 10, 7.0 to 7.1 from 11 to 20. The fastest other decoder never passes 0.64 GB/s (pbz2 at 6 workers), and pbz2 falls to 0.39 by 20.

**The step from 10 to 11 workers is placement, not scaling.** Up to 10 workers the recipe holds a decoder to one CPU a core. `decode_parallel`'s direct route needs whole cores (`whole_output_workers`), so it starts only where the recipe stops confining it. `bench-release-decode-parallel` has the same step at 0.5.42: 4.51 GB/s at 10, 6.86 at 12. The page says so.

**Not known:** the competitors' whole-output rates at 10 workers unpinned. Only mibz2 is known to change route there.

**Next:** five more runs, about an hour each.

incidents: none
