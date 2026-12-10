claim: sparse-trigram-direct-induction
by: codex
outcome: done
evidence: PR #2965 head 605086ed128e91d31b47e7d2be000f5cf3f4b72c; review 6276658154; merge a8e3d5cac4b8312fe56cb5ceb2053330c6b48446; source pins 083eac9aaaa2cd73bd458c41ec2cb209e15284d5, 6902dfe1ab60697e51faa226425c7a1da7bb222d, a2338e00fde8c5a2440ca3eed8a7d5506ff2fd2c

**What was asked:** independently review one existing PR at its current head, without new benchmarks, code changes or a new PR.
**What I found:** no findings requiring changes. Pinned v4d code reserves r+10, returns final FlatSpanMap, and uses two_grams internally for trigram selection; the contracted v5 source chases core.edges. The card accurately leaves the different terminal-LF construction, reusable raw intervals/live grammar and matched top_2gram product unresolved.
**Evidence check:** both v4 archived exactness logs report 431/431 canonical blocks. Existing TSVs reproduce C/v2 0.6623–0.6793 with zero overlap and CE/control 2.0659–2.1154 in three valid cells; baseline EVICT64 spread 1.6021 remains unresolved. v5h has four valid cells and CE/control 1.5580–1.6467, preserving 0/4 paid break-even passes. No measurements rerun.
**Frozen invariants:** only question, why and pr changed in the card. stop_test, done_when, idea status, owned_paths, needs and needs_louis are unchanged. No prior verdict, registration, raw result, implementation or successor card changed.
**Validation:** frontier.py check reports 0 errors and 0 warnings; git diff --check passed; source pins fetched explicitly; commit attribution inspected. The exact-head check and CI gate passed before squash merge; the exact merged-head check passed afterward.
**Disposition:** exact-head review posted at https://github.com/lmmx/mibz2/pull/2965#pullrequestreview-6276658154; merged as a8e3d5cac4b8312fe56cb5ceb2053330c6b48446; finish-review released the reservation. The PR head was not modified. This delta is preserved separately to honor the current-head and one-PR bounds.
**What's next:** the idea retains its ordinary admission and unchanged contract tests; this consolidation does not admit either successor.
**Incidents:** none. Initial unrestricted clone was deliberately interrupted before completion and confirmed exited; the master-only full-history clone used a new path and completed normally.
**Utility:** 2 | independently validates and integrates a useful evidence reconciliation without weakening research obligations.
