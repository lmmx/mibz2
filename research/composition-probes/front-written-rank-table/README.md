# English Wikipedia's fallback route: the MTF front writes the backward table (small gain, not put forward)

Investigation `decoder-composition--front-written-rank-table`, 24 December 2026, on `9eaca3b5`. English Wikipedia
articles are a secondary target; Wikidata x4 stays the objective and is measured apart. The mechanism, predictions and
rule were pushed in [PREDICTIONS.md](PREDICTIONS.md) before the prototype ran, and the correction there before its run.

**Verdict: a small gain, no production patch.** On a fresh call the whole decode takes 0.934 [0.893, 0.976] of the shipped
time at one worker and 0.978 [0.948, 1.009] at four. The rule needed both intervals below 0.97. `src/` is unchanged.

## Mechanism

The shipped front writes run records and a second pass turns them into the backward table, because an entry's bucket
base needs the whole block's counts. Here the front writes `byte | rank << 8` for each row itself, and each step of the walk
adds its byte's base from a 1 KiB array. The records and the second pass go; the table keeps its size. It applies where
the literals alone show that Open would refuse the block (at least 21 per 100 rows of `max_len`).

## The first deciding run passed, and was confounded

Its two arms decoded twelve windows twice in one process. Ratios to the shipped decoder, 95% intervals, 4-vCPU VM:

| comparison | version | one worker | four workers |
|---|---|--:|--:|
| deciding run, repeated calls, 16 rounds | prototype | 0.890 [0.835, 0.949] | 0.912 [0.883, 0.941] |
| held-out windows, repeated calls, 16 | prototype | 0.962 [0.936, 0.989] | 0.898 [0.861, 0.936] |
| repeated calls, 24 | production | 0.960 [0.908, 1.014] | 0.901 [0.883, 0.919] |
| repeated calls, every output fresh, 24 | production | 0.996 [0.948, 1.046] | 0.959 [0.946, 0.973] |
| **one 97.2 MB stream, one call a process, 24** | production | **0.934** [0.893, 0.976] | **0.978** [0.948, 1.009] |

After each call glibc may keep the freed output and hand it back, already faulted in, to the next. The arms allocate
differently, so they do not get it back equally often: the candidate took 12,000 minor faults against 20,000 at one worker, and
15,000 to 18,000 against 25,000 to 26,000 at four. Fixing glibc's mmap threshold makes every output fresh. The last row is what
the project asks about, a fresh decode; both arms then fault alike (about 13,800 and 14,000).

**The same effect reverses on `text`,** at four workers:

| `text`, 40 rounds | ratio |
|---|--:|
| best of 8 calls in a process, two runs | 1.071 [1.040, 1.103] and 1.121 [1.094, 1.149] |
| the same, every output fresh | 0.994 [0.971, 1.018] |
| one call a process | 1.008 [0.977, 1.040] |

The shipped arm itself switches between about 12,000 and 28,000 faults from process to process.

**For other work:** a paired bench that repeats calls in one process can show a 5 to 12% difference that belongs to the
allocator. Count minor faults in both arms, or make one call a process.

## Stages, prototype, one worker, pinned windows

| | predicted | pinned | held out |
|---|--:|--:|--:|
| R1 front, against front + fill | 0.72 | 0.720 [0.660, 0.786] | 0.790 [0.735, 0.849] |
| R2 walk and join | 1.06 | 1.003 [0.947, 1.062] | 1.062 [1.043, 1.081] |
| R3 front + fill + walk | 0.92 | 0.875 [0.815, 0.939] | 0.940 [0.906, 0.975] |

So the mechanism does what it says: about a quarter of front and fill goes, and the walk gives back a few per cent of itself.

## Other corpora

- **Wikidata:** no block takes the path. The prototype was just outside its check at one worker (1.009 against an A/A of [0.986,
  1.007]); it ran its new front as far as the literal count. The production version refuses those blocks by one comparison,
  leaves the shipped kernel's 791 instructions unchanged but for addresses, and measured 0.991 [0.948, 1.036] and 0.994 [0.970, 1.018].
- **`text`:** no gain on a fresh call. Six of its 11 blocks take the path, and their fill is cheaper to begin with.
- **`records`, `random`:** the column route, untouched.

## Correctness of the patch

Output equalled libbzip2's on every file at one and four workers. In the production patch, 20,739 generated blocks'
tables equal the scalar front's entry for entry, and their walks `bwt::walk`. Miri passes on the front tests with AVX2 on, in one
case of the new bound test. Of 12 mutants (`mutants.py`), 11 are caught, one after a test was added for it; the last (a word's bound checked one
row late) changes nothing, since the final count check refuses the same blocks. The new unsafe code has had no independent review.

## What remains

- `production.patch` is complete, with its tests, if a later change makes the saving larger or `text` gains from it.
  It needs the independent B5 review and an i9 panel first.
- Nothing was run on the i9, and no hardware counters were read.
- Huge pages for every large allocation moved the walk by 1 to 5% in a three-round look with no rule; not pursued.
- The walk is still about 40% of the call.

## Reproduce

Both patches apply to `9eaca3b5`. `prototype.patch` carries stage clocks; `REL=1` selects the candidate, `W` the workers
(`pair.py`). `dpair.py` runs the production version through `dp.rs.txt`, as `examples/dp.rs`. Pinned windows:
`enwiki-fallback-route/results/windows.tsv` (PR #3973); held out: `results/heldout-windows.tsv`; the 97.2 MB stream is the
pinned windows' block streams joined in order. `results/pair-*` are the prototype's rounds and `results/prod-*` the production
version's: `fixed-threshold` sets `MALLOC_MMAP_THRESHOLD_=131072 MALLOC_TOP_PAD_=0`, `text-repeat` is the second of the two
eight-call runs (the first's rounds were overwritten), and `prod-text-w1`, `-w4` make one call a process. Those two and
`text-fixed-threshold` used a build that also reserved the larger table before the shipped fill; that moved no fault count and was
dropped. The enwiki `fresh` and `fixed-threshold` runs and `text-repeat` used exactly `production.patch`.
