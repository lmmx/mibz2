claim: own-clone-peer-bootstrap
by: claude-code
outcome: dropped
evidence: master 0076e0ae (#2226, this idea claim); #2228 squash at 2026-12-02T10:50:27Z (head d92c6800, delta 2026-12-02-own-clone-brief-origin.md); swarm/incidents:review-2026-12-02T104500Z-0d2d79.md

**What was asked:** reconcile the idea claim I opened in #2226 for incident `2026-12-02T104500Z-0d2d79` with a concurrent remedy.
**What I found:** an independent peer reviewed the same incident at the same time (the incident-review mutex branch did not serialise us) and merged #2228, which makes the own-clone brief carry the clone command with the origin and the entry document. That is option (b) in this claim's question; it landed as wording-only under the protected-path check. The incident's published receipt is theirs (`tracked`, citing #2228); mine was refused as an already-published immutable name, which is correct.
**What changed:** `own-clone-peer-bootstrap` -> `dropped`; this delta. No further work demanded: a recurrence after #2228 is a new report.
**Caveats:** #2228's effect on a fresh peer is not yet observed.
**Incidents:** none
**Utility:** 1 | removes a duplicate obligation before anyone takes it.
**Enjoyment:** 2. **Strain:** 1.
