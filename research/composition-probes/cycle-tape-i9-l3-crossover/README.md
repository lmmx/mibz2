# decoder-composition--cycle-tape-i9-l3-crossover

**Question (frozen 2026-12-04, before any physical data).** #2489 found on a 2-vCPU VM that the
V2 cycle-tape emitter (`E2v2_W1`) cuts full-decoder CPU on Wikidata by 5-8% at one and two
workers. It does so by removing `assemble_slabs`' rewrite of the 900 KiB output (L2 read misses
-23%), at the price of a ~503 KiB `u16` tape per worker. The zero-extra-heap decoupled emitter
(`E1_W0`) won about 2%. #2501 (`bench-cycle-tape-emitter-i9`) asks whether they beat `OpenCells`
on the i9 under the untuned `Plan::Workers(t)`: `t` eager workers, `OpenCells` forced at every
`t`, `4t` blocks in flight.

That is not how the default decoder runs on the i9. Unpinned, it runs the plan's own workers on
the lazy kernel from 4 to 9 threads, and from 10 threads asked it trims to **8 lazy workers on a
scaled window** (`UNPINNED_FROM_TEN`; src/parallel.rs `new`, `unpinned_cell`). 20 threads asked,
all of the i9's CPUs, is what a user gets by default. This experiment asks the question that
matters for the default decoder:

1. **At the default decoder's own i9 operating points** (4 to 10 threads asked, unpinned), with every plan, window, worker-count and admission decision unchanged, does
   replacing its lazy Open kernel with `E1_W0` or `E2v2_W1` give a paired elapsed-wall win?
2. Does `E2v2_W1`'s tape still pay at 8 trimmed workers, the default's ceiling? There 8 tapes
   (about 4 MiB) share the 20 MiB L3 with 32 blocks in flight.
3. What does each emitter cost in the default decoder's peak RSS?

It is distinct from #2501. That experiment measures the kernels under one untuned plan at
`t` = workers. This one measures them as drop-in kernels of the shipped default at its real
operating points. The two compose, and neither replaces the other.

## Contract

- **Arms** (`examples/ab.rs`, built with `--features moonshot`, which only changes
  `Runs::records`' visibility). The emitter code is #2501's vendored, byte-identical copy of the
  #2489 probe at `research/composition-probes/cycle-tape-emitter-i9/src` (`forbid(unsafe_code)`).
  This investigation adds no second copy.
  - `mibz2`: the default decoder, `BzReader::parallel(file, T)` (the base);
  - `cells-default-open`: `BzReader::parallel_lazy_as::<OpenCells>(file, T)`, which rebuilds
    the same decoder through the swap route (the A/A identity control; it also checks that the
    route changes nothing but the kernel);
  - `cells-default-chunk8-split16`: the same with `FactorCells<EMIT_CHUNK8, MODE_SPLIT16>`
    (E1_W0);
  - `cells-default-cycletape-packed16`: the same with `FactorCells<EMIT_TAPE8_V2,
    MODE_PACKED16>` (E2v2_W1).
  `parallel_lazy_as` (src/read.rs, `StreamDecoder::new_lazy_as`) takes `Plan::for_threads`, the
  same `4·T` window and, on the measured i9, `new`'s trimmed lazy cells, replacing only the lazy
  kernel. Where the default is not lazy workers it builds the default itself. Every arm in a
  cell therefore has the same total-thread budget and worker count.
- **Threads asked:** 4, 5, 6, 7, 8, 9, 10; unpinned, 100 ms pre-spin, `--settle 0`. On the i9
  these are the plan's own lazy workers at 4 to 9 (`unpinned_cell` for 4 to 7, `Plan::lazy` at
  8 and 9) and 8 trimmed workers on 32 slots at 10. 20 threads asked builds exactly the 10-thread
  decoder (`Plan::for_threads(20)` is `Workers(10)` on the i9, trimmed to 8/32), so it is not
  registered: it would be a replicate scored as a separate cell. Below 4 the default is eager
  `Cells`, so there is no lazy kernel to swap. The swap at 4 to 7 and the trim at 10 hold only
  where `trimmed_here` admits the machine: the i9 profile, the whole machine's affinity and no
  CPU quota (see the operating-point check below).
- **Corpus:** `corpora/wikidata.bz2` only (sha256 `82f65ace…`, 431 blocks, 233 Open-admitted).
  `verify_grid` admits one output hash per plan. The text guard is out of scope: text has 0
  Open-admitted blocks, so every arm runs the identical fallback there (#2489's route counters).
  Wikidata's 198 fallback blocks are in the grid.
- **Correctness:** every timed run hashes its full output, and `verify_grid` refuses the grid
  unless one hash holds in every cell. Pre-registration on the 4-vCPU VM:
  - 12/12 full-output SHA-256 checks (4 arms × 4/8/10 threads) equal `bzip2 -dc | sha256sum`
    (`3f075e30…`; `data/parity_default_vm.tsv`).
  - Route counters (a temporary local print, not committed) show both candidates taking
    exactly 233 Open / 198 fallback blocks at 8 and 10 threads (`data/route_default_vm.txt`).
    At 4 threads the VM's plan is eager `Cells`, so the candidate is not reached there; on the
    i9 unpinned it is, through `unpinned_cell`'s lazy cells from 4.
  - The probe's malformed-input `ErrorKind` parity is #2489's (13/13).
- **Grid and budget** (`bench/cooperative/bench-cycle-tape-default-i9.json`, schema 2,
  `comparative-development`): 4 batches × 6 global rounds, giving 24 paired rounds. These are
  three full cycles of the 4-arm rotate-and-reverse order, so positions balance. That is 28
  cells a round. One discarded
  warmup round runs per batch and a 60 s settle precedes each batch. `batch_seconds` is 300,
  `budget_seconds` 900, and the investigation ceiling 3600 s.
- **Regime:** `measure.regime.equal` as in the coop-policy plans; host, kernel, executables
  and corpus are always equal.
- **Dispatch condition:** `roles.candidate` = `1ecb9659` (master at this registration). Dispatch
  only where `git diff --quiet 1ecb9659 <pin> -- src Cargo.toml Cargo.lock
  research/composition-probes/cycle-tape-emitter-i9/src` holds.

## Decision rule (frozen)

Scored by `score.py` (tested by `test_score.py`) only after `verify_grid` accepts the complete
grid. For each thread count and arm: the geometric mean of the 24 paired wall ratios
arm/`mibz2`, with its two-sided 95% t-interval, plus median CPU-seconds and peak-RSS
(`rss_kb`) ratios.

- **Operating point:** `score.py` reads batch 0's recorded `machine.env`. Unless it shows 10
  cores, all 20 CPUs allowed and an unlimited CPU quota, every verdict is VOID, because the
  4-7 cells would compare the default with itself and 10 would not be 8 workers. These are the
  facts `trimmed_here` reads, beside the host's i9 profile. `verify_grid` already requires every
  batch to equal batch 0's.
- **A/A validity:** a cell is valid iff `cells-default-open/mibz2` has a mean within ±3.0% (the
  bound the earlier i9 screens used) and a **99%** t-interval containing 1. The A/A is an exact
  identity here (same plan, window, workers and kernel), and 99% keeps the chance that some
  null cell fails low across seven cells: 5.5% in 400 simulated null grids at 3% noise
  (`test_score.py`). An invalid cell voids every candidate's verdict. The next step would then be
  a redesigned experiment, not an unchanged repeat.
- **Cell class:** WIN if the upper bound < 0.99; HARM if the lower bound > 1.01; else NEUTRAL.
- **Verdict per candidate** over 4 to 10 threads:
  - `TRANSFERS`: WIN at every count and median peak RSS at most 1.05× `mibz2` at 8, 9 and 10
    threads. Otherwise `TRANSFERS-VETOED`, naming the veto.
  - `L3-CROSSOVER`: WIN from 4 threads up to some count, and not WIN from the next count on.
    The crossover is the first non-WIN count.
  - `STOP`: no WIN cell. `MIXED` otherwise.
- The two candidates are compared descriptively from the same rows, together with #2501's
  untuned-plan result once that returns.

**Evidence-informed variant (registered now, chosen by this rule; within the 3600 s ceiling):**
- if a candidate shows `L3-CROSSOVER` (at any count): the same arms at the last WIN count and
  the first non-WIN count, with 48 rounds, to confirm the crossover rather than a noisy edge;
- if a candidate `TRANSFERS` (vetoed or not): the best candidate and the A/A pair at 8 and 10
  threads with 48 rounds. This tightens the interval at the default's ceiling, which is where a
  port would be decided;
- if both `STOP` or `MIXED`: no variant; record the scoped obstruction for the default decoder.

Diagnostic only: no production change, port or adoption follows. A port would need its own C6
transfer-confirmation registration.

## Record (append-only)

- 2026-12-04: a first registration (#2505 at 34070cb5, then 794ed30f) compiled the probe as
  `cte-*` arms under untuned `Plan::Workers(T)`. Independent review found the first grid
  unverifiable (two corpora; `verify_grid` admits one hash); it was revised to Wikidata only.
  #2501 then merged the same untuned-plan question first. To avoid duplicate i9 spend, this
  investigation was re-scoped before any data to the default decoder's own operating points
  above. It reuses #2501's vendored modules and removes its own `cte-*` arms and plan. The
  earlier VM checks stay in `data/` as history: `parity_vm.tsv` and `route_vm.tsv` for the
  `cte-*` arms, and `vm_dry_batch0_score.tsv` for the first two-corpus grid at the 2% bound.
- 2026-12-04: a second independent review of the re-scoped plan (at 5d831ca5) confirmed the A/A
  is an exact identity at every cell and the candidates are swapped in on the i9. It found three
  rule defects, fixed here before any data:
  - a 95% A/A in each of five cells would void about a quarter of perfect runs;
  - 10 and 20 threads build the same decoder;
  - nothing in the bundle showed the swap and trim happened.
  The fixes are the 99% A/A, threads 4 to 10, and the operating-point check.
- 2026-12-04: registered and frozen as above. Not yet run on the i9.
- 2026-12-04: **run and read back.** Attempt `bench-cycle-tape-default-i9/20261204T204443Z-83e58c6fcaaf`
  at `83e58c6f` (#2505; dispatch condition held) ran 20:44:43-20:57:14Z, four batches with no
  overrun. Effort was 303 s of the 900 s budget (99.3 + 43.4 + 139.4 + 60.7 s, settle included).
  The investigation has spent 303 s of 3600 s.
  - Final evidence is at commit `5c8f8212`: bundle sha256 `6aa591b0…`, matching its sidecar
    and receipt.
  - `cooperative.py --verify-bundle` accepts the grid: 672 cells, one output hash
    `a8830caee5c511a6`, and the registration digest `b98aa046…` equals the frozen plan's.
  - Operating point: batch 0 recorded 10 cores, all 20 CPUs, an unlimited quota, powersave
    with EPP balance_performance, turbo on and no throttling. The check passes.
  - Raw samples: `data/i9_samples_20261204T204443Z-83e58c6fcaaf.tsv`.
  - Frozen scoring: `data/i9_score_20261204T204443Z-83e58c6fcaaf.tsv`.

  **Frozen verdicts.** Every A/A cell is valid: `cells-default-open/mibz2` stays within
  0.971-1.023 and every 99% interval contains 1. Ratios are arm/`mibz2` wall, geometric mean
  with 95% interval, 24 paired rounds:

  | threads | E1_W0 (chunk8) | class | E2v2_W1 (tape) | class | E2v2 RSS ratio |
  |---|---|---|---|---|---|
  | 4 | 0.990 [0.931, 1.052] | NEUTRAL | 0.904 [0.883, 0.926] | WIN | 1.049 |
  | 5 | 0.977 [0.944, 1.013] | NEUTRAL | 0.969 [0.903, 1.039] | NEUTRAL | 1.057 |
  | 6 | 0.940 [0.912, 0.968] | WIN | 0.919 [0.879, 0.960] | WIN | 1.056 |
  | 7 | 0.952 [0.925, 0.979] | WIN | 0.926 [0.897, 0.956] | WIN | 1.054 |
  | 8 | 0.961 [0.928, 0.995] | NEUTRAL | 0.964 [0.937, 0.992] | NEUTRAL | 1.071 |
  | 9 | 0.950 [0.922, 0.979] | WIN | 0.974 [0.946, 1.004] | NEUTRAL | 1.079 |
  | 10 | 0.940 [0.909, 0.972] | WIN | 0.939 [0.904, 0.976] | WIN | 1.063 |

  `cells-default-chunk8-split16` (E1_W0) is **MIXED**. `cells-default-cycletape-packed16`
  (E2v2_W1) is **MIXED**, with peak RSS above 1.05 at 8, 9 and 10. Neither `TRANSFERS`, and
  neither shows the registered prefix-shaped `L3-CROSSOVER`. **By the frozen variant rule, no
  variant is run.** No cell is HARM, and every candidate geometric mean is below 1.

  **Descriptive reading.** This is not a verdict. It compares against the A/A twin
  `cells-default-open`, which is the same decoder rebuilt by the swap route, so the route's
  own 0-3% offset cancels.
  - **E1_W0** is a steady zero-memory gain: 0.963 [0.949, 0.978] pooled over 168 rounds. Per
    count it runs 0.943-0.980, and its peak RSS is 0.97-1.00×. Seven of seven geometric
    means are below 1, but the frozen bar of an upper bound under 0.99 in every cell is not
    met at 24 rounds.
  - **E2v2_W1** wins clearly at 4 to 7 workers: 0.884, 0.954, 0.922 and 0.939 against the
    twin. The intervals at 4, 6 and 7 exclude 1.
  - At 8 to 10 workers E2v2_W1's gain falls to 0.98, 0.98 and 0.97, and every interval
    reaches 1. There the 8 tapes add 6-8% peak RSS (+3.4 to +4.1 MiB).
  - That fade is the shape the question anticipated: the tape pays while few tapes share the
    L3, and stops paying clearly near the default's 8-worker ceiling.
  - Throughput at 10 threads asked (8 trimmed workers, Wikidata x1, ~210 MB decoded): the
    default reaches 4.03 GB/s, the twin 4.30, E1_W0 4.44 and E2v2_W1 4.37.

  **Disposition.** At the default decoder's own i9 operating points, the zero-heap decoupled
  emitter (E1_W0) is the better production candidate. It gives a ~3.7% wall gain at every
  count at no memory cost. The cycle tape's larger 1-7 worker gain does not survive to the
  default's 8-worker ceiling at significance, and it costs 5-8% RSS.
  - **Next eligible action:** a C6 transfer-confirmation registration of E1_W0 as the default's
    lazy Open kernel. It is not part of this diagnostic and is outside its scope, so the
    claim's owner or production review must take it up. That registration would include a
    workload-guard plan per corpus.
  - The untuned-plan result is #2501's; read the two together.

