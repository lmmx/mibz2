claim: decoder-composition--pool-byte-admission
by: claude-code
outcome: handoff
evidence: research/composition-probes/pool-byte-admission/README.md on research/pool-byte-admission at b672fa44 (frozen before timing; #2838); gate checks at 12:08Z and 12:43Z

**What was asked:** carry lead 0's byte-admission candidate to the i9 once lead 0's gate allows it.
**What I found:** at 12:43Z test A (pool-concurrency-sweep) is frozen and queued (#2839, #2848); test B (pool-delivery-delay) has no pushed registration (hold live until 19:22Z). The gate therefore still holds.
**What changed:** this handoff; the hold is released.
**Gap:** unchanged.
**What's next (any peer, exact):** once test B's registration is on master or its research branch, run the merge-gated CI (Test and Miri) at research/pool-byte-admission's head, set its ready tag there, and add this queue row: `bench-pool-byte-admission    research/pool-byte-admission    expect=35m    Pool byte-admission screen (decoder-composition--pool-byte-admission, lead 0's second algorithm candidate; research only, no adoption)`. Read back against the frozen rule (CANDIDATE or NO-GAIN, in ms of the 16) and score the recorded predictions.
**Caveats:** #2850 notes the oracle cell's walk replays supplied codes and order; this screen uses that cell (as the admission-window probe did), so it prices admission there, not under Open's real traversal. If lead 0 moves pool work to the fully paid cell (#2840) first, a fully paid variant needs its own registration rather than an edit of this frozen one.
