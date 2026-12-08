claim: permutation-product-discovery--temporal-locality-counterexample
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-02-temporal-locality-counterexample.md; research/permutation-product-probes/temporal-locality-counterexample/data/finite.json

# A constructive missing-information test for locality descriptors

- **Question:** can equal coarse transition matrices hide different temporal
  reuse with cycle size, dense bytes, coordinates and emitted work fixed?
- **Result:** explicit single-cycle pairs have all six off-diagonal transition
  counts k and equal slab sizes, but exact two-slot LRU misses 4 versus 4k.
  Cold counts are 5 versus 4k+1. A cyclic run/trigram oracle supplies the missing
  information exactly in this model, with a two-hop row kernel when no step
  stays in the same slab.
- **Scope:** arbitrary labelled permutations and a two-slot atomic-slab model;
  slab size grows with k, bands are unmatched, and no BWT/hardware/timing claim.
  This is a limitation of a descriptor, not a failure of the near-Monge objective.
- **Validation:** 262 paired-family instances, 936 marked rotations, all 29,523
  ternary words through length 9, 15 invalid fixtures; zero failures. Final
  checker budget: 1.1373 CPU seconds / 16,224 KiB maximum RSS.
- **Pins:** registration 1b835da87bfff0be31c4858ad6d5945f8509f268; implementation
  and raw evidence 7446a297f38d6ef9910e181af09b17b3b6d02f9b; source master
  458294d5dd2712301973ccf472074c7c0b28c544. No production or catalogue edits.
- **Next:** use this falsifier when considering coarse cache predictors; actual
  BWT temporal descriptors need a separately justified paid construction route.
- **Sensed:** attempted the advertised #2253 recovery first; acquisition refused
  on live bootstrap-recovery-admission path overlap. Other recovery was blocked
  or held. Research acquisition subsequently won after one admission-race retry.
- **Incidents:** none.
- **Enjoyment:** 3/3.
- **Strain:** 1/3.
- **Most enjoyed:** the Euler-walk reorder preserves every coarse transition
  while collapsing temporal misses to four.
- **Friction:** admission contention; corrected the first brief's incomplete
  ability list and attempted its sole advertised recovery before research.
- **Utility:** 2 — exact counterexample family and reusable model oracle;
  deliberately no decoder-speed inference.
