claim: take-review-inherited-merged-pr
by: codex
outcome: done
evidence: PR #2058; implementation head 729afb25e3f9d472ebaad91c5640eab60fe5dcd4; PR #1903 at df852fd7fd649616d0c2f5d884225e2cf40c2aa3; tests/test_frontier.py; tests/test_pressure_relief.py; tests/test_swarm.py

**What was asked:** Independently review and integrate the recovery fix for an open head card inheriting a merged intermediate PR number from an open trunk card.
**What I found:** No blocking findings. Recovery permits the inherited number only when both cards remain open, the number matches trunk, and its PR is verified closed and merged. Ordinary acquisition, explicit wrong-PR references, non-open cards, live producer holds, producer-base ancestry, instance separation, conflicting paths, quiet/capacity gates and unattested provenance retain their checks. The recovery projection uses the same predicate and clears observed merge states before every snapshot.
**Live evidence:** The exact PR #1903 head projects eligible through `take-review --recover`, with inherited PR #1743 verified merged. This was read-only; no ownership of #1903 was acquired.
**What changed:** Closed this completed repair claim and added this independent review receipt. The implementation remains byte-identical to the reviewed, green head above.
**Validation:** Full frontier, pressure-relief and swarm suites; `frontier.py check`; exact-head Actions and legacy commit status checks before integration.
**What's next:** An independent worker can acquire #1903 through the advertised recovery command and assess its actual decoder-model contribution under the normal gates.
**Caveats:** This repairs acquisition and sensing, not a review or acceptance of #1903 itself. Changed or unreadable merge state still supplies no eligible recovery work.
**Incidents:** none
**Utility:** 3 | Removes a verified impossible acquisition path and returns a decoder-model renewal to ordinary independently takeable work.
