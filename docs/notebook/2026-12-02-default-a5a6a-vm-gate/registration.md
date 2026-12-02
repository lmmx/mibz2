Registered 2026-12-02T16:08:43Z, before run 2's data.
Run 1 (done, 11 rounds, 7 corpora, base build only, 4 arms) is the guard sweep.
Run 2: wikidata.bz2 only; arms mibz2-workers-lazy base/cand on the default build and base/cand on the JCC-32B build; threads 1 and 4 (4 vCPU VM: 4 workers stand in for the 8W clause, which this machine cannot run); 20 rounds; settle 1 s.
Clause-3 verdict: pool every wikidata mibz2-workers-lazy pair from runs 1 and 2 per build and thread count; CPU geometric-mean ratio, 95% bootstrap CI (4000 resamples, seed 1). PASS needs upper <= 0.960 for t=1 and t=4 on both builds, and RSS GM <= 1.020. Guards from run 1: ci_lo <= 1.020 on all six guard corpora.
Exploratory (no verdict): V2 records_injective vs base and V1, wikidata, lazy t=1,4, base+JCC, 15 rounds, registered 2026-12-02T16:15:28Z
