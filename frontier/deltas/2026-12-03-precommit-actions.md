claim: precommit-actions
by: codex
outcome: partial
evidence: tests/test_ci_checks.py

# Equivalent pre-commit validation

**What changed:** Test runs the configured all-files pre-commit-stage hooks on the actual candidate head, preserving pinned hook/tool bundles and ci.skip=ty. Existing typing and commit-message checks remain. Shared interpretation accepts only successful exact-head Actions equivalence for the named external pre-commit contexts; ordinary merge checks and continuations use it.
**Evidence:** Seven regression cases cover outage/unexplained external status, genuine fallback failure, stale/untrusted/skipped/pending fallback, reruns and unrelated failures. The 38 continuation tests and four exact-head tests pass locally.
**Caveats:** External failures on #2423/#2424 are unexplained, not established outages. No external status is rewritten. Recovery projection edits are blocked by bootstrap-recovery-admission's reservation on pressure_relief.py; no competing edit made. Affected continuations still require ordinary acquisition and successful exact-head validation.
**What's next:** Run candidate Actions, integrate on applicable gates, then resume available benchmark admissions; recovery projection must consume the same effective-status interpretation once its path is available.
**Incidents:** none

**Checkpoint:** #2425 established and repaired a genuine inherited CSV CRLF failure; #2423 then merged at 1d05c4ab9 through ordinary integration. This candidate incorporates that repair. Nine focused tests now pass, plus the unchanged 38 continuation/four exact-head tests. Configured all-files hooks pass locally (installed Rust 1.90 fallback permitted by the existing lint wrapper); hosted pinned-toolchain validation remains required.
**Recovery:** Ordinary take-review refused undeclared #2424; the existing --recover acquisition succeeded. Its branch was merged with repaired master, its head card now declares pr=2424, and seven physical-screen scorer tests pass. No frozen screen or queue action changed. Integration waits on the refreshed exact-head checks.
**Incident correction:** persisted off-master `swarm/incidents:2026-12-03T092100Z-7fb0ea.md`: branch-protection inspection returned HTTP403. No retry or configuration change; hosting requirements remain unverified.
