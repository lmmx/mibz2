# A pricing model of the i9-10900K's core

`trace` runs a program under Valgrind's lackey and keeps the instructions and addresses between its
marks. `sim` replays them through an out-of-order core: 4 issue slots, 224 reorder entries, 97
scheduler entries, eight ports, the slots, ports and latencies uops.info measured on Coffee Lake (the
same core), 32 KiB L1d, 256 KiB L2, a first-level TLB, two prefetchers, store forwarding and a
history-based branch predictor. It runs the code that was compiled on the data it will see, so
selector-run mispredicts, table misses and strips are priced and not assumed.

It is a price, not a measurement. It leaves out: other cores and the shared cache's queueing, wrong-path
work, 4 KiB aliasing, pages first touched. `jcc=1` sends windows touched by the jump erratum through the slow
decoders; it over-prices the front by about 1.8 times and is off.

## Known answers

One full Wikidata block (index 73: 104,353 symbols, 64,630 literals), a warm-up block before it.
i9 figures are averages over the Open blocks, scaled by this block's symbols or runs.

| stage | model, first rules | model, present rules | i9 | present / i9 |
|---|---:|---:|---:|---:|
| Huffman | 616 k | 656 k | 702 k | 0.93 |
| records front | 585 k | 585 k | 621 k | 0.94 |
| constructor's first pass | 704 k | 719 k | 680 k | 1.06 |
| rank-writing front | 801 k | 783 k | about 856 k (10 workers, by difference) | 0.91 |
| what the rank-writing front saved | 488 k | 522 k | 550 k | 0.95 |

The i9's costs a run are for the 69,746 "MTF runs" that `research/cost-map` counts in this block, and not for its 64,630
literals; the first version of this table multiplied by the wrong one.

The first rules priced wave 1 (`sim TRACE first=1`). The present ones add three things that uiCA publishes for this core and
that a check against thirty past arms asked for: delivery by ways of six micro-operations, a port bound when the operation
issues, and four slots for eliminated moves. Without them, moving a loop by a few bytes changed its price and one arm of #3990 had the wrong
sign. With them every past failure tested keeps its verdict (`waves/wave1.json`, `calibration`; tables in `waves/wave1-src/calibrate`):

| past arms | recorded on a VM | model of the i9 |
|---|---|---|
| #3971 overrun and rewind, four arms | 0.996-1.015, ceiling 0.974 | 1.014-1.020, ceiling 0.970 |
| #3977 stride tables | 1.04-1.07 | 1.06-1.08 |
| #3990 carried ranks, three-shuffle move, best arm | 0.917-0.926 | 0.938 |
| #3983 fixed groups | 1.03-1.06 | 1.06-1.08 |
| #3974 every position free (an oracle) | 0.53 | 0.70: a 6-wide VM's ceiling does not carry over |

So a stage is priced within about 10%, and the one large front change with an i9 result has the
right sign and 0.95 of its size. Differences under 3% in Huffman and 1.5% in the front are not resolved.

Still wrong: Huffman's mispredicts are too few (4,000 against about 4,900 on the i9); code that restarts vector passes at
every selector run is 7 to 18% too cheap.

## Use

```sh
CARGO_TARGET_DIR=../../../../target/cfe-sim cargo build --release
python3 ../shipped/make.py HEAD ../../../../target/cfe-shipped/head       # the decoder with marks
(cd ../../../../target/cfe-shipped/head && CARGO_TARGET_DIR=../build-head cargo build --release --example cfe)
T=../../../../target/cfe-sim/release
$T/trace /path/head-73.t ../../../../target/cfe-shipped/build-head/release/examples/cfe \
  ../../../../corpora/wikidata.bz2 9 2 0 17354504 17723888     # about two minutes
$T/sim /path/head-73.t annotate=40000                          # what-ifs: oracle=1 flat=1 l3=70 rob=512
```

Marks 101 to 105 are the warm-up block's. `tables/cfl.tsv` comes from uops.info's `instructions.xml`
(29 March 2026) by `tables/extract.py`.

Facts it corrected: `vpshufb xmm,xmm,[m]` takes two slots with any address, so the shipped list move is
8 slots of loads and shuffles; `cmp`, `bzhi` and `blsr` with an indexed operand take two;
`vpbroadcastd ymm,[m]` takes one and no shuffle port, `vpbroadcastw` from memory takes the shuffle port.
