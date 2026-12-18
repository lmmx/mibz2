# Python whole-output handover, filled in parallel

Claim `python-decompress-shrink-behind`, 15 December 2026. This is a VM measurement, as for
`python-abi3-delivery-build`. It makes no claim about the i9.

## What was measured

`mibz2.decompress(data, threads)` hands its decoded `Vec` to a `bytes` that is allocated
uninitialised through the Limited API. The `bytes` is filled from the back while the `Vec`
shrinks behind it, so the two full-size buffers never coexist. This mechanism is
`python-zero-extra-copy`'s `python-uninit-bytes-handover` (#3394). Two sessions implemented
it independently; this note's first implementation is `build/python-decompress-shrink-behind-v1`
at 5c094448. The one difference measured here is the fill itself. #3394 writes each step on one
thread. Here each step is split among up to `min(threads, 4)` scoped copiers, and the last piece
is written by the calling thread. Spreading the first-touch faults of fresh memory this way is
the same reasoning as `src/whole.rs`'s copiers.

## Instrument

- Machine: a cloud VM with 4 vCPU and 15 GB. Python 3.13.
- Wheels: `maturin build --release`, `cp310-abi3`, one per arm, each installed into its own venv.
- Inputs: `corpora/wikidata.bz2`, built by `bench/corpus.sh` and SHA-checked, 209.7 MB decoded.
  `small.bz2` is 1 MiB of word text.
- Runs: `one.py` takes one fresh process per measurement. For Wikidata it times one
  `decompress` call. For small it takes the median of 50 calls. It reports wall, CPU and
  `ru_maxrss`.
- Pairs: `ab.py` runs n = 9 interleaved pairs per cell, alternating which arm goes first.
  Each figure is the median paired ratio, candidate over base, with a bootstrap 95% interval
  of the median.
- Exactness: both arms' Wikidata output SHA-256 equals `bz2.decompress`'s
  (`3f075e30…65cdaf`).

## Results

### A: independent first implementation against master 9609e3ae (`ab-vs-master-9609e3ae.json`)

Steps are 32 MiB and the switch is at 1 MiB. Copiers are `min(threads, 4)`.

| cell | wall | CPU | peak RSS | MiB base → cand | wall ms base → cand |
|---|---|---|---|---|---|
| wikidata t1 | 0.972 [0.966, 1.039] | 0.981 | **0.616** | 437 → 269 | 703.2 → 690.1 |
| wikidata t2 | **0.867** [0.838, 0.881] | 1.012 | **0.624** | 449 → 280 | 370.7 → 316.5 |
| wikidata t4 | **0.752** [0.728, 0.773] | 1.009 | **0.639** | 480 → 306 | 324.1 → 244.5 |
| small t1 | 0.993 [0.964, 1.018] | 0.995 | 1.001 | 27 → 27 | 4.7 → 4.7 |
| small t4 | 1.014 [0.951, 1.023] | 1.002 | 0.989 | 36 → 36 | 8.4 → 8.3 |

This passes the claim's stop test, which was frozen in #3395 before these data. Peak RSS is
at most 0.80x at every `t`. Wall is at most 1.02x at t1 and at most 0.95x at t4, with the
interval's upper end below 1.00. The small input is at most 1.02x.

### B: parallel fill on #3394's head 9709fd99, against #3394's head (`ab-vs-3394-9709fd99.json`)

Steps are `4 MiB × copiers`, pieces at least 1 MiB, and copiers `min(threads, 4)`. `readall`
keeps 1 copier.

| cell | wall | CPU | peak RSS | MiB | wall ms base → cand |
|---|---|---|---|---|---|
| wikidata t1 | 1.012 [0.973, 1.024] | 1.009 | 1.000 | 242 → 242 | 662.1 → 673.4 |
| wikidata t2 | **0.908** [0.893, 0.974] | 1.036 | 1.009 | 272 → 272 | 348.8 → 312.3 |
| wikidata t4 | **0.800** [0.792, 0.879] | 1.040 | 0.996 | 305 → 305 | 302.6 → 244.0 |
| small t1 | 0.982 | 0.983 | 1.000 | 27 | 4.6 → 4.6 |
| small t4 | 1.022 [0.984, 1.042] | 1.000 | 0.998 | 36 | 8.4 → 8.4 |

At t1 and on the small input the code path is unchanged (one copier, the same step, or
`PyBytes::new` below 4 MiB), so those cells show noise. The parallel fill costs about 4% CPU
at t2 and t4, from thread starts and faults taken concurrently. That buys 9–20% of the wall
time.

## B5 evidence

- **Miri:** `cargo miri test --lib` on nightly passes. This covers v1's
  `whole::b5::miri_move_tail_first` and the follow-up's `handover::b5::miri_move_back_first_*`,
  each of which reads an uninitialised destination through `assume_init`, so an unwritten
  byte is reported.
- **Mutations (v1):** all six mutations were caught by the native tests:
  - the last piece skipped;
  - misaligned pieces;
  - source pieces reversed;
  - the length check removed;
  - `clear` in place of the shrink;
  - a source off by one.
- **Differential:** Python tests compare against `bz2` at lengths around the switch, several
  steps with a partial last one, multi-stream input, `threads` in {1, 2, 4, None}, and
  corrupt or empty inputs raising as before (91/91 on v1).
- **Independent adversarial review:** still owed for the follow-up. For the handover's
  `unsafe` itself it was done on #3394 by another session (#3396).

### C: integration rerun, the rebased follow-up against merged master bb6d710c (`ab-vs-master-bb6d710c.json`)

This was rerun under the narrowed rule fixed in #3398 before the run, with the same instrument
and n = 9.

| cell | wall | CPU | peak RSS | MiB | wall ms base → cand |
|---|---|---|---|---|---|
| wikidata t1 | 0.990 [0.940, 1.010] | 0.990 | 1.000 | 232 → 232 | 553.1 → 546.3 |
| wikidata t2 | **0.926** [0.904, 0.949] | 1.020 | 0.994 | 273 → 273 | 354.1 → 326.1 |
| wikidata t4 | **0.799** [0.766, 0.848] | 1.023 | 1.006 | 305 → 305 | 314.9 → 254.8 |
| small t1 | 1.002 | 1.008 | 1.001 | 27 | 4.7 → 4.7 |
| small t4 | 0.990 | 1.002 | 0.996 | 36 | 8.5 → 8.6 |

**PASS.**
- At t4, wall is at most 0.95x and the interval's upper end, 0.848, is below 1.00.
- At t1, wall is at most 1.02x.
- Peak RSS is at most 1.02x at every `t`.
- CPU is +2% at t2 and t4. That is reported and weighed under §2d against 7–20% less wall time.

All 68 Python tests pass on the rebased head, and the Miri tests pass.
