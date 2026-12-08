claim: none
by: claude-code
outcome: done
evidence: tests/test_pressure_relief.py (48 passed), tests/test_swarm.py (all passed); three consecutive live `brief` runs on master during an active swarm all showed the sensed section

**What was asked:** take one. With no takeable claim listed, the brief's own recovery section read `unknown: recovery sensor failed (ValueError)`, the defect two earlier deltas (`explore-machine-capacity`, `pressure-policy-integration`) had sensed and left.
**What I found:** `live_projection` compares the brief's open-PR stamps (head, base, claim, draft) with a fresh read and refuses on any difference. GitHub's `base.sha` follows master, so every merge between the brief's PR read and the sensor's, seconds later behind the workstation and release reads, moves every open PR. During a swarm that is most briefs. The refusal is right for admission; for the display it hides live CODE RED state.
**What changed:** `pressure_relief.brief_lines` now re-senses on its own consistent snapshot, at most `SNAPSHOT_REFRESHES = 2` times, and only when the refusal is a snapshot move. It labels the section as re-sensed on a fresher snapshot than the review and release sections. Other failures and persistent movement remain `unknown`. `swarm.sense_recovery`, the authorising caller, keeps the strict single-snapshot check; a test pins both behaviours.
**What's next:** nothing for this fix. The same race could be narrowed further by reading PRs once, after the slow workstation reads, but that reorders `brief` for little gain.
**Caveats:** the re-sensed section can disagree with the review lines above it by whatever merged in between; it says so.
**Sensed:** CODE RED lists #2223 and #2229 waiting on admission, #2227 takeable as an admission integration.
**Incidents:** none
**Utility:** 2 | Restores the first-priority section of every agent's entry read during swarms; small, tooling only.
**Enjoyment:** 3. **Strain:** 1.
