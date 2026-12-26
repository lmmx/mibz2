# Forecast J: F, H and T joined (frozen before any code of the join)

The whole front end, from a block's first bit to what the constructor reads, two full blocks at a time: H's two lanes with T's tables, then F for the first block and F for the second.
All figures are model prices by the present rules, traced with `--vex-guest-chase=no`. Nothing is timed.

## The parts, as a mean of a full Wikidata block (thousands of cycles)

| | shipped | new | from |
|---|---:|---:|---|
| Huffman stage | 699 | 314 | 19 blocks and 19 pairs over the whole range of sizes, fitted to all 233 (`waves/pairing/mean.py`, `results/huffman-mean.txt`); largest miss 58 a block, 47 a pair |
| front | 795 | 438 | the red team's fit over 19 blocks, 232 blocks taken |
| symbols that waited | 0 | 4 | the red team's run of the front after a pair; a lower bound, the first forecast allowed 20 |
| **both** | **1,494** | **756** | |

Block 73 is not an average block: it is small for Huffman (652) and favourable to F (0.52). Earlier sums that used it as the mean are replaced by this table.

## Forecast

| | forecast | range |
|---|---:|---:|
| pair 73+75, both stages, both blocks (shipped 2,816) | 1,400 | 1,370-1,490 |
| mean over the file, a block | 756 | 740-830 |
| saved, a block | 738 | 660-755 |
| wall on x4 at ten workers by 0.0185 ms per 1,000 cycles, less 0.1 for the end of the file | 13.6 ms | 12.1-13.9 |
| **the same after the red teams' discount of a quarter: what to expect** | **10.2 ms** | 8-13.6 |

From 125.77 ms that leaves about 115 ms (112 to 118). The target of 83.88 ms is not reached by this change; the front end would then cost about 14 ms of the wall by the same rate.

## Rules

- Pair a full block with the next full block; pass over the tiny ones; stop pairing when a pair a worker is left.
- A lane that fails, a front that refuses, a block that is not admitted: the block goes the shipped way, with the shipped error.
- Stop: less than 600 saved a block over the sample, or any later stage dearer by more than 15 a block. Then find what moved before anything else.
- Kept beside it as the smaller change: one lane, no pairing (shipped order of work). The Huffman loop is then 430 and not 292.
- Exactness: the decoder copy's whole test suite, all corpora, damaged copies, both orders of the pair, one block of a pair damaged; the bytes, the errors and their order must equal the shipped decoder's.
