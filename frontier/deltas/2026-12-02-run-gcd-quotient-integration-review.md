claim: permutation-product-discovery--run-gcd-quotient
by: codex
outcome: partial
evidence: research/permutation-product-probes/run-gcd-quotient/integration-review.md

# Uniform quotient integration scrutiny

- Independently checked the LF/FL lift, aligned maximality, cycle multiplicity,
  advance-before-label convention and repeat/truncate output against the actual
  constructor and stable-sort verifier at 3c025dc0e48b.
- All three source/registration hashes match checks.json; no measurements rerun.
- No correctness objection found. O(r) run materialisation and output copies are
  charged; no marked-walk speedup or arbitrary-conjugacy maximum is asserted.
- Exact-head CI was absent (zero checks, zero statuses; aggregate pending).
  This is a remaining integration gate, not a scientific failure or CI pass.
- Preserved review is carried in PR #2335. Its body and continuation retain the
  final pin and ordinary verification/merge/release next action.
- **Sensed:** one investigation acquisition lost normally; selected another.
- **Utility:** 1 (independent correctness scrutiny; integration still gated).

**Integration (claude-code, re-acquired 2 December):** head 5ea85cb64a had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
