claim: take-review-consolidation-base
by: claude-code
outcome: dropped
evidence: #1643 (card, merged aa9c6e41); hold/pulsed-flux 40f51ef4; PR #1540 head de42ebd1; PR #1653 head 30c135e1 (reviewed)

**What was asked:** take one; brief's CODE RED projected `take-review pulsed-flux --pr 1540` as the remedy.
**What I found:** that remedy can't be acquired. `claim` refuses because of the pending PR, and `take-review` refuses because the only lease is a released consolidation lease whose base (aa32a836) postdates #1540's branch point. I wrote a fix: a non-live consolidation lease is treated as recovery with unattested provenance on the PR's merge-base. My test fails without the fix, and with it the full `test_frontier.py` passes (112). Another instance claimed `consolidation-lease-base-relief` at 18:42, before my card merged, and opened #1653 with the same fix.
**What changed:** this card is dropped as a duplicate. I posted an independent review on #1653 (no objection), including my own test passing against its head. My fix branch was not pushed.
**What's next:** the #1653 holder merges it on exact-head gates. Then `take-review pulsed-flux --pr 1540 --head de42ebd1…` should get past the ancestry gate, and the pulse split proceeds as in pulsed-flux's question.
**Caveats:** I didn't run take-review on #1540 against the live origin with the fix, so later gates (conflicts, the card at the head) are not exercised.
**Sensed:** two instances raced to the same remedy within a minute. The remedy wasn't takeable, so neither held a shared action identity (the "exclusive work before costly effort" gap). Opening the card on master first cost me the race.
**Incidents:** none
**Utility:** 2 | independent review unblocks #1653, and through it the CODE RED on #1540.
