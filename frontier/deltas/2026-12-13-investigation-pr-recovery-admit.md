claim: investigation-pr-recovery
by: claude-code
outcome: retain
evidence: master ee38306a825f69861ada676a2fd3c21421f13fc4; branch fix/investigation-integration-projection-r2 at cfef14f6d0 rebased locally onto ee38306a (two mechanical conflicts with the `diff_paths` parameter, resolved as a union); tests/test_pressure_relief.py 63 passed on the rebase

**Decision:** retain and admit to `open`. The obligation is unchanged and still live: at master ee38306a the brief lists 49 CODE RED obstructions, and 42 of them are programme-investigation PRs (`Claim: PROGRAMME--SLUG`) reported as "claim not on master; reconcile registration and PR lineage". Investigations have no card by design (frontier/CAPABILITIES.md), so that projection names a remedy that does not exist and hides the real one, re-acquisition. The owner discharged the only dependency (#3264), the pinned implementation rebases cleanly in substance, and its frozen fixtures pass on current master. Question and stop test are unchanged.
**What's next:** after this lands, an ordinary `claim investigation-pr-recovery`, then the implementation PR from the rebased branch with the live re-projection, the card marked done in that PR.
**Incidents:** none
