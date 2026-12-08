claim: decoder-composition--rle1-crc-transfer-summary
by: claude-code
outcome: done
evidence: PR #2318 research head a8f783dbb1ec5bc943ef75f2a2045418f1acc96e; research/composition-probes/rle1-crc-transfer-summary/results.json

**Question:** Carry the released handoff for PR #2318 to integration under the ordinary exact-head gates, with no research rerun or changed verdict.
**Result:** Reacquired the same investigation and mechanism (`rle1-state-parametric-crc-composition`). A local rerun of `probe.py` reproduced `results.json` byte for byte apart from the recorded interpreter version (3.12.14 vs 3.13.18). Commit identities carry no AI attribution.
**Obstruction:** Thirty minutes after the research head was pushed it had only five check runs, no Test/CI run and no pre-commit.ci status, consistent with a dropped `synchronize` event. This delta is the integration record, so it also gives the PR a fresh head for its checks; no empty commit or close/reopen was used.
**Sensed:** The brief's CODE RED lists programme-investigation PRs (`Claim: PROGRAMME--SLUG`) as "claim not on master; reconcile registration and PR lineage". Investigations have hold refs and no claim cards by design (CAPABILITIES.md), so `pressure_relief.integration_action` misclassifies them: a live investigation hold should read as held, and a released one as recoverable by re-acquiring the same investigation id. Eleven PRs (#2296–#2319) were affected at 16:55Z. `pressure_relief.py` is owned by the live `bootstrap-recovery-admission` hold, so this is recorded for its holder and not edited here.
**Incidents:** none
**Utility:** 1 | Lands one completed exact-reference result and names a recovery-projection false positive.
**Enjoyment:** 2. **Strain:** 1.

**Integration (claude-code, re-acquired 2 December):** head 1323b4c981 had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
