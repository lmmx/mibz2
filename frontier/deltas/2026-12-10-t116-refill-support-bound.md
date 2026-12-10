claim: grothendieckian-synthesis--t116-refill-support-bound
by: codex
outcome: partial
evidence: research/synthesis/t116-refill-support-bound/{README.md,check.py,results.json}; base 6a77f0a8; freeze 4d318eb6

**What was asked:** An independently checkable no-copy T116 refill bound with compulsory traffic and dependent-chain cost kept separate.
**What I found:** Weighted line-support certificates add refill floors without double counting; two disjoint five-line paths need two refills versus the old maximum's one, tight over all 184,756 merges. Fixed-layout dictionary traffic raises a synthetic K=2 total from 48 to 56 fills while edge-family refills stay 14.
**Integration:** PR #3006; mathematical contribution complete, integration handed off while exact-head CI is pending. Next action: run head-sha and checks on the PR head, merge only on applicable green gates, then verify merged head.
**What changed:** Exact rational certificate verifier, proof, exhaustive eviction-DP checks and a complete synthetic traffic ledger. CERTIFIED-REFILL-BOUND; runtime UNSEPARATED.
**What's next:** Apply supplied support certificates to the existing ordered no-copy replay; acquiring that trace is paid hindsight work, never a scheduling policy.
**Caveats:** Synthetic paging witness, not Wikidata gain, faithful M2 control flow, hardware timing or a proven latency crossover. No production, active-copy or hardware-queue changes.
**Incidents:** none.
**Utility:** 2 | strengthens a reusable traffic floor and catches invalid addition of overlapping refill bounds.
