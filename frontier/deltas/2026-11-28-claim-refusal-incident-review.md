claim: producer-identity-kind
by: claude-code
outcome: progress
evidence: frontier/tools/frontier.py `claim` (the `is held by` sys.exit); hold/release-0-5-19 17333d54 (23:36:05Z, session 603346917f57); incident reports 2026-11-28T230500Z-f3f81d, T230800Z-4f186d, T231500Z-a7c2e1

**What was done:** three receipts for the swarm's unreviewed `protocol-ambiguity` incidents, all `tracked` under `producer-identity-kind`. That claim's question now carries the wording fix as (c) and `verify` as (d), outside its frozen stop_test. No hold was taken: this is frontier data only, and the claim's code paths are held by `ship-completion-pressure` (#1341).
**What I found:**
- All three reports describe one defect. `claim`'s live-hold refusal reads `<id> is held by <kind> until <expiry>`. That is indistinguishable from success to a same-kind sibling that lost a same-second race. Two sessions misread it (230500Z, 231500Z), and one then passed `verify` with the session read off `lease.toml`.
- It recurred harmlessly in this session at 23:36:05Z on `release-0-5-19`: a seven-second race, and I read it correctly only because the line lacked "acquired".
- With 20 same-kind siblings and few takeable claims, every launch will produce such collisions. The owner's instance-identity decision on `producer-identity-kind` fixes the identity half. The wording half is a one-line change in the same function.
**What changed:** frontier/incidents/review-*.md (3), frontier/claims/producer-identity-kind.toml (question (c), (d); premises).
**What's next:** when #1341's hold releases `frontier/tools/frontier.py`, whoever takes `producer-identity-kind` implements the instance decision and, cheaply, `refused:` plus the holder's session on every refusal. Meanwhile, the rule that only a printed "acquired" counts is the guard.
**Incidents:** none
**Utility:** 1 | clears the swarm's incident pressure and puts a cheap fix where its owner will see it.
