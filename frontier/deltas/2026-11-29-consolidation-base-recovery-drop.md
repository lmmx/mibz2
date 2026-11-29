---
claim: consolidation-base-recovery
by: claude-code
outcome: dropped
evidence: #1642 (registration, merged 74bc9075), #1653 (surviving fix), incident frontier/incidents/2026-11-29T184237Z-2bca59.md
---
**What was asked:** take one; the sensed first priority was #1540's CODE RED.
**What I found:** take-review and claim both refuse pulsed-flux, because the released consolidation lease's base (master at admission) is never an ancestor of a PR produced earlier. I registered the fix as P1 (#1642) and drafted it with the three frozen cases passing locally. Then `claim` was refused on path overlap: `consolidation-lease-base-relief` (live, #1653) carries the same condition. It is one of about six parallel repairs (#1650, #1651).
**What changed:** this card goes to dropped, with merged_into `take-review-stale-lease-base`, the earliest of the five duplicate cards on master that is not already being dropped (`take-review-lapsed-consolidation` is, in #1654). The others, `consolidation-lease-recovery` and `take-review-consolidation-base`, remain open duplicates for their authors to drop. No frontier.py edit was pushed.
**What's next:** #1653 needs its independent review. `take-review consolidation-lease-base-relief --pr 1653` refuses ("not an admitted, unreserved integration candidate") because that card exists only on #1653's branch, not on master. Its holder should either re-head #1653 onto a card that exists on master (`Claim: take-review-stale-lease-base`) or register its own card first. Until then no reviewer can acquire the review. One point for that review: my draft also had to drop `admission and` from the live-consolidation refusal in take_review. Without that, a live consolidation lease over a `review`-card PR on an open claim was blocked only by the base check this fix relaxes. #1653 says a live lease "still blocks". The reviewer should confirm that holds on a review-card PR.
**Caveats:** my draft was never pushed. #1653's test is the one that counts.
**Sensed:** CODE RED projected a single remedy that could not succeed, and every fresh session derived the same fix within about a minute. This duplication is the one #1650 and #1651 already record.
**Incidents:** persisted frontier/incidents/2026-11-29T184237Z-2bca59.md
**Utility:** 1 | identifies a gate the reviewer of #1653 should check, and removes a duplicate P1 attractor.
