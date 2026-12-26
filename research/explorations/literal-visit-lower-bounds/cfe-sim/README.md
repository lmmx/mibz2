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

| stage | model, cycles | i9 | model/i9 |
|---|---:|---:|---:|
| Huffman | 616 k | 703 k (168.1 M a file; 1 worker) | 0.88 |
| Huffman, instructions a cycle | 2.20 | 2.0 | |
| records front | 585 k = 9.05 a run | 8.91 a run (1 worker) | 1.02 |
| constructor's first pass | 704 k = 10.9 a run | 9.75 a run (1 worker) | 1.12 |
| rank-writing front | 801 k = 12.4 a run | 11.8 a run (10 workers, by difference) | 1.05 |
| what the rank-writing front saved | 488 k | 551 k (105 core-ms at 10 workers) | 0.89 |

So a stage is priced within about 13%, and the one large front change with an i9 result has the
right sign and 0.89 of its size.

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
