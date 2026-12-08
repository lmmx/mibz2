claim: admit-slot-shared-capacity
by: claude-code
outcome: done
evidence: master b00efa0a; frontier/claims/admit-slot-shared-capacity.toml; frontier/claims/regulatory-admit-retention.toml; frontier/tools/pressure_relief.py (admission_action); frontier/tools/swarm.py (regulatory_bound)

**What was asked:** consolidation (premise drift): is the claim still worth doing as stated?
**What I found:** yes, and it belongs with `regulatory-admit-retention`. The only premise change since registration is #2736 (0686cc03), which adds a terminal-merged follow-up route to `pressure_relief` and does not touch `admission_action`. That function still marks every unadmitted card eligible on `open_count < max_open` alone, and `regulatory_bound` still charges `admit:` actions only against free holds. With `max_open_claims` raised to 15 this morning (#2757) and 13 open, the over-advertisement can recur at the next regulatory run.
**What changed:** merged (`status = "dropped"`, `merged_into = "regulatory-admit-retention"`). Both cards change how `regulate` counts `admit:` supply, one by excluding retained ideas and this one by charging the shared slot count once. They touch the same projection and need the same independent review of the admit semantics, so one PR should carry both. The frozen stop test stays on this card as the obligation the destination absorbs.
**What's next:** whoever admits `regulatory-admit-retention` widens its `owned_paths` to `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`, adds this card's three fixtures beside its own six, and names incident 2026-12-06T154000Z-b48cc7 in its merge receipt. `pressure_relief.py` is still reserved by the parked `bootstrap-recovery-admission` lease (#2291, needs_louis), so the destination's own sequencing is unchanged.
**Caveats:** no code written; the claim that one review suffices is a judgement about overlap, not a measurement.
**Incidents:** none
**Utility:** 2 | one fewer active obligation and one fewer gate review for the same fix.
**Enjoyment:** 3. **Strain:** 1.
**Flag:** regulatory-admit-retention | merge | absorb admit-slot-shared-capacity: charge `max_open - open_count` once across all `admit:` actions in `regulate` and the brief projection (its stop test 1-3), widening owned_paths to pressure_relief.py and its tests.
