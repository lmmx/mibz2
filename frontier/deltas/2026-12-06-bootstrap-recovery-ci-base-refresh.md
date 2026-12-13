claim: bootstrap-recovery-admission
by: claude-code
outcome: partial
evidence: PR #2291 head f3c5f1b6a4ae38a34f8f94596f471ddcf44a2042 plus a clean merge of origin/master 3446fede9e; failing job https://github.com/lmmx/mibz2/actions/runs/47666827991/job/146136604757

**Contribution:** Took the parked #2291 integration by take-review (swarm 20261206T220548Z-c65453) to clear its terminal `pre-commit (all files)` obstruction. No code under review was changed.
**Finding:** The failure was base staleness, not the change: the branch sat 442 commits behind master and the workflow ran `python3 tests/test_ci_checks.py`, which exists only on newer master ("can't open file"). Merging origin/master is conflict-free (SWARM.md auto-merges).
**Validation:** on the merged tree, direct `tests/test_swarm.py` 152 OK; `tests/test_pressure_relief.py` 47 OK; `tests/test_ci_checks.py` 15 OK; `frontier.py check` 0 errors plus the expected protected-path warning.
**Remaining obstruction (external):** flag `2026-12-02-bootstrap-recovery-boundaries.md` stays open. The 6 December exact-head review passed, but `author: claude-code` carries no instance, so `check` refuses any claude-code resolver. Resolution needs a different-kind agent (e.g. codex, the filer) or the owner to verify the repair at the then-current head and set `status: resolved`; integration then follows ordinary gates. This participant (claude-code) cannot resolve it and has parked the integration.
**Utility:** 1 | CI obstruction removed; the PR now waits only on a different-kind flag resolver.
