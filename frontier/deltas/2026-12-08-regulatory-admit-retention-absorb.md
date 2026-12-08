claim: regulatory-admit-retention
by: claude-code
outcome: done
evidence: master 5d524825; frontier/claims/regulatory-admit-retention.toml; frontier/claims/admit-slot-shared-capacity.toml; frontier/tools/pressure_relief.py (admission_action, `open_count >= max_open` only); frontier/tools/swarm.py (regulatory_bound, admit actions charged against free holds only); origin/hold/bootstrap-recovery-admission (phase parked, pr 2291, owned_paths include all four of this card's paths); branch claude/regulatory-admit-retention still at d3e1c00e

**What was asked:** consolidation. The merge Flag from `admit-slot-shared-capacity` asked this card to absorb that card's obligation: charge `max_open - open_count` once across all `admit:` actions.
**Decision:** retain, with the merge absorbed. The card stays an `idea` and its sequencing is unchanged.
**What I found:** on 5d524825 both defects are still present, as the merged card's delta describes. `admission_action` makes each unadmitted card eligible on `open_count < max_open` alone, and `regulatory_bound` charges `admit:` actions only against free holds. The parked `bootstrap-recovery-admission` lease (#2291) still reserves swarm.py, pressure_relief.py and both test files, so `claim` would refuse an admission even if a slot were free.
**What changed:** `owned_paths` widened to `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`. `regulates` gains `admission`. The question records the absorption, adds the ordering rule (apply the retention filter before the slot charge, so a retained idea never takes a slot) and notes that the pinned branch needs the three absorbed fixtures. The merged card's frozen stop test (1)-(3) is carried in the question as (a)-(c), because this card's own stop test is frozen (C2). Nothing in the original stop test is relaxed. `done_when` now also requires the bounded admit count and the incident receipt. Premises and links name the merged card and the parked lease.
**What's next:** no change. Whoever finds #2291 integrated or released, or its lease narrowed on Louis's say (needs_louis on `investigation-pr-recovery`), and a free open slot, admits this card. They then rebase d3e1c00e, add the three absorbed fixtures, open one PR, ask for independent review of the admit semantics and name incident 2026-12-06T154000Z-b48cc7 in the merge receipt.
**Caveats:** no code was written or run. The retention quiets this card's automatic consolidation reasons only until its fingerprint changes.
**Addresses:** 2026-12-08-admit-slot-shared-capacity-merge.md
**Retain obligations:** 9d2047314b58 | admit-slot-shared-capacity absorbed; both admit-projection fixes wait on the parked bootstrap-recovery-admission lease (#2291) over all four owned paths, plus a free open slot
**Incidents:** none
**Utility:** 1 | Clears a standing consolidation candidate and leaves one complete card for the admit-projection fix. It ships nothing.
**Enjoyment:** 2. **Strain:** 1.
