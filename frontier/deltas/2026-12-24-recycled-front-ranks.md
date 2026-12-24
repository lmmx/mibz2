claim: decoder-composition--recycled-front-ranks
by: claude-code
outcome: done
evidence: research/composition-probes/recycled-front-ranks/ (README.md, results/, candidate.patch), on master db20935f merged with #3940 at c92ce3b1

**What was asked:** find speedups that a constructor or route cost had ruled out and no longer does, and drive the best to a net gain.
**What I found:** three old stops whose limiting number has changed. The MTF front that feeds Open's first pass now costs about 0.82 ns a thin run (derived from #3940's stage table) where it cost 2.50 and had to cost under 2.1, so I gave it to the recycled-buffer workers (in-memory pool, VM, 4 workers): 0.957 to 0.959 on Wikidata x1, 0.932 and 0.955 on a held-out file. The sequential reader, lending the buffer a block was settled in: 0.913 to 0.916 on x1, 0.953 to 0.958 held out. Both missed their frozen bar, an upper 95% bound under 0.97 in all four cells: **STOP, STOP**. Every interval of the deciding runs excludes 1. The third, Open's row cap, is #3935's.
**What changed:** the record, a patch, two dead-ends rows. No `src/` or queue change.
**What's next:** nothing here before #3940 merges. After that both paths are small and add no `unsafe`; one i9 run with its own rule could price them. Separately, the shipped sequential reader zeroes its scratch again for each large block after a small one, about 181 MB on x1 (210 MB out).
**Caveats:** shared 4-CPU VM. The sequential primary was run twice: the first missed too, with intervals up to 11% wide, and the terms of the second were written before it. Guards were not timed.
**Incidents:** none
**Utility:** 3 | two priced, exact patches ready for an i9 decision, and a reason x1 overstates sequential gains.
