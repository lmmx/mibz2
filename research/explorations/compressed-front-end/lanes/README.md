# Lanes: a block's Huffman symbols for half the cycles

Candidate H of `../prices/H-lean-lanes.md`: the Huffman stage from a block's first bit to its symbols, for one block, or for two or three
blocks in one loop. Same symbols, end bit and error as the shipped stage. Model cycles a block (`../sim`), Wikidata blocks 73 and 75:

| | shipped | one lane | two lanes | three lanes (71, 73, 75) |
|---|---:|---:|---:|---:|
| lookup loop, run ends, long codes | 571 k | 418 k | 260 k | 221 k |
| forecast, range | | 460 k, 430-510 | 305 k, 285-350 | none |
| header, selectors, code lengths | 15-19 k | 11 k | 11 k | 11 k |
| tables, as shipped | 62-66 k | the same | the same | the same |
| stage with the shipped tables' cost | 652 k | 493 k | 335 k | 296 k |
| forecast | | 540 k | 385 k | none |
| stage with the builder of `../tables`, as run | | 438 k | 280 k | 241 k |

No time was measured. These are the simulator's cycles for an i9-10900K, from traces of the code that ran.

## How it works

`src/head.rs` reads the header. The selectors come as runs: 57 bits at a time become two masks (first ones, and the zeros that end them), and each
run costs one move of the table order (`vpermd`). Code lengths come up to four at a step from a 256-entry table.

`src/tree.rs` is the table. `Build` is the interface for a builder: code lengths in, a `Tree` out. `Plain` is a slow one written from the
format's definition; `with-tables/` puts in the fast one of `../tables`. A root entry (10 bits) is a `u32`: bits used and number of symbols in the low byte, up to
three symbols above it. An entry that is not one to three literals has a zero low byte.

`src/lanes.s` is the loop for one lane and for two, `src/three.s` for three. What makes it lean:

* **One sum.** The place of the next symbol (from the run's end) and the bits used share a register, `place * 64 + bits`. One `add` of the
  entry's low byte moves both. It counts up from below zero, so the same `add` carries at the run's end: no compare, and no second branch.
* **An odd entry stands still.** Its low byte is 0, so nothing moves, and the next lookups find it again. One test in four lookups is enough.
  Codes of 11 to 20 bits then go through a second level, symbol 256 is noted, and the end of block or a missing code leaves the loop.
* **No tail.** A lookup may take one or two symbols past the run's end. Their bits are given back from their own code lengths, by two `cmov`s, and
  the next run begins at the exact bit in the middle of the batch.
* **No staging buffer.** Lookups store 4 bytes straight into the block's symbols.
* **The table's address carries the shift.** Tables are 256-aligned; address + 54 is used, so `shrx` by it leaves the ten index bits.
* **`bswap` and not a shift** takes the low byte off the symbols: shifts and branches share ports 0 and 6, which are what is short.

`src/lanes.rs` sets lanes up and takes over at the exits. A run that might read past the input's end is cut to the groups that fit, and the last
groups are read a symbol at a time. With several lanes the others go on after one ends or fails. A block found unsound is read again
by the shipped stage from its first bit, which then names the error; so a refusal is the shipped one.

## How the trace differs from an ordinary pair of lanes

The earlier pair (`drive_pair_u32_bmi2`, `docs/notebook/2026-12-02-scanner-u16-two-lane/probe`) was built and traced for this, on blocks 69, 71, 73 and 75
in its rolling order, with marks round its loop. A block, on average:

| | shipped, one lane | earlier pair | this pair |
|---|---:|---:|---:|
| cycles | 571 k | 488 k | 260 k |
| slots | 1,113 k | 1,248 k | 563 k |
| slots a lookup, everything in | 22 | 25 | 11.4 |
| mispredicts | 2,890 | 2,834 | 1,396 |
| mispredicts a run end | 4.0 | 3.9 | 2.0 |
| tail loop | yes | yes | none |

(Shipped: block 73 alone. By these cycles the earlier pair saves about 0.13 of the stage; it was measured at 0.08 to 0.11 on a VM, so the model is not far off there.)

A lookup is 8 slots and a refill with its test 11 in four lookups: 10.75. Of this pair's 2.0 mispredicts a run end, 1.0 is the
run's end itself (1,461 for 1,424 ends) and 0.9 the test for odd entries, which is the long codes.

## Prices

Thousands: cycles / slots / mispredicts. "Rest" of the shipped stage is header and tables. `Plain`'s tables cost 265 k a block and are left out. Pairs and threes are the sum of their blocks.

| block | symbols | shipped loop | shipped rest | one: loop | one: header |
|---|---:|---:|---:|---:|---:|
| wikidata 69 | 112,907 | 621.9 / 1211.9 / 3.2 | 79.6 / 192.7 / 0.9 | 454.9 / 620.5 / 1.6 | 11.2 / 29.6 / 0.1 |
| wikidata 71 | 100,467 | 540.5 / 1060.2 / 2.6 | 87.4 / 196.1 / 1.2 | 400.0 / 547.3 / 1.3 | 10.5 / 26.4 / 0.1 |
| wikidata 73 | 104,353 | 570.9 / 1112.9 / 2.9 | 81.0 / 188.0 / 1.0 | 418.6 / 571.2 / 1.5 | 10.6 / 26.8 / 0.1 |
| wikidata 75 | 102,662 | 548.3 / 1076.0 / 2.7 | 80.4 / 186.2 / 1.0 | 404.6 / 554.8 / 1.3 | 10.9 / 26.4 / 0.1 |
| wikidata 77 | 108,049 | 579.0 / 1141.5 / 2.7 | 88.2 / 200.4 / 1.1 | 431.0 / 591.6 / 1.3 | 10.6 / 26.7 / 0.1 |
| text 10 | 339,309 | 2049.3 / 3794.8 / 14.7 | 184.1 / 483.0 / 1.6 | 1423.5 / 1873.4 / 7.9 | 38.1 / 110.2 / 0.3 |
| text 11 | 321,061 | 1934.2 / 3582.3 / 14.2 | 187.0 / 495.8 / 1.6 | 1345.6 / 1776.1 / 7.3 | 38.6 / 112.5 / 0.3 |
| cargo 10 | 633,913 | 6602.9 / 11690.3 / 45.3 | 238.6 / 683.6 / 1.5 | 4333.4 / 5477.2 / 34.5 | 57.6 / 169.9 / 0.5 |
| cargo 11 | 606,719 | 6352.1 / 11254.5 / 43.9 | 242.6 / 698.6 / 1.5 | 4184.6 / 5282.0 / 33.2 | 58.4 / 172.4 / 0.5 |
| random 10 | 899,923 | 8870.9 / 17134.1 / 12.9 | 287.5 / 874.5 / 1.0 | 7030.4 / 10053.7 / 10.8 | 80.0 / 244.1 / 0.7 |
| random 11 | 899,929 | 8979.7 / 17737.8 / 15.0 | 358.0 / 1095.4 / 1.2 | 7059.7 / 10195.1 / 10.3 | 101.4 / 314.5 / 0.9 |

| together | shipped loops, summed | loop | header |
|---|---:|---:|---:|
| wikidata 69 + 71 | 1162.4 | 562.8 / 1167.4 / 2.9 | 22.6 / 55.8 / 0.2 |
| wikidata 73 + 75 | 1119.2 | 519.8 / 1125.6 / 2.8 | 21.4 / 53.1 / 0.2 |
| wikidata 77 + 79 | 1132.4 | 535.3 / 1156.9 / 2.5 | 21.1 / 50.5 / 0.2 |
| text 10 + 11 | 3983.5 | 1923.8 / 3646.4 / 15.1 | 75.4 / 222.6 / 0.7 |
| cargo 10 + 11 | 12955.0 | 5854.3 / 10779.0 / 67.3 | 117.1 / 343.7 / 1.1 |
| random 10 + 11 | 17850.6 | 9348.1 / 20330.8 / 27.1 | 194.6 / 599.8 / 1.7 |
| wikidata 71 + 73 + 75 | 1659.7 | 664.2 / 1834.0 / 4.1 | 32.0 / 79.5 / 0.3 |
| text 10 + 11 + 12 | not run | 2666.6 / 6225.5 / 23.9 | 114.2 / 338.1 / 1.0 |

The builder of `../tables`, run in `with-tables/`: 9.8 k for block 73, 18.7 k for 73 + 75, 27.6 k for 71 + 73 + 75.

Two runs of one program differ by up to 0.5 per cent. The cargo and random prices are from earlier builds with the same loop source.

## Exactness

`check file` compares with `mibz2::cfe::Stage` the symbols, the places of symbol 256, checksum, origin, alphabet, end bit, and for a refusal the shipped error and bit. Each input
ends at a page that may not be read. Every block of Wikidata and of text, cargo, random, records, runs, pattern and onebyte
was read in the file, cut out alone, with one other block, and with two others, in any lane: 8,316 readings, all taken by the loops, none by asking the shipped stage.
Damage of ten kinds (bits flipped in header, selectors, lengths, symbols; ends cut; stretches overwritten; noise), a third alone, a third in a pair, a third in a three with sound blocks,
and every length less 0 to 199 bytes for each 40th block: 36,826 spoilt copies and 3,118 cuts. With the sound blocks beside them that is
49,511 readings taken by both and 27,259 refused alike.

`check odd` writes blocks with random codebooks (3 to 258 symbols, two to six tables, 1 to 18,900 selectors; complete, incomplete, over-subscribed, all of one length, all of 20
bits, one short code and the rest long; symbol 256; steps that turn back in the lengths), alone, in pairs, in threes and cut near the end:
6,000 blocks from three seeds, 19,266 readings taken by both and 16,704 refused alike as written, 3,126 and 20,874 when cut. The format's smallest alphabet has three symbols
(two for runs and the end of block), so "one symbol" is a block with one byte in use.

In all this 2 cut blocks were sound to the shipped stage and not to these lanes, which asked it, and so gave its answer. The one looked at
is an input of 208 bits whose header ends past the input, with no symbol before the end of block; the shipped stage takes the missing bits as zeros.

The same program under Valgrind memcheck, no error: 425 odd cases, 18 blocks of Wikidata with 60 damaged copies each, one block of random with 10. With `../tables`' builder: 1,000 odd cases and every third block of Wikidata.

## Unsafe code

Stated beside it: `src/lanes.rs`, points 1 to 5 (input, output, tables, runs, places of symbol 256), the bits a batch may count on at the head of `src/lanes.s`,
`Build`'s contract in `src/tree.rs` (an unsafe trait, for the loops trust a table), what `head::read` promises them, and each `SAFETY` note. In short: a run is entered only if 125 bytes a group and 16
more are left; no run list holds more symbols than the buffer; the end mark's table has no codes, so a lane cannot pass it.
AVX2, BMI1, BMI2, LZCNT and POPCNT are tested at each call; `pext` and `pdep` are not used.

## Tried

Loop only, one lane on 73 and two on 73 + 75, thousands of cycles:

| version | one | two | |
|---|---:|---:|---|
| 1 | 454.6 | 574.6 | the design as drawn |
| 2 | 454.7 | 572.8 | the odd test closes the loop |
| 3 | 432.7 | 533.9 | `bswap` for a shift: ports 0 and 6 |
| 4 | 423.5 | 527.0 | a run end loads its bits anew from before `inp` |
| 5 | 421.0 | 524.4 | no refill after a long code of 16 bits or fewer |
| 6 | 418.4 | 520.1 | the sum counts up to zero (`add`, carry), the table address holds the shift |
| 7 | 418.2 | 519.5 | shorter give-back |
| 11 | 418.1 | 519.3 | symbol 256 inside the loop; before, each was an exit (about 7,800 a block of records) |

Lost: the second lane half a batch behind the first (519.7 against 518.8); ends and odd paths aligned to 32 (518.7, nothing); the loop's
start moved by 8, 16, 24 bytes (518.5 to 519.7, nothing). The first header reader, a selector run and a length at a time, was 23.4 k a block; the present one is 11 k.
On paper only, and left: testing for the run's end every second lookup, 9-bit roots, prefetching the next root.

## What is left, and what would take it

* Three lanes are the best here, 0.85 of two. They were not in the forecast; they need three blocks at once and three symbol arrays.
* For two lanes (520 k the pair, tried on version 6): perfect prediction would take off 57 k, no cache misses 52 k, both 115 k. The misses are twelve roots of 4 KiB in 32 KiB: smaller
  roots would answer them, at more lookups. The chain itself is 28 cycles for four lookups, about 340 k the pair, and only more lanes hide it.
* When a pair's shorter block ends, the longer goes on alone at one lane's price. A driver that puts the next block in at once is not built.

Not covered: what pairing costs outside this stage (blocks without a partner, a second symbol array read back from L3, small blocks between full ones); a real clock; other processors than
the model's. The crate is for x86-64 only.

## Again

    # from the repository's root; `kern/README.md` and `sim/README.md` build the shipped copy, `stage`, `trace` and `sim`
    e=research/explorations/compressed-front-end/lanes
    $e/price.sh                    # shipped, one, two, three
    $e/price.sh with-tables        # with the fast builder
    c=target/cfe-lanes/release/check
    $c file corpora/wikidata.bz2 1 30 ; $c file corpora/other/random.bz2 1 6 ; $c odd 2000 1
    valgrind $c odd 400 11

`check file FILE EVERY DAMAGED`, `check odd CASES SEED`; `price (one|two|three) FILE LEVEL TRACED BIT...` for `trace`.
