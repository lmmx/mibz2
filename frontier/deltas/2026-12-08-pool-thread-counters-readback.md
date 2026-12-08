claim: decoder-composition--pool-thread-counters
by: claude-code
outcome: done
evidence: receipts/bench-pool-thread-counters/20261208T112858Z-5ba9b1e5e431 (evidence be4033cb; bundle sha256 0504257c verified); pin 5ba9b1e5; frozen physical.py rescore reproduces outcome.txt; research/composition-probes/pool-thread-counters/{readback.md,findings.tsv}, also at research/pool-thread-counters 42a2372f

**What was asked:** lead 0 P1's readback (HANDOFF.md at research/pool-thread-counters a0f12201): the three H1 verdicts with shares and parts, traffic by role and part, scheduling, overhead; the operation, its cost in ms of the 16, and the paired test.
**What I found:** VALID. Contention (default window against window 9) DRAM-STALL-DOMINATES, +156.7 core-ms, invert 88%; matched (window 9 against the stream) NOT-STALLED-DOMINATES, +15.9 core-ms; context DRAM-STALL-DOMINATES. The walk's L2-miss stream is constant across arms; under seven active decoders its demand loads miss L3 6.8 times as often, +92.6 core-ms of DRAM stall.
**What changed:** lead 0 P1 carries the result and SCORE its 0 ms; hold released.
**What's next:** price removing the walk's L3 load misses at the default's concurrency (Open tables against a smaller-L2-miss-stream walk with the H1 pass); test B (queued in #2871) prices the waiting bytes.
**Caveats:** the 13 ms is a projection; the counters cannot say whose lines evict the walk's. Stream H2 pass overhead flagged (1.033), context only.
