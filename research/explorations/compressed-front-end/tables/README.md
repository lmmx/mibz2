# Tables: a block's six Huffman tables for 9 to 15 thousand cycles

Candidate T of `../prices/T-suffix-tables.md`: a replacement for the whole of `Huff::build_into` (counts, limits, bases, canonical
order, root, second level). All cycles below are the simulator's (`../sim/README.md`), on traces of code that ran; nothing here was timed.

| six tables | shipped | shipped layout (`wide`) | lean lanes' layout (`lean`) |
|---|---|---|---|
| Wikidata block 73 | 56,402 | 9,409 | 9,147 |
| Wikidata block 71 | 64,499 | 9,746 | 9,436 |

The forecast was 25 to 42 thousand cycles and at most 60 mispredicts a table. The result is under that range: 1,600 cycles and 19 mispredicts a table.
In place in the shipped decoder, the Huffman stage outside its lookup loop goes from about 81 to about 34 k cycles (block 73) and from about 89 to about 33 k (block 71).
That is for full blocks; for the small ones between them see the prices.

The builder was attacked by somebody else after it was built, and repaired: the section *The attack* says what was found and what became of it. Since then it takes
**every** set of code lengths of 1 to 20 bits, over-subscribed ones too, with the shipped builder's result and at its own price. The shipped builder is
left only for processors without AVX2, BMI1, BMI2 and LZCNT.

## What is here

| file | what |
|---|---|
| `src/fast.rs` | the builder: `Maker::build` into a `Tab`, `Maker::parts` into any table that has the room `Parts` names |
| `src/lib.rs` | the entry layouts, `Layout` (an unsafe trait): `Wide` (that of `src/huff.rs`), `Lean`, `Lane` (that of `../lanes/src/tree.rs`) |
| `src/slow.rs` | the same tables entry by entry from the definition: the reference of the checks |
| `src/bin/check.rs`, `src/sets.rs` | the corpora's tables and random length sets against the shipped builder |
| `src/bin/seams.rs` | length sets aimed at the builder's borders; first written by the attacker |
| `src/bin/mem.rs`, `src/memcheck.rs` | every access looked at by Valgrind's memcheck (feature `guard`); first written by the attacker |
| `mutants.py` | whether those three notice a broken builder |
| `src/bin/price.rs`, `run.sh`, `prices.sh`, `hot.py`, `lines.py` | prices; by part of the builder; code size |
| `losers/`, `losers.sh` | what was tried and lost, as patches, to be priced again |
| `with-lanes/` | `Quick`: the builder as the lanes' `Build`, for their `Tree`, and its check against their `Plain` |
| `inplace/` | the shipped decoder with this builder in it: `make.py` (the change), `compare.sh` and `compare-made.sh` (both decoders on sound, damaged and made blocks) |

## How it works

A root entry is the sum of what its symbols add, and the fields never carry into each other. If the first code has `l` bits, the rest of
the entry depends only on the other `10 - l` bits. So the root is, code by code, one constant plus a run of `2^(10 - l)`
entries copied from a table for patterns of `10 - l` bits: one load, one add and one store for eight entries. This is the idea of the
*suffix tables*. The first design made each of those narrower tables from the codes again. The second (*tables by halving*)
made one from the next wider: a pattern of `j` bits is every other pattern of `j + 1`, and an entry whose symbols no longer
fit loses its last one. The builder takes the first for the root and for the widest level of each suffix table, and the second for all narrower levels.

1. **Lengths.** Copied, with zeros past the alphabet; a length over 31 is refused at once.
2. **Counts.** No counter in memory: each symbol adds a vector with a single one, loaded from 64 bytes at an address that slides with the
   length, so byte `31 - l` counts the codes of `l` bits. Two accumulators, each at most 129. This replaces the
   load, add and store per symbol of the shipped loop, whose chain through memory runs for as long as neighbours share a length.
3. **First places and last codes**: twenty scalar steps. A length of 0 or over 20 is refused here.
4. **Canonical order**: a counting sort that writes finished second-level cells (`symbol * STEP + length`) and not bare symbols. It runs from both ends of the
   alphabet at once, one chain up from each length's first place and one down from its last, because half the alphabet (the unused symbols) often shares one length.
5. **Constants.** Cells widened to entries: each short code as first, second and third symbol of an entry (`own`).
6. **`third`**: for patterns of up to `10 - 2 min` bits, the symbol they begin with, as an entry's third. Widest level from the codes, narrower ones by halving.
7. **`two` and `alone`**: for up to `10 - min` bits, the one or two symbols they begin with, as second and third; and only one. The widest `two` is `own` + `third`;
   a narrower one is halved from the wider, and an entry that is too long is replaced by the one in `alone`.
8. **Root**: `own` + `two`. The end symbol and 256 are struck out of the suffix tables if their codes are short (rare for the end symbol).
9. **Second level.** All patterns past the short codes lie at the end of the root. Per length: the pointers, eight at a time, are a ramp; the cells are the sorted cells of
   step 4, copied 48 at a time; only the few shorter codes under a length's first entry are repeated.

Most of the remaining cost was mispredicted loop ends, so trip counts are made not to vary: a span of 16 to 64 entries is always written as 64
(or 32), one of up to 8 as 8, and the next code covers the overshoot; codes too long for a level have span 0, so the short ones go by fours without a test.

**More codes than patterns.** The shipped decoder reads an over-subscribed set all the same: at the length where the patterns run out the first codes in order take
what is left, and all others are never met. So what it can reach is a complete set, and from that the tables are made. `cut`, called after step 4 and only for such sets, takes the lost
codes off the ends of the counts; limits, bases and order are written out for the whole set, as the shipped builder does.

**More cells than fit** (1,024 as shipped; only codes near 20 bits want so many): entries get cells as long as there is room, and the first that has none and all after it
are `NONE`, since later ones want as many or more. That is the shipped builder's rule too.

## The lean layouts and their exceptional entries

`Lean`: byte 0 = bits used | symbols << 6, bytes 1 to 3 the symbols, first one lowest. An exceptional entry (code over ten bits, end, 256, no code) has
byte 0 = 0, byte 1 = `64 - d` and in its upper half `w`: the next `d` bits (1 to 10) pick a half word `w` or after, counted from the table's first byte.
There is always such a cell, so one path of one load serves every kind:

    cell = half[w + (bits << 10 >> byte 1)]        (`bits`: 64 bits of input, the next one on top)

A cell of a long code is the low half of a one-symbol entry: byte 0 = bits used in all (11 to 20) | 1 << 6, byte 1 the symbol. Bit 6 clear means no symbol:
byte 1 = 1 is the end and 2 is symbol 256, with the bits used in byte 0. The cell 0 means no code, or cells that did not fit: leave the lane and let the shipped decoder decide.

`Lane` is the layout of `../lanes/src/tree.rs`: as `Lean`, but `w` counts from the second level's first cell, and a cell without a symbol is 0 for the end as for no code, or has symbol 256's bits
in byte 1. `with-lanes/src/lib.rs` implements the lanes' `Build` for it; run `cfe-tables-with-lanes` again after any change to `tree.rs`. The lanes first had the symbols from byte 3 down, and turned to this order
while this was being repaired; the builder writes it directly (`STRAIGHT`), so that the lanes' pass that turns the bytes is not made.
Its second level has room for every set, over-subscribed ones too: a length `10 + d` takes at most `2^d` cells and one more for each of its codes, the longest
another 1,024, so under 3,400 in all of 4,288.

## What a caller must do

The lengths must be in a buffer of 288 bytes (`Lens`), whatever stands past the alphabet, and be 1 to 20 each, as every reader of the format holds them already: `parts` returns `None` for a set with
another length, and `build` panics. There is no set to be sent elsewhere.

## Invariants of the unsafe code

They stand beside the code; in short:

- **Features**: AVX2, BMI1, BMI2 and LZCNT; only `Maker::new` makes a `Maker`, and only after finding them. No `pext` or `pdep`.
- **Layouts**: the builder writes where a `Layout` says and reads lengths back from what it made, so `Layout` is an unsafe trait with these conditions; those about constants are asserted where a builder is compiled.
- **Places in the sort**: the counts are of these very lengths, every one 1 to 20, so each length's places stay between its first and the next length's.
- **Spans**: codes in canonical order tile a level from 0 up. The set is not over-subscribed, or was cut, so no span ends past `2^bits`, and a write at most `BLOCK` (64) entries past it.
  Every table has those 64 entries of room; the next field of the root is written after the root.
- **Codes past the short ones**: `own` is read up to 3 past the last short code, into longer codes or cells of length 31 (as the lost codes of a cut set are), whose span is 0.
- **Cells**: the codes under a length's entries have as many cells as its pointers were given, and pointers are given only for cells within `CELLS`; a copy goes at most 48 cells further, and `SPARE` is 64.
- **Order of writing**: root, cells, then lengths, limits, bases, order: nothing written past an end is written after what stands there.
- **Pointers**: a caller's six pointers come from one to the whole table, since the root's is written through past the root's end.

The feature `guard` puts filled words between all fields of table and scratch; `check` and `seams` look at them after every build, and for `mem` they are out of bounds.

## Exactness

All on the final source, but where a line says otherwise.

- `check`: all 2,828 tables of all 603 blocks of `corpora/wikidata.bz2` and `corpora/other/{text,cargo,records,random,runs}.bz2`, each with
  pairs and triples on and off in all four combinations, so 11,312: each root entry, each used cell, the limits, bases, order and lengths equal to the shipped builder's; each `Lean` entry and every cell behind it, read by the formula
  above with noise below, equal to the shipped entry's meaning. With `guard`, debug assertions and overflow checks on, and 100,000 random sets the same way.
- Random length sets, 3 to 258 symbols, lengths 1 to 20: 1,200,006 (597,568 incomplete, 306,508 complete, 295,930 over-subscribed), 2,100,024 builds the same, 519,010 of them
  of over-subscribed sets and 233,898 of sets that want too many cells. None is sent elsewhere any more.
- `seams`: every set of three and of four symbols (192,000 builds), every alphabet at every single length with one odd symbol among them (250,880), the end symbol and 256 at every pair of lengths
  (174,400), counts beside powers of two (600,000), about 1,024 cells (500,000), sets that take every pattern exactly or one more or less (500,000), sets with a few codes too many at any length
  (500,000), all the same; 5,664 sets with a length of 0 or 21 to 255 refused.
- `mem`: 450,579 builds of the three layouts into allocations of just the size asked for, all scratch undefined before each: no error, no undefined output. 180,000 are random, 60,000 over-subscribed, 60,000 without room for all cells, 109,824 flat, 40,755 chains of lengths.
- `mutants.py`: 24 changes that break the builder, one at a time; each is refused by `check`, `seams` or `mem`, and `mem` alone sees a single byte read too far. Two more of the first run survived: each showed a line of the repair that did nothing, now removed. A third did no harm by itself and was replaced.
- `cfe-tables-with-lanes`: `Quick` equal to the lanes' `Plain` in every field and every cell that the root leads to: 2,828 tables of the corpora and 250,000 random sets, 61,484 over-subscribed.
  The lanes themselves with these tables (`../lanes/with-tables`, `check odd` and `check file`): 1,500 made blocks, alone, in pairs and threes, and every eighth block of Wikidata with damaged copies, as the shipped stage reads or refuses them.
- In place, `inplace/compare.sh 1000`: the Huffman stage's output, end bit and error the same from both decoders for all 603 blocks and 603,000 damaged copies (one to three bits changed, in three of four copies
  within the code lengths): 70,265 of those were read and 532,735 refused, at the same bit with the same error.
- In place, `inplace/compare-made.sh 20000 31 32 33 34 35 36 37 38`: 160,000 whole blocks written from any code lengths, two to six tables, with selector counts at the decoder's gates and limits, a random payload and
  one in four cut short: the same output, end bit and error from both. 21,126 were read, 105,620 ended at a code that is none, 15,134 at too many symbols for the selectors, 18,120 at the end of the data.
- The decoder copy's own library tests: all 351 pass, 7 are marked as ignored there.

## Prices

Cycles / slots / mispredicts for six tables, each after those of another block (`prices.sh`), with as many symbols an entry as the decoder allows for that block:

| block | shipped | `wide` | `lean` | `lane` |
|---|---|---|---|---|
| Wikidata 73 (after 71) | 56,402 / 121,917 / 854 | 9,409 / 27,766 / 112 | 9,147 / 27,075 / 105 | 9,673 / 27,967 / 123 |
| Wikidata 71 (after 73) | 64,499 / 132,354 / 1,070 | 9,746 / 28,489 / 123 | 9,436 / 27,777 / 117 | 9,775 / 28,650 / 122 |
| Wikidata 120 | 74,814 / 137,435 / 1,522 | 10,695 / 28,892 / 159 | 10,381 / 28,185 / 151 | 10,676 / 29,047 / 158 |
| Wikidata 200 | 65,982 / 120,475 / 1,379 | 10,715 / 28,275 / 168 | 10,381 / 27,570 / 157 | 10,736 / 28,445 / 168 |
| Wikidata 301 | 61,049 / 131,359 / 930 | 9,211 / 27,596 / 103 | 9,008 / 26,891 / 103 | 9,384 / 27,756 / 111 |
| Wikidata 350 | 75,769 / 139,300 / 1,521 | 10,904 / 28,977 / 168 | 10,613 / 28,266 / 159 | 10,965 / 29,149 / 171 |
| text 20 | 74,038 / 168,950 / 1,011 | 10,948 / 34,615 / 106 | 10,892 / 33,868 / 116 | 11,192 / 34,981 / 115 |
| text 40 | 75,013 / 161,775 / 1,160 | 10,928 / 34,204 / 111 | 10,882 / 33,519 / 119 | 11,253 / 34,515 / 125 |
| cargo 20 | 75,779 / 198,226 / 822 | 14,090 / 46,055 / 110 | 13,678 / 45,036 / 107 | 14,256 / 46,502 / 114 |
| cargo 33 | 77,332 / 194,741 / 1,007 | 14,314 / 44,552 / 146 | 14,259 / 43,555 / 158 | 14,464 / 45,015 / 150 |
| records 20 | 38,881 / 132,796 / 46 | 11,878 / 44,472 / 19 | 11,551 / 43,260 / 19 | 11,818 / 44,250 / 19 |
| random 20 | 45,875 / 136,373 / 214 | 13,010 / 42,501 / 88 | 12,627 / 41,497 / 84 | 13,357 / 42,970 / 98 |
| runs 1 (no triples) | 47,924 / 147,561 / 343 | 14,663 / 48,563 / 113 | 14,331 / 47,452 / 112 | 14,685 / 48,435 / 116 |
| Wikidata 33 (small: one symbol an entry) | 3,014 / 6,863 / 53 | 1,911 / 4,780 / 30 | 1,995 / 4,710 / 33 | 2,229 / 5,404 / 37 |
| Wikidata 28 (small) | 2,513 / 6,543 / 33 | 1,737 / 4,647 / 22 | 1,822 / 4,579 / 26 | 1,989 / 5,273 / 26 |
| Wikidata 72 (small) | 2,158 / 4,189 / 48 | 1,831 / 3,907 / 38 | 1,970 / 3,851 / 43 | 2,171 / 4,535 / 47 |
| hostile sets, after sound ones | 50,782 / 105,613 / 631 | 16,918 / 46,503 / 202 | 16,636 / 45,519 / 201 | 17,888 / 48,935 / 219 |

So full blocks of all these corpora cost 9 to 15 thousand cycles. Of Wikidata's 431 blocks 198 are small, and for those there is little to win.
The hostile six are over-subscribed at 1, 8 and 20 bits or want too many cells (`dump hostile`); by instructions such a table is 7,083 to 8,187, a sound one of 258 symbols 6,750, and the shipped builder's 9,949 to 23,875.
Traced or built again, the shipped builder moves by up to 3.5 per cent (56,113 to 58,077 on block 73), and this one by up to 3; the difference of `lean` from `wide` is at the edge of what that resolves.

Block 73 with cold data caches: shipped 56,895, `wide` 10,026, `lean` 9,813. With every branch predicted:
37,314, 7,794 and 7,577. The first block of a run, block 71 with untrained predictors: 72,481, 11,425, 11,339. Code touched, which the model does not price: 135 lines of 64 bytes shipped, 129 and 120 here.

### In place

The stage outside its lookup loop, cycles / slots / mispredicts:

| decoder | block 73 | block 71 |
|---|---|---|
| shipped | 81,948 / 187,145 / 993 | 88,611 / 194,831 / 1,209 |
| shipped, `read_selectors` not inlined | 81,328 / 184,821 / 979 | 88,505 / 192,617 / 1,234 |
| this builder | 41,373 / 101,469 / 241 | 40,418 / 99,588 / 253 |
| this builder, `read_selectors` not inlined (what `make.py` makes) | 33,710 / 91,858 / 251 | 32,722 / 90,370 / 255 |

The third row was 35,230 and 34,477 before the repair. The builder is not dearer; the loop that reads the selectors, inlined beside it, now has its bits on the stack instead of in a register. That
is chance, and it is worth 6,000 cycles a block, so the copy gives that loop a function of its own. With the same done to the shipped decoder the gain is 47.6 k (block 73) and 55.8 k (block 71),
or 0.88 and 1.03 ms by the forecast's rule (0.0185 ms for a thousand cycles a block, full blocks only). A model's figure, not a timing. The lookup loop is the same in the first, third and fourth row (570 to 571 k and 540 to 542 k). In the second it is 553 and 524 k, and it was that too in a
build in which nothing had been changed but the directory: so much does the same loop vary by how the function around it falls out.

### By part

Both blocks together, so twelve tables (`hot.py`; `wide`, first block with untrained predictors):

| part | cycles | mispredicts |
|---|---|---|
| lengths | 280 | 7 |
| counts | 1,114 | 8 |
| first places, last codes | 773 | 1 |
| canonical order | 3,239 | 8 |
| end symbol and 256 | 224 | 4 |
| constants | 228 | 11 |
| `third` | 1,834 | 49 |
| `two` and `alone` | 4,848 | 71 |
| root | 3,582 | 75 |
| second level | 2,195 | 58 |
| lengths, limits, bases, order written out | 838 | 5 |
| the caller's loop and marks | 2,963 | 19 |

## The attack

Every finding was run again before anything was changed.

| finding | verdict | what was done |
|---|---|---|
| `Layout` was a safe trait whose constants the safe `build` trusted: a layout of one's own could write out of bounds without `unsafe` | confirmed (it crashed) | an unsafe trait with its conditions stated; constants asserted at compile time; a test that a safe `impl` does not compile |
| `Tab::parts` took the root's pointer from the root alone, and the builder writes past it | confirmed (32 entries) | all six from one pointer to the table |
| over-subscribed sets went to the lanes' `Plain`, 4 to 19 times the shipped builder's work, on input that an attacker chooses | confirmed (101,647 and 187,303 instructions a table against 23,875 and 9,949) | the builder takes these sets itself: 7,083 and 8,187. No slow way is left, and the lanes' interface need not change |
| a set that wants too many cells was refused only after its root was built | confirmed | taken as well |
| a set of zeros only panicked in a build with overflow checks | confirmed | it is refused, in every build |
| `Tab::lens` had 288 bytes of which 256 were written | confirmed | it has 256 |
| "up to 14.1 k" was the range of the blocks priced; two others cost more | confirmed | the text says 9 to 15 thousand, and the two blocks are in the table |
| all prices had pairs and triples on, and the decoder turns them off for small blocks | confirmed | `price` follows the decoder's gates; three small blocks are in the table |

Nothing was rejected. No wrong table was found then or now.

## What lost

Cycles of `wide`; the first line is the builder as it is, run in the same way. The patches are in `losers/`, and `losers.sh` prices them.

| variant | 73 | 71 | 200 | cargo 20 | |
|---|---|---|---|---|---|
| none | 9,402 | 9,739 | 10,737 | 14,084 | |
| `levels`: every level of the suffix tables from the codes | 10,244 | 10,705 | 11,943 | 14,647 | fewer slots, 30 to 80 more mispredicts |
| `alone-first`: `third` from the narrow levels of `alone` (the attacker's) | 10,294 | 10,483 | 11,378 | 15,015 | 1,300 to 1,500 more slots and more mispredicts |
| `one-loop`: one loop for all spans of 16 and more, no branch between codes | 9,777 | 10,187 | 10,875 | 14,567 | 10 to 40 fewer mispredicts, 1,100 to 1,600 more slots |
| `halve-32`: halving 32 entries a turn | 9,828 | 10,229 | 11,278 | 14,414 | 900 to 1,400 more slots, no fewer mispredicts |
| `sort-by-masks`: the sort a length at a time from compare masks | 13,589 | 13,768 | 15,655 | 27,368 | twelve or so lengths a table times two to nine vectors, and loop ends |
| `four-chains`: the sort in four chains | 9,450 | 9,572 | 10,881 | 14,178 | -1.7 to +1.3 per cent: nothing that the model resolves |
| `pointers-16`: root entries of long codes 16 at a time | 9,406 | 9,515 | 10,807 | 14,017 | -2.3 to +0.7 per cent, two of four blocks dearer, and more slots on all: nothing that the model resolves. Not taken |

From before the repair, at 9,130 and 9,465 for blocks 73 and 71 at that time: the first version, all levels from the codes, 13,120 and 13,844 (281 and 309 mispredicts); halving with one loop a level 10,448 and 10,732;
blocks of 16 entries for `two` and 64 for the root 9,318 and 9,650; 64 and 64 9,223 and 9,479; 32 and 32 9,226 and 9,577; 32 and 16 9,773 and 9,937. All of the root by halving was priced on paper only, at 27 k: three passes over 1,024 entries a table where this makes one.
The attacker also tried one and three shorter codes under a pointer without a branch, for two: nothing.

## Not covered

- The simulator does not price instruction fetch; a builder runs once a block with cold code. It touches fewer lines than the shipped one.
- Each price is one block's after one other block's, with nothing of the decoder between them.
- `inplace` is a copy made by a script, for the comparison; it is no change to `src/`.
- The pointer rules (which pointer may reach what) were reasoned about only: no interpreter that checks them was at hand. Memcheck sees every access to memory on the heap; arrays on the stack (counts, places) it does not fence.

## What remains

In the builder, a sixth of the cost is mispredicted loop ends (about 19 a table): without them the six tables would take 7,800. The variants above were the ways named to get at them or at the sort, and none pays. Nothing worth having is left here.

Outside it, the stage in place still spends about 24 k cycles a block on header, selectors and code lengths, most of it on selectors, one at a time. The attacker named a reader that takes several
at once as the next thing to price. The lanes have it: `../lanes/src/head.rs` reads 57 bits of selectors as two masks, and header, selectors and code lengths together are about 10 k a block with it (10.4 k in their own `price.sh`, traced here with this builder: blocks 73 and 75 as a pair; tables 9.3 k).

## How to repeat it

From this directory, with `target/cfe-sim`, `target/cfe` and `target/cfe-shipped` built as `../kern/README.md` says:

    export CARGO_TARGET_DIR=$PWD/../../../../target/cfe-tables
    B=$CARGO_TARGET_DIR/release; C=$PWD/../../../../corpora
    cargo build --release -j 2 --offline
    $B/check 300000 $C/wikidata.bz2 $C/other/{text,cargo,records,random,runs}.bz2       # then 300001 and so on: other sets
    for s in range small flat odd "counts 600000" "cells 500000" "exact 500000" "over 500000"; do $B/seams $s; done
    cargo test --release --offline --doc                             # a layout in safe code does not compile
    CARGO_TARGET_DIR=$CARGO_TARGET_DIR/guard-plain cargo build --release --offline --features guard --bin mem
    for s in "random 60000" "over 20000" "full 20000" flat chain; do valgrind -q --redzone-size=4096 $CARGO_TARGET_DIR/guard-plain/release/mem $s; done
    CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true CARGO_TARGET_DIR=$CARGO_TARGET_DIR/guard \
      cargo build --release --offline --features guard --bin check --bin seams           # `check` and `seams` again from there
    python3 mutants.py
    (cd with-lanes && cargo build --release --offline && $B/cfe-tables-with-lanes 250000 $C/wikidata.bz2)
    python3 inplace/make.py                                          # then build both copies as `compare.sh` says
    inplace/compare.sh 1000; inplace/compare-made.sh 20000 31 32 33  # the first also writes the lists of blocks that `prices.sh` reads
    ./prices.sh; ./losers.sh
    ./run.sh wide 1                                                  # block 73, cold caches: region 2
    ./run.sh wide; python3 hot.py $CARGO_TARGET_DIR/traces/wide-0-17723888.t
