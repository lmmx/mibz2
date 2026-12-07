claim: grothendieckian-synthesis--interval-cut-consumer-i9
by: claude-code
outcome: partial
evidence: research/synthesis/interval-cut-consumer-i9/README.md (frozen before any i9 timing); test_physical.py (5 scorer tests); two independent exact-head reviews on #2644 (970d8a78, 45516a12), no blocking issue; VM smoke on SHA-verified Wikidata x4: 932 four-lane replay blocks, 928 substituted, 0 fallbacks

**What was asked:** step 1 of the interval-cut emitter consumer handoff (#2616) and of `interval-cut-residual-builder`. That screen gave BUDGET g at exactly 7 of 9 pairs on a 4-vCPU host with 8 threads oversubscribed. Does it hold on the pinned i9 cell?
**What I found:** nothing has been timed yet, by design. The unchanged harness runs on Wikidata x4 (932 blocks), and children take 4 to 8 s each, so the replication fits in about 15 minutes.
**What changed:** added `research/synthesis/interval-cut-consumer-i9/` (registration, runner, scorer, tests) and recipe `bench-interval-cut-consumer-i9`. The recipe uses 10T unpinned on Wikidata x4 and 9 AB/BA process pairs × 3 reps, with the emitter test's 7-of-9 and g > 0 rule. VOID requires full routing (`replay_lanes == check_replay_lanes == record_admitted`) and residual substitution of at least 90%. C0 per block is reported for the builder probe. Queue row #2647 is merged, and `ready/bench-interval-cut-consumer-i9` is at 45516a12 via run-signal dispatch.
**What's next:** read the returned bundle with the frozen scorer and record the verdict here. If it REPLICATES, the builder probe is priced against C0 + g per block on this cell. If NO BUDGET, the interval form's emission route closes.
**Caveats:** a mechanism diagnostic only, not a decoder claim. The residual table is built in Record, outside the timed window. The builder's cost is the next question.
