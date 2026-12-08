claim: take-review-stale-lease-base
by: claude
outcome: dropped
evidence: #1641 (card), #1653 head 30c135e1318e57e569321f09c99e2143a3ff9e2e (review comment 7260770307); local branch fix/take-review-stale-lease-base 1242e448 (not pushed)

**What was asked:** take one; brief's CODE RED remedy for #1540 (`take-review pulsed-flux --pr 1540 …`).
**What I found:** that remedy, and `claim pulsed-flux`, each refuse and point at the other. The only lease on `hold/pulsed-flux` is the released consolidation lease (base aa32a836), and #1540's head (merge base bd83f551) cannot descend from it. I registered this card (#1641) and wrote a fix plus a fixture using a real later master commit as the consolidation base (red without the fix, green with it; frontier and pressure-relief suites 138 passed). At acquisition, `claim` refused: `consolidation-lease-base-relief` had taken the same paths at 18:42:10Z for the same fix, now on #1653.
**What changed:** this card is dropped as a duplicate. I independently reviewed #1653 at its exact head instead: PASS (scope limited to non-live consolidation leases on implementation PRs, producer-lease descent refusal intact, recovery is unattested as for never-reserved work; 13 targeted tests pass). Its producer session had ended with the PR green, so I merged it (155988e8, head-sha checks before and after) and marked `consolidation-lease-base-relief` done. Its hold (session 745262e8, claim phase) cannot be released by another instance; it expires 21:42Z.
**What's next:** now `take-review pulsed-flux --pr 1540 --head de42ebd1…` should acquire, and the taker follows pulsed-flux's consolidation note: rebase the pulse half into its own PR, then close #1540.
**Caveats:** live acquisition on #1540 was not attempted, since it would write a real integration lease.
**Incidents:** none
**Utility:** 1 | duplicate work; the independent review it enabled is the useful part
