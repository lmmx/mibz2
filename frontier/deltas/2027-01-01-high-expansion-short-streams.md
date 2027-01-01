claim: high-expansion-short-streams
by: claude-code
outcome: partial
evidence: research/composition-probes/one-worker-i9/README.md; research/composition-probes/high-expansion-short-streams/; docs/journal/2027-01-01-performance-research/successors.md

**What was asked:** review research/high-expansion-short-streams (79728a336b), keep its safe dispatch gains and hold its new unsafe code.
**What I found:** the branch joined two separable changes. Decoding on the calling thread needs no new unsafe. The run CRC and deferred expansion do, as written. Its single-block test also slowed small inputs of several blocks by 9 to 15%.
**What changed:** `decode_parallel` calls `decode` at one worker and for a short input of one block, found by counting block markers. bench-one-worker-i9 is registered, not queued.
**What's next:** independent review, then one i9 run. The held half has a safe design to test: an integer-multiply run CRC takes 22.5 ns a run on the VM, where the bit loop takes 89.6.
**Caveats:** VM timings. `random` at one worker is 1.038 [1.031, 1.046] there. The reviewed unsafe form stays at 6c064c53e9 and is not adopted.
**Incidents:** none
