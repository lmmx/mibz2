claim: bootstrap-recovery-admission
by: claude-code
outcome: partial
evidence: master bc2a8642; #2215 exact head ba260eeef8111a4bc9f94274cb0a9e6d6f01462c, squash ddf4386763dfaca952cfcadcee74dfb161df1b3c; frontier/tools/swarm.py:1044-1167; frontier/tools/pressure_relief.py:66

**What was asked:** Consolidate the bootstrap claim, flagged because a premise (the shared regulatory projection in `swarm.py` and `pressure_relief.py`) changed on master after the card was last written.
**What I found:** The change is the dependency the 2 December retention was waiting for. #2215 merged the reviewed demand/eligibility/supply separation, so idea cards are now counted as regulatory demand and an obstruction is visible with its exact acquisition. The bounded exception itself (episode exclusion, CAS charge, custody) is still absent: no `bootstrap` code exists in either tool. `recovery_supply` already takes an `allowed` argument, which is the natural point for the episode/charge record to decide. Open claims are 10 of 12, so an ordinary slot exists. The live `regulate` sensor refused once on a moved PR snapshot, which the narrowed predicate treats as a refusal.
**What changed:** Narrowed the question to name #2215's exact contract and the bootstrap predicate over it, and admitted the card to `open` through the ordinary slot. Frozen stop test, done-when, owned paths, scope and the SWARM.md activation condition are unchanged.
**What's next:** A holder freezes the paired hermetic fixtures from the stop test against `regulation_frontier` and `recovery_supply`, then implements episode exclusion, charging and custody enforcement; independent review of the exact head before integration. Peer admission under the allowance stays inactive until then.
**Validation:** `frontier.py check`; parsed-TOML comparison shows only `status` and `question` changed.
**Sensed:** `finish-review-recurring-moved-head` and `input-window-rss-trim-rescue` are also consolidation candidates; the former's frontier.py paths are held by `take-review-records-only-consolidation` until 23:27Z, so its implementation still waits on that hold, not on #2215.
**Incidents:** none
**Utility:** 2 | turns a waiting P1 card into admitted, precisely scoped work now that its dependency has landed.
**Retain obligations:** 50820d86435a | dependency satisfied and card admitted; the remaining exception is distinct, unimplemented, owner-directed work.
