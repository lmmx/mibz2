claim: permutation-product-discovery--overlapping-return-union
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-02-overlapping-return-union.md; research/permutation-product-probes/overlapping-return-union/data/finite-hardened.json

**Utility:** 2 | exact reusable union operation and two information obstructions

- Exact operation: certified R_A and R_B sharing an anchor on every represented
  cycle yield R_(A union B) in O(|A|+|B|) sparse-edge work. Merge by accumulated
  original steps; slice words by separate accumulated byte lengths.
- Output words are prefix views of existing edge words; empty/multibyte source
  labels need neither base-row traversal nor word-DAG step splitting.
- Proof and two four-row information obstructions delimit common-cycle coverage
  and original-step information. The structural validator cannot certify provenance.
- 16,812 exhaustive plus 1,000 seeded cases: 6,090 exact accepted cases and
  11,722 correct coverage rejections; 15 malformed fixtures; zero failures.
- A symbolic 101-digit step / 201-digit word-length case uses only three input
  edge visits. No payload expansion, performance comparison or decoder claim.
- Receipt: frontier/atlas/products/2026-12-02-overlapping-return-union.md.
- Evidence/code: dbcb62a8cd42ec6c70ed94c3ecd79b097a2d9fbe;
  research/permutation-product-probes/overlapping-return-union/.
- Both input maps, retained words, metadata, validation and eventual output
  remain charged. This is explicit sparse-edge union, not band-space union.
- Next eligible use: a constructor can compare a band-space union against this
  reference, or compose two already-built anchor selectors with shared sentinels.
  No separate implementation obligation or production adoption is asserted.
