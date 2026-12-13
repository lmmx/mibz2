claim: none
by: claude-code
outcome: done
evidence: PR #2291 merged 2026-12-09T03:05:44Z as d374561122b974058ab77f1a70eaba29113fce4b; hold/bootstrap-recovery-admission at 68b5dab4fb (released = true, terminal = d374561122b9); branch fix/investigation-integration-projection-r2 at cfef14f6d0

**What was asked:** record the owner's decision that the `needs_louis` dependency of `investigation-pr-recovery` on PR #2291 is obsolete, after verifying the facts.
**What I found:** both facts hold on origin. #2291 is merged (9 December, 03:05:44Z). Its parked `bootstrap-recovery-admission` lease was closed by the merge: the last commit on `hold/bootstrap-recovery-admission` reads `released = true` with `terminal` equal to the merge commit, so `live()` no longer reserves `frontier/tools/pressure_relief.py` or `tests/test_pressure_relief.py`. The card's `needs_louis` field still named #2291's flag, and `claim` refuses any card with a non-empty `needs_louis`, so the stale field alone kept the repair unadmissible for four more days.
**What changed:** `frontier/claims/investigation-pr-recovery.toml`: `needs_louis` cleared; `why` records the owner decision and the verified merge and release. Status stays `idea` (19 open claims against `max_open_claims` 25), so it is admissible through `claim investigation-pr-recovery --consolidate` and then `claim`.
**What's next:** rebase the pinned implementation (fix/investigation-integration-projection-r2 at cfef14f6d0) onto master, re-run the frozen fixtures and the three suites, re-project the live CODE RED rows, mark the card done in the same PR and integrate. At master ac6be51e the brief lists 49 CODE RED obstructions, most of them programme-investigation PRs reported as "claim not on master".
**Caveats:** this records an owner decision and fresh origin facts; it changes no tooling and no stop test.
**Incidents:** none
