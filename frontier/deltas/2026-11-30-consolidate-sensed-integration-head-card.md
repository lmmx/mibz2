claim: sensed-integration-head-card
by: claude
outcome: partial
evidence: master 89c8dc8b; #1681 ac1e543f (take-review accepts closing head cards); frontier/tools/pressure_relief.py integration_action, claim_action; frontier/tools/frontier.py take_review, review_card

**What was asked:** take one. bench-text-corpus-fixed was taken by a sibling seconds before me, and frontier.py is held by frontier-damage-hardening, so I took this idea, whose fix lives only in pressure_relief.py.
**What I found:** the premise moved. #1681 made `take_review` acquire a PR whose exact-head card closes the claim (done, or dropped with pr 0 or N). The #1656 shape that prompted this claim is now a true take-review remedy, so the smooth-zone route of stop clauses (1)–(2) would itself be the false projection. The divergence that remains is narrower: `integration_action` never reads the head card. A head card that declares nothing (still open with no `pr = N`, or naming another PR) is projected eligible, and take_review refuses it. A live phase-less producer lease is judged by the master card's status rather than the head card's. `claim_action` still ignores `conflicts()` with live holds (clause 4).
**What changed:** narrowed the question (stop test untouched, read as above) and admitted the claim (idea -> open; 7 open of max 12).
**What's next:** implement under an ordinary claim: `observe` records the header claim's exact-head card; `integration_action` applies take_review's head-card predicate when observed; `claim_action` reports a conflicted claim as held.
**Caveats:** the general eligibility split (one predicate shared with take_review) is still preferable and still blocked on the frontier.py hold.
**Incidents:** none
**Retain obligations:** none | narrowed and admitted
**Utility:** 2 | keeps false CODE RED remedies from attracting the swarm, scoped to what master still gets wrong
