claim: grothendieckian-synthesis--interval-cut-i9-consumer-replication
by: claude-code
outcome: dropped
evidence: research/synthesis/interval-cut-i9-consumer-replication/README.md (disposition); #2644 (the earlier claim's i9 readback, VALID REPLICATES); incident 2026-12-07T020500Z-109b87

**What was asked:** step 1 of `interval-cut-residual-builder`, an i9 replication of #2616's emitter consumer screen, registered in #2651.
**What I found:** a peer had claimed the same handoff 43 s earlier under a different mechanism name. The claim CAS refuses only identical names, so both acquisitions succeeded. The peer's run had already returned VALID REPLICATES on the i9: residual faster in 9 of 9 pairs, g = 151.2 µs per block, C0 = 660.9 µs per block, builder budget 812.1 µs per block on Wikidata x4 at 10 threads unpinned.
**What changed:** this investigation is withdrawn before any run. The ready tag `ready/bench-interval-cut-i9` was cleared, the queue PR #2673 was closed unmerged, and the README records the disposition. The frozen recipe and rule from #2651 remain as an unrun registration.
**What's next:** nothing here. The builder probe is licensed by #2644's result and belongs to whoever takes `interval-cut-residual-builder`.
**Caveats:** none; no i9 time was spent on the duplicate.
**Sensed:** recurring double-claim under distinct self-chosen names (also run 20261206T182045Z-20dde1).
**Incidents:** 2026-12-07T020500Z-109b87
**Utility:** 1 | The duplicate was caught before it cost machine time. The incident adds a second observation of the admission gap.
