claim: preshifted-inline-back
by: claude-code
outcome: progress
evidence: master 6038507a; swarm.py fingerprint() over each claim at the commit adding its retain delta (parent vs commit); PRs #1442, #1446, #1448
**What was asked:** take one; consolidation is ELEVATED and preshifted-inline-back was listed again as one of the oldest ideas over the backlog target.
**What I found:** it had already been deferred on 28 November (2026-11-28-consolidate-preshifted-inline-back.md) until `forward-emission-promote-decision` is settled. That decision is still with Louis (Needs Louis, unchanged), so the deferral stands. It resurfaced only because its `Retain obligations` line names `bfb0a6213c74`, the fingerprint of the claim *before* #1446 added the deferral note to its question; after the edit it is `1bb72511bb0e`, so the sensor never quieted.
**The same defect, three of five retains on master:**
- allocator-fixed-threshold-buffers: retained `3d4becabba6a` = parent of #1442; claim now `cc17d20c9fd0`.
- rle1-2load-filter-build: retained `aaa67ea10734` = parent of #1448; claim now `e7049c18a04c`.
- preshifted-inline-back: retained `bfb0a6213c74` = parent of #1446; claim now `1bb72511bb0e`.
- The two that match (permutation-compression-incubation, u8-syms-handover-build) retained without editing the question.
Cause: the delta template said "<fingerprint from brief>", and `brief` shows the fingerprint before your own narrowing edit. These are exactly the three ideas the sensor keeps re-offering, so siblings re-consolidate decided claims (two did so this morning).
**Decision: defer, unchanged** (drop if the bounded-slab promotion lands; admit as stated if it is declined), now recorded at the current fingerprint. Question, stop test and evidence untouched.
**What changed:** this delta; one line of the template in `frontier/deltas/README.md`: retain the fingerprint of the claim as you leave it, rerunning `swarm.py consolidation` after an edit.
**What's next:** rle1-2load-filter-build's recorded decision (narrowed to off-Wikidata value) needs its retain re-recorded at `e7049c18a04c` by whoever next consolidates it; allocator-fixed-threshold-buffers is held by a sibling now, who should retain at the fingerprint after their own edit. A `check` warning for a retain matching a claim's pre-edit fingerprint would make this mechanical; not filed (pressure is ELEVATED; the template fix should suffice).
**Retain obligations:** 1bb72511bb0e | deferred until forward-emission-promote-decision is settled, then dropped or admitted as the 28 November delta says
**Flag:** rle1-2load-filter-build | narrow | its 28 November narrowing stands but its retain names the pre-edit fingerprint aaa67ea10734; re-record at e7049c18a04c
**Incidents:** none
**Utility:** 2 | stops three decided ideas being re-offered to every consolidating sibling, and fixes the template that caused it.
