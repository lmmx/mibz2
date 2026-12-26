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
`attack MODE KERNEL CASES [SEED]` steers made blocks to the seams of `dense` and of the format; its first lines list the ten modes.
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
- `State` is reached by raw places alone while a pointer into it lives; the alignment and order of fields that the assembly needs are asserted.
- The assembly calls one routine of its own (`call` and `ret`, matched), so it is not `nostack`; it names no reserved register and needs no unwinding.

### Prices

Model cycles, slots (thousands) and mispredicts, each block after the one before it. Shipped is `price shipped`.

| block | literals | shipped | | | dense | | | ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **73** | 64,630 | **797 k** | 2,583 | 6,691 | **418 k** | 1,415 | 1,749 | 0.52 |
| 5 | 56,930 | 773 k | 2,385 | 7,799 | 429 k | 1,361 | 2,461 | 0.56 |
| 20 | 53,087 | 699 k | 2,173 | 6,820 | 384 k | 1,234 | 2,075 | 0.55 |
| 40 | 118,021 | 1,372 k | 4,618 | 9,467 | 790 k | 2,501 | 4,434 | 0.58 |
| 52 | 122,470 | 1,310 k | 4,596 | 6,966 | 733 k | 2,414 | 3,444 | 0.56 |
| 65 | 62,436 | 774 k | 2,525 | 6,268 | 401 k | 1,347 | 1,753 | 0.52 |
| 130 | 47,958 | 619 k | 1,974 | 5,464 | 331 k | 1,077 | 1,669 | 0.53 |
| 145 | 55,833 | 727 k | 2,297 | 6,703 | 395 k | 1,268 | 2,130 | 0.54 |
| 160 | 71,526 | 805 k | 2,729 | 5,385 | 475 k | 1,482 | 2,905 | 0.59 |
| 190 | 57,000 | 720 k | 2,349 | 5,841 | 377 k | 1,280 | 1,510 | 0.52 |
| 225 | 49,209 | 613 k | 1,993 | 4,969 | 334 k | 1,085 | 1,719 | 0.54 |
| 240 | 50,022 | 651 k | 2,046 | 6,147 | 353 k | 1,164 | 1,689 | 0.54 |
| 375 | 85,984 | 1,096 k | 3,482 | 10,008 | 640 k | 2,016 | 3,586 | 0.58 |
| all 13 | | 10,956 k | | | 6,060 k | | | 0.55 |

By part, block 73 (feature `parts`), against the frozen forecast (`../prices/F-dense-front.md`):

| part | forecast | cycles | slots | mispredicts |
|---|---:|---:|---:|---:|
| structure and compaction | 90 k | 59 k | 216 k | 23 |
| append loop | 320 k | 303 k | 997 k | 1,562 |
| strips | 65 k | 45 k | 174 k | 55 |
| all the rest | 35 k | 11 k | 31 k | 110 |
| together | 510 k (460-580) | 418 k | 1,415 k (1,600-1,950) | 1,749 (1,200-2,200) |

It is under the forecast's range in cycles and slots. By the forecast's own rate, 0.0185 ms of wall time at ten workers for 1,000 cycles a block, the
380 k saved on block 73 would be 7.0 ms where 5.3 (4.0-6.3) was forecast. Nothing was timed.

With every branch predicted block 73 is 367 k. The append loop's 303 k are 14 slots a literal and 7 more for each sixteen (about 240 k), and
1,562 mispredicts at about 33 cycles each: a branch here waits for the chain compare, mask, count, cursor. The block has 990 carries: 614 ranks
of 32 or more, 298 inside a chunk, 78 at a chunk's end. The test of the carry misses 1,074 times, the test that knows a carry inside a chunk 311 times, the
one between a deep rank and a full chunk 88 times.

Inside the decoder (below) the front of block 73 is 423 k, with the copying of links and totals between the kernel's own structures and the
decoder's, against 789 k; the constructor that reads its queues is 1,653 k against 1,654 k.

### Exactness

| what was compared with the shipped front | the same | refused by both | declined alone | taken alone |
|---|---:|---:|---:|---:|
| Wikidata, all 431 blocks | 232 | 1 | 0 | 0 |
| the same with 48 damaged copies of each | 4,197 | 4,170 | 1,715 | 0 |
| the eight files of `corpora/other`, 48 damaged copies of each block | 543 | 1,932 | 180 | 0 |
| made blocks, 4 seeds of 5,000 | 222,990 | 31,674 | 0 | 0 |
| made blocks that take about all the buffer's chunks (`full`) | 4,449 | 475 | 0 | 0 |
| made blocks with about the most strips that are taken (`many`) | 16,792 | 2,547 | 0 | 0 |

- All of the 1,895 declined alone hold a symbol outside the alphabet, which the shipped front reads as a byte of the unused end of the list.
- The made blocks have alphabets of 1 to 256 bytes, and each is tried with about 17 primary rows: at the ends and inside of strips, beside them,
  at the multiples of 2^16 retained rows, at the block's ends and past them.
- `wire.py` makes a copy of the decoder whose shipped constructor reads this kernel's queues: all 431 blocks of Wikidata and all of
  the eight other files decode with the right CRC, 232 + 24 blocks of them by this front.
- The mutants tried (a test off by one, a term of a count left out, no `plain`) each fail within 35 made blocks.
- A build with overflow checks and debug assertions passes; Valgrind's memcheck finds no bad access on 60 made blocks.

### What lost

Block 73, thousands of cycles, each against the version it was tried on.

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

- Room for a group: it needs a fill for each chunk in `cursor_init` and `cursor_refill`, and it saves no slot once the test is part of the addition. It takes 330 mispredicts
  off and puts on 25 slots for each group. The 1,008 of 1,024 test is therefore kept, which the shipped wiring reads.
- Batches of 3,072 are 3 k better alone but take half as many L1 misses again; 2,048 is the choice.

### Not covered

- Every byte of the alphabet takes a chunk at once and the first chunk is left out: 175.8 chunks a block against 172.7 (at most 7 more, at most 298
  in all), so the flat tape after the queues has about 6 KiB less.
- `plain` is slow. It is reached only when all of the buffer's chunks (695 for a full block) are wanted.
- A block that is refused after its runs are read has cost a whole pass; the shipped front refuses some of these sooner.
- The model has no price for other cores or the other hyperthread; it is a price and not a time.
- `State` is one allocation reached by raw pointers beside short-lived references; it has not been through Miri, which cannot run the assembly.

### Again

```
python3 research/explorations/compressed-front-end/shipped/make.py HEAD target/cfe-shipped/head      # once
export CARGO_TARGET_DIR=$PWD/target/cfe-kern VALGRIND_OPTS=--vex-guest-chase=no
(cd research/explorations/compressed-front-end/kern; cargo build --release)                         # --features parts for marks 10, 11, 12
B=target/cfe-kern/release; S=target/cfe-sim/release
$B/check dense corpora/wikidata.bz2 target/cfe/wikidata.blocks 1 48
$B/made dense 5000 101; $B/made dense 120 33 full; $B/made dense 1500 34 many; $B/made dense-plain 3000 35
$S/trace target/cfe-kern/d73.t $B/price dense corpora/wikidata.bz2 9 1 17354504 17723888; $S/sim target/cfe-kern/d73.t
python3 research/explorations/compressed-front-end/kern/wire.py
(cd target/cfe-kern-wired; CARGO_TARGET_DIR=../cfe-kern-wired-build cargo build --release --example cfe)
target/cfe-kern-wired-build/release/examples/cfe corpora/wikidata.bz2 9 1 1 $(cut -d' ' -f3 target/cfe/wikidata.blocks)
```
