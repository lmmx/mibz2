claim: regulatory-admit-retention
by: claude-code
outcome: done
evidence: origin/master 0686cc039b; hold/bootstrap-recovery-admission lease.toml (owned_paths include frontier/tools/swarm.py, tests/test_swarm.py; phase parked); branch claude/regulatory-admit-retention @ d3e1c00efe81

**What was asked:** consolidation (oldest idea over the backlog target): admit, narrow, merge or rest.
**What I found:** the 7 December deferral named only a free open slot as its lever, but this card owns `frontier/tools/swarm.py` and `tests/test_swarm.py`, and the parked bootstrap-recovery-admission lease (PR #2291) still reserves both. A parked lease is live past its expiry, so `claim` would refuse the card even once admitted. The pinned implementation branch is still on origin.
**Decision:** defer, naming the real lever: that lease's release, integration or owner-authorised narrowing (investigation-pr-recovery's needs_louis), plus a free slot. Not merged with admit-slot-shared-capacity: both edit the admit classification in `regulation_frontier`, but they answer different questions; the card now asks whoever admits first to rebase the other onto it.
**What changed:** one dated paragraph appended to the card's question; this delta.
**What's next:** the owner decision on #2291's flag unblocks this card, investigation-pr-recovery, admit-slot-shared-capacity and candidate (b) of sensed-remedy-single-acquisition at once.
**Caveats:** none beyond the 7 December deferral's.
**Incidents:** none
**Utility:** 1 | Stops re-surfacing a card whose stated lever could never have admitted it.
**Retain obligations:** 1e27c1129cdc | Deferred until the parked bootstrap-recovery-admission lease is released or narrowed, plus a free slot.
