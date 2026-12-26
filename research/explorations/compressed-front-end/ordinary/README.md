# Two small changes to the ordinary route

The ordinary route is the one most dense blocks take: the front writes run records, Open is asked and declines, and the inverse
transform is walked from a table of 4 bytes a row. Two of its steps are changed here, and nothing else: the question to Open, which
the block-parallel driver asks twice, and the filling of the table.

All prices are the simulator's (`../sim`) with its default rules, on traces of code that ran, each block after another so that caches and predictor
are warm. They are model cycles, not times.

| | text 11 | cargo 11 |
|---|---:|---:|
| question to Open, shipped | 1,134 k | none (0.50 records a row: settled by their number) |
| the same, asked once | 522 k | none |
| the same, asked once and counted | 38 k | none |
| fill, shipped | 1,431 k | 2,598 k |
| fill by rows | 763 k | 1,370 k |
| whole block after its Huffman stage: shipped, both changes | 10,421 k, 8,660 k | 16,223 k, 14,995 k |

## What is here

- `src/rows.rs`: the fill by rows, a drop-in for `runs::fill_avx2_trusted`, and `takes`, the blocks it should have.
- `src/admit.rs`: `count`, the exact vector count, and `surely_over`, the one-sided bound.
- `src/bin/check.rs`, `guard.rs`, `price.rs`, `price.sh`: each stage alone, against the shipped one.
- `decoder/make.py`: writes two copies of the decoder into `target/cfe-ordinary`: `base`, the shipped one with marks and the private
  functions made public, and `changed`, that and `change.py`'s edits. Cargo features choose them: `once`, `count`, `bound`, `band`, `rows`.
- `decoder/build.sh`, `same.sh`, `price.sh`: build the copies, compare them over every block, price whole blocks.

## The question to Open

### Who asks

Open takes a block outright under 0.10 records a row, never from 0.21 up, and between them if its rows in runs of at most 16
(`m`) and its longer runs (`strips`) stay under a cap. From 0.15 up `within_cap` answers that by a scan of the records; below, the first
pass of Open's own constructor finds it out and stops.

`Decoder::plan` (`placed/contiguous.rs`) asks in `try_program`, then after a refusal in `invert_and_unrle_runs`, and in the rare case that this returns
`NotHandled` in `invert_runs`. Records, rows, primary row and cap are the same each time, so the answers are too.
The other callers:

| caller | asks |
|---|---|
| `decode_owned` in `lib.rs` (the pooled, fused and parallel drivers) | once; `invert_runs` again only after `NotHandled` on a block Open took |
| `SeqRouted` (the calling thread's decoder and the reader) | once; its fallback never asks |
| `Cooperative`, `coop.rs`, `parallel.rs`'s own inversion | never: they have their own `invert_runs` |

So only `plan` pays twice, and only there is an answer handed on.

### Handing the answer on

`Asked` holds a borrow of the records, the number of rows, the primary row and the cap if the block may go to Open. The calls that act on it
(`try_program_asked`, `invert_and_unrle_asked`, `invert_asked`) take those from it and have no other parameter for them. The borrow keeps the
records from being changed or refilled while the answer lives, and `Asked` carries the kernel's kind in its type, because the forced
one has another cap. The old functions are still there with their old parameters; each asks anew and calls the new one.

A block refused inside Open's first pass (0.10 to 0.15) is still refused twice, as shipped. With the feature `band` the count is made for those
too: see the losers.

### Counting

`count` compares 16 records at a time with the 16 before them, one record back. A record with its neighbour's byte is the rest of a run
cut at 127 rows, belongs to a run that is counted already, and adds nothing. Of the others those of at most 16 rows add their rows and the longer
ones count one strip. It looks at the caps every 1,024 records.

What it leaves out is the primary row. If that row is in a run of at most 16, or in none that matters, the scan's totals are these. If it is in a long
run, the scan counts that run as one row and one or two strips where the count has one strip. So each of the scan's totals is the count's or one more:

- a total past its cap here is past it there: refuse;
- both totals below their caps here are within them there: accept;
- otherwise (a total equal to its cap) the shipped scan answers.

Both totals only grow, so stopping early is no other answer. It needs two neighbouring records of one byte to be a cut run and nothing else, which holds when the
front's byte map is injective; the others go to the scan. No block of any corpus reached the edge.

`surely_over` is the simple alternative: the rows of all records of at most 16, less 16 for each record of 127 and 16 more. Past the cap, the block is
refused; otherwise the shipped scan answers.

**The count is the better one.** It costs 38 k cycles on text 11 where the bound costs 29 k. The bound can only refuse, and only for `m`: of the 36
blocks of the corpora that are scanned today it leaves 10 to the scan (cargo 1 of 3, rustc 2 of 2, runs 2 of 2, wikidata 5 of 5), each at
half a million cycles or more. The count leaves none.

## The fill by rows

### How it works

The shipped loop takes a record at a time and stores its rows eight to a step. The number of steps is a branch on the data (29 k
mispredictions on text 11), and most stores write rows that the next record writes again.

Here `next[c]` holds the table's entry for the next row of byte `c`: its place shifted up by 8, and `c`.

1. **Gather.** A record stores that one entry at its first row in a tile of 2,048 rows on the stack, which holds `NONE` elsewhere, and moves
   `next[c]` and the row on by its width. Eight records to a turn and no branch but the loop's.
2. **Spread.** The rows of a run have entries that grow by 256 a row. So an entry less 256 times its row is the same for a whole run, and a row
   without an entry takes that difference from the nearest row before it that has one. Eight rows at a time: subtract, take the signs (a row without
   an entry), look the eight sources up in a table of 256, permute, take the carry where there is none among the eight, and
   subtract from the rows again. The rows are put back to `NONE` on the way.

Each step of the second pass waits for the carry of the one before, so a full tile is done in two halves side by side. The second half's
first carry is found by scanning back from the middle. The two halves share the vector of row numbers, because only differences count.

**The known hole.** That scan needs a record in the first half. In a full tile there is one: a half has 1,024 rows or more and a record at most
127. The last tile of a block may have too few rows, so it is not split: one pass from its first row with the old carry, and no scan back
at all.

Stores to the table are unaligned. The table has room for 8 entries past its end, as the shipped fill asks, and no more.

### Which blocks

The second pass costs the same whatever the runs are, and the shipped loop does little for a long one. Stage alone, cycles at the default 55 and at
90 for the shared cache:

| block | records a row | shipped | by rows | shipped, 90 | by rows, 90 |
|---|---:|---:|---:|---:|---:|
| pattern 4 | 0.00 | 163 k | 409 k | 219 k | 491 k |
| rustc 159 | 0.05 | 641 k | 519 k | 668 k | 620 k |
| wikidata 130 | 0.06 | 549 k | 525 k | 587 k | 626 k |
| wikidata 65 | 0.07 | 641 k | 554 k | - | - |
| wikidata 275 | 0.10 | 652 k | 608 k | 692 k | 716 k |
| runs 0 | 0.18 | 930 k | 780 k | 974 k | 883 k |

They cross near 0.05 on the default rules, and on the slower cache a little over 0.10 where widths are easy to predict (wikidata) and under 0.05 where they
are not (rustc 159). **The rule: at least one record for every 12 rows, and at least 4,096 rows** (caution only: 1,084 rows from
the middle of text 11 cost 3.0 k shipped and 2.4 k here, with the lookup table in the cache already). At its worst here it costs 24 k (wikidata 275 on
the slower cache). Where in this range the line is hardly matters: Open takes the blocks between 1/64 and 0.10 outright, so but for a rare refusal those that
reach the fill are either under 1/64, where the shipped loop is far better, or over 0.10.

## Prices inside the decoder

Cycles in thousands / mispredictions in thousands. `rest` is the inversion's own work about the walk.

| block | front | question | fill | walk | rest | finish | sum | slots |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| text 11, shipped | 1,633 / 17.1 | 1,134 / 6.4 | 1,431 / 29.4 | 4,261 / 4.9 | 843 / 13.4 | 1,121 / 10.0 | 10,421 / 81 | 24,050 |
| text 11, asked once | 1,633 / 17.1 | 522 / 3.2 | 1,432 / 29.5 | 4,264 / 4.8 | 847 / 13.6 | 1,120 / 10.0 | 9,817 / 78 | 22,626 |
| text 11, asked once, bound | 1,633 / 17.1 | 29 / 0.0 | 1,436 / 29.5 | 4,265 / 4.8 | 848 / 13.6 | 1,121 / 10.1 | 9,331 / 75 | 20,877 |
| text 11, asked once, count | 1,633 / 17.1 | 38 / 0.0 | 1,433 / 29.3 | 4,264 / 4.7 | 848 / 13.7 | 1,117 / 9.9 | 9,334 / 75 | 20,906 |
| text 11, fill by rows | 1,634 / 17.1 | 1,042 / 6.5 | 763 / 1.0 | 4,252 / 4.8 | 845 / 13.6 | 1,115 / 9.9 | 9,651 / 53 | 23,872 |
| text 11, count and rows | 1,633 / 17.1 | 38 / 0.0 | 763 / 1.1 | 4,263 / 4.7 | 846 / 13.6 | 1,117 / 9.9 | 8,660 / 46 | 20,333 |
| cargo 11, shipped | 8,584 / 174.6 | - | 2,598 / 21.6 | 4,380 / 4.9 | 302 / 3.6 | 359 / 3.7 | 16,223 / 208 | 37,023 |
| cargo 11, asked once, count | 8,582 / 174.5 | - | 2,596 / 21.4 | 4,379 / 4.8 | 302 / 3.6 | 359 / 3.7 | 16,218 / 208 | 37,023 |
| cargo 11, fill by rows | 8,590 / 174.8 | - | 1,370 / 0.8 | 4,384 / 4.8 | 301 / 3.6 | 360 / 3.7 | 15,004 / 188 | 33,589 |
| cargo 11, count and rows | 8,589 / 174.9 | - | 1,370 / 0.8 | 4,374 / 4.8 | 302 / 3.6 | 359 / 3.7 | 14,995 / 188 | 33,589 |
| text 21, shipped | 1,787 / 18.5 | 1,189 / 5.6 | 1,495 / 28.8 | 4,239 / 4.7 | 849 / 13.7 | 1,158 / 10.3 | 10,717 / 82 | 25,230 |
| text 21, count and rows | 1,789 / 18.6 | 40 / 0.0 | 798 / 1.0 | 4,229 / 4.7 | 857 / 13.8 | 1,159 / 10.4 | 8,872 / 49 | 21,127 |
| text 45, shipped | 2,352 / 20.8 | - | 1,811 / 28.0 | 4,273 / 4.9 | 720 / 11.7 | 969 / 11.6 | 10,126 / 77 | 24,165 |
| text 45, count and rows | 2,352 / 20.8 | - | 951 / 1.0 | 4,266 / 4.8 | 728 / 11.7 | 969 / 11.6 | 9,267 / 50 | 22,715 |
| cargo 20, shipped | 7,331 / 141.1 | - | 2,428 / 24.0 | 4,351 / 4.8 | 400 / 5.4 | 423 / 4.5 | 14,933 / 180 | 34,318 |
| cargo 20, count and rows | 7,336 / 141.3 | - | 1,270 / 0.9 | 4,344 / 4.8 | 402 / 5.4 | 424 / 4.6 | 13,777 / 157 | 31,359 |
| cargo 33, shipped | 2,761 / 48.2 | 1,658 / 12.7 | 1,205 / 20.5 | 4,166 / 4.7 | 369 / 1.5 | 666 / 0.3 | 10,825 / 88 | 25,906 |
| cargo 33, count and rows | 2,763 / 48.4 | 53 / 0.0 | 735 / 1.2 | 4,163 / 4.8 | 369 / 1.5 | 666 / 0.3 | 8,748 / 56 | 21,051 |
| rustc 3, shipped | 2,510 / 39.1 | 1,657 / 10.4 | 1,207 / 16.4 | 4,108 / 4.8 | 673 / 0.9 | 1,351 / 0.1 | 11,505 / 72 | 29,952 |
| rustc 3, count and rows | 2,507 / 39.0 | 55 / 0.0 | 766 / 1.0 | 4,100 / 4.8 | 672 / 0.9 | 1,351 / 0.2 | 9,450 / 46 | 24,807 |
| rustc 60, shipped | 8,942 / 184.0 | - | 2,667 / 20.1 | 4,422 / 4.8 | 313 / 4.0 | 367 / 4.1 | 16,712 / 217 | 38,172 |
| rustc 60, count and rows | 8,949 / 184.5 | - | 1,412 / 0.7 | 4,419 / 4.9 | 316 / 4.0 | 367 / 4.1 | 15,462 / 198 | 34,535 |

`slots` are the sum's, in thousands. The symbols come before all this: on text 11 the header and tables are 208 k and the lookups 1,928 k in every
copy, so that block goes from 12,557 k to 10,798 k; `../ORDINARY.md` has 0.27 M and 6.33 M for cargo 11. The question in the `fill by rows` copy is the shipped
scan, twice, compiled into a function of its own.

The stages that were not changed keep their prices to within about 1%, so nothing moved downstream. The simulator's own output for all of these is in
`results/whole-blocks.txt`.

**A slower shared cache** (`l3=90`). The shipped fill hardly notices, as its mispredictions hide its misses; the fill by rows does.

| `l3=90` | fill, shipped | fill by rows | question, shipped | counted | sum, shipped | both |
|---|---:|---:|---:|---:|---:|---:|
| text 11 | 1,447 | 876 | 1,136 | 57 | 13,215 | 11,576 |
| text 21 | 1,512 | 914 | 1,192 | 61 | 13,497 | 11,768 |
| text 45 | 1,828 | 1,076 | - | - | 12,933 | 12,184 |
| cargo 11 | 2,615 | 1,522 | - | - | 19,053 | 17,964 |
| cargo 20 | 2,444 | 1,414 | - | - | 17,776 | 16,751 |
| cargo 33 | 1,229 | 851 | 1,663 | 80 | 13,406 | 11,436 |
| rustc 3 | 1,233 | 879 | 1,662 | 82 | 13,939 | 11,996 |
| rustc 60 | 2,684 | 1,567 | - | - | 19,577 | 18,458 |

Its gain on text 11 falls from 668 k to 571 k and on cargo 11 from 1,228 k to 1,093 k. Both fills write the same lines of the
table and miss about the same number of them (61 k and 63 k past the second cache). In the shipped one the mispredictions leave the store buffer time to
empty; here it fills: 76 k lost slots become 430 k.

## Exactness

- **Answer.** `check admit`: `count` and `surely_over` against `within_cap` on every one of the 863
  blocks, with the block's own cap, and then with both caps set within two of the block's own totals, for primary
  rows inside, beside and at the ends of long runs and of runs cut at 127: 447 k cases on real records and 11.9 M on made ones, none wrong. The edge
  is left to the scan in 28% of these made cases and in none of the blocks'.
- **Fill.** `check fill`: every one of the 863 blocks of the nine corpora, 595 M rows, against the shipped fill, all entries; 63,000 made blocks
  with alphabets of 1 to 256 bytes and widths of up to 1 to 127; every number of rows from 1 to 2,300, 4,000 to 4,200 and 6,100 to 6,200 at ten
  widths with 1 and with 3 bytes. None differs. (`takes` is not asked here: the kernel is exact for sparse blocks too.)
- **Bounds.** `guard`: 40,000 made blocks with records and table allocated to the byte and a page behind each, or before each, that may not be touched. With
  the table's room cut from 8 spare entries to 6 the same program stops with a fault, so it does see one.
- **Decoder.** `same.sh both`: all 863 blocks take the same way through the decoder and give the same end, checksum and bytes; so do the copies
  with one change each on text, cargo, rustc, runs and wikidata. 2,118 damaged copies of the blocks of text, cargo, rustc, runs, pattern and
  onebyte, with one to three bits turned over, half of them in the header and tables: the same way, and refused or not alike.
- The decoder's own unit tests pass in the copy with both changes: 352, with 7 marked to be ignored. Its integration tests were not run.

## What the unsafe code rests on

- **`rows::fill`** has the shipped fill's contract: AVX2; records of 1 to 127 rows that add up to `n`; `next` the exclusive sums of the counts of those same
  records. `runs::fill` calls it only where it called the shipped one, for records of a finished front (`trusted`) and their own `n`. And `n` below
  2^20, which `takes` tests, so that entries and shifted rows stay under 2^28 and the sign bit is free to say `NONE`. (The format's most is 900,000.)
- A turn starts below row 2,048 of the tile and goes on for at most 8 x 127 rows; the tile has room for that and one more step of 32. So the last
  record's store, the last step's load and the rows moved to the front are inside it.
- The rows left at a flush are fewer than 32 past a multiple of 32, and all behind them are `NONE`, so moving 32 moves them all.
- The table is written in whole steps of eight from row 0, up to the first multiple of eight at or past `n`: at most 7 entries past it, and 8 are reserved.
  All `n` entries are written before `set_len`.
- The scan back from the middle ends in the first half, as said above.
- The two assembly fragments are one permute, written out because the compiler makes two shuffles of it, and an empty one that keeps a pointer in a register
  of its own (below).
- **`admit`** reads whole vectors only where 16 records are left, and one record back only from the second record on. A lane counts at most 64 records
  between two sums.

## Losers

| tried | text 11 | cargo 11 | |
|---|---:|---:|---|
| fill, final form | 761 k | 1,368 k | alone |
| first form: intrinsics, turns of 4 | 871 k | - | |
| one permute in assembly, a pointer into the tile | 838 k | 1,552 k | |
| turns of 8, one row vector for both halves | 845 k | 1,560 k | without plain pointers, no gain |
| tile of 1,024 rows | 794 k | 1,399 k | |
| of 1,536 | 772 k | 1,379 k | |
| of 3,072 | 759 k | 1,367 k | under 1%, for 4 KB more of the first cache |
| of 4,096 | 747 k | not priced | 2%, for 8 KB more |
| prefetch of the table ahead of the second pass | 778 k (877 k with `l3=90`) | 1,384 k (1,521 k) | the misses come in order already |
| `surely_over` for `count` | 29 k for 38 k | - | leaves 10 of 36 scanned blocks to the scan |

What made the last tenth of the fill was not a better algorithm but addresses. A store to an address with an index cannot use the third address port, and the
gathering is one store and a load a record; with every pointer in a register of its own it runs at the port's two cycles a record.

Rejected on paper: expanding in place in the table (as many stores, and lines split between them); 7-bit records with a rotation of bytes (the same store
port, dearer steps); a lookup table of bytes widened at use (one more step on the port that is already full).

**The count for the band under 0.15 too** (feature `band`). Those blocks are asked by Open's own first pass, which is work well spent where the block is taken.
On rustc 163, refused, the count saves both first passes: 37 k instead of 1,571 k. But 34 blocks of the corpora in that band are taken and would pay
the count for nothing, and this one is refused. Over all corpora that is 1.5 M saved and about 1.3 M spent, so it is not part of `both`.

## To repeat it

```
python3 decoder/make.py [REV]                # the two copies of the decoder (from HEAD if none is given; priced at 1e842bc17d6)
decoder/build.sh                             # base once bound count band rows both
export CARGO_TARGET_DIR=<top>/target/cfe-ordinary/build; cargo build --offline --release -j 2
```

Block lists belong in `target/cfe-ordinary/blocks/<corpus>.blocks`, made with `cfe`'s `blocks FILE`. Then, with `B=$CARGO_TARGET_DIR/release`:

```
$B/check fill FILE BLOCKS 1;  $B/check fill made 60000 7;  $B/check fill edges
$B/check admit FILE BLOCKS 1; $B/check admit made 20000 5
$B/guard 40000 1
decoder/same.sh both;  decoder/same.sh both 6 1            # as shipped; with 6 damaged copies of each block
./price.sh loop text 10 11 -- l3=90;  ./price.sh rows text 10 11 -- l3=90       # also scan, count, bound
SKIP=101,102,106,110,1,6 decoder/price.sh both text 10 11 -- l3=90              # whole blocks, by stage
```

The tracer takes 60 million instructions, two blocks from the front on. `SKIP` names the stages to leave out (100 more for the first block's).
