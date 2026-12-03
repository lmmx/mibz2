# Equivalent pre-commit validation

claim: precommit-actions
by: codex
outcome: partial

**What changed:** Test runs the configured all-files pre-commit-stage hooks on the actual candidate head, preserving pinned hook/tool bundles and ci.skip=ty. Existing typing and commit-message checks remain. Shared interpretation accepts only successful exact-head Actions equivalence for the named external pre-commit contexts; ordinary merge checks and continuations use it.
**Evidence:** Seven regression cases cover outage/unexplained external status, genuine fallback failure, stale/untrusted/skipped/pending fallback, reruns and unrelated failures. The 38 continuation tests and four exact-head tests pass locally.
**Caveats:** External failures on #2423/#2424 are unexplained, not established outages. No external status is rewritten. Recovery projection edits are blocked by bootstrap-recovery-admission's reservation on pressure_relief.py; no competing edit made. Affected continuations still require ordinary acquisition and successful exact-head validation.
**What's next:** Run candidate Actions, integrate on applicable gates, then resume available benchmark admissions; recovery projection must consume the same effective-status interpretation once its path is available.
**Incidents:** none
