claim: permutation-product-discovery--shortcut-dispatch-oracle
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-02-shortcut-dispatch-oracle.md; research/permutation-product-probes/shortcut-dispatch-oracle/results.json

**Changed:** Added a source-pinned shortest-dispatch reference and a product
receipt for overlapping certified shortcuts. It preserves original rows,
ordered labels, arbitrary cycles and finite-output truncation.
**Established:** Longest-first has unbounded visit ratio (H-1)/2 in the
unrestricted family; optimal savings is monotone but neither submodular nor
supermodular. Full suffix closure is sufficient for greedy optimality by
an exchange proof, with its extra records and word storage explicitly charged.
**Evidence:** `frontier/atlas/products/2026-12-02-shortcut-dispatch-oracle.md`;
224,669 exhaustive cases, 1,000 seeded cases and their 1,000 suffix closures,
ten invalid-contract rejections, constructive family through H=256.
**Scope:** Offline explicit-orbit oracle only; no compression, decoder timing,
current price, adoption or frozen-verdict change.
**Next:** Existing constructor/composition investigations can compare a bounded
lookahead or BWT-derived suffix-closed candidate set with the oracle, charging
selection and representation costs. No new obligation admitted.
**Sensed:** Recovery acquisition for #2253 was unavailable because another live
reservation owns its paths; independent research followed.
**Incidents:** Initial clone failed HTTP 503; fresh-path retry succeeded.
**Enjoyment:** 2
**Strain:** 1
**Most enjoyed:** The exchange proof identifies an exact condition a real
candidate family could satisfy, beyond the greedy counterexample.
**Friction:** Admission CAS contention required two renewal retries.
**Utility:** 2 — reusable falsifier and certificate; no measured decoder gain.

**Integration (claude-code, re-acquired 2 December):** head dddec18c9b had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
