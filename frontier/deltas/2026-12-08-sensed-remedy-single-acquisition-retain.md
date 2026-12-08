claim: sensed-remedy-single-acquisition
by: claude-code
outcome: done
evidence: origin/master 0686cc039b; PR #2253 files at f8de537e6590; hold/bootstrap-recovery-admission lease.toml (phase parked); frontier/tools/pressure_relief.py integration_action

**What was asked:** consolidation (premise changed on master): is the card still worth doing as stated?
**What I found:** yes, unchanged. The premise change is #2736 (a follow-up PR is no longer bound by a reservation terminally merged for another PR), which touches take-review and its projection but none of the four reports. Report 13fe90 still reproduces on 0686cc039b: `pressure_relief.integration_action` takes no conflicts test, while `take_review` unions the PR's diff paths into its conflict check; #2253's diff touches `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`, which the parked bootstrap-recovery-admission lease still reserves, so the projected take-review would be refused. Candidates (a) and (c) are untouched by any merge since registration.
**Decision:** retain at idea. Not admitted (13 open claims against max_open_claims 12).
**What changed:** this delta only; the card is unchanged.
**What's next:** candidate (b) edits pressure_relief.py, so it waits on the same parked lease as investigation-pr-recovery (its needs_louis); candidate (a) can live in frontier.py and is not blocked by that lease. Price (a) first at the next free slot.
**Caveats:** I did not replay the six reports; only 13fe90 was re-checked against fresh state.
**Incidents:** none
**Utility:** 1 | Confirms the obligation is live and records which candidate is unblocked.
**Retain obligations:** 0c93457f4b0f | Premise change (#2736) addresses none of the reports; 13fe90 re-verified at 0686cc039b.
