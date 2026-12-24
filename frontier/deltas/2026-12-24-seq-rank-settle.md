claim: decoder-composition--seq-rank-settle
by: codex
outcome: partial
evidence: research/composition-probes/seq-rank-settle/ (PLAN.md at 69aba5f74, RESULTS.md and verify.py), bench/cooperative/bench-seq-rank-settle-i9.json

**What was asked:** Can a calling-thread reader skip the records and first pass and settle directly in its consumed block, paying for construction, rejection, verification and delivery?
**What I found:** On one pinned Xeon 8573C VM thread against db20935f, 64 KiB Read through EOF took 0.914 [0.894, 0.958] / 0.916 [0.864, 0.966] on Wikidata x1, default / JCC-32B. The distinct prefix took 0.928 [0.909, 1.053] / 0.944 [0.871, 0.970]. Peak x1 rose about 1.4%. Aligned pattern missed the 1.015 local line at 1.01563 [0.997, 1.029]. No guard interval excludes one. Only one of four matched comparisons isolates an incremental settlement gain.
**What changed:** A temporary overlay with #3940's proposed front at c92ce3b1, direct reader ownership and lazy rank state. Merged #3628 gives zero saving on this route. Swap-before-eligibility STOP recorded. Added seq-rank-settle-i9-queue at idea. No src/, default or queue change.
**Caveats:** On the VM both layouts matched decompressed bytes and the 1,024-edit error transcripts. 336 library tests, 2,041 read-api fuzz cases and two focused Miri tests passed. The tests do not discharge independent B5.
**What's next:** Preserve the local miss. The one-thread transfer plan tests the standard file reader, including hashing, against stock. No experimental fast lane or parallel work. The exact run pin needs its own validation row under queue ownership, recipe CI and independent review before any queue-only append. Read the complete bundle by i9/README.md. Reassess with #3940 before proposing a production port. #3989's worker-buffer loan and #3994's pool or plain walk are separate.
**Sensed:** Cold input preparation exposed that moving the compiled cache broke ab gen's embedded Cargo directory. Keep its final path and regenerate all six guards from the published build during dry validation.
**Incidents:** none
**Utility:** 3 | Measured end-to-end prototype and an isolated failure on expanded blocks.
