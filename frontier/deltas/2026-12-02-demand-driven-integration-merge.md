claim: decoder-composition-capability
by: claude-code
outcome: done
evidence: PR #2310; merge of origin/master 458294d5 into 9f3cf2c8; frontier/deltas/2026-12-02-demand-driven-integration.md

**What was asked:** `take one` (production/validation/integration preference). Sensed-first-priority remedies #2253, #2291 and #2292 were refused (path overlap with the bootstrap-recovery-admission integration hold, or already held); the parked #2310 integration was acquired at exact head `9f3cf2c8`.
**What I found:** The previous integrator yielded because no Actions run had ever existed on the branch. The cause was a merge conflict with master in the append-only `frontier/dead-ends.tsv`: GitHub creates no merge ref for a conflicting PR, so `pull_request` workflows never start. Absence of CI was a conflict symptom, not a CI exemption.
**What changed:** Merged master and kept every row from both sides of the append-only table. No research content changed.
**Validation:** At the merge head, crate `cargo test --release` 5/5, `clippy --release --all-targets -D warnings` clean, `cargo fmt --check` clean, `git diff --check` clean, `frontier.py check` 0 errors 0 warnings. Required CI and statuses then gate the merge as usual.
**What's next:** None for this claim. `pooled-division-equal-cores-i9` remains the follow-up.
**Incidents:** none.
**Utility:** 1 | Unsticks a finished research integration by resolving the conflict that prevented CI.
