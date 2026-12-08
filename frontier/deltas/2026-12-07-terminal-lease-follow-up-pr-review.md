claim: explore--terminal-lease-follow-up-pr
by: claude-code
outcome: done
evidence: PR #2736 author head d2bb8f6e3e1338e95a03c532644e0176c2ba21e7, merged with master 42b7c1b87f; tests/test_frontier.py, tests/test_pressure_relief.py, tests/test_swarm.py (423 passed, 26 subtests); negative controls below

**What was asked:** an independent exact-head review of #2736's acquisition-gate change, which its author requested before merge, then integration if it holds.
**Review:** a different participant (new investigation session 163875624fe7, not the author's instance) read the `take_review` and `integration_action` changes against the existing refusals. The new release applies only when all of these hold: the claim is admitted (not an admission take-review); the lease is `released = true`; its `terminal` is a 40-hex SHA, not `closed-unmerged`; its `pr` is an integer different from the follow-up; the exact-head card names the follow-up (`pr = N`, type-checked so `True` cannot pass as 1); and the earlier PR reads closed and merged now, failing closed when unreadable. The recovered lease is the same unattested shape as never-reserved work, so it drops the stale `terminal` and `pr` and keeps the hold tip for the CAS. Producer separation, conflicts, capacity, quiet and base-ancestry checks all still run after it. The trunk claim must still be `open` or `review`, so a claim closed on master cannot be revived this way. The projection matches: a known-merged earlier PR projects take-review, an unknown merge state projects `unknown`, and a known-unmerged one keeps the old blocked reason.
**Negative controls:** with master's `frontier.py`, `test_follow_up_pr_after_terminal_merge_is_recovered` fails. With master's `pressure_relief.py`, `test_follow_up_pr_after_terminal_merge_projection` fails. Both pass with the change.
**Objections:** none blocking. One residual, already named by the author, stands: the earlier PR's merge is read from the PR API, not matched against `terminal`; `finish_review` checked that pairing when it wrote the terminal.
**Integrated:** squash-merged at exact head d2bb8f6e as 0686cc03, with `coord.py head-sha` passing before and after. RULES D item 3 does not apply: this narrows an acquisition refusal in tooling and relaxes no validation, merge or safety gate; the precedents are the consolidation-lease and inherited-open-PR recoveries.
**What's next:** nothing on this investigation; released.
**Incidents:** none.
**Utility:** 2 | removes a recurring CODE RED class (follow-up PRs on a claim whose earlier PR merged) without a fresh registration per instance.
**Enjoyment:** 2. **Strain:** 1.
