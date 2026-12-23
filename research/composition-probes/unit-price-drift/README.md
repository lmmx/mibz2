# What distinct Wikidata blocks cost that the shared prices miss, at one worker

Base `0164e72d` (0.5.35's code). VM, 4 vCPU, no hardware counters. Direct route, output kept. Predictions,
the frozen rule and every readback, misses included: [PREDICTIONS.md](PREDICTIONS.md).

## The answer

**The stage prices transfer. The admission rule did not.** Per symbol, record, step, band, hop and visit,
distinct blocks cost no more than the x1 benchmark's: 0.75 to 1.02 of it in the first run, 0.62 to 0.93 in a
second, noisier one (`results/stage-prices-and-arms.txt`). The one exception is a pass the shared
model charges only to blocks outside Open: `within_cap`, the scan that decides whether Open may take a block.

| | x1 benchmark | chunk c00 of the distinct corpus |
|---|--:|--:|
| full blocks scanned | 5 of 233 | 133 of 361 |
| the scan's share of decode time | 0.3 to 0.4% | 2.7 to 3.8% |
| full blocks it then refuses | 0 | 19 |
| those blocks' share of decode time | 0 | 12.3% |

The refused blocks miss the cap of 0.27 n retained rows by 0.0007 to 0.032 n. Segmented decodes them at
5.6 ns a byte. Open decodes the same 19 blocks in 0.45 of that time, byte for byte the same.

## What separates winners from losers

Not m/n. At the same m/n, Rust source and prose lose in Open (1.15 to 2.7 times Segmented) and Wikidata wins
(0.32 to 0.57). The split is **retained rows per run record**: at most 1.78 on Wikidata, at least 2.12 on every
losing Rust and prose block. Prose keeps many runs of 2 to 16 rows.

So the cap becomes `max(min(256000, 0.27 n), min(0.31 n, 2 x records))`. It needs nothing the caller does not
already have. On data not used to choose it (Wikidata's Turtle exports) it admits 38 more blocks at about 0.65 of
Segmented's summed time, with the gain gone by 0.31 n. In the git log it admits one (0.65) and refuses two
(1.06, 1.38).

The scan itself becomes one branch-free counting pass: 0.23 ns a record against 2.07 in a standalone loop,
safe code, baseline SSE2. It falls back to the old walk only when a count lies exactly on a bound or records merge.

## Whole calls

Branch over base; the last column is the same base binary against itself.

| 4 workers, 12 rounds | branch / base | base / base |
|---|---|---|
| c00 | 0.905 [0.844, 0.969] | 0.991 [0.939, 1.045] |
| entity Turtle | 0.912 [0.860, 0.968] | 1.010 [0.939, 1.086] |
| lexeme Turtle, two windows | 0.896 [0.856, 0.938], 0.889 [0.866, 0.914] | 1.044, 0.988 |
| x1 | 0.965 [0.910, 1.023] | 0.955 [0.917, 0.995] |
| text, Rust source, git log | 0.997, 1.003, 0.988 | 0.980, 0.959, 0.990 |

**Confirmation C did not pass.** At one worker x1 read 1.040 [0.987, 1.096] and Rust source 1.012, past the
registered 1.01. The identical-binary arm ranged from 0.92 to 1.06, so this machine cannot resolve that limit.
Callgrind can: the branch runs 0.50% fewer instructions on x1 and 4.4% fewer on text, mispredicts within 0.3%
on x1. The registered result stands as a miss; the i9 decides.

## How much it is worth

One worker, from per-block times: 7.5% (refusals) + 2.8% (scan) on c00; 3.4% + 1.5% on the first 1,200 distinct
blocks; 1.6% + 1.3% on all 3,532; about 0.3% on x1. **It does not move the 10 GB/s benchmark.** Refusals cluster:
19 of the corpus's 32 are in its first chunk, and none of 2,247 full entity blocks from elsewhere in the dump, or 869
from the lexeme dump, is refused. (PREDICTIONS.md says about 2,100; these are the counted figures.)

## The other residual, not explained here

From the decode-into bundle (`run-20261223T021718Z`), i9 user CPU per GB with output memory kept:

| | 4 threads | 10 threads | ratio |
|---|--:|--:|--:|
| Wikidata x4 | 1,166 | 1,368 | 1.17 |
| six distinct files | 1,687 to 1,959 | 2,074 to 2,676 | 1.22 to 1.37 |

The penalty grows with how dense the block is. The two thread counts also take different routes, so this is a lead
for `decoder-composition--shared-cache-residual`, which holds that question, and not a result.

## Next

`bench-admission-rows-i9` is written and validated at `e5ddc83c82d6821a1822d022c2fd27e3e0d0f773` (branch `research/unit-price-drift-i9`): fresh
`decode_parallel`, 10 threads, noise arm, predicted 0.960 [0.935, 0.980] on 1,200 distinct blocks. It is not
queued: `bench/workstation-queue.txt` is held by `contended-first-touch-queue`.
