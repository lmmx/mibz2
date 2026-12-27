# Results S and L: one admission question, and the fill by rows, for text and binaries (built, attacked, repaired)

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

## After the attack and the repair (27 December): these are the figures to use

The attack found no wrong row, answer or byte; six points, all right and all mended. Two changed the result:

- **A block that S made dearer is now three million cheaper.** Where the first pass refuses, its refusal is handed on, and blocks with a tenth to a seventh of their rows in long runs are counted too: rustc 163 11,414 to 7,784 (`rest` 3,214 to 109). One block of 863 (rustc 149) pays, 38.
- The fill's two halves no longer lie 4 KiB apart (a tile of 2,560 rows, built once, in place): the same price, and a third fewer loads that falsely wait for a store.

| k cycles, front to finish | shipped | S and L | S, L and R (`R-run-finder.md`) | |
|---|---:|---:|---:|---:|
| text 11 | 10,423 | 8,671 | **8,290** | -20% |
| text 5, 35, 45 | 9,966, 9,894, 10,126 | | 8,837, 8,793, 8,939 | -11 to -12% |
| text 21 | 10,717 | | 8,510 | -21% |
| cargo 11, 20 | 16,224, 14,933 | 14,977 | 14,976, 13,668 | -8% |
| cargo 33 | 10,825 | | 8,759 | -19% |
| rustc 3 | 11,505 | | 9,461 | -18% |
| rustc 40, 60, 100 | 16,569, 16,712, 16,026 | | 15,327, 15,430, 14,786 | -8% |
| rustc 163 | 11,414 | 7,784 | | -32% |

With a third level of 90 cycles: text 11 13,217 to 11,156, cargo 11 19,053 to 17,957. The fill itself: 762 for 1,432 on text 11, 1,369 for 2,598 on cargo 11 (878 and 1,527 with the slow level).

- Exact: 863 blocks of nine files, 2,706 made blocks, 14,472 damaged copies, 511 answers of the public calls, 352 unit tests; 11 planted faults, all caught (two only after the made strings had been mended).
- **Rust 1.80**: it did not build there (`avx` beside `avx2` for the assembly's operands, three library calls that are younger). Mended; the crate, the decoder's copy (dev and release) and, by programs that 1.80 built, 58,000 made and 13 real blocks of the fill, 2.4 M questions, 60,000 strings for the runs.
- A front that writes the heads itself, so that no fill is needed: tried in the one form that leaves the front alone. The walk pays 1,250 for the 330 to 920 it could save. Closed.
- Not done: the decoder's integration tests, a build for a processor without AVX2.
