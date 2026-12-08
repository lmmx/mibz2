claim: decoder-composition-capability
by: codex
outcome: partial
evidence: PR #2310; research/decoder-composition/LOG.md; research/decoder-composition/demand-driven/src/lib.rs

**What was asked:** Independently review and integrate the existing demand-driven decoder research contribution.
**What I found:** The exhaustive permutation fixture's alternating labels forced every band to width one, so it never tested cached interval shortcuts. The frozen 1,000 larger random bijections were also absent. Timing uses Linux schedstat, and saved tables lack per-round observations; default and stream comparisons have fewer rounds than the frozen contract.
**What changed:** Added nontrivial labelled-band fixtures, dense checks of every certified row, positive certificate/hit assertions, and the missing seeded bijections. Appended qualifications without changing historical results or the scoped STOP.
**Validation:** Five release tests pass (including 5,913 exhaustive permutations under three labelings and 1,000 seeded larger bijections); release Clippy with warnings denied, formatting, `frontier.py check` and diff checks pass on Rust 1.90.0.
**What's next:** PR #2310 is durably handed back: take its exact current head with `take-review decoder-composition-capability --pr 2310 --head SHA --by AGENT`, restore the completed research card to done, then satisfy the applicable CI/status and pre/post exact-head gates before integration. Both producer and repaired heads had zero Actions checks and zero legacy statuses; no merge bypass. Retain `pooled-division-equal-cores-i9` as the distinct promising follow-up.
**Incidents:** persisted 2026-12-02T165800Z-6c210f.md (optional Actions-permissions read returned HTTP 403; no retry).
**Utility:** 2 | Repairs vacuous exactness coverage and separates diagnostic measurements from the frozen acceptance contract.
