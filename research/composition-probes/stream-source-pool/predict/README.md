# Which reader, from the first block's header

24 December 2026, after `bench-stream-pool-gate-i9` returned NONE. That verdict stands. The question: can a cheap predictor
keep text and `pattern` off the pool before they cost anything?

**Yes, by not starting the pool.** The selector count in a block's header (15 bits, read before any symbol) bounds its symbols
at 50 each. Set against the level's block size (`x = 50 n_sel / (100000 level)`), it says which blocks the open kernel will take.

## Every large block (`census/`, `acc.py`)

1,861 blocks of 256 KiB or more, from 20 files (Wikidata x4 left out, as it repeats x1). `x` on the i9 inputs:

| input | large blocks | walked | x, least to most |
|---|---|---|---|
| Wikidata x1 | 233 | 0 | 0.079 to 0.222 |
| 1,200 distinct | 948 | 21 | 0.090 to 0.258 |
| text x8 | 56 | 56 | 0.515 to 0.636 |
| `pattern` | 112 | 112 | 0.003 |
| random | 67 | 67 | 0.668 to 1.000 |
| zeros | 9 | 9 | 0.0001 |

Calling a block refused outside 1/64 to 1/4 is right for 1,835 of the 1,861 (25 refused blocks missed, 20 of them Wikidata's; one false). The best
single bound tried, 0.235, gets 1,844. Source trees, binaries, JSON, HTML and a git log fill the range from 0.02 to 0.74, so the gap on the i9 inputs is wider than in general.

It predicts the route, not the output: either reader decodes any stream. It is not a proof of the route either. After the symbols are read the
route is known exactly, but by then the pool is running.

## The choice (`src/pooled/predict.rs`, arm `route`)

The first 4 KiB are read and put back. The first block there with `x` of 1/64 or more decides: under 1/4 the pool, else `BzReader::parallel` as it is. A block below 1/64 is short
or very compressible and the header cannot say which, so the next is looked at. The first form took the first block alone and sent Wikidata itself to the old reader,
because the dump begins with a 13-byte block in its own stream. If none decides, the old reader is used.

Output equals `serial`'s on 23 files. All six i9 inputs go where intended: Wikidata x4 and distinct to the pool, the other four to the old reader. On a 4-CPU VM at 4 threads,
90 paired rounds, `route` against `serial`: text 1.011 [0.989, 1.034], `pattern` 1.006 [0.984, 1.028]; a repeat of `serial` gave 0.997 and 1.008.

## What the i9 evidence says it saves (10 threads, unrestricted; ratios to `BzReader::parallel`)

| input | pool | pool, cap 6 | expected of `route` |
|---|---|---|---|
| Wikidata x4 | 0.807 | 0.805 | the pool's |
| 1,200 distinct | 0.772 | 0.777 | the pool's |
| text x8 | 1.448 | 1.178 | 1.00 |
| `pattern` | 1.339 | 1.128 | 1.00 |
| random | 0.741 | 0.763 | 1.00 (its gain is given up) |

The last column is composed from arms already timed, not measured. It needs no hold on back halves, so no Wikidata block can be held.

## Limits

- One choice a stream. Wikidata followed by text goes to the pool and pays text's loss there; the reverse gives up the gain.
- A dump cut to begin at one of its densest blocks goes to the old reader (3 of the 948 distinct blocks have `x` of 1/4 or more).
- It does nothing for the gains under 5% at 4 threads and at 6 pinned.
- The uncapped pool was timed on the i9 at 10 threads unrestricted only.
