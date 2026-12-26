# The records front by traced windows

It replaces the front of `runs::front_compact` (`front_avx2_u8`, and the same with symbol 256) for text and binaries, and leaves what that leaves:
a record `byte << 8 | rows` for each run in order, runs over 127 rows in pieces of 127, each byte's rows, the block's length. The shipped front spends
10 model cycles a literal on text and 16 to 24 on binaries, most of it in mispredicted branches on how deep a rank is. This one has no branch on a rank:
5.0 to 5.3 cycles a literal on text, 5.4 to 5.9 on binaries, all of it, from symbols to records.

`src/front.rs` is the kernel, `make.py` writes the copy of the decoder that it is compared with, `check` and `made` compare, `price` and the scripts
around it price, `wire.py` puts it into a copy of the decoder, `mutants.py` tests the tests. The table's fill is not here.

## How it works

Literals are taken 2,048 at a time, as 32 windows of 64. The list of bytes is kept oldest first, with no byte ever moved inside a window: a literal's
byte is written anew at the end and its old place is dead. So a window reads 64 entries at places that depend on the ranks alone, and those can be
worked out beforehand, for the 32 windows side by side.

1. **Structure** (`Work::structure`). 2,048 symbols at a time, 32 in a turn, no branch: which are literals, and each one's rows from the six symbols after it by
   byte shuffles; both closed up over the run symbols by a table of 256 shuffles. Runs of six run symbols or more are measured one at a time in one loop; those of seven or more are over 127 rows
   and go to a short list.
2. **The trace** (`rows_in`, `trace`, `rows_out`). The ranks are transposed, so that a vector holds literal `i` of each window. A literal's list position is taken back through the
   moves of the literals before it in its window, latest first: at a move of rank `r` a position up to `r` was one less, and one that falls below 0 is
   the byte of that very literal. Two instructions a move and vector (compare, add) for alphabets of up to 192 bytes, where a byte holds every position
   and place; three (a saturating add more) above, where ranks under 64 have a scale of their own. Transposed back, it is a list of places.
3. **The window loop** (`turns`, in assembly), five instructions a literal: load the place, load the entry there, add the literal's rows, store a mark at the place, store the
   entry at the end. An entry is `rows so far << 8 | byte`, so the list is also the count of each byte's rows.
4. **Between the literals of a window, the trace of the next batch.** What a trace costs is the 28 pairs of eights (each eight of rows after the moves of each eight before it): one pair is
   64 steps, one to each literal of a window. Windows 0 to 27 do one pair each. What lies inside the eights is done with the transposition, before the windows.
5. **Records**, 64 at a time from the entries' bytes and the widths, for the window before the last, whose stores have left the store queue.
6. **The list closed up**: the entries without the window's mark go to the list's other copy, eight at a time, by a table of 256.

A mark is a byte that changes from window to window, so the marks are cleared once in seven batches. A window with a run over 127 rows leaves the assembly
after its records are written, and `in_pieces` spreads them.

**Rows over 127.** The list gets at most 127 rows of a run; the rest goes to the byte's count when its records are made in pieces. Only the sum is wanted, so it need not pass through the list, and
no run is lost by its byte coming again in the window. (The design as it was priced first added it to the entry after the window, and lost it in three cases of
four. Putting the exact width into the window's widths before the loop is right too, and was the first version here; it costs a mispredict for each such window.)

**What it does not take.** `front` returns `None` and the shipped front goes over the block, so its verdict stands: every refused block (a run of more than 21 run symbols, more rows
than the bound), a symbol past the alphabet rounded up to 16, places of symbol 256 that no Huffman stage leaves (not ascending, or not at a 255), a bound over 4 Mi rows. A block refused late costs a whole pass more; nothing sound is left.

**The shipped front's other outputs.** `trusted` (length under 2^24) and `len` follow from the length. `injective`, which `ranks` and the fill ask for, is a test of the block's list alone (`injective` here;
the shipped `seq_is_injective` serves). Its bitmaps `lit` and `one` are scratch, read nowhere else outside one unit test. The sums of the open admission (`within_cap`) and the prefix
states of the cooperative fill (`cuts`) are made later from records and counts, and are not touched. `try_program` and `invert_and_unrle_runs` read the same records.

## Prices

Model cycles of the whole front in thousands, slots in thousands, mispredicts; each block after the block before it.

| block | literals | shipped | | | this | | | ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **text 11** | 163,071 | 1,686 k | 5,202 | 17,312 | 865 k | 2,771 | 1,598 | 0.51 |
| text 2 | 168,381 | 1,726 k | 5,356 | 17,443 | 860 k | 2,760 | 1,515 | 0.50 |
| text 13 | 188,424 | 1,912 k | 5,972 | 18,851 | 945 k | 3,052 | 1,458 | 0.49 |
| **cargo 11** | 446,650 | 8,707 k | 19,296 | 174,671 | 2,401 k | 8,253 | 1,866 | 0.28 |
| cargo 3 | 426,829 | 10,322 k | 22,434 | 201,657 | 2,300 k | 7,912 | 1,722 | 0.22 |
| cargo 13 | 318,875 | 6,653 k | 14,169 | 140,005 | 1,777 k | 6,002 | 2,470 | 0.27 |
| rustc 3 | 162,110 | 2,553 k | 6,612 | 39,427 | 950 k | 3,150 | 1,848 | 0.37 |
| rustc 7 | 210,093 | 4,014 k | 9,388 | 72,543 | 1,180 k | 3,954 | 1,902 | 0.29 |
| all 8 | | 37,573 k | | | 11,279 k | | | 0.30 |

Against the frozen forecasts (`../prices/wave2-verdicts.md`):

| | shipped | forecast | range | came to |
|---|---:|---:|---:|---:|
| the design without step 4, text 11 | 1,637 | 1,000 | 920-1,150 | 944 |
| the same, cargo 11 | 8,575 | 2,850 | 2,650-3,500 | 2,714 |
| step 4 on top, text 11 | | 55 less | 20-80 | 79 less |
| the same, cargo 11 | | 230 less | 150-320 | 313 less |

(The shipped front alone is 1,686 and 8,707 here; the forecasts had it inside the decoder.) The first stop rule, trace, window loop and list on cargo 11 above 6.0 cycles a literal, was met at 4.84
by the first version; now, with the records in it, that part is 4.1.

By part (`./parts.sh`, whose marks add about 50 k on the binary): thousands of cycles.

| part | cargo 11 | text 11 |
|---|---:|---:|
| structure (1) | 384 | 216 |
| transpositions, both (2) | 170 | 45 |
| what lies inside the eights (2) | 81 | 17 |
| windows: loop, weave, records, list (3 to 6) | 1,750 | 580 |
| the rest of a batch | 28 | 11 |

With every branch predicted cargo 11 is 2,358 k and text 11 829 k; with every load in L1 2,341 k and 832 k; with the third level at 90 cycles 2,535 k and 945 k.

### From how many literals on

Blocks cut to N literals (`./short.sh`), cycles a block, 8 traced after 8 others:

| literals | text, this | shipped | binary, this | shipped |
|---:|---:|---:|---:|---:|
| 64 | 3,749 | 2,491 | 5,494 | 4,173 |
| 128 | | | 5,887 | 5,358 |
| 256 | 4,719 | 4,240 | 6,386 | 8,853 |
| 400 | 5,669 | 5,388 | 7,329 | 11,775 |
| 600 | 6,569 | 7,648 | | |
| 1,024 | 8,194 | 13,426 | 9,750 | 25,428 |
| 2,048 | 12,433 | 24,437 | | |
| 3,000 | 17,955 | 33,987 | | |

It is even at about 430 literals of text and 150 of a binary. **From 512 literals on** it wins on both; below that it loses at most 1,300 cycles a block, so a caller that does not know
the number may as well ask for 1,024 symbols, or for nothing. (Rows matter too: a block of `pattern`, 8 literals and 112 run symbols for 900,000 rows, is 6.5 k here and 23.7 k in the shipped front, whose long runs are slower.)

### Blocks with few run symbols

These take `mtf::mtf_compact`, which writes the column and no records. The price of that front against this one's, on blocks cut to 20,000 (12,000) literals, cycles a literal:

| | `mtf_compact` | this |
|---|---:|---:|
| `random` block 1 | 26.7 | 5.3 |
| `cargo` block 4 | 30.4 | 5.6 |

Whole blocks cost this front 4,611 k (`records` 1, 897 k literals) and 3,316 k (`cargo` 4, 633 k literals). So about 21 cycles a literal, 19 M a block of random bytes, are there to be had. Not all of it is gain: the stage after wants a
column (one byte a row, from records of mostly one row) or a fill from the records. Neither is made or priced here. The kernel is compared
with the shipped records front on all these blocks too, and is exact on them.

## Exactness

`Pair::compare` asks that records, each byte's rows, length, `trusted`, `len` and `injective` be the shipped front's. It stops at any difference, and at a block that is taken here and refused there.

| | same | refused by both | left to the shipped front, which takes it |
|---|---:|---:|---:|
| text, 52 blocks, 8 damaged copies of each | 261 | 94 | 113 |
| cargo, 39 blocks, 8 | 192 | 69 | 90 |
| rustc, 170 blocks, 3 | 432 | 163 | 85 |
| records, 43 blocks, 8 | 188 | 74 | 125 |
| random, 36 blocks, 8 | 177 | 61 | 86 |
| runs, 2 blocks, 40 | 52 | 13 | 17 |
| pattern, 88 blocks, 40 | 1,896 | 838 | 874 |
| onebyte, 2 blocks, 40 | 48 | 14 | 20 |
| Wikidata, 431 blocks, 2 | 616 | 269 | 408 |
| made blocks, 8 seeds of 2,880, 1 (137 M symbols) | 17,661 | 24,060 | 4,140 |

- Every sound block was taken and is the same: all 863 blocks of the nine files (text 52, cargo 39, rustc 170, records 43, random 36, runs 2, pattern 88, onebyte 2, Wikidata 431), and every sound made block with a bound of at most 4 Mi rows.
- The damaged copies: symbols changed, run symbols written over a stretch, the end cut off, another bound, another alphabet, a doubled byte in the list, a stray place for symbol 256.
  The last column holds symbols past the alphabet, which the shipped front reads from the unused end of its list, and stray places for symbol 256, which no input can cause.
- Made blocks (`made CASES SEED`): every alphabet from 1 to 256, ranks crowded at 31 to 33, 62 to 65, 127 to 129, 190 to 193 and the last places, one rank throughout (a window then has the most moves there can be), symbol 256, runs up to 22 run symbols, long opening runs,
  blocks that end about a window's and a batch's border, no literal at all, bounds at the block's rows, one under and past them.
- One seed found a difference in an earlier state: places for symbol 256 out of order inside one chunk were taken here and not there. No Huffman stage writes such a list; the kernel now leaves the block.
- In the decoder (`wire.py`): all 863 blocks decode with the right CRC, 473 of them by this front (the rest take the settled ranks or `mtf_compact`). The copy's own unit tests pass with this
  front in place: 351, and 7 that need other files are not run. (One of them asks by the shipped front's bitmaps whether a fast front took the block; the copy leaves one word there for it.)
- `mutants.py`: 17 kernels with one error each (a class border, a move left out, the pairs in the wrong order, the ninth bit of a place, marks cleared late, ...), all caught.
- The `checked` profile (overflow checks, debug assertions) passes `made 2880 201` and every third block of cargo and text with 4 damaged copies; memcheck finds nothing on 60 made blocks.

## What the unsafe code rests on

- **No rank is trusted for a bound.** With one class a place is a byte, so under 256; with two it is a byte and one more bit that is set only where the byte is under 64, so under 320. A copy of the list has 512 entries
  and there are 352 marks, whatever the ranks were. A symbol past the list is noticed at the end of the block, by the largest symbol, and the result is thrown away.
- **The list.** The pack writes eight entries where at most as many were kept as were read, so it ends inside the `la + 64` (rounded up to 32) entries that it reads, however many places are marked.
- **The batch.** `structure` is called with fewer than 2,048 literals in the batch and adds at most 2,048 and 8 bytes of a last store: the arrays have 4,160. Symbols are read up to 96 bytes past a chunk; the block's last ones are read from a copy
  that has literals after them.
- **Records.** Room is reserved for one a symbol, one for each 127 rows of the bound, and two windows. Rows of long runs are held to the bound when they are measured, before any of their records is written.
- **Entries** hold 24 bits of rows. The bound is at most 4 Mi, rows are compared with it after each batch, and a batch adds at most 2,048 × 127.
- **The assembly** uses no stack and no register it does not name; its places in `State` and `Batch` come from `offset_of!`, and what is loaded aligned is asserted when it is compiled. It holds pointers to both batches at once: one is read, the other's `v` rows are written.
- `Turn` holds pointers, written anew in each call of `front`; so `Send` and `Sync` are sound to claim for it.
- AVX2, BMI1, BMI2, LZCNT and POPCNT are asked for on every call. No pext or pdep, no gather.

## What lost, and what each step gave

Thousands of cycles, cargo block 11 / text block 11.

| version | cargo | text |
|---|---:|---:|
| step 4 not there yet; intrinsics but for the loop and the pack; widths of long runs put into the window's widths | 2,862 | 1,068 |
| `structure` in assembly: addresses without an index, halves stored by `vmovhps`, one test for long runs in a chunk | 2,768 | 977 |
| the next batch's trace in the window loop | 2,506 | 902 |
| the whole turn of a window in one block of assembly, all widths spread once a batch (8 KB more in L1) | 2,451 | 894 |
| the widths spread window by window again, rows over 127 straight to the counts | 2,415 | 881 |
| chunks of 2,048 symbols, not 1,024, and one loop over the long runs, not one in another | 2,401 | 865 |

- Marks and a loop over the bits of a window's long runs in Rust cost about 40 slots a window in moves to and from the stack: hence the one block.
- Patching long widths window by window: a mispredict or two for each window that has one, some 500 on the text block.
- Not built, by arithmetic only: windows of 128 (the trace doubles, 3 slots a literal more with two classes, and the pack saves under 2); starting the pack at the first dead entry (on a binary nearly every window has one among the first 32; the start would be a mispredict).

## What is left

Cargo block 11 is 18.5 slots a literal, 4.6 cycles if all four were always filled; it takes 5.4.

- The window's own five and the woven three are 8 of them, the pack 4.5, `structure` 2.7, transpositions 1.2, what lies inside the eights 0.6, a window's widths, records and pointers 1.3.
- About 250 k cycles are waits: the loop stores two things a literal and fills the store queue, and the pack then waits for the last marks and entries. A part of the next batch's transposition between the
  loop and the pack would fill them; it needs one batch more in hand.
- The 1,866 mispredicts are 43 k: ends of loops whose number of turns the data sets (chunks of a batch, long runs of a chunk, what a batch hands on), and windows that hold a run over 127 rows.
- The pack reads 320 entries a window for 256 bytes. It is the one part that grows with the alphabet.

Not covered: the model has no price for other cores, the second thread of a core or page faults of the records' first growth. Nothing was timed. The assembly has not been through Miri, which cannot run it.
A 32-bit or non-x86 build keeps the shipped front.

## Again

```
python3 research/explorations/compressed-front-end/windows/make.py          # target/cfe-windows/head, once
cd research/explorations/compressed-front-end/windows
T=../../../../target; C=../../../../corpora
CARGO_TARGET_DIR=$T/cfe-windows/build cargo build --release                 # `--profile checked` for the checked build
B=$T/cfe-windows/build/release
$B/check $C/other/cargo.bz2 $T/cfe/cargo.blocks 1 8                         # FILE LIST EVERY DAMAGED; lists by `cfe`'s `blocks`
$B/made 2880 101                                                            # CASES SEED
python3 mutants.py
./pair.sh                                                                   # cargo 11 and text 11; `oracle=1`, `flat=1`, `l3=90` may follow
K=shipped ./pair.sh                                                         # the same of the shipped front
./price.sh windows other/rustc 9 1 7879166 9578051                          # KERNEL FILE LEVEL TRACED BIT...
./parts.sh; ./short.sh other/text 14320484 256 512                          # by part; blocks cut short
CARGO_TARGET_DIR=$T/cfe-windows/build-plain cargo build --release --features plain; BUILD=$T/cfe-windows/build-plain ./pair.sh
python3 wire.py; (cd $T/cfe-windows/wired; CARGO_TARGET_DIR=../wired-build cargo build --release --example cfe)
$T/cfe-windows/wired-build/release/examples/cfe $C/other/cargo.bz2 9 39 1 $(cut -d' ' -f3 $T/cfe/cargo.blocks)
```

The first bits of the blocks priced: text 1, 2, 10 to 13 at 1530768, 3018922, 13136657, 14320484, 15450123, 16768326; cargo 2, 3, 10 to 13 at 3153629, 6609156, 29446680, 32731835, 35906301,
39271716; rustc 2, 3, 6, 7 at 3339878, 3899224, 7879166, 9578051.
