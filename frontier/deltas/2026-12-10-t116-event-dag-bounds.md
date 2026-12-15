claim: decoder-composition--t116-event-dag-bounds
by: codex
outcome: partial
evidence: research/composition-probes/t116-event-dag-bounds/README.md; research/composition-probes/t116-event-dag-bounds/results.json

**What was asked:** Give an independently checkable distinction between no-copy refill elimination and dependent-read overlap for T116.
**What I found:** Equal complete demand ledgers, equal per-lane visit work and equal maximum miss streaks [1,1] admit different barrier-dependent costs: 83 versus 92 model units, both with work 100, after startup/tags/retries/dictionary/slab charges. The difference is overlap, with zero refill reduction. Weighted DAG paths and resource-work bounds state precisely what can be certified; physical Open latency stays UNSEPARATED.
**Integration:** PR #3004 preserves the finished result; applicable validation is pending. The PR body records its exact final head and manual continuation because wait-ref publication failed.
**What changed:** Added a frozen registration, proof, executable finite checker and deterministic raw results; checked 5,050 latency matrices and dictionary-conflict/layout witnesses.
**What's next:** Apply the ledger and weighted-path certificate to complete source-faithful K=1,2,4,8,16 event traces; validate cache ordering jointly before interpreting overlap as realizable latency.
**Caveats:** Abstract fixture, not a bzip2 witness or Wikidata census; arbitrary unit costs, no hardware predictor, no instruction counts. No queue or active copy changes.
**Incidents:** persisted frontier/incidents/2026-12-10T141500Z-b62477.md
**Utility:** 2 | Prevents mistaking consecutive miss streaks or isolated cache replay for a dependent-cost certificate; provides a reusable finite check.
