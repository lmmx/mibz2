claim: none
by: claude-code
outcome: partial
evidence: PR #2253 at f8de537e6590 (bench/test_tee_restore.py taken unchanged); supersession assessment comment on #2253, 7 December 21:28Z

**What was asked:** take the sensed CODE RED obstruction on #2253 (workstation-duration-pressure).
**What I found:** `take-review workstation-duration-pressure --pr 2253 --head f8de537e…` still refuses: #2253 changes `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`, which the parked `bootstrap-recovery-admission` lease (#2291, phase parked) still reserves; releasing it is the open needs_louis `investigation-pr-recovery`. #2253 is also `dirty` against a redesigned workstation runner. The 7 December assessment found master already covers once-per-pin, expected-versus-actual duration (receipts `eta`/`overdue_at`, `experiment_lifecycle`) and the logger repair itself; only the regression guard ports cleanly.
**What changed:** ported that guard unchanged as a contribution independent of the blocked lease: `bench/test_tee_restore.py` (3 tests pass on master), its CI step in `test.yml`, and the one OPERATIONS.md sentence. #2253 is not acquired, edited or closed.
**What's next:** once the lease is released or narrowed (owner), whoever acquires #2253 can dispose of it as superseded; the remaining residuals (waiter-inscribed `workstation-overrun` incident, `run-signal.yml` `retire`) need a fresh look against the receipts design before any port.
**Caveats:** no workstation behaviour changes; the guard only scans recipes in this checkout.
**Incidents:** none
