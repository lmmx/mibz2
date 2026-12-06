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
- 2026-12-05: **variant (c) run and read back: valid; chunk8-split16 TRANSFERS, cycletape-packed16
  L3-CROSSOVER at 20 threads.** Attempt `bench-cycle-tape-emitter-i9-rep/20261204T204722Z-84f49486232e`
  at `84f49486` (dispatch condition held) ran 20:47:22Z-21:03:40Z, exit 0, 8 batches. Final
  evidence `37dc51d4` (bundle sha256 `2c3e0363…`, checked; `--verify-bundle` accepts).
  `verify_grid` accepts 1000 cells, one output hash `a8830caee5c511a6`. Every batch settled
  (package 35-38 °C), the regime was equal, and effort was 441.7 s. The investigation has spent
  727 s of its 2400 s. Scored by `score.py --plan bench/cooperative/bench-cycle-tape-emitter-i9-rep.json`
  (`score-20261204T204722Z-84f49486232e.json`). A/A shipped-b / shipped-a: 1.001, 0.976,
  1.010, 0.991, 1.006, all in band. Vendoring control: 1.003, 1.005, 1.012, 1.014, 1.003, all in band.

  | threads | chunk8-split16 wall (class, faster of 40) | CPU | RSS | cycletape-packed16 wall (class, faster of 40) | CPU | RSS |
  |---|---|---|---|---|---|---|
  | 1 | 0.955 [0.949, 0.961] WIN 40 | 0.962 | 1.003 | 0.892 [0.886, 0.898] WIN 40 | 0.913 | 1.024 |
  | 4 | 0.948 [0.927, 0.969] WIN 37 | 0.955 | 1.003 | 0.932 [0.894, 0.971] WIN 35 | 0.944 | 1.053 |
  | 8 | 0.977 [0.956, 0.999] WIN 28 | 0.969 | 0.999 | 0.967 [0.949, 0.984] WIN 30 | 0.940 | 1.070 |
  | 10 | 0.983 [0.961, 1.005] NEUTRAL 25 | 0.969 | 0.983 | 0.993 [0.976, 1.011] NEUTRAL 25 | 0.960 | 1.073 |
  | 20 | 0.973 [0.963, 0.983] WIN 34 | 0.938 | 0.971 | 1.026 [1.018, 1.033] HARM 4 | 1.000 | 1.163 |

  **Reading.**
  - *The cycle tape transfers, then crosses over.* On the physical i9 the single-worker gain is
    larger than on the VM (10.8% against about 6%). It declines monotonically as workers are added,
    is gone by 10 threads and becomes a 2.6% loss at 20, where peak RSS is +16%. Its CPU-seconds
    stay at or below shipped's at every count, so at 20 threads the loss is wall-clock with no
    extra work. That points to the shared L3 and memory system, not instruction count: 20 workers
    × 503 KiB of tape is about 10 MiB of the 20 MiB L3. The mechanism is inferred, not measured;
    no counters were taken.
  - *The zero-heap chunk emitter transfers by the frozen rule.* It wins at 1, 4, 8 and 20
    threads, is neutral at 10, and never harms. It uses 3-6% fewer CPU-seconds everywhere and no
    extra RSS (−3% at 20).
  - Both results are inside the shipped pipeline at equal total-thread budgets. They are a
    diagnostic only, with no adoption.

  Next, by the pre-declared menu (frozen before data, as below): (e) a workload guard for the
  candidate that earned TRANSFERS, and (b) the crossover's location.

  **Variant (e), text guard** (`bench/cooperative/bench-cycle-tape-emitter-i9-text.json`,
  registration `3e616c236c4eb60c…`). The same five arms, arguments, settle and regime, at 1, 4, 10
  and 20 threads, on `ab gen` scale-1 text (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`,
  committed by #2504, SHA-256 `ef63d469…`; read-only use). 4 batches of 5 rotation-balanced rounds,
  budget 400 s. Frozen rule (`score.py --rule guard`): the same validity rule (A/A in [0.97, 1.03]
  at every thread count, else VOID) and per-cell classes. A candidate is GUARD-HARM at the fewest
  threads whose interval lies wholly above 1; otherwise GUARD-PASS, with any point estimate above
  1.05 named as a visible cost. A GUARD-HARM blocks treating that candidate's Wikidata TRANSFERS as
  a production-assessment candidate until a causal rescue exists. A local 4-vCPU smoke found one
  output hash `fc777964fd9417b8` for all five arms (SMOKE-NOT-EVIDENCE).

  **Variant (b), crossover grid** (`bench/cooperative/bench-cycle-tape-emitter-i9-smt.json`,
  registration `f2af5d32d36d0629…`). The same five arms, corpus, arguments, settle and regime, at
  10, 12, 14, 16, 18 and 20 threads, 8 batches of 5 (40 rounds a cell), budget 600 s. Frozen rule
  (`score.py --rule crossover`): the same validity rule. For each candidate, report the largest
  thread count still WIN and the fewest HARM, and whether HARM persists at every count above that.
  A persistent threshold at or below 20 locates the crossover. A cycle-tape design would then need
  a thread-count gate or a smaller tape before any production assessment.

  Budget: 727 + 400 + 600 = 1727 s of the 2400 s ceiling.
- 2026-12-05: **variants (e) and (b) run and read back; investigation concluded.**
  - *Text guard* `bench-cycle-tape-emitter-i9-text/20261205T074850Z-77dd7a9e223b` at `77dd7a9e`
    (dispatch condition held), 07:48:50Z-08:04:51Z, exit 0. Final evidence `52128b2f` (bundle
    sha256 `67b6a146…`, checked; `--verify-bundle` accepts). `verify_grid` accepts 400 cells with
    one output hash `fc777964fd9417b8`. Every batch settled; effort 114.0 s. A/A in band (0.999,
    1.015, 0.979, 1.011) and vendoring control in band. **Both candidates GUARD-PASS** (`score.py
    --rule guard`, `score-20261205T074850Z-77dd7a9e223b.json`). chunk8-split16 is 0.991 / 0.984
    (WIN) / 1.025 / 1.022 at 1/4/10/20 threads; cycletape-packed16 is 0.991 (WIN) / 0.995 / 0.996 /
    0.994. No interval lies above 1, and no point estimate exceeds 1.05. The walls are short
    (about 15-24 ms), so this guard is coarse: chunk8's 10- and 20-thread points (+2.5%, +2.2%)
    have intervals that touch 1 and are visible, not harmful.
  - *Crossover grid* `bench-cycle-tape-emitter-i9-smt/20261205T075205Z-77dd7a9e223b` at
    `77dd7a9e`, 07:52:05Z-08:18:16Z, exit 0. Final evidence `4f565441` (bundle sha256
    `488f2445…`, checked; `--verify-bundle` accepts). `verify_grid` accepts 1200 cells with one
    output hash `a8830caee5c511a6`. Every batch settled; effort 527.4 s. A/A in band at every
    count (0.984 to 1.003) and vendoring control in band (`score.py --rule crossover`,
    `score-20261205T075205Z-77dd7a9e223b.json`):

    | threads | chunk8-split16 wall (class) | CPU | RSS | cycletape-packed16 wall (class) | CPU | RSS |
    |---|---|---|---|---|---|---|
    | 10 | 0.985 [0.966, 1.004] NEUTRAL | 0.964 | 0.976 | 1.013 [0.996, 1.031] NEUTRAL | 0.944 | 1.063 |
    | 12 | 0.985 [0.969, 1.001] NEUTRAL | 0.956 | 0.978 | 1.015 [1.003, 1.027] HARM | 0.963 | 1.078 |
    | 14 | 0.977 [0.969, 0.986] WIN | 0.961 | 0.983 | 1.034 [1.025, 1.043] HARM | 1.002 | 1.107 |
    | 16 | 0.969 [0.962, 0.977] WIN | 0.954 | 0.976 | 1.030 [1.021, 1.040] HARM | 1.047 | 1.149 |
    | 18 | 0.973 [0.967, 0.980] WIN | 0.930 | 0.964 | 1.039 [1.028, 1.050] HARM | 1.002 | 1.157 |
    | 20 | 0.976 [0.968, 0.983] WIN | 0.946 | 0.978 | 1.035 [1.026, 1.045] HARM | 0.991 | 1.153 |

    By the frozen rule: cycletape-packed16 is **HARM from 12 threads (persistent)**, and
    chunk8-split16 is **NO-HARM, last WIN 20**. The 20-thread cells reproduce variant (c)'s from a
    different attempt and pin: cycle-tape 1.035 against 1.026, chunk8 0.976 against 0.973.

  **Conclusion (diagnostic, no adoption).** Inside the shipped parallel pipeline on the physical
  i9, at equal total-thread budgets:
  - The cycle-tape emitter's per-worker gain (10.8% at 1 thread) decays monotonically, is neutral
    by 10 threads and is a persistent 1.5-3.9% loss from 12 threads. In that region its tape
    raises peak RSS by 8-16% at about equal CPU. The crossover sits where workers begin sharing
    physical cores and the tapes' footprint approaches half the 20 MiB L3 (inferred; no counters).
  - The zero-extra-heap decoupled K=8 chunk emitter never harms on Wikidata (1-20 threads) or on
    text (1-20). It wins 2-5% at most counts on 3-7% less CPU and up to 4% less RSS.

  Implications for whoever takes up a production port (outside this investigation's scope):
  - The chunk emitter is the transferable mechanism. It would need the ordinary B5/C6 route and the
    shipped default policy's own grid (lazy trimmed workers), which this screen did not use.
  - The cycle tape is viable only gated to about 8 or fewer workers, or with a much smaller tape;
    an ungated port would regress the high-thread configurations.

  Spend: 727 + 114 + 527 = 1368 s of the 2400 s ceiling. Attribution of the cycle tape's
  single-worker gain (menu item (a)) is not pursued. With the crossover established, its value is
  in a gated design, which belongs to a production port, not to this transfer question.
