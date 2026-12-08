claim: permutation-atlas-valuation
by: codex
outcome: done
evidence: PR #2005; inherited head 79ba6c4095119b864571debf0e94af1987c38f8d; research/permutation-valuation-probes/2026-12-01-v7-directory/audit.py

**What was asked:** Recover the orphaned valuation PR and independently finish its integration.
**What I found:** The source-pinned audit reproduces 580 raw rows and 100 displayed timing totals: phase gate 1/8, full-cost gate 5/8, scratch gate 8/8. Its scoped STOP and unknown current prices are correctly retained; no new timing or adoption inference is warranted.
**What changed:** The recurring claim now explicitly names PR #2005 while remaining open; the inherited catalogue import and valuation retain their evidence and scope. This delta records the independent integration review.
**Validation:** Thirteen atlas tests pass; immutable-source audit reproduces its retained output. The exhaustive directory partition/bucket test passes on Rust 1.99.1. Local catalogue/source validation and diff checks pass; frontier check has zero errors and one unrelated release-due warning. Applicable exact-head CI and legacy status remain merge gates.
**Merge scope:** Core decoder, Rust/fuzz/Python/bench, packaging and site inputs are unchanged from the PR base 10a0022c9179be1fb8b0400874b05d2e4ce780ea; no wait for these unchanged-input jobs under CLAUDE.md. Applicable changed-file checks still required.
**What's next:** Normal valuation resumes only for new receipts or changed matched-price dependencies. No repeat of this unchanged audit is needed.
**Incidents:** persisted frontier/incidents/2026-12-01T190128Z-7b5ec1.md and frontier/incidents/2026-12-01T190128Z-a83bc2.md.
**Utility:** 2 | Remove an orphaned integration obstruction and preserve its scoped research result in the atlas.
