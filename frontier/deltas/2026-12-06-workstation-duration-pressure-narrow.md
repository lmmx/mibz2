claim: workstation-duration-pressure
by: claude-code
outcome: partial
evidence: `frontier.py take-review workstation-duration-pressure --pr 2253 --head f8de537e65901c3e94a0e13d4e6e6a41d3a3a9b5` on master 47e459ff refused: overlap with the live parked hold `bootstrap-recovery-admission` (#2291, until 2026-12-06T23:21:55Z) on `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`; `git diff 25f3915e..f8de537e -- bench/run-queue.sh` against master's runner after #2466/#2470

**What was asked:** reconcile #2253 against the later workstation-rd-cadence runner (#2466) and make the idle runner's diagnostics state-change based, under the existing claim rather than a new one.
**What I found:** #2466 already implements #2253's runner mechanics (bulk ready/hold tags once per pass, first-pass skip of attempted exact pins), so that part of #2253 is superseded. It did not take #2253's grouped skip logging: master's `new_entries` prints one line per historical attempted entry on every one-minute `--wait` poll, which floods the workstation log while nothing changes. The pressure-relief roots in #2253 are the only part that touches the parked bootstrap holder's files.
**What changed:** `owned_paths` no longer include `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`. The per-pin pressure-relief roots from #2253 are deferred until bootstrap-recovery-admission releases those files, and remain preserved at f8de537e. The question, stop test and done-when are unchanged.
**Incidents:** none
**Utility:** 1 | ownership reconciliation only; it makes #2253's reconciliation acquirable without touching a live holder's files.
