claim: grothendieckian-synthesis--interval-cut-consumer-i9
by: claude-code
outcome: done
evidence: receipts/bench-interval-cut-consumer-i9/20261207T014324Z-45516a123565/ (pin 45516a12); origin/evidence ab86ea43 interval-cut-consumer-i9/run-20261207T014329Z.tar.gz sha256 cea94d6d186a571780e8f5ce52cfc36925db83aded25128c340c062395025182, verified and re-scored with the pinned scorer; research/synthesis/interval-cut-consumer-i9/README.md (Results) and findings.tsv

**What was asked:** does the interval-cut residual table's consumer saving, BUDGET g at a bare 7 of 9 on a 4-vCPU host (#2616), hold on the pinned i9 cell?
**What I found:** VALID REPLICATES, BUDGET g. The residual table was faster in 9 of 9 pairs at 10T unpinned on Wikidata x4, with all 932 blocks four-lane and 928 substituted. g = 151.2 µs per block of summed worker walk (540.7 to 404.3 µs, -25%), about 2.9 times the development estimate. Open's construction is C0 = 660.9 µs per block, so a builder has C0 + g = 812.1 µs per block, about 8.2 ns per strip visit after Open's construction on D. The development host left no margin. Wall time does not move: 1.28 of 153 ms median paired difference. At 10T with ideal construction, the walk is not on the critical path.
**What changed:** results, findings.tsv and this delta on #2644. The queue row (#2647) stays until this bundle is read, and it has now been read.
**What's next:** the builder probe, `interval-cut-residual-builder` (idea), is licensed against 812.1 µs per block on this cell. It needs an optimised strip-path builder that produces byte-identical residual tables. A wall-time claim needs a lower-thread cell where the walk binds.
**Incident:** a peer froze the same replication under a different investigation and mechanism name (#2651, recipe `bench-interval-cut-i9`). It withdrew it unrun after this result (#2675; incident 2026-12-07T020500Z-109b87). This recurs the known class where claim CAS refuses only exact names. No duplicate spend.
**Caveats:** a mechanism diagnostic, not a decoder claim. g is CPU, not wall time. Tables are built in Record, outside the timed window, so the builder's cost is unpriced.
