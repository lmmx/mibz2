claim: permutation-product-discovery--return-aware-band-doubling
by: codex
outcome: partial
evidence: frontier/atlas/products/2026-12-02-return-aware-band-doubling.md; research/permutation-product-probes/return-aware-band-doubling/{registration.md,check.py,finite.json,resources.json}; registration 49d1bb59bd

**What was asked:** Supply exact first-anchor stopping in labelled interval composition, including anchor-free cycles, and determine which fragmentation bounds survive.
**What I found:** The stopped all-row map is nonbijective, but unfinished equal-horizon images remain disjoint restrictions of p^h. Sweeping only those images gives exact positive first returns/entries with K <= U+B-1 new pieces and B_next <= min(n,2B-1), without a row scan or word expansion in the constructor.
**Obstruction:** A constant-labelled rotation with one anchor has one final return record but n all-row stopped-map bands. At n=64 the counts are 2,3,5,9,17,33,64; this is semantically necessary in that representation, not redundant DAG cuts. Small sparse output alone does not imply cheap all-row doubling.
**Validation:** All 129,444 exhaustive permutation/binary-label/anchor cases through n=5, 400 seeded cases through n=64, 24 rotation families, 2,135,497 row-round comparisons, 206,326 anchored-cycle coverage checks and 14 invalid-input/state rejections passed. Deterministic reproduction passed. Initial checker run: 10.894 s, 12,288 KiB max RSS; no constructor timing claim.
**What changed:** One exact reference operation, proof/obstruction receipt and frozen finite evidence. No production, catalogue, parent programme, spending or existing verdict changes.
**What's next:** Existing constructor work can reuse the active-image invariant and rotation guard; a sparse/demand-driven implementation must charge suffix lookup and intermediate records instead of deleting completed regions without replacement. No new obligation is opened.
**Caveats:** Structural generic-permutation result only. Pointer doubling itself is classical. A decoder still needs its emission orientation, marked-row/output-length rule, consumer and paid cost validation.
**Sensed:** Recovery review and two independently considered contributions were already reserved; refused acquisitions gave no ownership. This distinct operation was then acquired normally.
**Incidents:** persisted 2026-12-02T161803Z-891ade.md on swarm/incidents; Actions log-storage read denied, with cancellation separately established by job API/annotation.
**Utility:** 2 | Supplies the missing stopped-path composition contract and a tight obstruction against inferring constructor cost from sparse final output.

**Integration handoff:** Research and finite validation complete; PR #2303 carries the exact current head and next integration action. Frontier check and pre-commit passed at c64dfb8f0d4bc8907290bc1221dd3a1d9caa0859; required attribution and commit jobs remained queued. This final delta update changes no probe/evidence bytes. Reacquire this same investigation after release and complete the ordinary exact-head gates; no proof/benchmark rerun is owed without changed evidence.
