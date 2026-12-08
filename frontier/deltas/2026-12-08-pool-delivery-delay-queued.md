claim: decoder-composition--pool-delivery-delay
by: claude-code
outcome: partial
evidence: frozen recipe bench-pool-delivery-delay at claude/project-thread-ntxzrv 3daa2cdaf5fca64a12abf8e06b532e2770366407; Test (run 48048769153) and Miri (run 48048838009) passed at that pin; test A's receipt (receipts/bench-pool-concurrency-sweep/20261208T115234Z-9d445f31fbc9) is on evidence, meeting lead 0's gate

**What was asked:** queue lead 0's test B, frozen before data by the registering session, which could push only its own branch (hold question, 12:45Z handoff).
**What I found:** nothing timed yet. The pin and its green checks are as the handoff states.
**What changed:** one queue row for bench-pool-delivery-delay from claude/project-thread-ntxzrv; the ready tag is requested at 3daa2cda after this row merges.
**What's next:** whoever takes the receipt re-acquires decoder-composition--pool-delivery-delay, scores the bundle with the frozen `physical.py score` (research/composition-probes/pool-delivery-delay/ at 3daa2cda) and reads it back into lead 0 test B with the verdict as frozen, the ms of the 16 moved with standing, and whether P2 (direct placement) is licensed. Never rerun on a receipt alone.
**Caveats:** diagnostic only; no production path, adoption or release gate changes.
