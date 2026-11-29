claim: takeable-honours-live-holds
by: claude
outcome: done
evidence: master 67389e87; frontier/claims/brief-take-path-conflicts.toml (#1589, 13:39Z) and frontier/claims/takeable-honours-live-holds.toml (#1583, 13:33Z); origin/build/brief-take-path-conflicts 53260b5f (diff +14 frontier.py, +16 test_frontier.py)

**What was asked:** one consolidation decision. Brief listed both claims as P1 takes, side by side.
**What I found:** they are one obligation. Both were opened from the same 13:30Z replay on master 5bd8e3b9, six minutes apart. They name the same cause: brief's `take` comprehension never calls `conflicts()`, and `claim` does. They own the same two paths, and both wait on the frontier.py hold. Only brief-take-path-conflicts has a preserved patch: `conflicts()` over each take candidate, hits moved to an "Open but blocked by a live hold's paths" section, plus a hermetic test. The patch does not cover four of this claim's stop-test items: (1) the hold's holder and expiry in the waiting row; (3) an expired or released hold returning the claim to the take list; (5) a failed strict hold read reported as unverified; and the same rule in `pressure_relief`'s remedies.
**What changed:**
- takeable-honours-live-holds: `status = "dropped"`, `merged_into = "brief-take-path-conflicts"`. Its question, frozen stop test and delta stay as evidence.
- brief-take-path-conflicts is unchanged, and its frozen stop test is not edited. The Flag below names what it should absorb.
**What's next:** whoever takes brief-take-path-conflicts once frontier/tools/frontier.py is free should rebase 53260b5f and add the four items above as tests. Until then brief lists one false P1 take instead of two.
**Incidents:** none
**Utility:** 1 | removes a duplicate P1 obligation and carries its extra cases onto the surviving patch
**Flag:** brief-take-path-conflicts | merge | absorb takeable-honours-live-holds' stop-test items (1) holder and expiry shown, (3) expired or released hold returns the claim, (5) strict-read failure reported as unverified, and the same conflicts() rule in pressure_relief remedies
