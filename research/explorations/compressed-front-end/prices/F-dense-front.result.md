# Result F: dense literal front (built, attacked and repaired; the final figures are at the end)

Against `F-dense-front.md`, frozen at 02aa7023a and left as it was. Model cycles from traces of code that ran, each block after the block before it. Nothing was timed.

| | found | forecast | range |
|---|---:|---:|---:|
| block 73, cycles (shipped 797 k) | 418 k | 510 k | 460-580 k |
| slots (shipped 2,583 k) | 1,415 k | 1,750 k | 1,600-1,950 k |
| mispredicts (shipped 6,691) | 1,749 | 1,500 | 1,200-2,200 |

- **The forecast missed on the cheap side.** Two things were not foreseen: the room test became part of the addition that moves the cursor, and the same carry finds ranks of 32 and more, so there is one fused branch
  a literal; and strips are reached by a conditional move, not by a pass over the list.
- Thirteen blocks across the file: 10,956 k shipped, 6,060 k new, 0.55; best 0.52, worst 0.59. That is 377 k a block on average.
- In a copy of the decoder, with the shipped constructor reading its queues, the front of block 73 is 423 k against 789 k and the constructor costs the same (1,653 and 1,654 k): no work moved downstream.
- Exactness, as the builder reports it: all 431 Wikidata blocks, eight other files, 48 damaged copies of each, and some 278 k results on made blocks; no block taken that the shipped front refuses. The made blocks
  found one real bug that no corpus showed (a long opening run's rows), since repaired. All blocks decode with the right CRC in the decoder copy.
- 1,895 damaged copies are declined where the shipped front takes them. All hold a symbol outside the alphabet, which the Huffman stage cannot make.
- Open: no Miri (assembly); `short_of_rows` is not covered; blocks refused late have paid for a whole pass; unsafe code needs its review.

## Tracing

The builder found that Valgrind by default joins short untaken paths to the code before them, and the trace then lists instructions that did not run. Runs now use `VALGRIND_OPTS=--vex-guest-chase=no`. Traced again that way, the
Huffman prices (shipped stage 73; lean lanes, `u32 v4` and `u16 A2` on 73+75) move by at most 0.1% in the loops and 1% in the 21 k of header, so H's result and `compact-tables-reconciled.md` stand.

## The three together, by the model

Front 377-380 k and Huffman stage 372 k less a block (T's part is inside the second): about 750 k, 13.9 ms at the forecasts' rate of 0.0185 ms per 1,000 cycles, before any discount and without the cost of pairing blocks. The red
team discounted wave 1's undiscounted sum by about a quarter. **A model price, to be replaced by the join and then by a timing on the i9.**
Later: block means over the whole file are in `J-join.md`: 743 k a block for the three before what the join costs, 13.6 ms before any discount.

## The attack: stands

- **No wrong output, no wrong refusal, no bad access** on any admitted block with valid symbols: some 1.3 M made blocks aimed at the seams (alphabets of every size, ranks 30-34 and at the list's end, queues at their chunk ends, several
  multiples of 2^16, primary rows in and beside strips, the class borders within 3 rows), compared with the shipped front; memcheck with guards between all arrays; five planted faults caught. The decoder copy gives the right CRC on
  Wikidata, `librustc_driver`, `cargo` and text.
- **Price reproduces**: 417.0 k and 797.3 k; the null arm 797.6 k. It holds under perfect prediction, without cache misses, with a dearer restart and with the jump erratum.
- **Correction: block 73 is one of its best blocks.** Over 19 blocks the ratio is 0.52 to 0.59, and a fit gives 357 k for the mean of the 232 blocks it takes, 795 k down to 438 k: **6.6 ms and not 7.0**. Still above the forecast's 5.3 (4.0-6.3).
- `librustc_driver` and `cargo`, where the front is admitted: 0.63 to 0.68, since they have 3.5 to 4.7 thousand ranks of 32 and more a block, against 1.0 thousand on Wikidata. It takes 21 blocks of `librustc_driver`, 3 of `cargo` and none of text.
- Repairs asked for, none of them a fault found in a run: pointers derived so that the aliasing rules hold, a compile-time check of an alignment and of the slack in two arrays. With `short_of_rows` true it would cost about 16 k more.
- What is left in this form: at most about 12% (slots alone 354 k, perfect prediction 367 k). More must come from outside the loop.

## After the repair (final)

All six findings of the attack were confirmed and mended.

| | shipped | attacked form | final |
|---|---:|---:|---:|
| block 73, cycles | 798 k | 418 k | **413 k** (1,386 k slots, 1,846 mispredicts) |
| mean of the 232 Wikidata blocks it takes, by a fit over 32 priced ones | 793 k | 438 k | **433 k**: 361 k less, 6.7 ms by the forecast's rule |
| `librustc_driver` 155 | 911 k | 608 k | 505 k |
| `cargo` 36 | 1,154 k | 783 k | 666 k |
| block 73 inside the decoder, front | 789 k | 423 k | 417 k |
| the same, constructor | 1,652 k | 1,653 k | 1,657 k |

- A block with many deep ranks changes to 64 slots at a batch's end. The rule was fitted to the blocks at hand: every admitted block of the other files changes, no Wikidata block does.
- The kernel asks `admits` itself, because its memory safety rests on it. This is the outside audit's first finding (`J-reconciliation.md`).
- `J-join.md` has 357 k for F (795 to 438); this is 4 k better. **The frozen figure is not changed for it.**
- Exact on all corpus blocks and damaged copies, on some 600,000 made cases in eleven modes, and in the decoder copy. 19 of 22 planted faults caught; one of the others changes nothing and two each cover for the other.
- Block 270, the one Wikidata block that both fronts refuse, now costs 52 k before it is refused (36 k shipped).
- Open: no Miri; the unsafe code's review; the strip loop's fifteen registers (`pending/one-register-less.patch`).
