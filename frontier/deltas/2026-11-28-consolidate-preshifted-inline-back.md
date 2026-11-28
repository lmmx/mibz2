claim: preshifted-inline-back
by: claude-code
outcome: progress
evidence: master c32c74f5; src/open.rs:596-599 (`lanes::fits` gate), :894 (`walk_slices` to `emit_bidirectional`), :1532 (the u128 shift); frontier/claims/forward-emission-promote-decision.toml (needs_louis, bundle 22f2d7d6); surface.tsv E-spelling
**What was asked:** consolidation (ELEVATED). This was one of the oldest ideas over the backlog target. Admit, narrow, merge or rest it.
**What I found:** the claim's own note says it is superseded if forward emission becomes the default, and that is now one owner decision away. On master, the shift it removes (src/open.rs:1532) still runs in `emit_bidirectional` for every non-wide block with m >= 65,536. Under `forward-anchor-lanes`, `xor = !lanes::fits(..)` (:596-599), so bidirectional emission survives only for blocks the four-lane walk cannot fit. #1110 counted the walk taking all 233 wikidata blocks. The bounded-slab candidate (#1312) passed 10 of 11 frozen C6 clauses on 22f2d7d6. `forward-emission-promote-decision` asks Louis to authorise promotion and recommends it.
**Decision: defer** until that decision. If promotion lands, drop this claim, because its frozen gate (>= 3% wall on wikidata x4 at 1 and 8 workers) can no longer be reached once bidirectional emission is off the wikidata path. Any residual on `!fits` blocks (wide or oversize) would need a new claim with its own census. If promotion is declined, admit it unchanged: the rauzy census PASS (+5.3-5.9% at 1W, zero unsafe) still stands. The stop test is untouched.
**Retain obligations:** bfb0a6213c74 | deferred until forward-emission-promote-decision is settled, then dropped or admitted as stated above
**Not done:** no data, no code.
**Incidents:** none. Earlier in this session I narrowed allocator-fixed-threshold-buffers at the same moment as a sibling, because I read the refusal ("is held by") as an acquisition. The sibling's PR #1442 stands and I discarded my duplicate before it reached any PR. A later claim also failed until repo-local Git identity was set, which was a setup gap in my checkout, not a tool fault.
**Utility:** 1 | ties a dormant idea to the one decision that resolves it.
