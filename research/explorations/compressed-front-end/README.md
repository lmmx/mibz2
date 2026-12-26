# A new compressed-data front end

Status: exploratory, open. Research branch only; nothing here changes production code.

**Question.** Can the compressed bitstream produce exactly what the next decoding stage needs while
doing substantially less work: fewer serial steps, fewer state transitions, less intermediate data,
less cost for each selector? This looks at the interfaces between Huffman decoding, run expansion,
inverse MTF and Open's constructor, and not at faster bodies for the loops that ship.

**Reference and target.** Fresh public `decode_parallel`, Wikidata x4 (838,800,784 bytes), ten
unrestricted workers, i9-10900K: 125.77 ms measured, 83.88 ms wanted. Binaries and ordinary text are
secondary and reported apart. No i9 time is claimed here: no physical run belongs to this study.

`CONTINUATION.md` says what is done, what is next and how to resume. `BUDGET.md` holds the price list.
`CLOSED.md` holds the mechanisms not to repeat. `prices/` holds frozen forecasts, `results/`
measurements, `evidence/` the digests of the earlier research they rest on, `cfe/` the code.

## What a block demands

Captured from the pinned Wikidata x1 file (SHA-256 `82f65ace...29915`), mean of the blocks the
retained constructor takes (`results/census-wikidata.txt`):

| quantity | per block |
|---|---:|
| Huffman symbols | 106,773 |
| of them literals, one a run | 64,490 |
| of them run digits | 42,283 |
| payload bits | 399,729 |
| selectors | 2,136 |
| selector runs, neighbours with the same table joined | 806 |
| 10-bit lookups, 3 symbols at most | 50,991 |
| rows | 899,990 |
| rows kept in the rank queues | 113,657 |
| strips (runs over 16 rows) | 3,252 |

The constructor reads only this:

1. for each byte, the retained ranks of its thin rows, in order;
2. for each strip: its place between retained rows, how many retained rows of its byte precede it,
   its width and its byte;
3. each byte's totals (rows, thin, thick);
4. the retained rank of the primary row;
5. the alphabet, the CRC and the length bound.

MTF ranks, symbol positions, symbol counts and the column L itself are read by nothing. Run
elimination reads only items 2 and 3.
