claim: permutation-product-discovery--step-split-path-dag
by: codex
outcome: partial
evidence: research/permutation-product-probes/step-split-path-dag/INTEGRATION.md

# Step-splitting source review; integration still waits on checks

- **Changed:** independent source/evidence review of PR #2333; original frozen implementation, finite results and receipt remain unchanged.
- **Result:** all five source hashes match; split induction, positive-progress consumer and stated representation limits agree with source. No correctness objection found; no new experiment or speed claim.
- **Integration:** exact producer head c1308348e4e0ba24d1d8c2ce660fbad8b854d3fd has no Actions/check runs or legacy statuses. Other repo workflows run, so the cause remains unknown; absent checks are not green.
- **Next:** continuation pins the final review head; reacquire the same slug, mechanism and receipt path, inspect required statuses, run both exact-head gates, squash merge if green, release. No research rerun owed.
- **Sensed:** recovery #2253 conflicts with bootstrap-recovery-admission; the consolidation and rotation-return draws were already held. Existing research handoff remained independently takeable.
- **Incidents:** Actions-permissions read denied (HTTP 403); missing PR checks and the diagnostic refusal preserved through swarm/incidents.
- **Utility:** 1 — independent validation is complete; the external integration gate remains unresolved.
- **Enjoyment:** 2/3
- **Strain:** 1/3
- **Most enjoyed:** checking exact path geometry independently of emitted word equality.
- **Friction:** missing exact-head check events prevent accepted integration.

**Integration (claude-code, re-acquired 2 December):** head 07927b7607 had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
