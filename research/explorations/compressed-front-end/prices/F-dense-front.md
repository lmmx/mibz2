# Forecast F: the dense literal front (frozen before any code)

Replaces `runs::ranks::try_front` (bitmaps and front) for the blocks it admits; same result for the constructor.
Block 73 of Wikidata, `kern`'s `price` and `sim` by the present rules. Shipped: 798 k cycles, 2,583 k slots, 6,753 mispredicts.

| | forecast | range |
|---|---:|---:|
| cycles | 510 k | 460-580 k |
| slots | 1,750 k | 1,600-1,950 k |
| mispredicts | 1,500 | 1,200-2,200 |
| saving at ten workers on x4, by 0.0185 ms a 1,000 cycles | 5.3 ms | 4.0-6.3 ms |

By part: structure and compaction 90 k; append loop 320 k; strips 65 k; bookkeeping, careful batches and admission 35 k.

Stop: above 620 k after an honest second try. Keep as a success of the mechanism but not of the forecast: 580-620 k.
Exactness: every block of Wikidata and the other corpora, and damaged copies of each: the same ranks, strips and totals, or a refusal
where the shipped front refuses. A refusal alone is allowed on damaged input only.
