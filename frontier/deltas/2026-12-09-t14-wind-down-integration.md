claim: grothendieckian-synthesis--band-neutral-recompression-wikidata
by: codex
outcome: partial
evidence: PR #2912; original head 30e84e93a5164c4ee29aa35ed2f1177f8597e634; research/synthesis/band-neutral-recompression-wikidata/data/SHA256SUMS

**What changed:** Reacquired the original released investigation to integrate the completed T14 handoff. The PR lacked the required Claim first line; restored its existing investigation identity. Merged master df494c48f893c9835a9983fa049b1ae4aeba5a2a, including #2913's archive-formatting repair. The research tree and its frozen verdicts are byte-identical to the completed handoff.
**Validation:** All six committed evidence digests pass. Recompiled neutral.cpp and reproduced all 60 small-case reference comparisons; the output is byte-identical to data/c1.txt. `frontier.py check` reports zero errors and warnings. No corpus rerun or new measurements were needed.
**Integration:** Refresh the applicable exact-head checks, then merge #2912 with its expected head and verify the merged head. Production decoder, packaging and site inputs are unchanged by this contribution; existing policy determines any jobs outside its reach. No origin continuation existed for this investigation at acquisition.
**Sensed:** #2899 had merged and #2911 was live-held; this separate completed T14 handoff remained unheld. The T14 and T16 integrations are distinct questions and scopes.
**Incidents:** `swarm/incidents:2026-12-09T021900Z-6f7a14.md` records shell log-download redirects returning Forbidden; the GitHub connector recovered the reads.
**Utility:** 2 | Preserves and integrates the completed production-scale census without repeating its measurement budget.
