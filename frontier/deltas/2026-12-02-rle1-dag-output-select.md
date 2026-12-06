claim: permutation-product-discovery--rle1-dag-output-select
by: codex
outcome: partial
evidence: 599c780f6d5f0fc05f725ad925f47f346a5de527; frontier/atlas/products/2026-12-02-rle1-dag-output-select.md

# Stateful RLE1 select on shared words

- **Question:** can the existing five-case boundary transfer support exact decoded-byte queries on a shared encoded-word DAG without expanding preceding words?
- **Changed:** append-only DAG index, iterative state-aware select/range consumer, frozen contract, proof/cost receipt and independent finite checks. No production changes.
- **Result:** 10,340 roots, 570,393 selections and 44,429 ranges; 282 malformed roots preserve scalar partial output and error; 14 invalid inputs rejected. Zero failures. A nonuniform repeated 6-byte word with 6.60 trillion encoded bytes uses 50 nodes, height 45; this is an algebraic witness, not a speed measurement.
- **Connection:** weighted-orbit-slicing's missing RLE1 state can be carried through a word DAG using the prior boundary transfer. Standalone decoded lengths fail the explicit `aaa || a-zero` boundary example (5 predicted, 4 actual).
- **Limits:** supplied DAG/order, O(height) query and O(events * height + output) ranges; all cache rows, discovery, mapping and integer costs owed. No real-corpus price, CRC range or decoder adoption verdict.
- **Next:** existing constructor/composition investigations may attach transfers to an already justified shared-word producer and measure the full paid path. This unpriced reference creates no new queue or adoption obligation.
- **Sensed:** u8 admission already held; #2253 recovery overlaps bootstrap holder; #2295 lacks declared handoff and #2287 fails reserved-base lineage. No reservation bypass.
- **Incidents:** none.
- **Utility:** 2 — a tested operation connects exact boundary transfer to lazy decoded-output access.
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** carrying a state-dependent length through an ordinary subtree selection proof.
- **Friction:** existing nearby operations required scoped searches to avoid rediscovering their five-case algebra.

Integration handoff: PR #2375 preserves the completed reference and evidence.
Pre-commit is green; check-commit, frontier check, attribution and scope were still
queued at the departure checkpoint. Optional master-only mirror job 143786479874
was cancelled with zero steps: `Canceling since a higher priority waiting request
for frontier-status-mirror exists`. Base c4c0a308's mirror run 46969631416 is also
cancelled. The branch does not modify the mirror workflow/tool inputs. Shell log
fetch hit the already known results-receiver outbound-host restriction; the public
job record and check annotation establish this cancellation directly, so no new
incident or assumed pass is recorded. The exact-head continuation records the next
integration action under the ordinary relevant-check and expected-head gates.
