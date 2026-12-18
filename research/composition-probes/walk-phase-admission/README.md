# walk-phase-admission: room for admitting k of ten workers to Open's walk

Investigation `decoder-composition--walk-phase-admission`, mechanism `walk-gate-k-of-ten`.
Disposition from returned evidence only: no build, no `src/`, queue, i9 or release change.

## The question

The [projected-ideas screen](../../../docs/journal/2026-12-18-projected-ideas/README.md) kept
three survivors. The third, b1, was provisional: Open's settled walk makes about seven times as
many L3 accesses per instruction as construction (14.7 against 2.1 per thousand), so if an L3
access gets dearer with concurrent L3 demand, letting at most *k* of ten workers walk at once
should cheapen every walk while the others construct. The journal named the input it lacked, L3
latency against active cores, and asked for it before any pool change.

That input has now been measured, and so has the thing b1 would act on. The cache-distillate
investigation's `bench-distillate-i9` run (origin/evidence `a2850cc6`,
`distillate-i9/run-20261218T105848Z.tar.gz`, SHA-256
`b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e`, recomputed here and matching
the `.sha256` beside it) carries:

- **m2:** load-to-use latency on one core while *k* − 1 cores each run eight chases through
  1.5 MiB, *k* = 1–10.
- **m3:** `try_walk_settle` timed on every one of Wikidata's 233 Open blocks inside the real
  `StreamDecoder::workers(n, 4n, OpenCells)` pool at *n* = 1 and 10, 25 decodes, outputs checked.

This note only draws on that bundle (`--draws-on cache-distillate`). Its readback, scoring and
projector verdicts belong to cache-distillate and are not restated as verdicts here.

## The bound

`python3 -I bound.py RUN_DIR` ([bound.py](bound.py); output in [results/bound.txt](results/bound.txt)).

Under synthetic load the L3 does get much dearer. With nine busy cores the 2 MiB chase's median
is 2.23× its idle value (2.95× at 4 MiB), while DRAM latency moves only 1.12×.

The walk inside the real pool barely notices. Summed over the 233 Open blocks, the walk costs
83.4 core-ms with one worker and 94.2 with ten, using each block's fastest decode; the medians give
86.0 and 110.6. The excess is 10.8–24.6 core-ms for one Wikidata, so 43–98 core-ms for ×4.

That is everything walk admission could recover, if gating brought every walk back to its
one-worker cost and itself cost nothing. Against qbase's 1513 in-API core-ms on ×4 at ten threads
([x4-core-ms-ledger](../x4-core-ms-ledger/README.md)), it is **2.8–6.5%** of the work: 4.4–10.0 ms
of the 146.76 ms call at the measured 1/9.8 conversion. The `jcc32` build agrees (2.9–5.4%).

## Why b1 stops here

- **The ceiling is below the cost of the nearest gate already measured.** Gating the decode phase
  to 7 of 9 workers (dead end 145, `staggered-phase-pool`) cost 1.12× wall and +0.42 GB of DRAM
  traffic a decode, because the gate removed no work and parked state was evicted and reread. A
  walk gate parks a constructed block, which is larger, at exactly that boundary.
- **The premise does not transfer from the probe to the walk.** If the walk were exposed to L3
  latency in proportion to its L3 accesses, a 2.23× latency rise would show as far more than a
  1.13× walk. Read linearly, about a tenth of the walk's solo time is exposed: its eight lanes and
  prefetches keep enough loads in flight that a slower L3 mostly does not lengthen it. The pool's
  actual concurrency, not nine saturating chasers, sets the walk's L3 load.
- **The median excess is an overestimate of what a gate could touch.** The runs were unpinned, and
  the median also carries ordinary interference among ten workers on ten cores; the min-statistic
  excess, 2.8%, is the closer bound on contention a gate could remove.

## Limits

- m3 times the OpenCells route's settled walk at the distillate's pin. The shipped deferred tour
  (qbase) replaces it with a chase plus spelling; the bound transfers only as far as that chase
  shares the walk's memory behaviour. The 17 December ledgers already put qbase's chase at 8% of
  work, which bounds any chase-only gate lower still.
- Wikidata only, the i9 only, one run. The core-ms total comes from a different run (#3604 samples)
  than the walk timings; the share is a ratio of two measurements, not one.
- This closes the walk-only gate. It says nothing against reducing L3 traffic per byte, which the
  m2 curve makes more valuable at ten workers, or against c1/b6, which act on the destination.
