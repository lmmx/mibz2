claim: decoder-composition--seq-rank-settle
by: claude-code
outcome: partial
evidence: research/composition-probes/seq-rank-settle-review/ (README.md, timings.txt), review 6496139119 on #4012 at c8bd0071

**What was asked:** the independent review of #4012: its producer dependency on #3940, B5 of the changed storage, errors, memory and timings; whether an i9 run is admissible after the pattern miss; and the registration if it is.
**What I found:** NOT FIT TO QUEUE `bench-seq-rank-settle-i9` at c8bd0071. B5: no objection to the storage or the reader's use of its block. The recipe pins #3940's producer at c92ce3b1, which #3940 replaced at 0918f871. The pinned one loses on small blocks on this reader too: Wikidata at `bzip2 -2` is 1.170 [1.162, 1.216] default and 1.173 [1.149, 1.221] aligned, and no registered input has small blocks. With the repaired producer it is 0.903 [0.862, 1.002] and 0.874 [0.869, 0.904].
**On the missed guard:** the VM verdict stays a miss (1.01563 against 1.015). It does not bar a separately registered transfer test under PERFORMANCE-POLICY 2b and 2c, which cannot decide adoption. The blocker is the producer, not the guard.
**What changed:** the review and this record. No `src/`, queue, registration, ready signal or change to #4012's branch.
**What's next:** the holder of decoder-composition--seq-rank-settle waits for #3940's i9 verdict, pins the producer it accepts, freezes a rule with `-1` and `-2` files, repeats the VM screen there, adds PERFORMANCE-POLICY 4a's missing statements, then asks for a review of what changed. The repaired producer's extra 512 KiB is zeroed again at each settled block on this route: 1.037 [0.996, 1.047] and 1.016 [0.985, 1.040] over the pinned one on x1, unresolved.
**Caveats:** one 4-CPU VM, summaries kept and not raw samples, 12 to 15 groups for small blocks. Five guards and default distinct were not re-timed. Miri ran the producer's two tests, not the whole reader.
**Incidents:** none
**Utility:** 3 | stops an i9 run of a superseded producer and finds the inputs its grid was missing
