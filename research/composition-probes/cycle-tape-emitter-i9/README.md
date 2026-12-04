# Cycle-tape Open emission on the physical i9

Investigation `decoder-composition--cycle-tape-emitter-i9`. Draws on the emitter-interaction
probe (#2489, `research/composition-probes/packed-word-emitter-interaction/`, merged at
`1f1083a0`). Physical experimentation on the existing native cooperative runner, per the owner's
direction of 4 December 2026 (Podman housing is not a prerequisite; `docs/journal/decisions.md`,
#2500). Diagnostic only: no production adoption follows from any result here.

## Question (frozen before data)

On the 2-vCPU VM, #2489's cycle-tape decoupled direct-to-out Open emitter with packed 16-byte
words (E2v2_W1) cut full-decoder Wikidata CPU by about 6% at one worker and 7% at two, and cut
L2 read misses by 23%, at the cost of a 503 KiB tape a worker. Its zero-extra-heap sibling, the
decoupled K=8 chunk emitter (E1_W0), cut 2-3% on the JCC-aligned build. Neither has been
measured on the i9-10900K, whose private 256 KiB L2 and shared 20 MiB L3 are exactly what the
two trade on.

**Inside the shipped parallel pipeline, at equal total-thread budgets 1, 4, 8, 10 and 20, does
either emitter beat the shipped OpenCells on the i9, and does the tape's extra footprint meet a
shared-L3 crossover where its single-worker gain turns into a loss as workers multiply?**

This is distinct from the other 4 December transfer questions: the Forward Slot4 route-parity
rescue (`decoder-composition--forward-slot4-parity-rescue-i9`) changes routing and kernels, and
the U9/U10 overlay compositions (#2499) are standalone pools. Here only the Open kernel's
emission changes, and everything else is the shipped decoder.

## Contract

- **Arms** (`examples/ab.rs`, `cells-workers-*`, built with `--features moonshot`, which only
  changes `Runs::records`'s visibility): every arm is
  `BzReader::parallel_workers_with::<I>(file, t, 4t, Kernels::detect())`, so the plan, window,
  worker count and total threads (t eager workers and the calling thread) are identical and only
  the inverse BWT `I` differs.
  - `cells-workers-shipped-a`, `cells-workers-shipped-b`: the shipped `OpenCells`, the A/A pair;
  - `cells-workers-coupled4-copy`: the probe's copy of the shipped coupled four-lane emitter
    (`FactorCells<EMIT_COUPLED4, MODE_SPLIT16>`, E0_W0), the vendoring control;
  - `cells-workers-chunk8-split16`: E1_W0, decoupled K=8 chase and slab leaf, no extra heap;
  - `cells-workers-cycletape-packed16`: E2v2_W1, cycle-tape V2 with packed 16-byte words.
- **Source**: `src/emitters.rs` and `src/ship_open/` here are byte-identical copies of the
  probe's files at `1f1083a0` (checked with `cmp`/`diff -r` when vendored), `#![forbid(unsafe_code)]`
  in origin and forbidden again at the module declarations. They are compiled into `ab` through
  `#[path]`; the decoder source is `948f3983` unchanged (`roles.candidate`).
- **Correctness**: every run's full decoded output is hashed by `ab`; `verify_grid` refuses the
  grid unless every cell has the one output hash. The local smoke gave `a8830caee5c511a6` for all
  five arms, the same digest as the shipped decoder's in the earlier cooperative runs. The probe's
  own suite covered exact Open/fallback routing (233/198 blocks), the six scale-4 guards and the
  malformed-input error kinds (#2489 REPORT).
- **Grid**: corpus `corpora/wikidata.bz2` (SHA-256 `82f65ace…`), unpinned, `--prespin-ms 100`,
  `--settle 0` between cells, a 60 s `ab settle` before each batch. Four batches of five global
  rounds and one warmup round: with five arms every batch is one complete rotation of the arm
  order (each arm once in each position), and the reversal on odd rotations balances batch pairs.
  20 paired rounds a cell, 500 cells.
- **Accounting**: wall, process CPU-seconds and peak RSS (`rss_kb`) per run, all recorded.
- **Budget**: `batch_seconds` 300, `budget_seconds` 600 for this experiment, an investigation
  ceiling of 2400 s for it and its evidence-informed variants. Expected effort about 3 minutes.
- **Workload guards**: only the pinned Wikidata corpus exists on the runner, and `verify_grid`
  admits one output hash a plan, so the six scale-4 guards are not in this grid. Both emitters
  keep the shipped admission and routing unchanged (VM: 12/12 guard PASS), so this grid cannot
  detect a guard regression; a guard plan is variant (e) below.

## Decision rule (frozen; `score.py`, tested by `test_score.py`)

Per round and thread count the baseline is the geometric mean of the two shipped arms' walls
(and likewise CPU and RSS). Each ratio is arm / baseline, summarised over the 20 rounds as a
geometric mean with a Student-t 95% interval on the logs.

1. **Validity**: `verify_grid` accepts the complete grid. The A/A ratio shipped-b / shipped-a
   must have its point estimate in [0.97, 1.03] at every thread count, or every speed verdict is
   VOID (correctness and RSS are still reported).
2. **Per cell**: WIN if the interval's upper end is below 1; HARM if its lower end is above 1;
   otherwise NEUTRAL.
3. **Per candidate**: REGRESSES if HARM at 1 thread; else L3-CROSSOVER at the fewest of 8, 10
   or 20 threads that is HARM, if any is and the candidate WINs at 1 or 4; else TRANSFERS if WIN
   at 1 and at 8 or 10, no HARM anywhere, and its RSS ratio at 8 threads at most 1.05; else
   INCONCLUSIVE.
4. The vendoring control is reported against the band [0.97, 1.03]; outside it, the candidates'
   contrasts against the control are read beside the primary contrasts, not instead of them.

## Evidence-informed variants (within the 2400 s ceiling; each frozen before its ready tag)

- (a) a candidate TRANSFERS or WINs at 1 thread: attribute it, cycle-tape with split words
  (E2v2_W0) and with chunked long words (E2v2_W2) against packed16 and shipped;
- (b) L3-CROSSOVER: a narrower thread grid around the crossover with more rounds;
- (c) A/A VOID: the same grid with more rounds and a longer settle;
- (d) INCONCLUSIVE everywhere: more rounds at 1 and 10 threads only;
- (e) a candidate earns a production assessment: a guard plan on a pinned committed guard corpus.

## Record (append-only)

- 2026-12-04: registered and frozen (this file, `score.py`, `test_score.py`,
  `bench/cooperative/bench-cycle-tape-emitter-i9.json`, registration digest
  `a01dfa1030afed27…`). Local 4-vCPU smoke (two rounds at 1 and 4 threads) only checked that
  the arms build, run and agree on the output hash: SMOKE-NOT-EVIDENCE. Not yet run.
- 2026-12-04: **run and read back: VOID by the frozen rule.** Attempt
  `bench-cycle-tape-emitter-i9/20261204T200814Z-1ecb9659e8e8` at `1ecb9659` (dispatch condition
  held: no `src`/`Cargo.*` change from `948f3983`) ran 20:08:14Z-20:15:08Z, exit 0, 4 batches.
  Final evidence `63a4d883` (bundle sha256 `cace687f…`, checked; `cooperative.py --verify-bundle`
  accepts). `verify_grid` accepts 500 cells, one output hash `a8830caee5c511a6` (every arm decodes
  the whole corpus byte-identically). Regime: powersave/EPP balance_performance, turbo on, no
  throttling, quota unlimited, every batch settled (package 36 °C at batch 0). Effort 285 s of the
  600 s budget. Scored by `score.py` (`score-20261204T200814Z-1ecb9659e8e8.json`).

  The A/A ratio shipped-b / shipped-a is 1.006, **0.962**, 0.999, 1.010 and 1.004 at 1, 4, 8, 10
  and 20 threads. 4 threads is outside [0.97, 1.03], so by rule 1 every speed verdict is VOID. The
  cause is visible in the raw cells: three single-cell spikes of shipped-a at 4 threads (98, 115
  and 129 ms against about 81 ms, rounds 2, 5 and 8) and two of shipped-b (93, 92 ms); the other
  rounds agree within about 3%. The vendoring control is inside the band at every thread count.

  Recorded descriptively only, **not a verdict** (paired wall ratio against the mean shipped
  baseline, 95% interval, rounds faster of 20):

  | threads | chunk8-split16 (E1_W0) | cycletape-packed16 (E2v2_W1) | cycletape RSS ratio | median wall, shipped-a |
  |---|---|---|---|---|
  | 1 | 0.957 [0.951, 0.964], 20/20 | 0.899 [0.893, 0.906], 20/20 | 1.022 | 277.9 ms |
  | 4 | 0.921 [0.886, 0.956], 17/20 | 0.883 [0.847, 0.920], 19/20 | 1.051 | 81.6 ms |
  | 8 | 0.995 [0.942, 1.051], 11/20 | 0.952 [0.914, 0.993], 16/20 | 1.073 | 46.5 ms |
  | 10 | 0.995 [0.963, 1.028], 14/20 | 0.998 [0.970, 1.026], 10/20 | 1.072 | 48.3 ms |
  | 20 | 0.980 [0.968, 0.993], 16/20 | 1.049 [1.038, 1.061], 0/20 | 1.183 | 55.5 ms |

  The shape is what the question anticipated. Cycle-tape's single-worker gain on the i9 (about
  10%) exceeds the VM's 6%, then shrinks as workers multiply, and turns into a loss at 20 threads.
  Its peak RSS grows with the worker count (+2% to +18%). The chunk emitter's smaller gain fades by
  8 threads but stays slightly positive at 20 on less CPU (0.938). None of this is evidence until a
  valid A/A holds.

  **Variant (c)**, as pre-declared for a VOID A/A: `bench/cooperative/bench-cycle-tape-emitter-i9-rep.json`
  (registration `f5e3c731c1d51592…`). Identical arms, threads, corpus, arguments, regime and
  decision rule, with twice the rounds (8 batches of 5, 40 a cell) and a 120 s settle before
  each batch. `budget_seconds` is 1500; the investigation has spent 285 s of its 2400 s.
  `score.py` gained `--plan` to read the variant's plan; the rule is unchanged and
  `test_score.py` still passes. Frozen before its ready tag.
