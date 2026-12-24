# `bench-settled-front-ranks-i9` (exploratory lane)

Frozen before any i9 run. It decides only whether to propose this front for the pooled reader once #3940 is settled. It is never
acceptance evidence.

**Built:** the commit in `source-pin.txt` (#3940's head) plus `../settled-ranks.patch`, in a worktree of its own. **Arms:** one
binary, a run-time switch, order alternating, 2 s of rest before each decode, two code layouts.

**Cells:** pooled in-memory reader at 10 threads on Wikidata x4 and 1,200 distinct blocks (the primaries); the streaming reader's
default at 10 and at 4 threads; `decode` on one thread; `text` on the pool and on one thread.

| verdict | when |
|---|---|
| PURSUE | both primaries wholly below 0.98 in both layouts, and pooled `text` not wholly above 1 with its point over 1.015 |
| PURSUE AFTER TEXT REPAIR | the primaries pass and `text` does not |
| STOP | a primary wholly above 1, or none wholly below 1 |
| SMALL GAIN | anything else |

**Predictions.** Pooled 0.965 (0.95 to 0.98): the VM reads 0.92, and #3940's own gain roughly halved between that VM and the i9.
Streaming at 10 threads 0.995 (0.98 to 1.005), because its scanner is the longest station; at 4 threads 0.96. One thread 0.95.
`text` 1.00 to 1.03.
