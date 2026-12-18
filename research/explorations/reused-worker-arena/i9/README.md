# bench-reused-worker-arena-i9: the driver's i9 harness (not queued)

**Not queued.** The owner's amendment (#3679, 18 December 2026) merged claim
`reused-worker-arena` into `worker-resident-decode`, whose i9 run is of the real-decoder
prototype. This recipe was reviewed (PR #3681) but has no Justfile entry or queue row; it is
kept as a harness to adapt. The text below is as frozen for review.

*Claim `reused-worker-arena` (owner direction, 18 December 2026; research only, no `src/`
change, decides nothing in production). Rule R6: the VM screen did not kill (../README.md),
so the claim's 7-10 worker question goes to the i9.*

```sh
just submit bench-reused-worker-arena-i9      # about 25 minutes; one tarball back
```

## What it runs

The prototype at this commit (`src/main.rs`), built twice: **default** and **jcc32**
(`-C llvm-args=-x86-branches-within-32B-boundaries`). Corpus: Wikidata ×4
(`corpora/wikidata.bz2`, SHA-256 `82f65ace…`, four times; SHA-256 `0b820d14…`), built from
the `bench-data` windows if absent. Threads 1, 4, 7 and 10, unpinned (every CPU the process
may use, as production's measured cell). Arms, each a fresh process:

| arm | output memory |
|---|---|
| `arena` | one reused arena a worker, kept across calls: no block's output in fresh memory after call 0 |
| `fresh-keep` | the same driver; every block into a new mapping, all freed after the workers finish |
| `fresh` | the same driver; every block into a new mapping, unmapped at once (adds a TLB shootdown a block) |
| `arena4` | four arenas a worker, rotated (Neon B6's `W = 4`) |
| `par` | shipped `decode_parallel` (on the i9's measured cell, the direct contiguous route into a fresh destination) |
| `into-reuse` | `try_decode_into` into one destination written once before call 0 (#3653) |
| `into-fresh` | `try_decode_into` into a fresh `vec![0; cap]` per call |

The driver arms find block boundaries on the calling thread first (`mibz2::scan`, serial);
their **decode wall** is wall less that scan, and is what the rule compares (the scan is the
same in every driver arm).

Per (build, arm, threads), three repetitions in rotated arm order, each a 1-call and a 6-call
process. From the 6-call process's repeat calls (1-5): wall, decode wall, CPU and minor faults
(medians). Per repeat call, from the difference of the two processes over the 5 extra calls:
`perf stat` core counters (cycles, instructions, `LONGEST_LAT_CACHE.MISS` and `.REFERENCE`,
`MEM_LOAD_RETIRED.L3_MISS`) and, if `perf stat -a` may count them, memory-controller bytes
(`uncore_imc/data_reads`, `data_writes`; less the idle rate measured for 5 s before the cells,
over the extra calls' wall; any event counted less than all the time is flagged). The crate is
built from a copy in the attempt's build directory, so cargo never rewrites the checkout's
`Cargo.lock`. Arm order rotates by repetition, and `arena` and `fresh-keep` swap places on even
repetitions. Every arm's output is checked against libbzip2's at
10 workers first; a mismatch voids the run.

## Rule (frozen here, before the run; scored by `score.py`)

- **KEEP** (reuse cuts decode wall by 8.5% or more at 7-10 workers) if `arena` / `fresh-keep`
  decode wall, paired within a repetition and the median over the three, is at most 0.915 at
  7 workers and at 10 workers, in both builds. **KILL** otherwise (the claim's kill rule: wall
  at 7-10 workers improves by less than the 8.5% floor). **VOID** if any planned cell is
  missing or failed, or the arms' output sizes differ.
- KEEP alone does not say the cliff *is* first-touch writes: the VM already shows 0.58-0.79 at
  1-4 workers, so the rule is expected to pass. The cliff is attributed to fresh memory only if
  the 7- and 10-worker ratios are clearly below the 1-worker ratio and `arena`'s scaling
  efficiency past 4 workers holds where `fresh-keep`'s falls; the scorer prints both.
- `fresh-keep` frees all its output on the calling thread after the workers finish, inside the
  timed call, as a destination's owner eventually must; the binary reports that free as
  `free_ms`, and the scorer prints the ratio on whole wall and on decode wall less the free
  beside the rule's.
- Reported, deciding nothing: the same ratio against `fresh`, and at 1 and 4 workers; scaling efficiency
  (throughput at `T` over `T` times throughput at 1) for every arm, which locates the cliff
  and shows whether it moves under `arena`; `arena4` / `arena` against Neon B6's provisional
  -8.1% walk time; memory-controller bytes per output byte against #3661 c1's projection
  (fresh 1.86 and reuse 0.07 at 7 workers; 3.36 and 0.89 at 10); LLC misses and instructions
  per output byte; `into-reuse` / `par`.
- No rerun to change a verdict. A void run (exactness, counters, corpus) may be repeated
  once its cause is fixed.

## Projection frozen before the run

From ../PREDICTION.md (#3661 c1 and Neon B6 at `9a5bb2f5`, not re-run): `arena` beats the
fresh destination by more than 8.5% at 7 and 10 workers; DRAM traffic per output byte falls
from 1.86 to 0.07 at 7 and from 3.36 to 0.89 at 10. The VM's own figures (no L3 regime) are in
../README.md.
