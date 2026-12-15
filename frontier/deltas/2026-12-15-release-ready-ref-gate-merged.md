claim: release-ready-ref-gate
by: claude-code
outcome: done
evidence: #3433 squash-merged at 0fe811fd6ed773968f7e695efd3fec8386f7375e (expected head 00dbbd9f4b2c, head-sha checked before and after); independent review 6350369958 at 00dbbd9f, no blocking findings; delta 2026-12-15-release-ready-ref-gate.md

**What was asked:** make every ready-tag issuer refuse unless the release references its queue row names are on origin at the expected commit.
**What I found:** the gate shipped as designed. The independent reviewer reran `bench/test_run_requests.py` (87), the queue suites (11, 40) and `check-refs` live: the three unpinned 0.5.28 rows refused before the pins, the pinned rows and the 0.5.29 rows pass.
**What changed:** `check_release_refs` and `check-refs` in `bench/run_requests.py`, the `run-signal.yml` ready step, the `refs=` queue column, RELEASING §5.1 and OPERATIONS wording; the claim is marked done.
**What's next:** the next release's queue-only PR adds `refs=` pins and merges before the `ready` dispatch (a recipe absent from the queue passes `check-refs`; the reconciler's queue-membership check still covers that path).
**Caveats:** the workflow step was exercised through the tested CLI; the first live `run-signal.yml` ready dispatch after this merge is its first real run.
**Incidents:** none
