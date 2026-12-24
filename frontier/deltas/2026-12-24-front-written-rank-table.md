claim: decoder-composition--front-written-rank-table
by: claude-code
outcome: partial
evidence: research/composition-probes/front-written-rank-table/ (README.md, PREDICTIONS.md, prototype.patch, results/) on 9eaca3b5; production patch in src/runs.rs, src/bwt.rs, src/open.rs, src/placed/contiguous.rs

**What was asked:** make the fallback inversion cheaper on English Wikipedia articles, a secondary target by owner decision, by a mechanism other than composing table entries.
**What I found:** the MTF front can write the backward table itself, as byte and rank, with the bucket base added at each walk step. The run records and the fill go. The whole call is 0.901 [0.883, 0.919] at four workers and 0.960 [0.908, 1.014] at one on the pinned windows, output exact. Wikidata takes no such block and its kernel's instructions are unchanged. `text` does not gain (1.008 [0.977, 1.040] on a fresh call).
**What changed:** the direct `decode_parallel` route's fallback for blocks of at least 21 literals per 100 rows; new unsafe code in the AVX2 front and the walk, with tests.
**What's next:** the independent B5 review of the new unsafe code at the exact head. Then an i9 panel, after the existing candidates. The performance policy asks for a gain on Wikidata or `text`, which this has not shown, so adoption on a secondary target's gain alone is the owner's decision.
**Caveats:** one VM. Eight repeated calls on `text` in one process are 7% slower at four workers, traced to the allocator reusing less freed output, not to the kernel.
**Incidents:** none
**Utility:** 2 | about 10% off a four-worker call on the secondary target, not yet admissible as a default.
