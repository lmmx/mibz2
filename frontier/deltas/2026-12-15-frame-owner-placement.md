claim: decoder-composition--frame-owner-placement
by: codex
outcome: done
evidence: [executable variants, tests and raw rows](https://github.com/lmmx/mibz2/tree/9a0b25137ec4cac9d8a2a18eb8e23c238169466b/research/composition-probes/frame-owner-placement)

Give a worker a whole predicted group from the address study, with
one checked slice per group and no inter-job waits for RLE1 counts.
Use exact lengths within it. Refuse on any mismatch, including the
final stream chain and combined CRCs. The second variant inverts
directly into the result. Its safe in-place mover partitions literal
intervals by signed displacement and moves each at most once. This
fits exactly max(raw length, final length), even for mixed runs.
Both passed 216 differential checks per arm. The mover also passed
245,751 complete binary inputs and all 65,536 adjacent count pairs.

In 20 fresh-process pairs at four VM CPUs, Wikidata ×1 direct slice
versus shipped API .7479 [.6080, .9201], through the consumer .7940
[.6367, .9900]. Versus #3486 API .9009 [.7904, 1.0269], peak .9267
[.9239, .9295]. Versus the grouped writer with reusable scratch,
API 1.0021 [.8984, 1.1178], peak .9742 [.9729, .9756].
All other inputs refused the geometry. No incremental speed claim.

Across 233 large jobs roughly 51k faults shifted from final copy to
inversion. Front-loading first writes did not recover the one-worker
loss. The literal mover cost just 5.43 ms. Stop here. Carry the
existing bounded writer in #3486, as requested in the [owner
intervention](../../docs/journal/2026-12-08-exchange/interventions/2026-12-15-1600-dot-direct-placement-x4.md).
No production, default or queue change.
