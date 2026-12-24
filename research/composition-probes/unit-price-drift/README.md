# What distinct Wikidata blocks cost that the shared prices miss, at one worker

Base `0164e72d` (0.5.35's code). VM, 4 vCPU, no hardware counters. Direct route, output kept. Predictions,
the frozen rule and every readback, misses included: [PREDICTIONS.md](PREDICTIONS.md).

> **Outcome, 24 December: neither change is adopted.** PR #3928 is closed unmerged by the owner's decision.
>
> - **The counting pass** ([counting-pass.patch](counting-pass.patch), against `b48edda3`) is exact, safe and keeps
>   every route, but too small to adopt alone: 0.5 to 5.6% fewer instructions, no resolved change in wall time.
> - **The second bound** ([second-bound.patch](second-bound.patch), against `0164e72d`, with the counting pass) was
>   dropped: `runs` took 1.405 times as long at 4 threads in CI.
>
> **What would bring the counting pass back:** #3935 or #3940 may take it only if a composed comparison, their
> branch with and without it, shows a material incremental gain. Nothing here is such a comparison.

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

So the bound tried was `max(min(256000, 0.27 n), min(0.31 n, 2 x records))`. It needs nothing the caller does not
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

## Why the bound was dropped

`runs` is one block of 506 k coded bytes that expands about 40 times after RLE1. It keeps 1.57 rows a record, the
same as Wikidata, so the bound admits it. One-worker block time goes from 11 to 61 ms on the direct route. Callgrind
puts 59% of the instructions in Open's fused settle, searching for RLE1 runs. Rows per record says nothing about
RLE1, so it cannot be the test on its own.

`runs` had been generated as a guard and never timed. Confirmation C had also not passed, and its rule was to drop
the bound; keeping it was a mistake that CI caught.

**What would reopen it:** an admission test that also bounds RLE1 expansion before Open is chosen. The prize is
the refusals' share above: 1.6% over all 3,532 distinct blocks at one worker, 7.5% on the first chunk.

**Read with** [shared-cache-residual](../shared-cache-residual/README.md), found independently: a cap of 0.30 n
with build-once, so that a refused capture walks the construction already built. It passes that record's per-block
conditions and is undecided until the i9 runs it. It is the live route to this prize; whether build-once is enough
on `runs` was not tested here.

## The counting pass alone

Same routes as master. Callgrind instructions, branch over base: c00 0.944, text 0.963, Rust source 0.989,
`runs` 0.993, x1 0.995. Whole calls at 1 and 4 workers, 12 rounds: no corpus is wholly above 1, and only text at 4
workers is wholly below (0.943 [0.894, 0.995]). The expected gain on distinct blocks, about 1.3%, is below what
this VM can resolve.

CI's paired benchmark (`9af931b9` against `b48edda3`, EPYC 9V74, 10 rounds) agrees: x1 at 1, 2 and 4 threads -0.1%
[-0.5, +0.3], -1.7% [-7.1, +4.0] and -0.4% [-2.4, +1.7]; `runs` at 4 threads 0.0% [-2.4, +2.6]; the same bytes
everywhere. Its corpora hold few of the blocks the pass speeds up. The merge gate was still pending when the PR was
closed, with no check failed. Not measured on the i9, and not independently reviewed.

`bench-admission-rows-i9` (branch `research/unit-price-drift-i9`) tests the dropped bound. **Do not queue it.**
