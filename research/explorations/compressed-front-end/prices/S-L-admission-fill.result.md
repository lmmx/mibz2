# Results S and L: one admission question, and the fill by rows, for text and binaries (built; attack under way)

Against `wave2-verdicts.md`, frozen before any code and left as it was. Model cycles in thousands inside a copy of the decoder, each block after the block before it. Nothing was timed. **Secondary targets, not part of J and not to be added to it.**

| | shipped | forecast | range | came to |
|---|---:|---:|---:|---:|
| S step 1, the first verdict passed on, text 11 | 1,134 | 500-670 less | | 610 less; no block changes route |
| S, vector count, both scans together | 1,134-1,657 | under 60 | | 38 on text 11, 40-55 elsewhere (57-82 with a third level of 90 cycles) |
| L, fill by rows, text 11 | 1,431 | 920 | 880-1,070 | **763**, below the range |
| L, cargo 11 | 2,598 | 1,650 | 1,600-1,900 | **1,370**, below the range |

Front to finish, S and L together:

| block | shipped | S and L | |
|---|---:|---:|---:|
| text 11 | 10,421 | 8,660 | -17% |
| text 21 | 10,717 | 8,872 | -17% |
| text 45 (asked nothing) | 10,126 | 9,267 | -8% |
| cargo 11 (asked nothing) | 16,223 | 14,995 | -8% |
| cargo 33 | 10,825 | 8,748 | -19% |
| rustc 3 | 11,505 | 9,450 | -18% |
| rustc 60 (asked nothing) | 16,712 | 15,462 | -7% |

- Nothing moved downstream: front, walk, rest and finish keep their prices to about 1%.
- L leans on the third address port and on the store buffer. With a third level of 90 cycles its gain on text 11 falls from 668 to 571 and on cargo 11 from 1,228 to 1,093. **At ten workers it is therefore less sure than S.**
- L is used from one record in 12 rows and 4,096 rows on. The line rests on six blocks.
- Exact, as its builder reports it: 863 blocks of nine files, 595 M rows, 447,000 caps about each block's own totals, 11.9 M made cases, 2,118 damaged copies, 352 unit tests. The hole found on paper (a carry sought before the tile) is closed.
- With W (`W-traced-windows.result.md`) the three were priced in different copies. **Their sum has not been measured and is not claimed.**
