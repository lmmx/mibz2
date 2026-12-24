# What a fresh `decode_parallel` call supplies to itself

Investigation `decoder-composition--call-scratch-acquisition`, 24 December 2026, from master `8cc3954e`
(0.5.35 plus #3628). All timings are from a 4-vCPU VM with the direct route forced, one call a process and
4 KiB pages. Rules were frozen in [PROTOCOL.md](PROTOCOL.md) before their rounds. **No i9 result yet.**

**Parked by Louis, 24 December 2026.** #3987 stays unmerged and its i9 comparison is not to be queued, unless a revised
scope offers a separately justified material gain. The source and measurements below stand as a record.

## Result

- **A call touches 47 MB of its own memory at ten workers on Wikidata x1, beside the output,** and 94 MB on
  436 distinct blocks. The in-memory reader recycles its output, but not this; every fresh call pays for it.
- **Part of it was never needed.** The change removes a quarter of the page faults beyond the output's on
  Wikidata (x1 0.73, x4 0.73 of base at ten workers) and 12 to 15% on distinct blocks.
- **It shortens small files by about 3%** on 1.5 MB files of blocks not used before: 0.972 [0.961, 0.985] in the
  default build and 0.968 [0.957, 0.979] in the aligned one, with A/A at 1.001 and 0.994.
- **On 12 MB files and larger no change was resolved.** The first rule, on x1, returned NULL.
- Whether it ships is for the i9: [`bench-call-scratch-i9`](i9/README.md), registered, never reviewed or queued, and now parked.

## Where the memory went

Resident at the join, ten workers, first call of a process (`results/residency-base.txt`):

| | x1 | distinct c00 | what it is |
|---|--:|--:|---|
| queue buffers (page tapes) | 15.1 MB | 26.3 MB | 41 or 42 buffers, though #3912 found about five programs live at a time |
| construction's work area | 9.0 | 9.0 | 900 kB a worker, zero-filled whole, used in part |
| links | 8.0 | 9.6 | needed |
| the column buffer | 3.4 | 4.8 | traded with the queue at every runt |
| fallback T-vector | none | 32.4 | blocks Open refuses: #3932 and #3934 own it |
| everything else | 11.1 | 12.3 | symbols, run records, dictionaries |

Why 42 buffers: 198 of x1's 431 blocks are runts of a few bytes. They plan at once and fill the look-ahead
window, each holding a recycled buffer. The buffers go round, so in time each one is given a full tape.

## The change (safe Rust)

1. A block under 65,536 rows is queued in a small buffer of its own. It neither takes a recycled buffer nor
   trades one with its worker.
2. Construction's work area is supplied once, lazily zeroed, at a full block's bound. Pages it does not write are
   never touched, and it is not doubled when a block is a few rows longer.
3. A tape is supplied the same way. It is written from its end, so every block reuses the same pages.

A first form gave the tape a second vector and missed its count (0.89 on x1, 1.00 on distinct). The residency
count above, repeated for the first call alone, showed the runts to be the cause.

## Measurements

Paired ratio to base with a bootstrap 95% interval, 4 workers (`results/t4.tsv`, `results/small.tsv`):

| input | rounds | default | aligned (JCC-32B) | extra faults, 4 workers | at 10 |
|---|--:|---|---|--:|--:|
| **five unseen 1.5 MB files, pooled** | 48 each | **0.972 [0.961, 0.985]** | **0.968 [0.957, 0.979]** | 0.86 to 0.96 | not run |
| w03, 1 MB | 48 | 0.957 [0.934, 0.981] | 0.967 [0.939, 0.996] | 0.75 | 0.81 |
| Wikidata x1 | 48 | 1.009 [0.974, 1.046] | 0.990 [0.959, 1.021] | 0.75 | 0.73 |
| Wikidata x4 | 24 | 0.999 [0.954, 1.046] | 0.984 [0.934, 1.035] | 0.72 | 0.73 |
| distinct c00 | 24 | 0.968 [0.916, 1.028] | 1.012 [0.977, 1.050] | 0.88 | 0.88 |
| distinct c07, held out | 24 | 1.022 [0.968, 1.083] | 0.996 [0.953, 1.040] | 0.85 | 0.85 |
| text x8 | 24 | 1.037 [0.974, 1.095] | 1.032 [0.979, 1.091] | 0.98 | not run |
| random | 24 | 1.045 [0.982, 1.117] | 1.024 [0.963, 1.086] | 1.00 | not run |
| records | 24 | 1.003 [0.939, 1.070] | 1.020 [0.950, 1.101] | 1.00 | not run |

The A/A arm on these inputs ranged from 0.951 to 1.083, so the larger files say nothing under about 4%. text and
random read slow in both builds without being resolved. They are guards of the i9 run.

**Predictions.** Extra faults at ten workers: x1 predicted 0.65 to 0.85, measured 0.73; distinct 0.72 to 0.90,
measured 0.85 and 0.88. x1's time was predicted at 0.985 and could not be resolved. Small files: 0.965 predicted.

**What the i9 may show.** There, keeping all scratch between calls was worth 6 to 8 ms of 138 (#3892). This
removes about a quarter of the faults, so perhaps 1 to 2 ms on x4, and a larger share of a short call. That is
arithmetic, not a measurement.

## Checks

- Library suite: 330 passed. One existing test pinned the tape's exact length and now pins its bound.
- New test: a small block between two programs asks for no recycled buffer and moves neither tape nor work area.
- `tests/kernel_routes.rs` on Wikidata: all 233 Open blocks still captured as programs.
- 1,100 damaged, cut and extended inputs give the base's bytes or its error (`damage.rs`).
- Every timed run's output hash equals the base's. `just validate-bench-call-scratch-i9` passes.
- No `unsafe` is added; the lazily zeroed vector is the existing `demand_zero::try_zeroed`.

## Reproduce

Copy `once.rs` into `examples/` of both trees, build with and without
`-C llvm-args=-x86-branches-within-32B-boundaries`, name the binaries `{base,baseAA,cand}-{default,jcc32}`, then
`run.py`, `score.py` and `pool.py`. x4 is x1 four times; c00 is `examples/cut.rs` on the first chunk of the
`bench-data` branch; c07 is `examples/windows.rs` on its chunk; h2 to h6 are the first 3,000,000 bytes of c02 to c06
through `windows`, then `cut` to 20 blocks.
