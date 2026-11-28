---
claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-28T230500Z-f3f81d.md, review-2026-11-28T230800Z-4f186d.md, review-2026-11-28T231500Z-a7c2e1.md; frontier/claims/lease-and-consolidation-freshness.toml item 4
---
**What was asked:** account for the three unreviewed `protocol-ambiguity` incidents `brief` listed (swarm `take one`).
**What I found:** one cause behind all three. `cmd_claim` refuses a live hold with `<id> is held by <kind> until <expiry>`: under a same-kind swarm that names the contender's own kind and an expiry one `--hours` ahead, and never says refused. Two sessions read it as success; one copied the winner's session off `hold/<id>`, and `verify` accepted it, because `mine()` only compares strings. Result: one consolidation written twice, no conflicting state.
**What changed:** item 4 added to `lease-and-consolidation-freshness` (refusals begin `refused:` and say `not acquired`; its own decision rule to be written before the change, since the claim's stop test is frozen). Three receipts, all `tracked`. Binding a session to its checkout is left to `producer-identity-kind` (owner chose independent instance).
**What's next:** `lease-and-consolidation-freshness` waits on `ship-completion-pressure`'s hold on frontier.py; its items 2 and 4 together close this class.
**Caveats:** no code changed; tracked is not resolved. The window before a consolidation PR exists is covered only by the hold itself.
**Incidents:** none
**Utility:** 1 | removes three unreviewed incidents from brief's pressure and gives the fix a home without a new claim.
