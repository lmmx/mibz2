claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/release-scaling/2026-12-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.41

# The Competitor comparison page leads with the i9

The page now opens with physical i9 results: a scaling chart in absolute GB/s, a matrix of mibz2 against the fastest other decoder, and ranked bars for any worker count. CI's comparison of all ten decoders moves to the CI evidence page. `docs/scripts/bench_competitors.py` draws one release at a time, and never joins another release, CPU, corpus file or output contract.

**What the i9 had already measured is narrow.** Only the lbzip2 program has been timed beside mibz2 there: Wikidata, streaming, at 1, 2, 4, 8, 10, 12, 16 and 20 threads. The 1, 2 and 4-thread comparison of all ten decoders was always CI's. Everything else shows as not run.

**The recipe for the missing cells is ready:** `bench/competitors.py`, six `bench-competitors-…` recipes of about an hour each, at every count from 1 to 20. Trials on a cloud VM at up to 3 workers completed, with every decoder's bytes equal; their times are not evidence. Counts above 3 and the reuse of 0.5.42's lbzip2 cells have run only as tests.

**Next:** a queue row per recipe for 0.5.42 once it is tagged, behind the release and StreamPool rows.

incidents: none
