# The records front by traced windows

It replaces the front of `runs::front_compact` (`front_avx2_u8`, and the same with symbol 256) for text and binaries, and leaves what that leaves:
a record `byte << 8 | rows` for each run in order, runs over 127 rows in pieces of 127, each byte's rows, the block's length. The shipped front spends
10 model cycles a literal on text and 10 to 24 on binaries, most of it in mispredicted branches on how deep a rank is. This one has no branch on a rank:
4.5 to 4.8 cycles a literal on text, 4.9 to 5.7 on binaries, all of it, from symbols to records.

`src/front.rs` is the kernel, `make.py` writes the copy of the decoder that it is compared with, `check`, `made` and `seams` compare, `price` and the scripts
around it price, `wire.py` puts it into a copy of the decoder, `mutants.py` tests the tests. The table's fill is not here.

## How it works

Literals are taken 2,048 at a time, as 32 windows of 64. The list of bytes is kept oldest first, with no byte ever moved inside a window: a literal's
byte is written anew at the end and its old place is dead. So a window reads 64 entries at places that depend on the ranks alone, and those can be
worked out beforehand, for the 32 windows side by side.

1. **Structure** (`Work::structure`). 2,048 symbols at a time, 32 in a turn, no branch: which are literals, and each one's rows from the six symbols after it by
   byte shuffles; both closed up over the run symbols by a table of 256 shuffles. Two passes in one loop, the first 128 symbols ahead of the second. Runs of six run symbols or more are measured
   one at a time in one loop; those of seven or more are over 127 rows and go to a short list.
2. **The trace** (`rows_in`, `trace`, `rows_out`). The ranks are transposed, so that a vector holds literal `i` of each window. A literal's list position is taken back through the
   moves of the literals before it in its window, latest first: at a move of rank `r` a position up to `r` was one less, and one that falls below 0 is
   the byte of that very literal. Two instructions a move and vector (compare, add) for alphabets of up to 192 bytes, where a byte holds every position
   and place; three (a saturating add more) above, where ranks under 64 have a scale of their own. Transposed back, it is a list of places. The transpositions are four rounds; the last two are mostly
   shifts and blends, since one port has every shuffle.
3. **The window loop** (`turns`, in assembly), five instructions a literal: load the place, load the entry there, add the literal's rows, store a mark at the place, store the
   entry at the end. An entry is `rows so far << 8 | byte`, so the list is also the count of each byte's rows. The place is loaded over the low byte or two of a register that holds the
   marks' address, so that the mark's store has an address of one register, which the third address port can make.
4. **Between the literals of a window, the trace of the next batch,** all of it but for the block's first batch. The 28 pairs of eights (an eight of rows after the moves of an eight before it) are
   64 steps each, one to each literal: windows 4 to 31 do one pair. What lies inside an eight is 28 steps: windows 0 to 3 do two eights each.
5. **What the next window wants** (its widths spread to 32 bits, its places to 16 with two classes) and the **records** of the window before are made here, while the last marks and entries leave the store queue.
6. **The list closed up**, in place: the entries without the window's mark move up, eight at a time, by a table of 256, from the first 64 that have a dead one among them; those before stay where they are.
   Then the new entries' bytes are kept for the records of the next turn.

A mark is a byte that changes from window to window, so the marks are cleared once in seven batches. A window with a run over 127 rows leaves the assembly
after its records are written, and `in_pieces` spreads them.

**Rows over 127.** The list gets at most 127 rows of a run; the rest goes to the byte's count when its records are made in pieces. Only the sum is wanted, so it need not pass through the list, and
no run is lost by its byte coming again in the window. (The design as it was priced first added it to the entry after the window, and lost it in three cases of
four. Putting the exact width into the window's widths before the loop is right too, and was the first version here; it costs a mispredict for each such window.)

**What it does not take.** `front` returns `None` and the shipped front goes over the block, so its verdict stands: every refused block (a run of more than 21 run symbols, more rows
than the bound), a symbol past the alphabet rounded up to 32, places of symbol 256 that no Huffman stage leaves (not ascending, or not at a 255), a bound over 4 Mi rows. A block refused late costs a whole pass more; nothing sound is left.

**The shipped front's other outputs.** `trusted` (length under 2^24) and `len` follow from the length. `injective`, which `ranks` and the fill ask for, is a test of the block's list alone (`injective` here;
the shipped `seq_is_injective` serves). Its bitmaps `lit` and `one` are scratch, read nowhere else outside one unit test. The sums of the open admission (`within_cap`) and the prefix
states of the cooperative fill (`cuts`) are made later from records and counts, and are not touched. `try_program` and `invert_and_unrle_runs` read the same records.

## Prices

Model cycles of the whole front in thousands, slots in thousands, mispredicts; each block after the block before it.

| block | literals | shipped | | | this | | | a literal | ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **text 11** | 163,071 | 1,686 k | 5,202 | 17,312 | 782 k | 2,633 | 2,441 | 4.8 | 0.46 |
| text 2 | 168,381 | 1,726 k | 5,356 | 17,443 | 801 k | 2,687 | 2,535 | 4.8 | 0.46 |
| text 13 | 188,424 | 1,912 k | 5,972 | 18,851 | 880 k | 2,971 | 2,581 | 4.7 | 0.46 |
| text 44 | 247,495 | 2,387 k | 7,750 | 20,498 | 1,103 k | 3,762 | 2,835 | 4.5 | 0.46 |
| **cargo 11** | 446,650 | 8,707 k | 19,296 | 174,671 | 2,251 k | 8,108 | 4,557 | 5.0 | 0.26 |
| cargo 3 | 426,829 | 10,322 k | 22,434 | 201,657 | 2,162 k | 7,887 | 3,121 | 5.1 | 0.21 |
| cargo 13 | 318,875 | 6,653 k | 14,169 | 140,005 | 1,675 k | 5,928 | 4,309 | 5.3 | 0.25 |
| cargo 26 | 506,858 | 10,453 k | 22,231 | 223,968 | 2,526 k | 9,167 | 4,553 | 5.0 | 0.24 |
| cargo 37 | 169,522 | 1,659 k | 5,304 | 14,929 | 822 k | 2,701 | 3,082 | 4.9 | 0.50 |
| rustc 3 | 162,110 | 2,553 k | 6,612 | 39,427 | 855 k | 2,940 | 3,186 | 5.3 | 0.33 |
| rustc 7 | 210,093 | 4,014 k | 9,388 | 72,543 | 1,073 k | 3,730 | 3,631 | 5.1 | 0.27 |
| rustc 111 | 484,346 | 9,153 k | 20,765 | 179,691 | 2,411 k | 8,700 | 4,906 | 5.0 | 0.26 |
| rustc 156 | 70,647 | 763 k | 2,279 | 8,561 | 402 k | 1,241 | 2,295 | 5.7 | 0.53 |

A block of a binary with a small alphabet (cargo 37) or few literals (rustc 156) gains half, as text does; the ratios of 0.21 to 0.33 belong to blocks with alphabets over 192 bytes.

**Inside the decoder** (`wire.py`'s copy, with and without `SHIPPED_FRONT`; the block alone, so the predictor and the caches start cold; thousands of cycles) the shipped front is cheaper than alone here. The pair to quote as the gain is this:

| region of the decoder | text 11, shipped | with this front | cargo 11, shipped | with this front |
|---|---:|---:|---:|---:|
| the front | 1,639 | 789 | 8,575 | 2,261 |
| lookups of the Huffman stage | 1,929 | 1,930 | 6,331 | 6,332 |
| the rest of the Huffman stage | 208 | 208 | 268 | 268 |
| the stage after the front | 7,739 | 7,760 | 7,410 | 7,375 |
| the last | 1,123 | 1,121 | 359 | 359 |

So the front takes 0.48 and 0.26 of what it took: 850 k of 12.6 M a block of text, 6.3 M of 22.9 M a block of `cargo`. No other stage moves by more than 0.5%.

Against the frozen forecasts (`../prices/wave2-verdicts.md`):

| | shipped | forecast | range | came to |
|---|---:|---:|---:|---:|
| the design without step 4, text 11 | 1,637 | 1,000 | 920-1,150 | 870 |
| the same, cargo 11 | 8,575 | 2,850 | 2,650-3,500 | 2,534 |
| step 4 on top, text 11 | | 55 less | 20-80 | 87 less |
| the same, cargo 11 | | 230 less | 150-320 | 283 less |

(The shipped front alone is 1,686 and 8,707 here; the forecasts had it inside the decoder.) Three of the four are now better than their ranges, and the fourth is in its own. The version at 2,401 and 865 in the
table at the end was inside all four (944, 2,714, 79 and 313). The first stop rule, trace, window loop and list on cargo 11 above 6.0 cycles a literal, was met at 4.84 by the first version.

By part (`./parts.sh`, whose marks add about 15 k on the binary): thousands of cycles.

| part | cargo 11 | text 11 |
|---|---:|---:|
| structure (1) | 348 | 193 |
| transpositions, both (2), and the first batch's trace | 102 | 36 |
| windows: loop, weave, records, list (3 to 6) | 1,786 | 546 |
| the rest of a batch | 30 | 11 |

What else the machine may do, thousands of cycles:

| | cargo 11 | text 11 |
|---|---:|---:|
| as priced | 2,252 | 783 |
| every branch predicted | 2,167 | 743 |
| every load in L1 | 2,230 | 764 |
| the third level at 90 cycles | 2,383 | 883 |
| store addresses on ports 2 and 3 only | 2,712 | 949 |
| 5 cycles for a load that meets an older store 4 KiB from it | 2,269 | 788 |
| such a load waits for the store to be written | 2,629 | 923 |
| the three: no port 7, 5 cycles, 90 cycles | 2,777 | 983 |

**The price rests on port 7.** A literal is three loads and two stores; the mark's store has an address of one register so that port 7 can make it, and if port 7 does not, the loop is held at 2.5 cycles a literal. That
is 20% on both blocks, more than anything else here that the model takes for granted. Read the port 7 counter on the target before relying on the lower figure. (The last four rows are from a private copy
of the simulator; the shipped front has almost no such loads, 16 k and 4 k against 144 k and 49 k here.)

## From how many literals on

Blocks cut to N literals (`./short.sh`), cycles a block, 8 traced after 8 others:

| literals | text, this | shipped | binary, this | shipped |
|---:|---:|---:|---:|---:|
| 64 | 3,704 | 2,491 | 5,122 | 4,173 |
| 128 | 4,038 | 3,006 | 5,513 | 5,369 |
| 256 | 4,618 | 4,240 | 5,992 | 8,853 |
| 400 | 5,476 | 5,388 | 6,963 | 11,775 |
| 512 | 5,664 | 6,436 | 7,109 | 14,163 |
| 600 | 6,319 | 7,648 | | |
| 1,024 | 7,925 | 13,426 | 9,268 | 25,428 |
| 2,048 | 11,668 | 24,437 | | |
| 3,000 | 16,682 | 33,987 | | |

It is even at about 410 literals of text and 135 of a binary. **From 512 literals on** it wins on both; below that it loses about 1,200 cycles a block at most, so a caller that does not know
the number may as well ask for 1,024 symbols, or for nothing. (Rows matter too: a block of `pattern`, 8 literals and 112 run symbols for 900,000 rows, was 6.5 k here and 23.7 k in the shipped front, whose long runs are slower.)

### Blocks with few run symbols

These take `mtf::mtf_compact`, which writes the column and no records. The price of that front against this one's, on blocks cut to 8,000 literals, cycles a literal:

| | `mtf_compact` | this |
|---|---:|---:|
| `random` block 1 | 26.5 | 4.9 |
| `cargo` block 4 | 30.3 | 5.4 |

So about 21 to 25 cycles a literal, 19 M a block of random bytes, are there to be had in the front. Not all of it is gain: the stage after wants a
column (one byte a row, from records of mostly one row) or a fill from the records. Neither is made or priced here. The kernel is compared
with the shipped records front on all these blocks too, and is exact on them.

## Exactness

`Pair::compare` asks that records, each byte's rows, length, `trusted`, `len` and `injective` be the shipped front's. It stops at any difference, and at a block that is taken here and refused there.

| | same | refused by both | left to the shipped front, which takes it |
|---|---:|---:|---:|
| text, 52 blocks, 8 damaged copies of each | 263 | 94 | 111 |
| cargo, 39 blocks, 8 | 193 | 69 | 89 |
| rustc, 170 blocks, 3 | 432 | 163 | 85 |
| records, 43 blocks, 8 | 189 | 74 | 124 |
| random, 36 blocks, 8 | 178 | 61 | 85 |
| runs, 2 blocks, 40 | 52 | 13 | 17 |
| pattern, 88 blocks, 40 | 1,901 | 838 | 869 |
| onebyte, 2 blocks, 40 | 48 | 14 | 20 |
| Wikidata, 431 blocks, 2 | 620 | 269 | 404 |
| every fifth cargo block, 60; every twentieth rustc block, 40 | 422 | 199 | 236 |
| made blocks, 8 seeds of 2,880, 1 (137 M symbols) | 20,274 | 24,060 | 4,103 |

- Every sound block was taken and is the same: all 863 blocks of the nine files (text 52, cargo 39, rustc 170, records 43, random 36, runs 2, pattern 88, onebyte 2, Wikidata 431), and every sound made block with a bound of at most 4 Mi rows.
- The damaged copies: symbols changed, run symbols written over a stretch, the end cut off, another bound, another alphabet, a doubled byte in the list, a stray place for symbol 256.
  The last column holds symbols past the alphabet, which the shipped front reads from the unused end of its list, and stray places for symbol 256, which no input can cause.
- Made blocks (`made CASES SEED`): every alphabet from 1 to 256, ranks crowded at 31 to 33, 62 to 65, 127 to 129, 190 to 193 and the last places, one rank throughout (a window then has the most moves there can be), symbol 256, runs up to 22 run symbols, long opening runs,
  blocks that end about a window's and a batch's border, no literal at all, bounds at the block's rows, one under and past them. Before them fixed blocks: two places of symbol 256 changed over, inside a chunk of symbols and across two, and long runs on the
  literals about the ends of windows and batches.
- **The borders of the arrays** (`seams PART SEED`, a build with `--features guards`). The symbols, the places of symbol 256 and the records each end against a page that is not mapped for use, and 4 KiB of a known byte stand between the
  arrays of `State` and `Batch`, where memcheck sees nothing; they are looked at after each block. Each block is taken twice, the second time with a new buffer for the records.

  | part | blocks | same | refused by both | left |
  |---|---:|---:|---:|---:|
  | 0: runs of 0 to 23 symbols from every place about a chunk's end, 23 ends after them, 3 bounds | 144,072 | 173,416 | 113,392 | 1,336 (bounds over 4 Mi) |
  | 1: literals about the ends of windows and batches, long runs there, 3 seeds | 42,120 | 56,160 | 28,080 | 0 |
  | 2: a long run on every literal up to the bound, 3 seeds | 3,600 | 4,800 | 2,400 | 0 |
  | 3: symbol 256 everywhere about 32s and chunks | 21,850 | 41,796 | 1,904 | 0 |
  | 4: any bytes, places, lists, alphabet sizes and bounds, 8 seeds | 160,000 | 28,330 | 101,708 | 189,962 |

  No guard was touched and no unmapped page was reached. (A load that strays into a guard is not seen, a store is.)
- In the decoder (`wire.py`): all 863 blocks decode with the right CRC, 473 of them by this front (the rest take the settled ranks or `mtf_compact`). The copy's own unit tests pass with this
  front in place: 351, and 7 that need other files are not run. (One of them asks by the shipped front's bitmaps whether a fast front took the block; the copy leaves one word there for it, so that one no longer says anything about this front.)
- `mutants.py`: 31 kernels with one error each (a class border, a move left out, the pairs in the wrong order, the ninth bit of a place, marks cleared late, the pack begun too late, symbols read past their end, ...), all caught. Four of them, whose error is a load or a store out of place, are for `seams`.
- The `checked` profile (overflow checks, debug assertions) passes `made 1440 201` and every sixth block of cargo and text with 4 damaged copies; memcheck finds nothing on 460 made blocks and three rustc blocks with 2 damaged copies. An unoptimised build that keeps a
  frame pointer compiles, so the registers suffice, and passes `made 60 3`.

**Errors found on the way.** Places for symbol 256 out of order inside one chunk were once taken here and not by the shipped front; no Huffman stage writes such a list, and the block is now left. And the pack's new beginning (step 6) at first had an error
of memory: with a small alphabet a damaged block may have every place of a window past the list, the pack then began after its end, and its count, taken without a sign, ran on. Five of the eight seeds of `made` died of it. The count now has a sign, `seams` part 4 has blocks of one
symbol past a small alphabet, and a mutant undoes the repair.

## What the unsafe code rests on

- **No rank is trusted for a bound.** With one class a place is a byte, so under 256; with two it is a byte and one more bit that is set only where the byte is under 64, so under 320. The list has 384 entries
  and there are 352 marks, whatever the ranks were. A symbol past the list is noticed at the end of the block, by the largest symbol, and the result is thrown away.
- **The list.** The alphabet is rounded up to 32 places, so the pack reads whole 32s, up to entry `la + 64`. It writes eight entries where at most as many were kept as were read, so no store passes what has been read, however many places are marked. It begins at a
  multiple of 64 no greater than the least place. In a sound block that is inside the list; in a damaged one with one class it may be 192 at most, and then at most 32 entries from there are gone over.
- **The marks' addresses** are a register whose low byte (or two) is written over: the marks begin at a multiple of 256 and lie inside one page, which is asserted, and a `State` begins a page.
- **The batch.** `structure` is called with fewer than 2,048 literals in the batch and adds at most 2,048 and 8 bytes of a last store: the arrays have 4,160. Symbols are read up to 129 bytes past a chunk; the block's last ones are read from a copy
  that has literals after them.
- **Records.** Room is reserved for one a symbol, one for each 127 rows of the bound, and two windows. Rows of long runs are held to the bound when they are measured, before any of their records is written.
- **Entries** hold 24 bits of rows. The bound is at most 4 Mi, rows are compared with it after each batch, and a batch adds at most 2,048 × 127.
- **The assembly** uses no stack and no register it does not name. It has the distances between arrays as numbers, since `const` operands came with Rust 1.82 and the crate asks for 1.80; each number is asserted to be what `offset_of!` says, and so is the alignment of
  whatever is loaded aligned. It holds pointers to both batches at once: one is read, the other's `v` and `off` rows are written. Where it goes from one array to its neighbour (`lit` to `far`, `s` to `w`, `m` to all that is after it), the pointer is made from the whole structure.
- `Turn` holds pointers, written anew in each call of `front`; so `Send` and `Sync` are sound to claim for it.
- AVX2, BMI1, BMI2, LZCNT and POPCNT are asked for on every call. No pext or pdep, no gather.

## What each step gave, and what lost

Thousands of cycles, cargo block 11 / text block 11.

| version | cargo | text |
|---|---:|---:|
| step 4 not there yet; intrinsics but for the loop and the pack; widths of long runs put into the window's widths | 2,862 | 1,068 |
| `structure` in assembly: addresses without an index, halves stored by `vmovhps`, one test for long runs in a chunk | 2,768 | 977 |
| the next batch's trace in the window loop: the pairs of eights, windows 0 to 27 | 2,506 | 902 |
| the whole turn of a window in one block of assembly, all widths spread once a batch (8 KB more in L1) | 2,451 | 894 |
| the widths spread window by window again, rows over 127 straight to the counts | 2,415 | 881 |
| chunks of 2,048 symbols, not 1,024, and one loop over the long runs, not one in another | 2,401 | 865 |
| what lies inside the eights woven in too: two eights in each of windows 0 to 3 | 2,375 | 854 |
| the next window's widths and places made between the loop and the pack, no list of places of its own | 2,366 | 858 |
| the mark's address in one register | 2,367 | 841 |
| the two passes of `structure` in one loop, the first 128 symbols ahead | 2,325 | 818 |
| the list closed up in place, from the first 32 entries that have a dead one | 2,298 | 797 |
| from the first 64 instead | 2,276 | 792 |
| two of four rounds of the transpositions by shifts and blends | **2,251** | **783** |

What lost, against the version before it:

| tried | cargo | text |
|---|---:|---:|
| part of the transpositions between the loop and the pack, one batch more in hand: half a transposition goes through memory, 200 k slots more, and the waits it was to fill stay | 2,400 for 2,325 | 843 for 818 |
| records of a window after its own pack: their stores miss the cache just before the loop, which fills the store queue | 2,502 for 2,325 | 877 for 818 |
| where the pack begins worked out a turn ahead, so that a wrong guess is known sooner: the pack is faster and the loop after it slower | 2,317 for 2,298 | 800 for 797 |
| the pack without a loop, entered by one jump: 1% fewer slots and 11% fewer mispredicts, but each is known later | 2,320 for 2,298 | 810 for 797 |
| the pack from the first 128 with a dead entry | 2,283 for 2,276 | 816 for 792 |
| 1,280 bytes before the marks against loads that meet a store 4 KiB away: nothing in the model, 26 k and 4 k if one costs 5 cycles; not needed once the list has one copy | 2,401 for 2,401 | 865 for 865 |

- Marks and a loop over the bits of a window's long runs in Rust cost about 40 slots a window in moves to and from the stack: hence the one block.
- Patching long widths window by window: a mispredict or two for each window that has one, some 500 on the text block.
- **Beginning the pack at the first dead entry** was first turned down here with the reason that on a binary nearly every window has one among the oldest 32. That is wrong. Counted from the real ranks, the share of windows that have is 74% (cargo 3), 49% (cargo 11), 52% (cargo 13), 48% (cargo 26 and rustc 111),
  30% (rustc 7), 25% (rustc 3) and 1% (text 11). It is built now, and won on both blocks; how coarse the beginning is matters as much as the skip, since the end of the pack's loop is what is not foreseen.
- Not built, by arithmetic only: windows of 128 (the trace doubles, 3 slots a literal more with two classes, and the pack saves under 2); the one-class trace for batches without a rank of 192 or more where the alphabet is large (218 of the 219 batches of cargo 11 have one).
- A prefetch of the symbols or of the records' lines cannot be priced: the tracer gives it no address.

## What is left

Cargo block 11 is 18.2 slots a literal, 4.5 cycles if all four were always filled; it takes 5.0. Text block 11 is 16.1, 4.0 and 4.8.

- The window's own five and the woven three are 8 of them (five and two on text, where the store port holds the loop at two cycles a literal). No form with fewer than two stores a literal was found that does not cost more slots.
- Mispredicts are 4,557 and 2,441, 85 k and 40 k cycles: on cargo over half of them the end of the pack's loop, the rest loops whose number of turns the data sets and windows that hold a run over 127 rows.
- What is neither is about 140 k and 85 k: mostly the pack waiting for the last marks, and the shuffle port in `rows_out`.
- The pack goes over an eighth fewer entries than it did on cargo 11 (4.4 turns of 64 a window, not 5), and it is still the one part that grows with the alphabet.

Not covered: the model has no price for other cores, the second thread of a core or page faults of the records' first growth, and none for decoding: each form of a window's turn is 740 to 820 instructions, so one fits the 1,536 micro-operations that the target
keeps decoded and two with `structure` do not, and a batch changes form twice. Nothing was timed. The assembly has not been through Miri, which cannot run it, and no compiler of 1.80 was at hand: a lint for later library functions finds none, and the `const` operands and `&raw` pointers, which
it does not see, were taken out by hand. A block that is refused late costs a whole pass here before the shipped front's. A 32-bit or non-x86 build keeps the shipped front.

## Again

```
python3 research/explorations/compressed-front-end/windows/make.py          # target/cfe-windows/head, once
cd research/explorations/compressed-front-end/windows
T=../../../../target; C=../../../../corpora
CARGO_TARGET_DIR=$T/cfe-windows/build cargo build --release                 # `--profile checked` for the checked build
CARGO_TARGET_DIR=$T/cfe-windows/build-guards cargo build --release --features guards; $T/cfe-windows/build-guards/release/seams 4 1   # PART SEED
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

The first bits of the blocks priced are in the lists (`target/cfe/*.blocks`, third column); for the pairs above, text 1, 2, 10 to 13 at 1530768, 3018922, 13136657, 14320484, 15450123, 16768326; cargo 2, 3, 10 to 13 at 3153629, 6609156, 29446680, 32731835, 35906301,
39271716; rustc 2, 3, 6, 7 at 3339878, 3899224, 7879166, 9578051.
