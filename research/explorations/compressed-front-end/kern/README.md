# Kernels, each against the shipped stage it would replace

`check KERNEL FILE BLOCKS EVERY FUZZ` compares what the constructor would read (each byte's ranks, strips, totals, primary
row) on sound blocks and on damaged copies; `price KERNEL FILE LEVEL TRACED BIT...` is for `trace` and `sim`.
`control` is the shipped front behind the same trait. The crate needs `shipped/make.py HEAD target/cfe-shipped/head` first,
and builds with `CARGO_TARGET_DIR=target/cfe-kern`. Block lists come from `cfe`'s `blocks`.

Checks of the harness: `control` against itself on every 24th block with 12 damaged copies each: 52 the same, 31 refused by
both, none taken or declined alone. Traced alone, the shipped front of block 73 is 804 k model cycles; inside the
decoder it is 801 k. So a candidate priced alone may be compared with the decoder's figure.

`stage FILE LEVEL TRACED BIT...` is the shipped Huffman stage alone: mark 6 is the lookup loop, mark 1 all the rest (header, selectors, tables).
Block 73 by the simulator's present rules (`results/shipped-alone-block73.txt`): front 798 k cycles; lookup loop 571 k; rest of the stage 81 k.

`made KERNEL CASES [SEED] [full | many]` is the same comparison on blocks made there, for what files hold rarely. `check` also says how many
of the blocks declined alone have every symbol inside the alphabet: the others the Huffman stage cannot make.
`attack MODE KERNEL CASES [SEED]` steers made blocks to the seams of `dense` and of the format; its first lines list the eleven modes.
`admitted FILE BLOCKS` lists the blocks that the front is asked about, with their symbols, literals, deep ranks and strips.

A name that ends in `-short` is compared with the shipped front as its caller with `short` has it (`Short` in `src/lib.rs`: the shipped
test of a short last block, from bitmaps as shipped). `dense-plain`, `dense-64` and `dense-64-later` run `dense` by paths that few blocks take.
The feature `portable` puts plain code in place of the assembly. `guard.py` writes a copy of the crate for memcheck, with 64 bytes that may not be
touched between the arrays of the kernel's state.

Trace with `VALGRIND_OPTS=--vex-guest-chase=no`. Without it the tracer's Valgrind joins a short untaken path to the code before it
and lists its instructions as run (193,000 in an earlier form of the kernel below). The shipped front has no such place: 797 k cycles with it, 798 k without.

## `dense`: the dense literal front (candidate F)

It replaces `runs::ranks::try_front` for the blocks that `admits` lets through, and leaves the same thing for the constructor: the queues
in the caller's output buffer in chunks of 1,008 ranks every 1,024, their links and first chunks, the lengths at each 2^16 retained
rows, the strips and the totals. The shipped wiring reads it as it is; nothing in the constructor changes.

This is the second form. The first was built and then attacked; what the attack found and what was done is under "The attack" below.

### How it works

Batches of 2,048 symbols, each through three loops (`src/dense.rs`):

1. `structure`, 32 symbols at a time, no branch. A run's width, 1 to 16, comes from the four symbols after its literal by three byte shuffles
   and the fifth decides at 16; longer runs (strips) get width 0. Pairs of (width, rank) are closed up over the run symbols by a table
   of 256 shuffles. The sets of strips go to a list of their own.
2. `append`, one step a literal, in assembly. `P` holds for each of 32 slots the list position of the byte that owns it, so comparing it
   with the rank names the slot, and the slot has the byte's cursor. Sixteen ranks are stored there whatever the width, the cursor moves
   by the width and is logged; a strip moves it by 0. So neither the width nor the strip is a branch.
   There is one branch a literal, and it is part of the addition that moves the cursor:
   - a cursor is the place in the buffer plus 15, so the carry out of its low byte comes at places 241, 497, 753 and 1,009 of a chunk. The
     first three go on after two more instructions; the last is the first place past a chunk's 1,008 ranks;
   - a rank of 32 or more equals no slot, so the count of trailing zeros is 32, and slot 32 has a cursor that carries whenever anything is
     added. `vpmaddubsw` adds the rank's high bits to the width of such a literal, so a strip of width 0 carries too. The byte then comes from
     the list's tail and takes the slot that has just passed position 31. Ranks to 95 are dealt with in the assembly, by a routine that all
     sixteen literals of a turn call; the rest outside.

   **64 slots.** Such a deep rank costs a mispredict and its handling, about 60 cycles. A block that has one for every 32 literals goes on with
   64 slots in two registers (7 slots of issue more a literal, 1.8 cycles). It is decided at a batch's end, from the tenth on, by the ranks of 32 to 63
   since the fourth. No block of Wikidata does; every admitted block of rustc, cargo and text does.
3. `strips`, in assembly. The next strip is reached by `cmov`, so the loop has one branch, at its end. The log gives the strip's byte and its
   count, and the last rank of the literal before gives its first row.

A batch whose retained rows reach a multiple of 2^16 is appended in two parts, split at the literal that reaches it (found by summing widths), and the
queues' lengths are taken between them; the strips past it are moved by 2^16. If the primary row falls in a strip, the batch is undone from the log and run
again with that row as a literal of its own. So there is no careful version of the loops. If the chunks run out, `plain` does the whole
block a symbol at a time and takes chunks as the shipped front does.

**Admission.** The tests are the shipped ones, but most are made after the last run, from exact counts:

- Too many literals (16%): the batches stop when they have more. After the fourth batch the block's share is estimated from them, and only if that is over nine
  tenths of the limit are the literals counted at once, so a block that is far past it is refused after 8,192 symbols and a count.
- Too many strips: the records say so except near the limit, where the runs that the shipped `strip_runs` counts are counted again.
- `short`, for the caller that asks for it: half of the shipped estimate is had from the rows and the block's last 128 symbols; the sampled half is computed
  only if that one fails. It costs nothing that the model resolves (below).
- The buffer grows only for a block that passes these tests, as the shipped front's does. How many chunks there are depends on the largest bound the buffer
  was made for, so a front that let a refused block enlarge it would later take a block that the shipped one refuses. The tests are therefore made
  first, and only then, when the buffer has to grow: once or twice in a file.

A block refused late costs a whole pass. The shipped front has the same with all but the first three tests.

### What its unsafe code rests on

Each function states what it needs; in short:

- The block is one that `admits` takes, which `Front::front` asks first: no byte is twice in the alphabet.
- Ranks: `structure` refuses a symbol past the alphabet before `append` sees it. So a rank is a list position in use, and a rank under 32
  (or 64) equals exactly one lane of `P`, which is always a permutation of the first positions.
- Stores into the buffer: a cursor less 15 is at most 1,008 ranks into a chunk its byte owns, and 16 ranks are stored, so the store ends
  inside the chunk's 1,024. A cursor moves only by a width whose sum did not carry, or in `grow`. The cursor that a deep rank reads is place 1,008 of the
  buffer's first chunk, which is given to no byte.
- When no chunk is left the cursor goes back to its chunk's start, the batch runs on inside memory it owns, and the result is thrown away.
- Reads of the symbols: a batch reads up to 66 bytes past its last symbol; the last ones are read from a copy padded with literals. A run of more
  than 21 run symbols is refused, so a strip's width is always inside the 32 symbols loaded.
- Batch arrays: a batch makes at most one pair a symbol and one more for the primary row, and the loops write at most 48 entries past that;
  the arrays have 64 (asserted). A strip has four run symbols, so the list of strips has room for a quarter of the batch.
- Strip records: rows are held to the block's bound after each batch, so there are at most a 17th of it and one batch's.
- A batch retains at most 16 rows a symbol, under 2^16, so its first rank and the count before it give the count after it.
- Chunks: the arrays for them have 1,152 entries, more than a block of 900,000 rows can want (892 full, 256 begun, the first), so their size refuses nothing.
- Every pointer into `State` that is kept comes from the block's one raw pointer to it, without a reference between; a function that takes a
  reference uses nothing else while it has it. The alignment and order of fields that the assembly needs are asserted.
- The assembly calls one routine of its own (`call` and `ret`, matched), so it is not `nostack`; it names no reserved register and needs no unwinding.

### Prices

Model cycles, slots (thousands) and mispredicts, each block after the one before it. Shipped is `price shipped`. Deep: ranks of 32 and more.

| block | literals | deep | shipped | | | dense | | | ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **73** | 64,630 | 614 | **798 k** | 2,583 | 6,771 | **413 k** | 1,386 | 1,846 | 0.52 |
| 5 | 56,930 | 1,103 | 773 k | 2,385 | 7,799 | 421 k | 1,320 | 2,558 | 0.54 |
| 20 | 53,087 | 954 | 699 k | 2,173 | 6,820 | 382 k | 1,214 | 2,189 | 0.55 |
| 40 | 118,021 | 2,108 | 1,372 k | 4,618 | 9,467 | 768 k | 2,417 | 4,530 | 0.56 |
| 52 | 122,470 | 1,554 | 1,310 k | 4,596 | 6,966 | 718 k | 2,350 | 3,633 | 0.55 |
| 65 | 62,436 | 631 | 774 k | 2,525 | 6,268 | 400 k | 1,331 | 1,874 | 0.52 |
| 130 | 47,958 | 743 | 619 k | 1,974 | 5,464 | 328 k | 1,055 | 1,800 | 0.53 |
| 145 | 55,833 | 997 | 727 k | 2,297 | 6,703 | 391 k | 1,240 | 2,254 | 0.54 |
| 160 | 71,526 | 1,340 | 805 k | 2,729 | 5,385 | 474 k | 1,456 | 3,078 | 0.59 |
| 190 | 57,000 | 564 | 720 k | 2,349 | 5,841 | 370 k | 1,247 | 1,610 | 0.51 |
| 225 | 49,209 | 657 | 613 k | 1,993 | 4,969 | 328 k | 1,053 | 1,817 | 0.53 |
| 240 | 50,022 | 717 | 651 k | 2,046 | 6,147 | 348 k | 1,135 | 1,800 | 0.53 |
| 375 | 85,984 | 1,872 | 1,096 k | 3,482 | 10,008 | 627 k | 1,960 | 3,716 | 0.57 |
| all 13 | | | 10,957 k | | | 5,968 k | | | 0.54 |
| rustc 155 | 59,893 | 3,366 | 911 k | 2,550 | 12,099 | 505 k | 1,668 | 2,409 | 0.55 |
| rustc 169 | 50,995 | 2,692 | 747 k | 2,138 | 9,363 | 460 k | 1,499 | 2,533 | 0.62 |
| rustc 164 | 95,835 | 3,691 | 1,288 k | 3,922 | 13,415 | 768 k | 2,671 | 2,554 | 0.60 |
| cargo 36 | 78,061 | 4,208 | 1,154 k | 3,283 | 14,715 | 666 k | 2,352 | 2,071 | 0.58 |

**A mean block.** Block 73 is one of the better ones. A least-squares fit over the 32 Wikidata blocks priced (by symbols, literals, deep ranks and strips; the largest residual
of the saving is 17 k) gives the mean of the 232 taken blocks: 793 k shipped, 433 k here, **361 k saved**. By the forecast's own rate, 0.0185 ms of wall time at ten workers for
1,000 cycles a block, that is 6.7 ms where 5.3 (4.0-6.3) was forecast, and block 73's 385 k alone would have said 7.1. That is a conversion: nothing was timed.
As a check, every twelfth taken block from the sixth (19 blocks: 9, 29, 51, 71, 95, 120, 143, 164, 186, 210, 235, 255, 278, 301, 325, 348, 371, 387, 409)
costs 836 k shipped and 459 k here, 377 k saved (standard error 25 k; these have 8% more literals than the mean), with ratios from 0.51 to 0.58.

By part (feature `parts`), block 73 against the frozen forecast (`../prices/F-dense-front.md`), and a block that goes on with 64 slots:

| part | forecast | cycles | slots | mispredicts | rustc 155: cycles | slots | mispredicts |
|---|---:|---:|---:|---:|---:|---:|---:|
| structure and compaction | 90 k | 59 k | 216 k | 24 | 74 k | 270 k | 20 |
| append loop | 320 k | 305 k | 997 k | 1,669 | 362 k | 1,146 k | 2,210 |
| strips | 65 k | 42 k | 163 k | 55 | 61 k | 239 k | 68 |
| all the rest | 35 k | 7 k | 14 k | 96 | 8 k | 17 k | 108 |
| together, without marks | 510 k (460-580) | 413 k | 1,386 k (1,600-1,950) | 1,846 (1,200-2,200) | 505 k | 1,668 k | 2,409 |

It is under the forecast's range in cycles and slots, and inside it in mispredicts.

Block 73 under the simulator's other rules, dense and shipped: every branch predicted 361 k and 655 k; the jump erratum priced (`jcc=1`, which overstates it) 416 k and 816 k.
`dense-short`, for the caller that passes `short`, is 415 k: the estimate costs under 2 k cycles, where the shipped front's bitmaps cost 15 k.
Block 270, which both refuse early, costs 52 k here and 36 k shipped.

Of the append loop's 305 k about 240 k are slots, 14 a literal and 7 for each sixteen, and 50 k mispredicts at about 33 cycles each: a branch here waits for the chain compare,
mask, count, cursor. The block has 990 carries: 614 ranks of 32 or more, 298 inside a chunk, 78 at a chunk's end.

Inside the decoder (`wire.py`) the front of block 73 is 417 k, with the copying of links and totals between the kernel's own structures and the
decoder's, against 789 k; the constructor that reads its queues is 1,657 k against 1,652 k.

### Exactness

Compared with the shipped front: each byte's ranks as the shipped reader finds them (links and cuts, 1,008 ranks every 1,024), strips, rows, totals, primary mark, runs.
All of it on the final form.

| data, and cases | the same | refused by both | declined alone | taken alone |
|---|---:|---:|---:|---:|
| Wikidata, all 431 blocks (198 not admitted) | 232 | 1 | 0 | 0 |
| the same with 48 damaged copies of each | 4,197 | 4,170 | 1,715 | 0 |
| the eight files of `corpora/other`, 48 damaged copies of each block | 543 | 1,932 | 180 | 0 |
| `made`, seeds 101 to 104 of 2,500 | 109,415 | 15,753 | 0 | 0 |
| `made`, blocks that take about all the buffer's chunks (`full`, two seeds) | 3,903 | 421 | 0 | 0 |
| `made`, about the most strips that are taken (`many`, two seeds) | 6,254 | 1,046 | 0 | 0 |
| `attack widths` | 54,372 | 332 | 0 | 0 |
| `attack edges`, 3,000 and 2,000 | 157,798 | 66,064 | 0 | 0 |
| `attack seams`, 800, 300 and 200 | 59,814 | 13,746 | 0 | 0 |
| `attack admit`, 3,000 and 2,000 | 79,525 | 16,099 | 0 | 0 |
| `attack packed`, 5,000 | 40,000 | 0 | 0 | 0 |
| `attack deep`, 2,000 and 1,000 | 29,222 | 112 | 0 | 0 |
| `attack fresh`, 3,000 and 1,000 | 11,545 | 4,455 | 0 | 0 |
| `attack history`, 800 | 8,477 | 3,065 | 0 | 0 |
| `attack long`, 1,500 | 1,805 | 12,880 | 0 | 0 |
| `attack wild`, 20,000 | 5,881 | 12 | 5,456 | 0 |
| `attack short` with `dense-short`, 4,000 | 25,318 | 15,811 | 0 | 0 |

- Everything declined alone holds a symbol outside the alphabet.
- `dense-short`, `dense-64`, `dense-64-later` and `dense-plain` each pass a smaller run of every mode of `attack` (about 33,000 the same and 11,000 refused by both), 500 cases
  of `made`, and Wikidata, rustc, cargo and text with 24 damaged copies of each block.
- `wire.py`'s decoder, where the shipped constructor reads this kernel's queues: all 431 blocks of Wikidata and all of the eight other files decode with
  the right CRC, 232 + 24 blocks of them by this front.
- With overflow checks and debug assertions, and with `portable`, a small run of every mode passes. So do 16 runs under memcheck with guards between
  the arrays of `State` (`guard.py`), about 14,000 the same and 6,000 refused by both.
- Mutants: 22 changes of one line or two. 19 are caught, among them one each that only `history`, `short`, `long`, `made full` or `made many` finds. The other three
  change nothing by themselves: 19 run symbols for 21 as the longest run (20 are more rows than any block has), and either of two tests of the
  literals, each of which covers the other (without both it is caught).

### The attack

What a hostile reading and its tests found in the first form, each verified again before anything was changed:

| found | here |
|---|---|
| The wall figure came from block 73, one of the best blocks | Confirmed. The mean above replaces it |
| The gain on rustc and cargo is smaller, and was not reported | Confirmed (0.63 to 0.68). Reported above, and 64 slots bring it to 0.55 to 0.62 |
| Pointers into `State` were used after a reference to it had been made between them, which Rust's aliasing models forbid | Confirmed by reading. All come from one raw pointer now. The feature `portable` replaces the assembly, so that Miri can run the rest; Miri itself was not at hand |
| A refused block enlarged the buffer, after which the kernel took a block that the shipped front refuses | Confirmed (`attack history`). The buffer grows only after the shipped front's early tests. The output was right either way |
| The caller that passes `short` was not served, and the price did not say so | Confirmed. It is served, with the shipped answer in every case tried, for under 2 k cycles |
| An aligned store in the assembly rested on the order of fields, unasserted | Confirmed. Asserted, with the room past the batch arrays |

Its test program is `attack` here, with two modes more (`deep`, `short`) and `history` now a comparison that must hold.

Two more changes came of it. The arrays for chunks have room for any block, so their size decides nothing. And the kernel asks `admits` itself, 1.2 k cycles.

### What lost

Block 73, thousands of cycles, each against the version it was tried on. First form:

| tried | cycles | against |
|---|---:|---:|
| the first version: intrinsics only, a second table pass for the list of strips | 543 | |
| assembly; cursors of 64 bits with the room left in the high half, so one carry a chunk; ranks of 32 and more tested four at a time | 474 | 543 |
| the carry of the low byte, a missing slot for the deep ranks, strips by `cmov` | 454 | 474 |
| widths broadcast as 32 bits, which spares the shuffle port | 446 | 454 |
| ranks too | 454 | 446 |
| a deep literal put in slot 31 and its step run again: the loop reloads 32 bytes over a 2-byte store | 452 | 446 |
| the same done by hand | 439 | 446 |
| the list step before the mask and count, so the chain is issued first | 418 | 428 |
| five other orders of the step | 417-419 | 418 |
| **room proved for 64 literals at once over the 32 slots, chunks closed early** | 429 | 418 |
| the other recurrence for widths (sums and compares instead of three shuffles) | 428 | 418 |
| two sets of 32 symbols a turn in `structure` | 418 | 418 |
| batches of 512, 1,024, 3,072 symbols | 439, 424, 415 | 418 |

Second form (418 k where it began):

| tried | cycles | against | |
|---|---:|---:|---|
| the strip loop in one piece of assembly | 415 | 418 | kept |
| a batch split at a multiple of 2^16, in place of counting back | 414 | 415 | kept; block 40, with three of them, 5 k |
| ranks of 32 to 95 handled inside the assembly | 410 | 412 | kept; rustc 155: 586 against 590 |
| 64 slots for every block | 493 | 410 | lost; rustc 155: 506 against 586 |
| **64 slots from a batch's end on, by the share of deep ranks** | 412 | 411 | kept; rustc 155: 503 against 590; cargo 36: 664 against 767 |
| literals counted only when an estimate is near the limit | | | kept; 10 k on block 40 |
| `admits` asked by the kernel | | | +1.2 k: the memory safety needs it |
| the literal's code 64 bytes long, so that no branch of the loop lies across 32 | 413 | 413 | kept: with `jcc=1` 416 against 432 |
| the same, tried before the deep ranks moved into the assembly | 414 | 414 | lost then: `jcc=1` 420 against 419 |
| the list's tail as positions in registers too, 64 at a time | 418 | 418 | lost; rustc 155: 608 against 608 |
| literals counted by a table of 4 KiB | 417 | 418 | lost: 2,300 L1 misses more |
| widths and ranks in arrays of their own | 417 | 417 | no gain |
| `structure` in assembly, 62 slots for 32 symbols in place of 66 | 416 | 417 | under what the model resolves; not kept |
| a load folded into it | 410 | 410 | no gain |
| no test of the alphabet in `structure` | 409.5 | 410.2 | refused: the memory safety of `append` rests on it |
| turns of 32 literals | 417 | 417 | no gain |

By reasoning only:

- One carry a chunk in place of four (a wider or a rotated cursor) needs a slot more a literal, about 16 k cycles, for about 17 k saved.
- Chunks of 240 ranks in 256 would end where the carries are: about 4 k saved in the front, and about 520 more refills a block for the constructor.

Notes on the first form's losers:

- Room for a group: it needs a fill for each chunk in `cursor_init` and `cursor_refill`, and it saves no slot once the test is part of the addition. It takes 330 mispredicts
  off and puts on 25 slots for each group. The 1,008 of 1,024 test is therefore kept, which the shipped wiring reads.
- Batches of 3,072 are 3 k better alone but take half as many L1 misses again; 2,048 is the choice.

### Not covered

- Every byte of the alphabet takes a chunk at once and the first chunk is left out: 175.8 chunks a block against 172.7 (at most 7 more, at most 298
  in all), so the flat tape after the queues has about 6 KiB less.
- `plain` is slow. It is reached only when all of the buffer's chunks (695 for a full block) are wanted. Whether they run out depends, in both fronts, on the
  largest bound the buffer was made for.
- A block with a symbol outside the alphabet is declined, where the shipped front reads it as a byte of the unused end of the list. The Huffman stage cannot make one.
- A block that is refused after its runs are read has cost a whole pass; the shipped front refuses some of these sooner.
- The model has no price for other cores or the other hyperthread; it is a price and not a time. It resolves about 1.5% of the front, so the last rows above are ties.
- The rule for 64 slots was fitted to the blocks at hand. Every admitted block of rustc, cargo and text goes on with them, and the four priced gain; none of Wikidata does. A
  block about the border loses or gains little either way.
- One Wikidata block, 270, is refused at 52 k where the first form took 12 k: its literals are now counted in full first.
- Miri has not run on it.

### Again

```
python3 research/explorations/compressed-front-end/shipped/make.py HEAD target/cfe-shipped/head      # once
export CARGO_TARGET_DIR=$PWD/target/cfe-kern VALGRIND_OPTS=--vex-guest-chase=no
(cd research/explorations/compressed-front-end/kern; cargo build --release)                         # --features parts for marks 10, 11, 12
B=target/cfe-kern/release; S=target/cfe-sim/release
$B/check dense corpora/wikidata.bz2 target/cfe/wikidata.blocks 1 48
target/cfe/release/blocks corpora/other/rustc.bz2 > rustc.blocks; $B/check dense corpora/other/rustc.bz2 rustc.blocks 1 48   # and the others
$B/made dense 2500 101; $B/made dense 60 33 full; $B/made dense 500 34 many; $B/made dense-plain 1000 35
$B/attack edges dense 3000 2          # and seams admit packed deep fresh history long wild widths; short with dense-short
$S/trace target/cfe-kern/d73.t $B/price dense corpora/wikidata.bz2 9 1 17354504 17723888; $S/sim target/cfe-kern/d73.t
python3 research/explorations/compressed-front-end/kern/wire.py
(cd target/cfe-kern-wired; CARGO_TARGET_DIR=../cfe-kern-wired-build cargo build --release --example cfe)
target/cfe-kern-wired-build/release/examples/cfe corpora/wikidata.bz2 9 1 1 $(cut -d' ' -f3 target/cfe/wikidata.blocks)
python3 research/explorations/compressed-front-end/kern/guard.py target/cfe-kern-guarded                      # a copy for memcheck
(cd target/cfe-kern-guarded; CARGO_TARGET_DIR=../cfe-kern-guarded-build cargo build --release)
valgrind -q --vex-guest-max-insns=20 --partial-loads-ok=no --error-exitcode=9 target/cfe-kern-guarded-build/release/attack edges dense 150 5
```
