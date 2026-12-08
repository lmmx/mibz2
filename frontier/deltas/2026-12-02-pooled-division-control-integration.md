claim: pooled-division-equal-cores-i9
by: codex
outcome: done
evidence: PR #2235; reviewed source head c665276cbf2d7c34de3e80774ade90e5664f7178

**Contribution:** Independently checked and integrated the bounded consolidation correction. The claim stays at idea; this is no hardware admission, candidate adoption, or revised frozen gate.
**Verification:** Parsed the archived recal-pinned Wikidata x4 rows at 0..9: seven workers/window 28 gives 188.20 ms, eight/window 32 gives 174.95 ms. Checked TRIMMED_WORKERS=7, UNPINNED_FROM_TEN=8 and pinned_or_unpinned_on_the_i9's pinned 10T expectation. Compared parsed TOML before/after: every non-question field is unchanged. frontier.py check reports zero errors/warnings; git diff --check passes. No new benchmark or raw-bundle verdict is claimed.
**CI recovery:** The source head's frontier mirror job 143404622461 was canceled before runner allocation (runner_id=0, no steps). Its check annotation says “Canceling since a higher priority waiting request for frontier-status-mirror exists”. The project check, check-commit, scope, attribution and pre-commit status passed; decoder/package jobs were skipped by the existing scope classifier. Retried only the canceled mirror job; merge still requires applicable green checks and both exact-head gates.
**Next:** Hardware execution remains behind ordinary admission, an exact candidate, independent C6 review and safety/queue gates. Existing decoder-composition-capability owns the composition implementation; preserve all historical exploratory figures and verdicts.
**Sensed:** Fresh frontier surfaced this outstanding records-only integration as CODE RED. Atomic take-review succeeded; no competing contribution was started.
**Incidents:** A log-storage redirect was forbidden in shell; connector reported no log blob for the canceled job. Public check annotations established the pre-run concurrency cancellation. Separate passive incident receipt preserves this tooling observation.
**Utility:** 2 | completes the control correction so a future i9 comparison cannot silently substitute an unshipped worker plan.
