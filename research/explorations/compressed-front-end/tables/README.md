# Tables: a block's six Huffman tables for 9 to 14 thousand cycles

Candidate T of `../prices/T-suffix-tables.md`: a replacement for the whole of `Huff::build_into` (counts, limits, bases, canonical
order, root, second level). All cycles below are the simulator's (`../sim/README.md`), on traces of code that ran; nothing here was timed.

| six tables | shipped | shipped layout (`wide`) | lean lanes' layout (`lean`) |
|---|---|---|---|
| Wikidata block 73 | 56,677 | 9,432 | 9,227 |
| Wikidata block 71 | 64,227 | 9,605 | 9,357 |

The forecast was 25 to 42 thousand cycles and at most 60 mispredicts a table. The result is under that range: 1,600 cycles and 19 mispredicts a table.
In place in the shipped decoder, the Huffman stage outside its lookup loop goes from 81.9 to 35.2 k cycles (block 73) and from 88.6 to 34.5 k (block 71).

## What is here

| file | what |
|---|---|
| `src/fast.rs` | the builder: `Maker::build` into a `Tab`, `Maker::parts` into any table that has the room `Parts` names |
| `src/lib.rs` | the entry layouts, `Layout`: `Wide` (that of `src/huff.rs`), `Lean`, `Flip` (that of `../lanes/src/tree.rs`) |
| `src/slow.rs` | the same tables entry by entry from the definition: the reference for `Lean`, and the way out for sets that `parts` refuses |
| `src/bin/check.rs`, `src/sets.rs`, `mutants.py` | exactness; random length sets; whether the check notices a broken builder |
| `src/bin/price.rs`, `run.sh`, `prices.sh`, `hot.py`, `lines.py` | prices; by part of the builder; code size |
| `with-lanes/` | `Quick`: the builder as the lanes' `Build`, for their `Tree`, and its check against their `Plain` |
| `inplace/` | the shipped decoder with this builder in it: `make.py` (the change), `compare.sh` (both decoders on sound and damaged blocks) |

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
3. **First places and last codes**: twenty scalar steps. Lengths of 0 or over 20 and over-subscribed sets are refused here.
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

## The lean layouts and their exceptional entries

`Lean`: byte 0 = bits used | symbols << 6, bytes 1 to 3 the symbols, first one lowest. An exceptional entry (code over ten bits, end, 256, no code) has
byte 0 = 0, byte 1 = `64 - d` and in its upper half `w`: the next `d` bits (1 to 10) pick a half word `w` or after, counted from the table's first byte.
There is always such a cell, so one path of one load serves every kind:

    cell = half[w + (bits << 10 >> byte 1)]        (`bits`: 64 bits of input, the next one on top)

A cell of a long code is the low half of a one-symbol entry: byte 0 = bits used in all (11 to 20) | 1 << 6, byte 1 the symbol. Bit 6 clear means no symbol:
byte 1 = 1 is the end and 2 is symbol 256, with the bits used in byte 0. The cell 0 means no code, or cells that did not fit: leave the lane and let the shipped decoder decide.

`Flip` is the layout of `../lanes/src/tree.rs`: symbols from byte 3 down, exceptional entries with their bytes reversed, 0 for the end as for no code, and symbol
256 with its bits in byte 1. `with-lanes/src/lib.rs` implements the lanes' `Build` for it. That interface was still moving while this was written (symbol 256's cells
and the field `used` came in between two runs of the check), so run `cfe-tables-with-lanes` again after any change there. To use it, depend on this crate and copy that file.
Its second level has room for every set that is not over-subscribed: a length `10 + d` takes at most `2^d` cells and one more for each of its codes, the longest
another 1,024, so under 3,400 in all of 4,288.

## What a caller must do

`parts` refuses (returns `None`) over-subscribed sets, lengths outside 1 to 20 and sets with more than `CELLS` second-level cells (1,024 as shipped). A decoder keeps its present
builder for those, as `inplace` does: its meaning of over-subscribed sets is kept exactly, and no table of any corpus goes there. `Maker::build` uses `slow.rs`
instead, which is right for a check but too slow to offer to hostile input. The lengths must be in a buffer of 288 bytes (`Lens`), whatever stands past the alphabet.

## Invariants of the unsafe code

They stand beside the code; in short:

- **Features**: AVX2, BMI1, BMI2 and LZCNT; only `Maker::new` makes a `Maker`, and only after finding them. No `pext` or `pdep`.
- **Places in the sort**: the counts are of these very lengths, every one 1 to 20, so each length's places stay between its first and the next length's.
- **Spans**: codes in canonical order tile a level from 0 up. The set is not over-subscribed, so no span ends past `2^bits`, and a write at most `BLOCK` (64) entries past it.
  Every table has those 64 entries of room; the next field of the root is written after the root.
- **Codes past the short ones**: `own` is read up to 3 past the last short code, into longer codes or cells of length 31, whose span is 0.
- **Cells**: the codes under a length's entries have as many cells as its pointers were given, checked against `CELLS` before a write; a copy goes at most 48 cells further, and `SPARE` is 64.
- **Order of writing**: root, cells, then lengths, limits, bases, order: nothing written past an end is written after what stands there.

The feature `guard` puts filled words between all these fields, and `check` looks at them after every build.

## Exactness

- `check` on `corpora/wikidata.bz2` and `corpora/other/{text,cargo,records,random,runs}.bz2`: all 2,828 tables of all 603 blocks, each with
  pairs and triples on and off in all four combinations, so 11,312: each root entry, each used cell, the limits, bases, order and lengths equal to the shipped builder's; each `Lean` entry and every cell behind it, read by the formula
  above with noise below, equal to the shipped entry's meaning. None went to the slow builder. With `guard`, debug assertions and overflow checks on.
- Random length sets, 3 to 258 symbols, lengths 1 to 20: 300,000 with `guard` and those checks, 1,000,000 without (498,077 incomplete, 255,438 complete, 246,485 over-subscribed); 1,750,000 tables the same, of which
  626,480 by the slow builder (over-subscribed, or over 1,024 cells).
- `mutants.py`: 15 changes that break the builder, one at a time; the check refuses each. (Its first run found a line that did nothing, now removed.)
- `cfe-tables-with-lanes`: `Quick` equal to the lanes' `Plain` in every field and every cell that the root leads to: 2,828 tables of the corpora and 200,000 random sets.
- In place, `inplace/compare.sh 200`: the Huffman stage's output, end bit and error the same from both decoders for all 603 blocks and 120,600 damaged copies (one to three bits changed, in three of four copies
  within the code lengths): 14,005 of those were read and 106,595 refused, at the same bit with the same error. The decoder's own tests that touch the Huffman stage and blocks (42, among them
  the builder against the reference and against libbzip2's decoding) pass with the new builder.

## Prices

Cycles / slots / mispredicts for six tables, each after those of another block (`prices.sh`):

| block | shipped | `wide` | `lean` |
|---|---|---|---|
| Wikidata 73 (after 71) | 56,677 / 121,881 / 866 | 9,432 / 27,646 / 112 | 9,227 / 27,043 / 111 |
| Wikidata 71 (after 73) | 64,227 / 132,318 / 1,049 | 9,605 / 28,373 / 115 | 9,357 / 27,747 / 114 |
| Wikidata 200 | 65,105 / 120,439 / 1,333 | 10,510 / 28,161 / 159 | 10,146 / 27,541 / 148 |
| Wikidata 350 | 74,901 / 139,264 / 1,474 | 10,696 / 28,866 / 163 | 10,410 / 28,242 / 153 |
| text 20 | 73,520 / 168,914 / 988 | 11,011 / 34,548 / 106 | 10,810 / 33,877 / 108 |
| cargo 20 | 75,804 / 198,190 / 821 | 14,102 / 45,970 / 110 | 13,959 / 45,022 / 116 |
| records 20 | 38,885 / 132,760 / 46 | 11,861 / 44,372 / 19 | 11,578 / 43,148 / 19 |
| random 20 | 45,829 / 136,337 / 213 | 12,962 / 42,494 / 84 | 12,805 / 41,518 / 88 |

`flip`, the lanes' present layout: 9,536 (73) and 9,639 (71). Block 73 with cold data caches: shipped 57,194, `wide` 10,169, `lean` 9,815. With every branch predicted:
37,204, 7,807 and 7,622. The first block of a run, block 71 with untrained predictors: 72,493, 11,492, 11,264. Code touched, which the model does not price: 134 lines of 64 bytes shipped, 126 and 120 here.

The in-place figure for block 73 (81.9 to 35.2 k) is 46.7 k, 0.86 ms by the same rule as the forecast (0.0185 ms a thousand cycles a block); for block 71 it is 54.2 k, 1.0 ms. A model's figure, not a timing.

By part, both blocks together, so twelve tables (`hot.py`; `wide`, first block with untrained predictors):

| part | cycles | mispredicts |
|---|---|---|
| lengths | 276 | 7 |
| counts | 1,114 | 8 |
| first places, last codes | 781 | 2 |
| canonical order | 3,230 | 8 |
| end symbol and 256 | 246 | 3 |
| constants | 220 | 10 |
| `third` | 1,841 | 53 |
| `two` and `alone` | 4,725 | 70 |
| root | 3,575 | 76 |
| second level | 2,192 | 62 |
| lengths, limits, bases, order written out | 878 | 5 |
| the caller's loop and marks | 3,430 | 19 |

So counts, first places and order are now about 2,560 cycles a block. The counts' chains through memory are gone; the order is bound by its two stores a symbol.

## What lost

Wikidata blocks 73 and 71, `wide` unless it says otherwise; the finished builder gives 9,432 and 9,605.

| variant | 73 | 71 | |
|---|---|---|---|
| every level of the suffix tables from the codes, first version | 13,120 | 13,844 | 281 and 309 mispredicts: a loop end a code a level |
| the same with all later improvements (`levels`, still built) | 10,434 | 10,900 | 172 and 191 mispredicts; fewer slots than the finished one |
| narrower levels by halving, one loop a level | 10,448 | 10,732 | 171 and 174 mispredicts |
| four chains in the sort | 9,091 | 9,404 | against 9,130 and 9,465 of two at that time: not worth its code |
| blocks of 16 entries for `two`, 64 for the root | 9,318 | 9,650 | against 9,130 and 9,465 for 32 and 64 |
| 64 and 64 | 9,223 | 9,479 | the same |
| 32 and 32 | 9,226 | 9,577 | the same |
| 32 and 16 | 9,773 | 9,937 | the same |
| all of the root by halving | 27 k, on paper | | three passes over 1,024 entries a table where this makes one; not built |

(The later 300 cycles are the limits, bases and order in the shipped arrays' exact form, and the room between fields.)

## Not covered

- The simulator does not price instruction fetch; a builder runs once a block with cold code. It touches fewer lines than the shipped one.
- Without AVX2, BMI1, BMI2 or LZCNT the shipped builder stays.
- Codebooks with over 1,024 cells (codes near 20 bits, which present encoders do not write) take the shipped builder in the shipped layout.
- `inplace` is a copy made by a script, for the comparison; it is no change to `src/`.
- The unsafe code was not run under an interpreter that checks each access: the guards see writes past a field, not reads. The reads were reasoned about only, beside the code.

## What remains

A sixth of what is left is mispredicted loop ends in the three placements and the second level (about 18 a table): without them the six tables would take 7,800.
The sort's 1,600 cycles a block could go only with a different second level. All that together is under 0.1 ms. The rest of the stage outside the lookup loop, about 26 k cycles of header, selectors and code lengths, is now the larger part.

## How to repeat it

From this directory, with `target/cfe-sim`, `target/cfe` and `target/cfe-shipped` built as `../kern/README.md` says:

    export CARGO_TARGET_DIR=$PWD/../../../../target/cfe-tables
    cargo build --release -j 2 --offline
    ../../../../target/cfe-tables/release/check 1000000 ../../../../corpora/wikidata.bz2 ../../../../corpora/other/{text,cargo,records,random,runs}.bz2
    cargo build --release --offline --features guard --bin check   # with a target directory of its own; add debug assertions and overflow checks
    python3 mutants.py
    ./run.sh shipped; ./run.sh wide; ./run.sh lean                 # block 73 after 71: region 2; `run.sh wide 1`: cold caches
    ./run.sh wide 0 wikidata 17723888 17354504                     # block 71 after 73
    python3 hot.py ../../../../target/cfe-tables/traces/wide-0-17723888.t
    (cd with-lanes && cargo build --release --offline && ../../../../../target/cfe-tables/release/cfe-tables-with-lanes 200000 ../../../../../corpora/wikidata.bz2)
    python3 inplace/make.py                                        # then build both copies as `compare.sh` says; it also writes the lists of blocks that `prices.sh` reads
    inplace/compare.sh 200 && ./prices.sh
