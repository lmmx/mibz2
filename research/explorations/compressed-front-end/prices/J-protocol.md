# How the join is judged (frozen before any code of the join)

Adds to `J-join.md`, which stays as it was: forecast, ranges and stop rules there are not changed by anything here.

## Arms, all from 29ce1ebc829a26a770188988df7dc0b1af9ec30c

| arm | source |
|---|---|
| S | the shipped decoder |
| J | S with the lanes, their tables and the dense front in `placed::contiguous`, two full blocks at a time |
| J1 | J with one lane and the shipped order of work (the smaller change) |
| B | `b2v9.patch` of `strip-constructor-lb64-i9` (e332590763d), by its registered digest |
| L | `lb64.patch` of the same, which contains B, by its registered digest |
| JB, JL | J on B, J on L |

## Identical conditions

- Same compiler, default release build, default features, no target flags; the same inputs, order of blocks, warm-up and tools for every arm. Each arm runs as its own worker would with one thread: S plans a block and finishes it;
  J plans two and then finishes both, so what waits is paid for.
- Every figure says which of three kinds it is: **count** (Callgrind, whole file), **model** (`sim`, traces with `--vex-guest-chase=no`), **bytes** (allocations). None is a time.
- Everything from a block's first bit to its last output byte is inside: Huffman, front, constructor, walk, spelling, RLE1, CRC, and the pool's own bookkeeping. A null arm (S against S in another build directory) gives the noise.

## Sets

- **Whole file**: all 431 blocks of `corpora/wikidata.bz2` by Callgrind, with the branch and cache simulation of the b2v9/LB64 comparison (L1 32 KiB, 256 KiB), and once more with 2 MiB, a worker's share of the shared cache.
- **Model sample**: full blocks are numbered from 0 and paired in order; pairs 3, 11, 19, ... of Wikidata. Listed in `join/sample.json`. Report it also without the blocks that were priced while the kernels were made.
- **Held out: h06**, 142 blocks of another window of the December dump (`arms.py`, SHA-256 0b33ed22...). No kernel, forecast or fit here had seen it when this was written, except one exactness run of the dense front (136 blocks the same, 6 not
  admitted). Callgrind over all of it; model on pairs 1, 5, 9, ...
- Guards, counts only: text, `cargo`, `librustc_driver`, records, random, runs, pattern, onebyte.

## Forecast for h06 (its blocks are 1.7 times Wikidata's: 183.7 k symbols, 120.8 k literals)

Thousands of model cycles a full block, from fits made on Wikidata alone.

| | shipped | new | saved |
|---|---:|---:|---:|
| Huffman stage | 1,155 | 525 | 630 |
| front | 1,340 | 765 | 575 |
| both | 2,495 | 1,290 | **1,205, range 1,050-1,300** |

If h06 falls outside its range, the fits do not carry over, and the Wikidata forecast is weakened too: say so.

## Composition with b2v9 and LB64

Savings are not added. The interaction is measured on the same blocks: I(B) = (J - JB) - (S - B), I(L) likewise, for counts and for the model, per stage. The forecast is no interaction: |I| below 10 k cycles a block. What is reported
for a combination is the combination's own figure. B reads the front's queues a second time by chunks of 1,008 ranks, their links and their cuts, so any change to those is a change to B.

## Whole-call model

Saved wall = saved cycles a block x 0.0185 ms per 1,000, less the end of the file, times what carries over to the i9. Carry: 0.75 for the centre (the discount in `J-join.md`), 0.5 at worst (`BUDGET.md`: a gain seen on a VM was worth about half),
1.0 at best. The b2v9/LB64 comparison plans with 0.6. **No line of it is a physical result.**

## Memory

Peak live bytes and bytes allocated by a counting allocator, at 1, 4 and 10 workers, for S and J on Wikidata, x4 and h06; the largest extra structure a worker keeps. Stop and report if J's peak is above S's by more than 5% on any input, the
limit that the b2v9/LB64 rule uses.
