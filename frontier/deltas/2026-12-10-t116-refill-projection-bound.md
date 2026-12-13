claim: grothendieckian-synthesis--t116-refill-projection-bound
by: codex
outcome: done
evidence: research/synthesis/t116-refill-projection-bound/README.md; check.py; results.json

**What was asked:** Independently bound T116 no-copy refill savings without confusing them with dependent-read overlap.
**What I found:** An exact two-stream paging relaxation strengthens the prior single-stream maximum: a fixed-layout mixed witness raises the fill floor from 13 to 14 against 24 observed fills (12 compulsory). A weighted form proves dictionary pressure can force an edge refill: edge floor 4 without dictionary, 5 with it. Summing per-stream refill minima is invalid (explicit shared-refill witness).
**What changed:** Proof, executable reference, 4,800 independent unweighted and 1,350 weighted optimum checks; bound checked against 20,833 LRU replays. Full observed witness ledger charges startup, tags, retries and dictionary accesses.
**What's next:** Apply bounded projections to a complete mixed no-copy replay; use this as a refill-saving ceiling beside an independently paid dependence model.
**Caveats:** Abstract trace witnesses, no BWT/Wikidata corpus result, no measured latency or policy. Interior trace acquisition and exponential diagnostic solve are additional work. Physical lane crossover remains UNSEPARATED. No hardware queue or active copy changes.
**Incidents:** none
**Utility:** 2 | reusable stronger refill certificate and weighted edge attribution; empirical tightness remains unknown.
