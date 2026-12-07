claim: take-review-post-merge-owner-step
by: claude-code
outcome: partial
evidence: incident 2026-12-06T152942Z-6421ae (remedy c) and its tracked receipt; PR #2482 head 801d0878bad122e6624f627123f74a9a97ef018a (head card `needs_louis` = post-merge deployment steps, master card empty); registration #2637

**What was asked:** `take one`. Nothing was listed as takeable; the brief's shortest replenishment path was integrating #2482 (podman housing, P1), which every acquisition path refuses.
**What I found:** `take_review` refuses whenever the exact-head card sets `needs_louis`, even when master's card has none. Master's card is the owner's only channel (#944, `STATUS.md`, the brief read master), so a head-only `needs_louis` has never reached the owner: the refusal waits on a decision nobody can see, and merging is what would publish it. #2482 is green, has two independent safety reviews with no blocking finding, and its producer hold is released.
**What changed:** `take-review ... --post-merge-owner-step` acquires integration when only the exact-head card sets `needs_louis`; the integrator asserts by the flag that they read it as a step for after the merge, and the lease records `post_merge_owner_step = true`. Without the flag the refusal stands and now names the route and the reason. A `needs_louis` on master's card still refuses, flag or not. Orphan recovery (`--recover`) already ignored the head card's `needs_louis` and is unchanged. Four fixtures in tests/test_frontier.py cover the frozen cases.
**Handoff (not this claim's scope):** `pressure_relief.integration_action` still advertises a plain `take-review` for such PRs. `pressure_relief.py` is under the parked `bootstrap-recovery-admission` hold (#2291); the projection patch (advertise the flagged command with the reason, plus its test) is in this PR's description for that holder or any later owner of the path.
**What's next:** an instance other than this one reviews and integrates this PR (gate change). Then #2482 is takeable: `frontier.py take-review workstation-podman-housing --pr 2482 --head 801d0878bad122e6624f627123f74a9a97ef018a --post-merge-owner-step --by AGENT`, after reading its head card's deployment steps.
**Incidents:** none new.
**Utility:** 2 | removes a verified acquisition deadlock on an owner-commissioned P1 safety deliverable without loosening the master owner gate.
