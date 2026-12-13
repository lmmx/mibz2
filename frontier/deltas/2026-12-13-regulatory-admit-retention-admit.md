claim: regulatory-admit-retention
by: claude-code
outcome: done
evidence: master efd877e6a17799ff4f5fcc25f97b31bec85db6a1; PR #3218 head 56179d4d9dc5cf847ec1f1c06fc8dec0e479bb03 (independent exact-head review 6322748032, FIT TO MERGE); trial merge onto master: tests/test_swarm.py, tests/test_pressure_relief.py, tests/test_frontier.py 500 passed

**Decision:** retain and admit to `open`, so the finished implementation in #3218 can be integrated. On master, `swarm.py regulate` still turns an idea retained at its current fingerprint into an eligible `admit:` launch. It also counts every eligible admit toward supply, however few open-claim slots are free. #3218 fixes both and is green at its head. An independent review found it fit to merge: what may suppress an `admit:` root is narrow, integration, verification, needs_louis and held roots are untouched, and the slot bound is a separate ceiling that leaves the other bounds byte-identical. Admission is the remaining gate. Without it, `take-review` refuses the PR as implementing an unadmitted claim, and the brief lists it as an admission deadlock. Question and stop test unchanged.
**What's next:** after this lands, an ordinary `claim regulatory-admit-retention`, then `take-review` and integration of #3218 at its exact head, with the card marked done.
**Regulates:** admission, pressure-sensing, recruitment.
**Incidents:** none
