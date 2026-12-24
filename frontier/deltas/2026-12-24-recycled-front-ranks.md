claim: decoder-composition--recycled-front-ranks
by: claude-code
outcome: done
evidence: research/composition-probes/recycled-front-ranks/ (README.md, results/, candidate.patch), on master db20935f merged with #3940 at c92ce3b1

**What was asked:** find speedups that a constructor or route cost had ruled out and no longer does, and drive the best to a net gain.
**What I found:** three old stops whose limiting number has changed. The MTF front that feeds Open's first pass now costs about 0.82 ns a thin run (derived from #3940's stage table) where it cost 2.50 and had to cost under 2.1, so I gave it to the recycled-buffer workers (VM, 4 workers, the streaming decoder): 0.957 to 0.959 on Wikidata x1, 0.932 and 0.955 on a held-out file. The sequential reader, lending the buffer a block was settled in: 0.913 to 0.916 on x1, 0.953 to 0.958 held out. Both missed their frozen bar, an upper 95% bound under 0.97 in all four cells: **STOP, STOP**. Every interval of the deciding runs excludes 1. The third, Open's row cap, is #3935's.
**What changed:** the record, a patch, two dead-ends rows. No `src/` or queue change.
**Correction:** the first figures were meant for the in-memory pool and recorded as such. #3998 showed that the driver's simulated machine gets no pool, so they are the streaming decoder's. The STOP stands for that route and says nothing against the pool.
**What's next:** nothing here. #3994 owns the continuation: it measured about 0.92 on the pool, and #3998 replicated that.
**Caveats:** shared 4-CPU VM. The sequential primary was run twice: the first missed too, with intervals up to 11% wide, and the terms of the second were written before it. Guards were not timed.
**Incidents:** none
**Utility:** 2 | the streaming and sequential price of the front, with exact patches; the pool's price is #3994's.
