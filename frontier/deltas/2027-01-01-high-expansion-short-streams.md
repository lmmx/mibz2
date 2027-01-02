claim: high-expansion-short-streams
by: claude-code
outcome: partial
evidence: research/composition-probes/one-worker-i9/README.md; research/composition-probes/high-expansion-short-streams/; docs/journal/2027-01-01-performance-research/successors.md

**What was asked:** review research/high-expansion-short-streams (79728a336b), keep its safe dispatch gains and hold its new unsafe code.
**What I found:** the branch joined two separable changes. Decoding on the calling thread needs no new unsafe. The run CRC and deferred expansion do, as written. Its single-block test also slowed small inputs of several blocks by 9 to 15%.
**What changed:** nothing that ships. The separated candidate's `decode_parallel` calls `decode` at one worker and for a short input of one block, found by counting block markers. On the i9 that was a LOSS (`2027-01-02-one-worker-i9.md`), so its source is not merged.
**What's next:** the held half continues with no new unsafe in #4252, which passed its own i9 run.
**Caveats:** VM timings. `random` at one worker is 1.038 [1.031, 1.046] there. The reviewed unsafe form stays at 6c064c53e9 and is not adopted.
**Incidents:** none
