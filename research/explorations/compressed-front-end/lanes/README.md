# Lanes: a block's Huffman symbols for less than half the cycles

Candidate H of `../prices/H-lean-lanes.md`: the Huffman stage from a block's first bit to its symbols, for one block, or for two or three
blocks in one loop. Same symbols, end bit and error as the shipped stage. Model cycles a block (`../sim`), Wikidata's blocks 73 and 75:

| | shipped, 73 | one lane, 73 | two lanes, 73 and 75 | three lanes, 71, 73, 75 |
|---|---:|---:|---:|---:|
| lookup loop, run ends, long codes | 571 k | 417 k | 257 k | 216 k |
| forecast, range | | 460 k, 430-510 | 305 k, 285-350 | none |
| header, selectors, code lengths | 74 k with the tables | 11 k | 10 k | 10 k |
| tables, by the builder of `../tables` | | 9 k | 9 k | 9 k |
| stage, as run | 645 k | 438 k | 277 k | 235 k |
| stage with the shipped tables' 64 k instead (a sum) | 645 k | 492 k | 332 k | 290 k |
| forecast of that | | 540 k | 385 k | none |

**These two blocks are of one length. Neighbours in the file are not**: full blocks and tiny ones alternate, and a full block beside a tiny one gains nothing.
See "What pairing costs". No time was measured. These are the simulator's cycles for an i9-10900K, from traces of the code that ran.

## How it works

`src/head.rs` reads the header. The selectors come as runs: 57 bits at a time become two masks (first ones, and the zeros that end them), and each
run costs one move of the table order (`vpermd`). Code lengths come up to four at a step from a 256-entry table.

`src/tree.rs` is the table. `Build` is the interface for a builder: code lengths in, a `Tree` out. `Plain` is a slow one written from the
format's definition; `with-tables/` puts in the fast one of `../tables`. A root entry (10 bits) is a `u32`: bits used and number of symbols in the low byte, then up to
three symbols. An entry that is not one to three literals has a zero low byte. A builder that is not `STRAIGHT` leaves the symbols in reverse and `turn` puts them right
(0.8 k a block). `Plain` is such a one, so the checks run that path too; the fast builder writes the loops' order itself.

`src/lanes.s` is the loop for one, two and three lanes, from one set of macros. What makes it lean:

* **One sum.** The place of the next symbol (from the run's end) and the bits used share a register, `place * 64 + bits`. One `add` of the
  entry's low byte moves both. It counts up from below zero, so the same `add` carries at the run's end: no compare, and no second branch.
* **An odd entry stands still.** Its low byte is 0, so nothing moves, and the next lookups find it again. One test in four lookups is enough.
  Codes of 11 to 20 bits then go through a second level, symbol 256 is noted, and the end of block or a missing code leaves the loop.
* **No tail.** A lookup may take one or two symbols past the run's end. Their bits are given back from their own code lengths, by two `cmov`s, and
  the next run begins at the exact bit in the middle of the batch.
* **No staging buffer.** Lookups store 4 bytes straight into the block's symbols.
* **The table's address carries the shift.** Tables are 256-aligned; address + 54 is used, so `shrx` by it leaves the ten index bits.
* **Two loads and no shift.** The low byte and the symbols are loaded from the table each by itself, so nothing has to take the entry apart.

`src/lanes.rs` sets lanes up and takes over at the exits. A run that might read past the input's end is cut to the groups that fit, and the last
groups are read a symbol at a time. A block found unsound is read again by the shipped stage from its first bit, which then names the error; so a refusal is the shipped one.

`Decoder::each` takes any number of blocks. A lane whose block ends or fails takes the next block at once, while the others stand still for its header.
Results come in the order in which blocks end, each with its number.

## How the trace differs from an ordinary pair of lanes

The earlier pair (`drive_pair_u32_bmi2`, `docs/notebook/2026-12-02-scanner-u16-two-lane/probe`) was built and traced for this, on blocks 69, 71, 73 and 75
in its rolling order, with marks round its loop. This pair ran the same four, 69 with 71 and 73 with 75. A block, on average:

| | shipped, one lane | earlier pair | this pair |
|---|---:|---:|---:|
| cycles | 571 k | 488 k | 269 k |
| slots | 1,113 k | 1,248 k | 525 k |
| slots a lookup, everything in | 22 | 25 | 10.8 |
| mispredicts | 2,890 | 2,834 | 1,461 |
| mispredicts a run end | 4.0 | 3.9 | 2.0 |
| tail loop | yes | yes | none |

(Shipped: block 73 alone. By these cycles the earlier pair saves about 0.13 of the stage; it was measured at 0.08 to 0.11 on a VM, so the model is not far off there, and somewhat kind.)

A lookup is 7 slots, and a refill with its test 11 in four lookups: 9.75 in the hot loop, against 13 in the forecast. A block takes 48,440 lookups. Of the 2.0 mispredicts a run
end, 0.97 is the run's end itself (715 for 734 ends) and 0.84 the test for odd entries, which is the long codes.

## What pairing costs

Of Wikidata's 431 blocks 198 are tiny (under 3,200 symbols), most of them between two full ones. So stretches of consecutive blocks were run, tiny ones and all, by several rules.
Loop, then whole stage as run with the fast builder, thousands of cycles for each full block:

| blocks (full ones; their mean symbols) | shipped | one lane | two, neighbours | two, next full | two, refilled | three, next full | three, refilled |
|---|---:|---:|---:|---:|---:|---:|---:|
| 35 to 60 (15; 136 k) | 785, 871 | 577, 602 | 513, 538 | 403, 426 | 366, 391 | 354, 376 | 315, 340 |
| 71 to 82 (6; 104 k) | 560, 639 | 414, 435 | 414, 436 | 260, 279 | 261, 283 | 218, 238 | 217, 239 |
| 150 to 162 (8; 119 k) | 646, 729 | 477, 500 | 429, 451 | 310, 331 | 309, 332 | 278, 299 | 262, 284 |
| 240 to 252 (8; 89 k) | 496, 573 | 362, 383 | 330, 351 | 231, 250 | 230, 250 | 204, 224 | 204, 225 |
| 300 to 312 (6; 96 k) | 535, 615 | 389, 411 | 389, 411 | 250, 269 | 250, 272 | 212, 231 | 212, 234 |
| 380 to 392 (10; 145 k) | 837, 927 | 612, 637 | 447, 472 | 406, 429 | 391, 415 | 359, 382 | 345, 369 |
| all 53, scaled to the file's mean block by symbols | **605, 680** | **444, 465** | **389, 410** | **295, 314** | **283, 304** | **259, 278** | **244, 265** |

"Next full": tiny blocks left out, and two or three full ones in a call, so the longer ends alone; the tiny ones' own cost, 1 to 2 k a full block, is then not in the row.
"Refilled": all blocks in one call of `each`.

* Neighbours are worth little: nothing where tiny blocks lie between, and more only where full blocks follow each other.
* A refilled lane is worth most where lengths vary (35 to 60: 70 k to 200 k symbols). Where they do not, the next full block does as well.
* With the shipped front run on each block as soon as it ends (blocks 71 to 82, `price 2x2+`), the front costs 785 k a block after two lanes and 786 k after three, against 780 k after the shipped stage:
  about 5 k for symbols that waited. The model has no queue at the shared cache, so that is a lower bound.
* The last block of a file, or of a worker's share, has no partner. That is not in any row.

## Prices of other blocks

Thousands: loop / header / tables, a block. Shipped: loop / all the rest.

| blocks | shipped | one lane | two lanes | three lanes |
|---|---:|---:|---:|---:|
| text 10 to 12 | 2,083 / 181 | 1,448 / 39 / 12 | 1,161 / 38 / 12 | 879 / 38 / 12 |
| cargo 10, 11 (three: to 12) | 6,480 / 239 | 4,301 / 58 / 15 | 2,934 / 57 / 15 | 2,586 / 57 / 15 |
| random 10, 11 | 8,938 / 322 | 7,016 / 91 / 13 | 4,447 / 90 / 13 | not run |
| records 5, 6 | 9,020 / 395 | 7,303 / 118 / 12 | 5,384 / 117 / 12 | not run |
| rustc 60, 61 | 5,854 / 229 | 3,906 / 55 / 15 | 2,771 / 55 / 15 | not run |

Two runs of one program differ by up to 0.5 per cent. `Plain`'s tables cost 265 k a block and are in no row.

## Exactness

`check` compares with `mibz2::cfe::Stage` the symbols, the places of symbol 256, checksum, origin, alphabet, end bit, and for a refusal the shipped error and bit. Each input
ends (or, a quarter of the made ones, begins) at a page that may not be read. The table builder starts from a table full of junk and leaves junk in every byte that `tree.rs` calls free.
All runs agreed. In thousands of readings where not said:

| | what | taken by both | refused alike |
|---|---|---:|---:|
| `check file` | every block of Wikidata, text, cargo, random, records, runs, pattern and onebyte, and each third of rustc: all in two lanes and in three, going from block to block; then alone, with one other, with two others | 10,726 readings | 0 |
| the same, spoilt | bits flipped in header, selectors, lengths, symbols; ends cut; stretches overwritten; noise; each 40th block less every length from 0 to 199 bytes. Two thirds beside sound blocks, whose readings count too | 35.6 | 20.3 |
| `check odd` | 6,000 blocks with random codebooks: 3 to 258 symbols, two to six tables, 1 to 18,902 selectors; complete, incomplete, over-subscribed, all of one length, all of 20 bits; and 24,000 cuts near the end | 17.7 | 33.3 |
| `check ends` | 150,000 blocks of short codes, so that lookups go 0, 1 and 2 symbols past a run, the next run beginning with 10, 11, 16, 17 or 20 bits, symbol 256 or the end | 413.5 | 261.2 |
| `check heads` | 60,000 headers: selectors round the 57-bit windows, a `1` too many, lengths that turn back or leave 1 to 20, every prefix of each sixth small block; and the lengths of 136,729 tables against a plain reading | 26.1 | 1,798 |
| `check wide` | 750 blocks: 18,001 to 18,003 and 32,767 selectors, one run of 900,100 symbols, nothing but symbol 256, the end as the last symbol | 1.7 | 1.7 |
| `check climb` | 9,600 code lengths of 26 steps and more | 0 | 43.2 |
| `guarded after`, `before` | the same kinds, every buffer of a page or more against a closed page after it, or before it, and full of junk: 114,840 made blocks, 619,582 cuts, and blocks of Wikidata, records and pattern | 246.8 | 906.4 |
| the same with overflow checks and debug assertions (`checked`) | 64,300 made blocks, 626,432 cuts, each twelfth block of Wikidata | 98.5 | 821.5 |
| the fast builder (`with-tables`) | 49,620 made blocks, 219,077 cuts, each second block of all eight files | 128.7 | 327.2 |
| Valgrind memcheck, no error | 9,408 made blocks, 16,070 cuts, each fourth block of pattern; both builders | 12.8 | 46.3 |

**The way out.** A block that the lanes will not finish goes to the shipped stage. On the corpora that is no sound block, so it costs nothing there. In made and cut blocks it happened to about 1 in 560 sound ones,
and `check` tests the cause each time: the header ends past the input, where the shipped stage reads zeros. The format's smallest alphabet has three symbols
(two for runs and the end of block), so "one symbol" is a block with one byte in use.

**Do the tests see faults?** Fourteen were planted one at a time, and each was caught: the long code's refill left out up to 21 bits, one or two symbols not given back, the next entry's
byte left in an odd entry, the guard halved (in both forms), a selector's `1` too many, room for 2 bytes past the symbols and not 4, 90 bytes a group and not 125, the last block's symbols kept, the other lanes not set up again after an exit, a run cut
short and not made whole, results given by lane and not by block, symbol 256 noted one place off. The first version's header reader fails `check climb` and `check heads` in the `checked` profile.

## Repairs

An attack on the first version found six things. All but the last were looked at again here before anything was changed.

| finding | seen again | now |
|---|---|---|
| A code length of 28 steps or more made the header reader skip 57 bits of the 56 it holds: a count below zero. Harmless as built (the lengths are read again), a panic with overflow checks | yes | at most 56 are skipped; `check climb`, and the `checked` profile |
| The pair's price is that of two equal full blocks | yes: from 71 to 82, neighbours cost what one lane costs | `each` refills a lane at once; the table above |
| The assembly built for ELF only | yes, for macOS and Windows | one source for ELF, Mach-O and COFF; `targets.sh` assembles all three. **It was run on Linux only** |
| After a refused header `Block` held the block before | yes | every block is cleared before it is read, and `check` looks |
| No unwind information | yes: no directive for it in the source | CFI, and SEH on Windows; `targets.sh` counts the entries |
| Smaller roots do not answer the cache misses, as this file had said | taken over from the attack, not run again: 9 bits 542 k and (five lookups a refill) 564 k, 11 bits 573 k, against 516 k | under "Tried" |

## Unsafe code

Stated beside it: `src/lanes.rs`, points 1 to 5 (input, output, tables, runs, places of symbol 256), the bits a batch may count on at the head of `src/lanes.s`,
`Build`'s contract in `src/tree.rs` (an unsafe trait, for the loops trust a table), what `head::read` promises them, and each `SAFETY` note. In short: a run is entered only if 125 bytes a group and 16
more are left; no run list holds more symbols than the buffer; the end mark's table has no codes, so a lane cannot pass it.
AVX2, BMI1, BMI2, LZCNT and POPCNT are tested at each call; `pext` and `pdep` are not used.
`Lane::new` and `run` are `unsafe fn`: the assembly follows `Room`, `Head` and the lane's own addresses unseen, and their `# Safety` sections say what a caller owes.

**Three bounds have nothing to spare, and a general generator misses each.** What sees one less, each planted once more on 27 December:

| bound | one less, or none | seen by |
|---|---|---|
| a refill from 17 bits on (`cmp ebp, 64 + 17`) | 18 | `the_last_bit_of_the_register` in `../counterexamples/tests/lanes.rs` and in the join (`joined/made.rs`): wrong symbols |
| `SLACK`, 4 bytes past the last symbol | 3 | `guarded after wide 120 1`: a closed page is written to |
| `MARGIN`, 16 bytes before the input's end | 0 (7 is not seen: 16 is more than the reads want) | `guarded after odd 400 3`: a closed page is read |

## Tried

Loop only, thousands of cycles: one lane on 73, two on 73 and 75, three on 71, 73 and 75, all their blocks summed. Versions 1 to 11 are the first builder's.

| version | one | two | three | |
|---|---:|---:|---:|---|
| 1 | 454.6 | 574.6 | | the design as drawn |
| 2 | 454.7 | 572.8 | | the odd test closes the loop |
| 3 | 432.7 | 533.9 | | `bswap` for a shift: ports 0 and 6 |
| 4 | 423.5 | 527.0 | | a run end loads its bits anew from before `inp` |
| 5 | 421.0 | 524.4 | | no refill after a long code of 16 bits or fewer |
| 6 | 418.4 | 520.1 | | the sum counts up to zero (`add`, carry), the table address holds the shift |
| 7 | 418.2 | 519.5 | | shorter give-back |
| 11 | 418.1 | 519.3 | 664.2 | symbol 256 inside the loop; before, each was an exit (about 7,800 a block of records) |
| 12 | 416.9 | 513.2 | 646.9 | **7 slots a lookup**: the bits and count loaded by themselves (byte 0), the symbols from byte 1 |
| 13 | 418.0 | 513.8 | 646.1 | all ones for `andn` from the frame, which frees a register; give-back by shifting the symbols |
| 14 | 417.5 | 514.5 | 645.8 | **kept**: prefixes so that no jump of the loops touches the end of a 32-byte window (of the main path: at the ends of runs 4 jumps of one lane's loop and 8 of two lanes' still do) |

Version 14 costs nothing by the model's usual rules. With its rule for the processor's jump erratum (`jcc=1`) the three lanes are 648.9 with the prefixes and 655.7 without, 677.4 in version 12; two are 517.3 and 516.0.

Lost:

| | one | two | three | |
|---|---:|---:|---:|---|
| **a fourth lane** | | | | 872.3 for 69, 71, 73 and 75: 218 a block, where three lanes take 216. Too much of it lies in the frame |
| bits and count in byte 3, symbols from byte 0 | 416.9 | 515.5 | 649.6 | four lanes 875.9 |
| refill after the store | 418.2 | 520.2 | 651.6 | |
| five lookups a refill, ten-bit roots | 446.4 | 551.0 | 676.0 | four lanes 895.6. It also counted its bits wrongly in 12 sound blocks, which was left when the price was seen |
| give-back from the stored bytes | 418.0 | 517.0 | 644.5 | a store and a load of it, for two lanes |
| the next run's root fetched ahead at each run end, all 64 lines | 440.3 | 566.0 | | |
| the same, each fourth line | 422.5 | 524.0 | | |
| roots of 9 bits; of 9 with five lookups; of 11 | 455.8; 465.1; 423.8 | 542.2; 564.0; 573.0 | | the attack's figures, beside 415.1 and 515.8 |
| second lane half a batch behind the first | | 519.7 | | beside 518.8 |
| ends and odd paths aligned to 32; the loop's start moved by 8, 16, 24 bytes | | 518.5 to 519.7 | | nothing |

The first header reader, a selector run and a length at a time, was 23.4 k a block; the present one is 11 k.

On paper only, and left:

* Testing for the run's end every second lookup: the test is part of the `add` and takes no slot, so nothing is saved.
* Long codes without a branch: about 600 mispredicts a block, but some 10 cycles more on a chain of 28 in every batch.
* The input's bytes turned round beforehand, to save the refill's `bswap`: 1 to 2 per cent at best, and a pass over the input.

## What is left, and what would take it

What-ifs on the kept loop, thousands of cycles for all blocks: one lane, two, three.

| | one | two | three |
|---|---:|---:|---:|
| as it is | 417.5 | 514.5 | 645.8 |
| every branch predicted | 389.4 | 457.4 | 546.8 |
| no cache miss | 406.6 | 462.6 | 578.8 |
| both | 378.4 | 401.0 | 465.2 |
| a first-level load of 6 cycles and not 5 | 467.1 | 556.5 | 677.2 |

* What then remains of two lanes is mostly the chain: 28 cycles for four lookups, about 340 k of the 401 k. Of three lanes it is the slots: 414 k of the 465 k. A fourth lane found no registers.
  So the loop is near what this table layout allows.
* The misses are the roots: twelve or eighteen of 4 KiB in a cache of 32 KiB. Neither smaller roots nor fetching ahead answered them.
* Header and tables are 20 k a block.
* The next step is outside this crate: a driver that has the next full block's first bit at hand, two or three symbol buffers a worker, and a rule for the end of the file.

Not covered: a real clock; other processors than the model's; Windows and macOS beyond the assembler; blocks without a partner at the end of a file or a share. The crate is for x86-64 only.

## Again

    # from the repository's root; `kern/README.md` and `sim/README.md` build the shipped copy, `trace` and `sim`
    e=research/explorations/compressed-front-end/lanes
    $e/price.sh                    # blocks 71, 73, 75: shipped, one, two, three lanes
    $e/price.sh 71 82              # a stretch by every rule of pairing; also 35 60, 150 162, 240 252, 300 312, 380 392
    WARM=1 ROWS="shipped one next" $e/price.sh 10 11 corpora/other/random.bz2
    $e/targets.sh                  # Linux, macOS and Windows objects
    cd $e; export CARGO_TARGET_DIR=$PWD/../../../../target/cfe-lanes
    cargo build --release --offline ; cargo build --profile checked --offline
    c=$CARGO_TARGET_DIR/release
    $c/check file ../../../../corpora/wikidata.bz2 1 30
    $c/check odd 2000 1 ; $c/check ends 50000 1 ; $c/check heads 20000 1 ; $c/check wide 250 1 ; $c/check climb 9600 1
    $c/guarded after ends 40000 11 ; $c/guarded before ends 40000 12
    valgrind $c/check ends 2500 41

`src/check.rs` and `src/price.rs` say what else their programs take. `with-tables/` has both with the fast builder.
