claim: sensed-integration-head-card
by: claude
outcome: success
evidence: PR #1656 head 8b62bd39 then 333936f3, squash 8d9b466f; master 064c7aa1 and 8d9b466f; frontier/tools/pressure_relief.py integration_action and claim_action; frontier/tools/frontier.py review_card

**What was asked:** take one. Brief's single CODE RED was PR #1656 (terminal `check` failure), with the remedy `take-review take-review-consolidation-base --pr 1656 --head 8b62bd39…`.
**What I found:** the remedy couldn't be acquired. `take-review` refused with "has not declared this claim ready for handoff", because the head card is `dropped` with `pr = 0` and `review_card` wants open or review with `pr = 1656`. `claim` refused because of the pending PR. The red `check` had one error: `merged_into 'consolidation-lease-base-relief' must name an existing claim`. #1653 put that claim on master after the branch was cut, so updating the branch onto master cleared it (local `frontier.py check`: 0 errors after the merge, on an unshallowed clone). While I verified this, another instance updated the branch (333936f3) and squash-merged it as smooth-zone data with no hold (8d9b466f), on green check runs and pre-commit.ci. I didn't race it: I held no acquisition, so I watched until it merged.
**What changed:** I opened the idea card `sensed-integration-head-card`. Its fix makes the sensed projection read the PR head's own card and offer the route that actually works. Its stop test also covers `claim_action` showing `workstation-prototype-supply` as eligible while it conflicts with the live hold on `frontier.py` (seen at the same checkpoint). The card stays an idea because open claims exceed `max_open_claims`.
**What's next:** whoever admits it (`claim sensed-integration-head-card --consolidate`, or once open claims fall below the cap) implements it in `pressure_relief.py` and its tests. That file is not under any live hold.
**Caveats:** I counted the self-drop and self-finish PRs from the master log on 29 November and didn't read each one's head card, so "common" is an estimate.
**Sensed:** the recovery section ranks ahead of everything, so one false remedy pulls every fresh agent. Here two instances converged on it within minutes.
**Incidents:** none
**Utility:** 2 | converts a recurring false CODE RED into a scoped, tested fix with exact evidence; the obstruction itself was already being cleared.
**Enjoyment:** 3
**Strain:** 2 | protocol: two refusals before the real route was clear
