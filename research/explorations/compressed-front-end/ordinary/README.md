# Three small changes to the ordinary route

The ordinary route is the one most dense blocks take: the front writes run records, Open is asked and declines, the inverse
transform is walked from a table of 4 bytes a row, and the bytes are scanned for RLE1's runs. Three of its steps are changed here,
and nothing else: the question to Open, which the block-parallel driver asks twice; the filling of the table; and that scan.

All prices are the simulator's (`../sim`) with its default rules, on traces of code that ran, each block after another so that
caches and predictor are warm. They are model cycles, not times.

| | text 11 | cargo 11 |
|---|---:|---:|
| question to Open, shipped | 1,134 k | none (0.50 records a row: settled by their number) |
| the same, asked once | 522 k | none |
| the same, asked once and counted | 38 k | none |
| fill, shipped | 1,431 k | 2,598 k |
| fill by rows | 761 k | 1,370 k |
| scan for RLE1's runs with the rest of the inversion, shipped | 843 k | 302 k |
| the same, by a list where runs are close | 471 k | 265 k |
| whole block after its Huffman stage: shipped | 10,421 k | 16,223 k |
| with the first two changes (`both`) | 8,671 k | 14,977 k |
| with all three (`all`) | 8,290 k | 14,976 k |

## What is here

- `src/rows.rs`: the fill by rows, a drop-in for `runs::fill_avx2_trusted`, and `takes`, the blocks it should have.
- `src/admit.rs`: `count`, the exact vector count, and `surely_over`, the one-sided bound.
- `src/fours.rs`: the scan for RLE1's runs, a drop-in for `rle::find_runs_avx2`.
- `src/craft.rs`: a bzip2 block for any column given as runs, for tests to the row.
- `src/bin/check.rs`, `guard.rs`, `price.rs`, `price.sh`: each stage alone, against the shipped one. `src/bin/streams.rs`: files
  of made blocks.
- `runs/`: the reviewers' prototype of that scan.
- `decoder/make.py`: writes two copies of the decoder into `target/cfe-ordinary`: `base`, the shipped one with marks and the
  private functions made public, and `changed`, that and `change.py`'s edits. Cargo features choose them: `once`, `count`,
  `bound`, `band`, `stop`, `rows`, `fours`.
- `decoder/build.sh`, `same.sh`, `api.sh`, `price.sh`: build the copies, compare them over every block and over whole files, price
  whole blocks. `both` is the question and the fill as they are kept (`count,band,stop,rows`), `all` has `fours` too.

## The question to Open

### Who asks

Open takes a block outright under 0.10 records a row, never from 0.21 up, and between them if its rows in runs of at most 16 (`m`)
and its longer runs (`strips`) stay under a cap. From 0.15 up `within_cap` answers that by a scan of the records; below, the first
pass of Open's own constructor finds it out and stops.

`Decoder::plan` (`placed/contiguous.rs`) asks in `try_program`, then after a refusal in `invert_and_unrle_runs`, and in the rare
case that this returns `NotHandled` in `invert_runs`. Records, rows, primary row and cap are the same each time, so the answers
are too. The other callers:

| caller | asks |
|---|---|
| `decode_owned` in `lib.rs` (the pooled, fused and parallel drivers) | once; `invert_runs` again only after `NotHandled` on a block Open took |
| `SeqRouted` (the calling thread's decoder and the reader) | once; its fallback never asks |
| `Cooperative`, `coop.rs`, `parallel.rs`'s own inversion | never: they have their own `invert_runs` |

So only `plan` pays twice, and only there is an answer handed on. Of the corpora's blocks it scans the records of 32 (text 24,
cargo 3, rustc 2, runs 2, wikidata 1). Four more of wikidata are dense enough for the scan, but the rank-writing front takes them
before the question comes up.

### Handing the answer on

`Asked` holds a borrow of the records, the number of rows, the primary row and the cap if the block may go to Open. The calls that
act on it (`try_program_asked`, `invert_and_unrle_asked`, `invert_asked`) take those from it and have no other parameter for them.
The borrow keeps the records from being changed or refilled while the answer lives, and `Asked` carries the kernel's kind in its
type, because the forced one has another cap. `invert_runs` and `invert_and_unrle_runs` keep their old parameters; each asks anew
and calls the new one. `try_program` had no other caller and goes.

**A refusal inside Open's first pass** (0.10 to 0.15 records a row) is handed on as well (feature `stop`). That pass stops at the
cap or when the queues find no room in a buffer of `n` bytes; both follow from the records, the row and the cap, so the next
constructor's pass over the same records would stop too. `Asked` then loses its cap. A program that was built but could not be
captured takes nothing from the answer: the second constructor is wanted then, as shipped.

**The count for that band too** (feature `band`). A block that will be refused there costs both first passes, and a count settles
it for a fortieth of that. Where the count accepts, or cannot tell, the first pass decides as before, so the shipped scan never
runs for these. Two blocks of the corpora in this band come to the question: rustc 163, which is refused, and rustc 149, which
Open takes and which pays the count for nothing. The other 33, three of rustc and 30 of wikidata, go to the rank-writing front
before it.

| rustc 163 | question | first passes and `rest` | rustc 149, taken: question |
|---|---:|---:|---:|
| shipped, and `count` | - | 3,219 k | - |
| `count,stop` | - | 1,643 k | - |
| `count,band` | 40 k | 114 k | 38 k |
| `count,band,stop` (kept) | 38 k | 109 k | 38 k |

All of rustc 149 past its front is 12,469 k shipped, 12,579 k with `count` and 12,575 k with `count,band,stop`. Only the question
is new there. The rest of the difference, about 1%, is Open's own capture of the program, whose source is the same in every copy
and which the compiler lays out a little differently: `count`, which runs nothing new on this block, has it too.

An earlier version of this page left `band` out, as a wash. That was wrong on both sides: it compared the first of the two passes
only (the marks put the second into a region of its own), and it charged the count to 33 blocks that never reach the question.
`stop` stays because it costs nothing and serves the blocks at the edge, and because it spares the taken blocks a look at the
records' neighbours when the front already vouches for them.

### Counting

`count` compares 16 records at a time with the 16 before them, one record back. A record with its neighbour's byte is the rest of
a run cut at 127 rows, belongs to a run that is counted already, and adds nothing. Of the others those of at most 16 rows add
their rows and the longer ones count one strip. It looks at the caps every 1,024 records.

What it leaves out is the primary row. If that row is in a run of at most 16, or in none that matters, the scan's totals are
these. If it is in a long run, the scan counts that run as one row and one or two strips where the count has one strip. So each of
the scan's totals is the count's or one more:

- a total past its cap here is past it there: refuse;
- both totals below their caps here are within them there: accept;
- otherwise (a total equal to its cap) the shipped scan answers.

Both totals only grow, so stopping early is no other answer. It needs two neighbouring records of one byte to be a cut run and
nothing else, which holds when the front's byte map is injective; the others go to the scan. No block of any corpus reached the
edge.

`surely_over` is the simple alternative: the rows of all records of at most 16, less 16 for each record of 127 and 16 more. Past
the cap, the block is refused; otherwise the shipped scan answers.

**The count is the better one.** It costs 38 k cycles on text 11 where the bound costs 29 k. The bound can only refuse, and only
for `m`: of the 32 blocks that `plan` scans today it leaves 6 to the scan (cargo 1 of 3, rustc 2 of 2, runs 2 of 2, wikidata 1 of
1), each at half a million cycles or more. The count leaves none.

## The fill by rows

### How it works

The shipped loop takes a record at a time and stores its rows eight to a step. The number of steps is a branch on the data (29 k
mispredictions on text 11), and most stores write rows that the next record writes again.

Here `next[c]` holds the table's entry for the next row of byte `c`: its place shifted up by 8, and `c`.

1. **Gather.** A record stores that one entry at its first row in a tile of 2,560 rows on the stack, which holds `NONE` elsewhere,
   and moves `next[c]` and the row on by its width. Eight records to a turn and no branch but the loop's.
2. **Spread.** The rows of a run have entries that grow by 256 a row. So an entry less 256 times its row is the same for a whole
   run, and a row without an entry takes that difference from the nearest row before it that has one. Eight rows at a time:
   subtract, take the signs (a row without an entry), look the eight sources up in a table of 256, permute, take the carry where
   there is none among the eight, and subtract from the rows again. The rows are put back to `NONE` on the way.

Each step of the second pass waits for the carry of the one before, so a full tile is done in two halves side by side. The second
half's first carry is found by scanning back from the middle. The two halves share the vector of row numbers, because only
differences count.

**The known hole.** That scan needs a record in the first half. In a full tile there is one: a half has 1,280 rows or more and a
record at most 127. The last tile of a block may have too few rows, so it is not split: one pass from its first row with the old
carry, and no scan back at all.

**Why 2,560 rows.** With 2,048 the two halves lie 4,096 bytes apart or a little more, and a load whose address has the same low 12
bits as a store still under way waits for it. The simulator does not model that. A copy of it that does (a load that meets such a
store waits 5 cycles) counts 87 k of them on text 11 with 2,048 rows and 66 k with 2,560. By the ordinary rules the two tiles cost
the same.

Stores to the table are unaligned. The table has room for 8 entries past its end, as the shipped fill asks, and no more.

### Which blocks

The second pass costs the same whatever the runs are, and the shipped loop does little for a long one. Stage alone, cycles at the
default 55 and at 90 for the shared cache (the corpora's blocks priced with a tile of 2,048 rows):

| block | records a row | shipped | by rows | shipped, 90 | by rows, 90 |
|---|---:|---:|---:|---:|---:|
| pattern 4 | 0.00 | 163 k | 409 k | 219 k | 491 k |
| rustc 159 | 0.05 | 641 k | 519 k | 668 k | 620 k |
| wikidata 130 | 0.06 | 549 k | 525 k | 587 k | 626 k |
| wikidata 65 | 0.07 | 641 k | 554 k | - | - |
| wikidata 275 | 0.10 | 652 k | 608 k | 692 k | 716 k |
| runs 0 | 0.18 | 930 k | 780 k | 974 k | 883 k |
| made, all runs of 12 rows | 0.083 | 434 k | 532 k | 455 k | 624 k |
| made, all of 8 | 0.125 | 539 k | 615 k | 543 k | 715 k |
| made, 1 to 8 evenly | 0.222 | 957 k | 821 k | 964 k | 938 k |

On the corpora they cross near 0.05 by the default rules, and on the slower cache a little over 0.10 where widths are easy to
predict (wikidata) and under 0.05 where they are not (rustc 159). **The rule: at least one record for every 12 rows, and at least
4,096 rows** (caution only: 1,084 rows from the middle of text 11 cost 3.0 k shipped and 2.4 k here, with the lookup table in the
cache already).

**Where the rule is wrong.** What the shipped loop loses is branches on runs of more than 8 rows. A block whose runs are all of
one width, or all of at most 8 rows, has none to lose, and then the density says nothing: at its worst here the rule costs 98 k
(172 k on the slower cache), on the made blocks above. No block of the corpora is like that; the lowest share of runs of more than
8 rows among those that reach the fill is 0.8%, at 0.65 records a row. On those blocks the rule costs 24 k at most (wikidata 275
on the slower cache). And Open takes the blocks between 1/64 and 0.10 outright, so but for a rare refusal those that reach the
fill are either under 1/64, where the shipped loop is far better, or over 0.10.

## The scan for RLE1's runs

RLE1 writes four equal bytes and a count for a run of four or more. `rle::plan` finds them in the inverted block before the
finishing job copies the pieces between them. The shipped scan makes a bitmap of 62 places at a time, and branches on whether
another run starts in the window and on whether one goes past its end: 13.6 k mispredictions on text 11, nearly all of `rest`'s.

`fours::find` takes the block in parts of 64 windows. In a part where runs are close, every place where four equal bytes start is
put on a list, three to a window whether there are any or not (a window with more goes round again); then one pass over the list
turns places into runs and drops those inside the five bytes of the run before by a conditional move. Where runs are far apart
there is little to guess and the list costs more than it saves, so a part that comes after one with fewer than a run for every 8
windows is scanned as shipped. The last bytes, 70 at most, go to the shipped scalar loop, and so does the one error there is (a
run whose count is past the block's end).

| stage alone, k cycles at `l3` 55, then 90 | runs | shipped | `fours` | the list for every part |
|---|---:|---:|---:|---:|
| text 11 | 28.5 k | 868, 1,041 | 463, 578 | 459, 586 |
| cargo 11 | 3.1 k | 313, 404 | 272, 366 | 294, 410 |
| cargo 33 | 21.6 k | 369, 444 | 371, 458 | - |
| rustc 3 | 53.8 k | 640, 703 | 625, 726 | 685, 825 |
| wikidata 275 | 25 | 107, 155 | 108, 156 | 270, 393 |
| onebyte 1 | 133.7 k | 1,457, 1,474 | 973, 1,094 | 925, 1,051 |

**What it costs.** Where runs are many but easy to predict (long stretches of one byte, as in cargo 33 and rustc 3) there is next
to nothing to win, and alone on the slower cache it loses 13 k and 23 k. A block of wikidata has next to no runs, and is scanned
as shipped but for its first part's bookkeeping.

**Against its forecast** (`../prices/R-run-finder.md`, frozen before this was in the decoder; differences between `both` and
`all`, front to finish):

| | forecast | `rest` | sum |
|---|---|---:|---:|
| text 11 | 320 to 380 k less; stop under 250 | -380 k | -381 k |
| text 5 | 250 to 420 k less | -379 k | -383 k |
| text 35 | 250 to 420 k less | -378 k | -376 k |
| cargo 11 | within 20 k; stop at 30 k more | -37 k | -1 k |
| rustc 40 | within 20 k; stop at 30 k more | -39 k | -9 k |
| rustc 100 | within 20 k; stop at 30 k more | -23 k | -7 k |

Inside on every block, on text 11 at its very edge. On cargo and rustc the saving in `rest` is lost in the front, whose price
differs by up to 37 k between copies of the same code.

**Near its stop line on a slower cache.** The line is 30 k more on any priced block of cargo or rustc, by the default rules, and
none is: rustc 3 costs 11 k more than with the first two changes alone, cargo 33 11 k. With `l3=90` they cost 59 k and 32 k more.
(Their `both` was traced with the earlier tile, which accounts for a few k.) If the target's shared cache is that slow under full
load, blocks of this kind are over the line.

It is a change to `rle::find_runs`, which every other route calls too, so it is kept apart from `both`.

## Prices inside the decoder

Cycles in thousands / mispredictions in thousands. `rest` is the inversion's own work about the walk, with the scan for RLE1's
runs in it.

| block | front | question | fill | walk | rest | finish | sum | slots |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| text 11, shipped | 1,636 / 17.2 | 1,133 / 6.4 | 1,432 / 29.5 | 4,258 / 4.7 | 842 / 13.5 | 1,121 / 10.0 | 10,423 / 81 | 24,050 |
| text 11, asked once | 1,633 / 17.1 | 522 / 3.2 | 1,432 / 29.5 | 4,264 / 4.8 | 847 / 13.6 | 1,120 / 10.0 | 9,817 / 78 | 22,626 |
| text 11, asked once, bound | 1,633 / 17.1 | 29 / 0.0 | 1,436 / 29.5 | 4,265 / 4.8 | 848 / 13.6 | 1,121 / 10.1 | 9,331 / 75 | 20,877 |
| text 11, asked once, count | 1,633 / 17.1 | 38 / 0.0 | 1,433 / 29.3 | 4,264 / 4.7 | 848 / 13.7 | 1,117 / 9.9 | 9,334 / 75 | 20,906 |
| text 11, fill by rows | 1,634 / 17.1 | 1,042 / 6.5 | 763 / 1.0 | 4,252 / 4.8 | 845 / 13.6 | 1,115 / 9.9 | 9,651 / 53 | 23,872 |
| text 11, scan for runs | 1,635 / 17.2 | 1,044 / 6.5 | 1,439 / 29.6 | 4,251 / 4.7 | 473 / 2.3 | 1,117 / 9.9 | 9,958 / 70 | 24,533 |
| text 11, question and fill (`both`) | 1,636 / 17.2 | 38 / 0.0 | 762 / 0.9 | 4,265 / 4.7 | 852 / 13.8 | 1,119 / 10.0 | 8,671 / 47 | 20,328 |
| text 11, all three (`all`) | 1,638 / 17.3 | 38 / 0.0 | 761 / 0.9 | 4,265 / 4.7 | 471 / 2.3 | 1,117 / 9.9 | 8,290 / 35 | 20,416 |
| cargo 11, shipped | 8,584 / 174.6 | - | 2,598 / 21.6 | 4,380 / 4.9 | 302 / 3.6 | 359 / 3.7 | 16,224 / 208 | 37,023 |
| cargo 11, asked once, count | 8,582 / 174.5 | - | 2,596 / 21.4 | 4,379 / 4.8 | 302 / 3.6 | 359 / 3.7 | 16,218 / 208 | 37,023 |
| cargo 11, fill by rows | 8,590 / 174.8 | - | 1,370 / 0.8 | 4,384 / 4.8 | 301 / 3.6 | 360 / 3.7 | 15,004 / 188 | 33,589 |
| cargo 11, question and fill (`both`) | 8,560 / 173.7 | - | 1,369 / 0.7 | 4,386 / 4.9 | 302 / 3.6 | 359 / 3.7 | 14,977 / 187 | 33,585 |
| cargo 11, all three (`all`) | 8,597 / 175.1 | - | 1,370 / 0.7 | 4,385 / 4.7 | 265 / 1.2 | 359 / 3.7 | 14,976 / 185 | 33,811 |
| text 5, shipped | 2,088 / 20.0 | - | 1,632 / 26.8 | 4,329 / 4.9 | 820 / 13.4 | 1,096 / 10.8 | 9,966 / 76 | 23,231 |
| text 5, question and fill (`both`) | 2,089 / 20.0 | - | 875 / 0.8 | 4,332 / 4.7 | 829 / 13.5 | 1,094 / 10.8 | 9,219 / 50 | 22,123 |
| text 5, all three (`all`) | 2,090 / 20.1 | - | 875 / 0.8 | 4,326 / 4.6 | 450 / 2.0 | 1,096 / 10.8 | 8,837 / 38 | 22,223 |
| text 21, shipped | 1,787 / 18.5 | 1,189 / 5.6 | 1,495 / 28.8 | 4,239 / 4.7 | 849 / 13.7 | 1,158 / 10.3 | 10,717 / 82 | 25,230 |
| text 21, all three (`all`) | 1,790 / 18.6 | 40 / 0.0 | 797 / 0.8 | 4,245 / 4.6 | 483 / 2.4 | 1,156 / 10.3 | 8,510 / 37 | 21,210 |
| text 35, shipped | 2,011 / 19.7 | - | 1,592 / 27.1 | 4,337 / 4.8 | 831 / 13.4 | 1,123 / 10.8 | 9,894 / 76 | 23,026 |
| text 35, question and fill (`both`) | 2,012 / 19.8 | - | 854 / 0.8 | 4,342 / 4.7 | 838 / 13.5 | 1,123 / 10.8 | 9,170 / 50 | 22,018 |
| text 35, all three (`all`) | 2,013 / 19.8 | - | 854 / 0.8 | 4,342 / 4.6 | 460 / 2.1 | 1,124 / 10.9 | 8,793 / 38 | 22,112 |
| text 45, shipped | 2,352 / 20.8 | - | 1,811 / 28.0 | 4,273 / 4.9 | 720 / 11.7 | 969 / 11.6 | 10,126 / 77 | 24,165 |
| text 45, all three (`all`) | 2,352 / 20.8 | - | 951 / 0.8 | 4,281 / 4.8 | 389 / 1.4 | 967 / 11.6 | 8,939 / 39 | 22,852 |
| cargo 20, shipped | 7,331 / 141.1 | - | 2,428 / 24.0 | 4,351 / 4.8 | 400 / 5.4 | 423 / 4.5 | 14,933 / 180 | 34,318 |
| cargo 20, all three (`all`) | 7,324 / 140.9 | - | 1,273 / 0.7 | 4,357 / 4.7 | 292 / 0.9 | 422 / 4.5 | 13,668 / 152 | 31,631 |
| cargo 33, shipped | 2,761 / 48.2 | 1,658 / 12.7 | 1,205 / 20.5 | 4,166 / 4.7 | 369 / 1.5 | 666 / 0.3 | 10,825 / 88 | 25,906 |
| cargo 33, all three (`all`) | 2,760 / 48.3 | 53 / 0.0 | 733 / 1.0 | 4,170 / 4.7 | 377 / 1.6 | 666 / 0.3 | 8,759 / 56 | 21,229 |
| rustc 3, shipped | 2,510 / 39.1 | 1,657 / 10.4 | 1,207 / 16.4 | 4,108 / 4.8 | 673 / 0.9 | 1,351 / 0.1 | 11,505 / 72 | 29,952 |
| rustc 3, all three (`all`) | 2,506 / 39.0 | 54 / 0.0 | 765 / 0.8 | 4,113 / 4.7 | 671 / 1.2 | 1,351 / 0.2 | 9,461 / 46 | 25,206 |
| rustc 40, shipped | 8,299 / 165.2 | - | 2,590 / 21.0 | 5,006 / 5.0 | 310 / 3.7 | 365 / 4.1 | 16,569 / 199 | 37,010 |
| rustc 40, question and fill (`both`) | 8,280 / 164.4 | - | 1,367 / 0.6 | 5,011 / 4.8 | 315 / 3.7 | 363 / 4.0 | 15,336 / 178 | 33,571 |
| rustc 40, all three (`all`) | 8,308 / 165.6 | - | 1,367 / 0.6 | 5,011 / 4.8 | 276 / 1.0 | 364 / 4.0 | 15,327 / 176 | 33,843 |
| rustc 60, shipped | 8,942 / 184.0 | - | 2,667 / 20.1 | 4,422 / 4.8 | 313 / 4.0 | 367 / 4.1 | 16,712 / 217 | 38,172 |
| rustc 60, all three (`all`) | 8,946 / 184.4 | - | 1,411 / 0.6 | 4,426 / 4.7 | 280 / 1.2 | 367 / 4.1 | 15,430 / 195 | 34,800 |
| rustc 100, shipped | 8,387 / 161.7 | - | 2,611 / 20.9 | 4,386 / 4.8 | 296 / 3.6 | 346 / 3.8 | 16,026 / 195 | 37,413 |
| rustc 100, question and fill (`both`) | 8,379 / 161.3 | - | 1,379 / 0.6 | 4,391 / 4.7 | 298 / 3.6 | 345 / 3.7 | 14,792 / 174 | 33,918 |
| rustc 100, all three (`all`) | 8,395 / 162.1 | - | 1,379 / 0.6 | 4,392 / 4.7 | 275 / 1.1 | 345 / 3.7 | 14,786 / 172 | 34,179 |
| rustc 163, shipped | 2,707 / 30.4 | - | 1,213 / 29.1 | 4,088 / 4.8 | 3,214 / 28.5 | 192 / 0.2 | 11,414 / 93 | 26,166 |
| rustc 163, question and fill (`both`) | 2,704 / 30.2 | 38 / 0.0 | 659 / 1.0 | 4,082 / 4.7 | 109 / 0.3 | 192 / 0.2 | 7,784 / 36 | 19,790 |
| wikidata 275, shipped | 904 / 4.9 | - | - | - | 1,354 / 14.1 | 845 / 8.5 | 3,103 / 27 | 7,618 |
| wikidata 275, all three (`all`) | 904 / 4.9 | - | - | - | 1,356 / 14.0 | 843 / 8.3 | 3,103 / 27 | 7,618 |

`slots` are the sum's, in thousands. The rows `shipped`, `asked once`, `count`, `bound` and `fill by rows` were traced before the
later changes (the last with a tile of 2,048 rows); the shipped copy traced again gives every stage of text 11 and cargo 11 within
2.2 k. The symbols come before all this. They were traced on text 11 only, in the earlier copies: 208 k for the header and tables
and 1,928 k for the lookups in each, so that block goes from 12,557 k to 10,426 k; `../ORDINARY.md` has 0.27 M and 6.33 M for
cargo 11. The question in the `fill by rows` copy is the shipped scan, twice, compiled into a function of its own: 0.1 M less by
its place in the code alone, so what asking once saves on text 11 is 0.52 to 0.61 M.

The stages that were not changed keep their prices to within about 1%, so nothing moved downstream. The simulator's own output for
all of these is in `results/whole-blocks.txt`.

**A slower shared cache** (`l3=90`). The shipped fill hardly notices, as its mispredictions hide its misses; the fill by rows
does.

| `l3=90` | fill, shipped | by rows | question, shipped | counted | rest, shipped | `fours` | sum, shipped | `all` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| text 11 | 1,448 | 878 | 1,136 | 57 | 1,008 | 584 | 13,217 | 11,156 |
| cargo 11 | 2,615 | 1,527 | - | - | 385 | 350 | 19,053 | 17,957 |
| text 5 | 1,649 | 998 | - | - | 988 | 560 | 12,775 | 11,694 |
| text 21 | 1,512 | 916 | 1,192 | 61 | 1,015 | 595 | 13,497 | 11,365 |
| text 35 | 1,609 | 976 | - | - | 1,000 | 570 | 12,679 | 11,633 |
| text 45 | 1,828 | 1,080 | - | - | 878 | 492 | 12,933 | 11,815 |
| cargo 20 | 2,444 | 1,424 | - | - | 507 | 381 | 17,776 | 16,639 |
| cargo 33 | 1,229 | 850 | 1,663 | 80 | 438 | 455 | 13,406 | 11,467 |
| rustc 3 | 1,233 | 880 | 1,662 | 82 | 751 | 789 | 13,939 | 12,055 |
| rustc 40 | 2,607 | 1,525 | - | - | 392 | 364 | 19,715 | 18,630 |
| rustc 60 | 2,684 | 1,571 | - | - | 395 | 368 | 19,577 | 18,446 |
| rustc 100 | 2,628 | 1,537 | - | - | 375 | 363 | 18,850 | 17,770 |

Both fills write the same lines of the table and miss about the same number of them. In the shipped one the mispredictions leave
the store buffer time to empty; here it fills: on text 11, 76 k lost slots become 430 k (with a tile of 2,048 rows).

## Exactness

- **Answer.** `check admit`: `count` and `surely_over` against `within_cap` on every one of the 863 blocks, with the block's own
  cap, and then with both caps set within two of the block's own totals, for primary rows inside, beside and at the ends of long
  runs and of runs cut at 127: 447 k cases on real records and 11.9 M on made ones, none wrong. The edge is left to the scan in
  28% of these made cases and in none of the blocks'. `check admit seams`: numbers of records about a vector and about the 1,024
  of a sum, runs cut at 127 across every one of them, both caps within one of the totals of a scan written again from its
  description: 90,576 cases, none wrong.
- **Fill.** `check fill`: every one of the 863 blocks of the nine corpora, 595 M rows, against the shipped fill, all entries;
  63,000 made blocks with alphabets of 1 to 256 bytes and widths of up to 1 to 127; every number of rows from 1 to 2,300, 4,000 to
  4,200 and 6,100 to 6,200 at ten widths with 1 and with 3 bytes. None differs. (`takes` is not asked here: the kernel is exact
  for sparse blocks too.) `check fill seams`: 20,000 blocks that steer where the turns end: every size of a full tile (32 of
  them), every number of rows left over (0 to 31) and every distance from the middle back to the record before it (1 to 127),
  against a table written one entry at a time, also in a build whose bounds are asserted (`checked`). `check fill most`: blocks of
  up to 2^20 - 1 rows.
- **RLE1's runs.** `check fours`: the inverted bytes of every one of the 863 blocks, against the shipped scan and its scalar loop,
  and 600,000 made strings of up to 32,000 bytes whose runs come and go, so that the scan changes its form, 43% of them ending in
  a run without its count: the same runs, and the same answer at the end.
- **Bounds.** `guard`: 40,000 made blocks with records, table, bytes and list of runs allocated to the byte and a page behind
  each, or before each, that may not be touched.
- **The tests themselves.** Eleven faults were put in, one at a time: windows one place further, room for one run less, places
  inside a run kept, the end of the last part's run forgotten in either form of the scan, a place just after a run dropped, a run
  of four bytes instead of five, pieces of cut runs counted, a total on its cap accepted, a table with 6 spare entries, a carry
  one row off. Each is caught by the test meant for it. Two were not at first (the room, and the end forgotten when the shipped
  form takes over), and the made strings were changed until they were.
- **Memory.** Valgrind's memcheck finds nothing in the fill, the scan and the whole decoder on some hundred made cases each.
- **Decoder.** `same.sh all`: all 863 blocks take the same way through the decoder and give the same end, checksum and bytes, and
  so do those of `both`. So do 2,706 made blocks (`streams`, six seeds) at every line the route draws, to the row: both caps,
  65,536 rows, the densities where the route turns, sizes about a tile and the fill's least block, alphabets of 1, 2, 255 and 256;
  and transforms of made text, in 122 of which the answer is used a third time. 14,472 damaged copies (10,824 of the made blocks,
  3,648 of all nine corpora's), with one to three bits turned over, half of them in the header and tables: the same way and
  refused alike, 8,563 of them before there is a plan and 5,806 by their checksum alone; 103 are taken by both. The bytes are
  compared in every case where there is a plan.
- **Whole files.** `api.sh all`: `decode`, `decode_parallel` with 1, 2, 3 and 5 threads, `decode_whole` and the reader, on the
  made files, text, cargo, runs and pattern and on 39 damaged files: the same bytes, or the same error at the same place.
- The decoder's own unit tests pass in the copy with all changes: 352 pass, 7 are ignored as shipped. Its integration tests were
  not run.

## What the unsafe code rests on

- **`rows::fill`** has the shipped fill's contract: AVX2; records of 1 to 127 rows that add up to `n`; `next` the exclusive sums
  of the counts of those same records. `runs::fill` calls it only where it called the shipped one, for records of a finished front
  (`trusted`) and their own `n`. And `n` below 2^20, which `takes` tests, so that entries and shifted rows stay under 2^28 and the
  sign bit is free to say `NONE`. (The format's most is 900,000.)
- A turn starts below row 2,560 of the tile and goes on for at most 8 x 127 rows; the tile has room for that and one more step of
  32. So the last record's store, the last step's load and the rows moved to the front are inside it. All of it is written with
  `NONE` before it is read.
- The rows left at a flush are fewer than 32 past a multiple of 32, and all behind them are `NONE`, so moving 32 moves them all.
- The table is written in whole steps of eight from row 0, up to the first multiple of eight at or past `n`: at most 7 entries
  past it, and 8 are reserved. All `n` entries are written before `set_len`.
- The scan back from the middle ends in the first half, as said above.
- The two assembly fragments are one permute, written out because the compiler makes two shuffles of it, and an empty one that
  keeps a pointer in a register of its own (below).
- **`admit`** reads whole vectors only where 16 records are left, and one record back only from the second record on. A lane
  counts at most 64 records between two sums.
- **`fours::find`** loads 65 bytes from a window's first, and starts a window only where 66 are left, so the fifth byte of every
  place found is inside. The list has room for every place of 64 windows and one turn of stores more. Before a part's runs are
  written, room is reserved for as many as it has places, and at most as many have been written before a place as there are places
  before it.

## Losers

| tried | text 11 | cargo 11 | |
|---|---:|---:|---|
| fill, final form | 759 k | 1,369 k | alone |
| first form: intrinsics, turns of 4 | 871 k | - | |
| one permute in assembly, a pointer into the tile | 838 k | 1,552 k | |
| turns of 8, one row vector for both halves | 845 k | 1,560 k | without plain pointers, no gain |
| tile of 1,024 rows | 794 k | 1,399 k | |
| of 1,536 | 772 k | 1,379 k | |
| of 2,048 | 760 k | 1,365 k | the halves 4 KiB apart |
| of 3,072 | 759 k | 1,367 k | |
| of 4,096 | 747 k | not priced | 2%, for 6 KB more of the first cache |
| prefetch of the table ahead of the second pass | 778 k (877 k with `l3=90`) | 1,384 k (1,521 k) | the misses come in order already |
| table aligned to 32 bytes | 760 k | - | 56 k split stores fewer |
| lookup table of bytes, widened at use | 839 k | - | 6.6 k first-cache misses fewer, 112 k slots more |
| tile filled in place rather than copied | 761 k | 1,366 k | no price, but 12 KB less of the stack: kept |
| `surely_over` for `count` | 29 k for 38 k | - | leaves 6 of 32 scanned blocks to the scan |
| `fours`, final form | 463 k | 272 k | alone |
| the list for every part | 459 k | 294 k | 2.5 times the shipped scan on wikidata |
| the list where there is a run a window | 470 k | 325 k | |
| where there is one every 2 windows | 463 k | 312 k | |
| every 4 | 463 k | 282 k | |
| every 16 | - | 270 k | flat from 8 on |
| the list for every part, two places a window | 595 k | 290 k | |
| the same, six | 478 k | 386 k | |
| the same, three, with a prefetch 512 bytes ahead | 461 k | - | 459 k without |

(The table's alignment, the lookup table of bytes, and two and six places a window are the reviewers' figures, from prototypes
that priced the final forms at 761 k and 1,367 k, and at 474 k and 310 k.)

What made the last tenth of the fill was not a better algorithm but addresses. A store to an address with an index cannot use the
third address port, and the gathering is one store and a load a record; with every pointer in a register of its own it runs at the
port's two cycles a record.

Rejected on paper: expanding in place in the table (as many stores, and lines split between them); 7-bit records with a rotation
of bytes (the same store port, dearer steps).

**A front that writes the heads itself**, so that the fill is the second pass only, would save the gathering: by its slots about
0.33 M on text 11 and 0.92 M on cargo 11. But a byte's first row is not known before the last record is. One way round it was
tried: a table of rows counted from each byte's first, with the first row added at every step of the walk. The walk goes from
4,265 k to 5,511 k on text 11 and from 4,386 k to 5,633 k on cargo 11, more than the gathering costs on either.

## What the prices leave out

- No time was taken on any machine. The fill's gain leans on the model's branch misses, its third store-address port and its store
  buffer.
- One worker with the memory to itself. `l3=90` is the only hint of a loaded one, and the fill's and the scan's gains shrink with
  it.
- Loads that meet a store 4,096 bytes away. The copy of the simulator that has them puts 764 k on the fill of text 11 and 1,374 k
  on cargo 11 at 5 cycles each. When the fill is timed on the target, read the counter for address aliases.
- Every sum starts at the front, and the first block's symbols and walk are left out of the traces, to stay inside the tracer's 60
  million instructions.
- All that the scan for runs gains is mispredictions, charged at the model's own rate. Before anything else, read the target's
  counter for them on text.

## To repeat it

```
python3 decoder/make.py [REV]                # the two copies of the decoder (from HEAD if none is given; `src` as at 1e842bc17d6)
decoder/build.sh                             # base once count band stop rows fours both all
export CARGO_TARGET_DIR=<top>/target/cfe-ordinary/build; cargo build --offline --release -j 2
CARGO_TARGET_DIR=$CARGO_TARGET_DIR-checked cargo build --offline --release -j 2 --features checked --bin check      # the fill's bounds asserted
```

Block lists belong in `target/cfe-ordinary/blocks/<corpus>.blocks`, made with `cfe`'s `blocks FILE`. Then, with
`B=$CARGO_TARGET_DIR/release`:

```
$B/check fill FILE BLOCKS 1;  $B/check fill made 60000 7;  $B/check fill edges;  $B/check fill seams 20000 1;  $B/check fill most
$B/check admit FILE BLOCKS 1; $B/check admit made 20000 5; $B/check admit seams 150 1
$B/check fours FILE BLOCKS 1; $B/check fours made 300000 1
$B/guard 40000 1
$B/streams DIR SEED                                        # files of made blocks with their lists
decoder/same.sh all;  decoder/same.sh all 6 1              # as shipped; with 6 damaged copies of each block
FILES="$(ls DIR/*.bz2)" decoder/same.sh all [4 3];  decoder/api.sh all 2 1 DIR/*.bz2
(cd <top>/target/cfe-ordinary/changed && cargo test --offline -j 2 --lib --features count,band,stop,rows,fours)
./price.sh loop text 10 11 -- l3=90;  ./price.sh rows made 8 -- l3=90       # also scan, count, bound, quartets, fours
SKIP=101,102,106,110,1,6 decoder/price.sh all text 10 11 -- l3=90              # whole blocks, by stage
```

The tracer takes 60 million instructions, two blocks from the front on. `SKIP` names the stages to leave out (100 more for the
first block's). A stage 5, where there is one, is what follows a first pass of Open's; it belongs to `rest`.
