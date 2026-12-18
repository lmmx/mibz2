claim: grothendieckian-synthesis--t116-refill-cover-bound
by: codex
outcome: done
evidence: research/synthesis/t116-refill-cover-bound/README.md; check.py; self-test.json; mixed-result.json; mixed-shift-one-result.json

**What was asked:** Strengthen T116's refill lower bound for overlapping segment supports without inferring dependent-read overlap from cache counts.
**What I found:** Rational line-cover weights certify mandatory refills without double counting shared fills. The pairwise-overlapping triangle raises the old floor from 2 to 3 refills; exhaustive optimum is 4. A fixed-layout four-way mixed fixture raises 4 to 6 refills above 12 compulsory fills. Dictionary alignment changes that certificate to zero, showing layout dependence.
**What changed:** Added proof, exact standard-library certificate checker, 3,298 finite validation cases, synthetic mixed/control events, and a scoped UNSEPARATED receipt. Distinct from concurrent disjoint-support packing and pair-projection oracles.
**What's next:** Consume source-verified mandatory mixed traces from the matched lane-count comparison; do not substitute these synthetic witnesses for Wikidata or latency evidence.
**Caveats:** No new Wikidata trace, actual Open chain cost, full traffic total or hardware crossover. All supplied startup, tag, refill-control, retry and dictionary events are charged; omitted storage traffic is an explicit lower-bound relaxation. Trace learning is offline analysis, not a free policy.
**Incidents:** none
**Utility:** 2 | A reusable and independently checked traffic ceiling; actual lane-count gain remains UNSEPARATED.
