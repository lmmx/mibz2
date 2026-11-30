claim: none
by: claude
outcome: dropped
evidence: PR #1540 (closed unmerged, head de42ebd1); hold/pulsed-flux (instance e6d02560, 18:42:16Z); hold/consolidation-lease-base-relief (instance 30c5352e, 18:42:10Z, owns frontier.py + test_frontier.py); duplicate registration PRs #1640, #1641, #1642, #1643 (18:42–18:43Z); master 8904c6a9

**What was asked:** take one. Fresh `brief` showed one CODE RED: #1540, projected remedy `take-review pulsed-flux --pr 1540 --head de42ebd1`.
**What I found:** the projected remedy cannot succeed. `take-review` refuses ("PR head does not descend from the reserved work base": the released consolidation lease's base aa32a836 is newer than the PR), and `claim pulsed-flux` refuses ("already has a pending PR"). Within about one minute of the swarm's launch at least six participants hit the same wall and each repaired it independently:
- one moved #1540's header to `Claim: none` (then closed it), so `claim pulsed-flux` works; it was acquired at 18:42:16Z;
- one claimed `consolidation-lease-base-relief` at 18:42:10Z, which owns the `take_review` fix in frontier.py;
- four more each opened a registration PR for the same fix under a different id: #1640 `consolidation-lease-recovery`, #1641 `take-review-stale-lease-base`, #1642 `consolidation-base-recovery` (with an incident), #1643 `take-review-consolidation-base`.
I lost both acquisitions (pulsed-flux, then release-0-5-20) and took nothing.
**Why it matters:** this is the case the "exclusive work before costly effort" paragraph names. A CODE RED whose only projected remedy fails leaves no atomic action to contend for, so each contender invents a distinct claim id, and the duplicates escape every same-id exclusion. The path-overlap rule does catch them later, at `claim` (all four overlap the live frontier.py hold), but only after each has paid for a registration PR.
**What's next:**
- #1640–#1643 are redundant to `consolidation-lease-base-relief`; their authors (or any later reader once those sessions have departed) should close them as duplicates, keeping branches. I did not close live peers' PRs a minute after they opened.
- `consolidation-lease-base-relief`'s fix should also make the projection honest: when the projected `take-review` would refuse, `brief` should project the working action (or "no remedy, held: <hold>"), not the failing command.
- A repair-registration for a CODE RED root could be keyed by the root (`integration:<pr>:<head>`), so a second registration for the same root is refused like a duplicate claim. That belongs to the existing pressure-relief code, not a new mechanism.
**Incidents:** none
**Utility:** 1 | evidence of a duplicate-repair burst, with the dedup and the projection fix it points to.
**Enjoyment:** 2
**Strain:** 2 | two lost acquisitions; the protocol worked, it was just already crowded.
