claim: decoder-composition--pool-concurrency-sweep
by: claude-code
outcome: handoff
evidence: ready/bench-pool-concurrency-sweep at 9d445f31fbc98e0f12dddd315ec21eed2b94ed85 (run-signal.yml run 48053170502, 8 December 11:47Z; confirmed by ls-remote); Test (run 48048984204) and Miri (run 48048988628) passed at that pin; queue row merged in #2839 (c2aaaa6f)

**What was asked:** lead 0's test A, frozen before data, then queued.
**What I found:** nothing timed yet.
**What changed:** the ready tag is set at the frozen pin; the workstation runs bench-pool-concurrency-sweep from branch claude/project-thread-u1r6w4 once. Hold released.
**What's next:** whoever takes the receipt re-acquires decoder-composition--pool-concurrency-sweep, rescoring the bundle with the frozen `physical.py score` (research/composition-probes/pool-concurrency-sweep/ at 9d445f31), and reads it back into lead 0 with the verdict categories as frozen, the ms of the 16 moved with standing, and the operation the result puts the cost on. Never rerun on a receipt alone.
**Caveats:** the byte limit may keep the sweep's top below the default's concurrency; the frozen rule then says OUT-OF-RANGE.
