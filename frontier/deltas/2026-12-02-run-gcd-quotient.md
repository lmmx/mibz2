claim: permutation-product-discovery--run-gcd-quotient
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-02-run-gcd-quotient.md

# Exact smaller tables from uniform column runs

- Derived a full-coordinate LF/FL quotient from the gcd of canonical run lengths,
  extending the existing periodic-column identity to arbitrary columns, all
  cycles, original marks and exact n-byte source-label output.
- The standalone reference builds only n/q rows; no n-row table or output
  transcript is needed for construction. Maximum q is proved within the
  uniform aligned label-preserving model.
- 19,092 columns; 829,168 coordinate rows; 203,096 marked outputs; 21,013 cycle
  comparisons; 77,654 maximality checks; 32 invalid-input rejections; no failures.
- Existing cycle-aware consumers already walk d rows, so there is no claimed
  q-fold marked-walk speedup. Reduced construction and off-cycle duplication
  are the distinct potential savings; selector, mapping and output remain paid.
- Histogram-only divisibility and gcd-as-period-detector both have explicit
  counterexamples. Workload prevalence and paid decoder value remain unknown.
- The next useful action is an existing constructor/composition consumer's
  exact q>1 census where run lengths already exist, followed by paid comparison
  only if avoided full-row work justifies it. No successor obligation created.
- Frozen registration adf73842; sources/raw checks/resources in the probe.
- No production change, unsafe code, catalogue edit, queue or spending change.
- Integration gates and precise final disposition remain in the PR/continuation.
- Operational friction: a release push failed with missing necessary objects;
  the unchanged frontier CAS succeeded with a clone-local no-thin Git wrapper.
- **Utility:** 2 (reusable exact operation and a limit on its promised gain).
