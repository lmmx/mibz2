# decoder-composition--cycle-tape-i9-l3-crossover

**Question (frozen 2026-12-04, before any physical data).** #2489 found, on a 2-vCPU VM, that
the V2 cycle-tape emitter (`E2v2`) inside the exact shipped `OpenCells` contract cuts
full-decoder CPU on Wikidata by 5-8% at one and two workers. It does so by removing
`assemble_slabs`' rewrite of the 900 KiB output (L2 read misses -23%), at the price of a
reusable ~503 KiB `u16` tape per worker (+227k L3 write misses in Callgrind). The zero-extra-RSS
decoupled emitter (`E1_W0`) won only 2% on the VM. The VM could not ask the hardware question:

1. On the i9-10900K (10 cores, 20 MiB shared L3, 256 KiB private L2), does `E2v2` keep a paired
   **elapsed-wall** win over the shipped `OpenCells` kernel at 1, 4, 8 and 10 workers, at equal
   thread budgets, inside the shipped worker pipeline? (Scope: the base is `OpenCells` forced at
   every worker count under untuned `Plan::Workers(T)`. Production uses `Cells` below 8 workers
   and trims 10 unpinned threads to 8 workers, so a win here is a win over `OpenCells`, not over
   the default decoder at that count.)
2. If the win fades as workers are added (8-10 workers multiply the tape to 4-5 MiB of the
   shared L3), at which worker count does it cross over, and does `E1_W0` hold up there?
3. What does each emitter cost in peak RSS on the real decoder process?

This is distinct from the other 4 December physical transfers: it is neither #2488's forward
Slot4 rescue nor #2499's U9/U10 stack, and the emitters here run under the shipped admission,
scheduling and fallback, not a standalone pipeline.

## Contract

- **Arms** (`examples/ab.rs`, `cte-*`, built with the research `moonshot` feature, which only
  changes visibility). Every arm is `BzReader::parallel_workers_with::<I>(file, T,
  4·T slots, Kernels::detect())`: the shipped reader, scan, admission (`Segmented`), fallback
  and output path, with `T` workers. They differ only in the inverse-BWT kernel `I`, which is
  #2489's code at `research/composition-probes/packed-word-emitter-interaction/src`, compiled
  unchanged into the harness:
  - `cte-s0`: shipped `mibz2::bwt::OpenCells` (the base);
  - `cte-s0b`: the same `OpenCells` under a second name (A/A validity control);
  - `cte-e1w0`: `FactorCells<EMIT_CHUNK8, MODE_SPLIT16>`, decoupled K=8 chase, zero extra RSS;
  - `cte-e2v2w0`: `FactorCells<EMIT_TAPE8_V2, MODE_SPLIT16>`, cycle tape, unchanged words;
  - `cte-e2v2w1`: `FactorCells<EMIT_TAPE8_V2, MODE_PACKED16>`, the VM's primary winner;
  - `cte-e2v2w2`: `FactorCells<EMIT_TAPE8_V2, MODE_PACKED16_CL>`, plus 32-byte-chunk LONG words.
  - (`cte-e2v2w3`, PackedWord32, is built but not registered: its question is native AVX2
    codegen, which this build does not test.)
- **Threads:** 1, 4, 8, 10; unpinned, 100 ms pre-spin, `--settle 0`; the same `T` for every
  arm in a cell (equal total-thread budget).
- **Corpus:** `corpora/wikidata.bz2` only (the pinned bench corpus, sha256 `82f65ace…`, 431
  blocks, 233 Open-admitted). `verify_grid` admits one output hash per grid, so a second corpus
  needs its own plan. No text guard is registered: text has 0 Open-admitted blocks (VM route
  counters, 0 / 8), so every arm runs the identical fallback kernel on it and a guard could only
  measure the probe's per-block counters. Wikidata's own 198 fallback blocks are in the grid.
- **Correctness:** every timed run hashes its full output; `verify_grid` refuses the grid unless
  one output hash holds across every arm, thread count and round. Pre-registration, on the VM:
  48/48 full-output SHA-256 checks (8 arms × 1/2/4 threads × Wikidata and an `ab gen` text) agree
  with each other and with `bzip2 -dc | sha256sum` (`3f075e30…` for Wikidata;
  `data/parity_vm.tsv`, columns: file, arm, threads, bytes, sha256, error, wall, rss), and the
  route counters at 4 workers reproduce #2489's exact split, 233 Open / 198 fallback on
  Wikidata, for each of the four registered `FactorCells` arms (`data/route_vm.tsv`; `cte-e2v2w3`
  is unregistered and was not counted). The probe's malformed-input `ErrorKind` parity is
  #2489's (13/13).
- **Grid and budget** (`bench/cooperative/bench-cycle-tape-l3.json`, schema 2,
  `comparative-development`): 4 batches × 6 global rounds (24 paired rounds: two full cycles of
  the 6-arm rotate-and-reverse order, so positions balance), one discarded warmup round per
  batch, 60 s settle before each batch; `batch_seconds` 300, `budget_seconds` 900; investigation
  ceiling 3600 s. A VM dry run of the earlier two-corpus batch 0 (192 cells, 4 rounds) took
  100 s; this batch is 168 Wikidata cells.
- **Regime:** `measure.regime.equal` as the coop-policy plans (affinity, cores, quota, driver,
  governor, EPP, turbo); host, kernel, executables and corpora always equal.
- **Dispatch condition:** `roles.candidate` = `948f3983` (master at registration). Dispatch only
  where `git diff --quiet 948f3983 <pin> -- src Cargo.toml Cargo.lock
  research/composition-probes/packed-word-emitter-interaction/src` holds.

## Decision rule (frozen)

Scored by `score.py` (tests: `test_score.py`) only after `verify_grid` accepts the complete grid.
Per (corpus, threads) cell and arm: the geometric mean of the 24 paired wall ratios
arm/`cte-s0` with its two-sided 95% t-interval; median CPU-seconds and peak-RSS (`rss_kb`)
ratios.

- **A/A validity:** a cell is valid iff `cte-s0b/cte-s0`'s interval contains 1 and its mean is
  within ±3.0% (the bound the earlier i9 transfer screens used). An invalid primary cell voids every candidate's verdict (no repeat of an
  unchanged grid; the next step would be a redesigned experiment).
- **Cell class:** WIN if the upper bound < 0.99; HARM if the lower bound > 1.01; else NEUTRAL.
- **Verdict per candidate**, on the four Wikidata cells:
  - `TRANSFERS`: WIN at 1, 4, 8 and 10 workers and median peak RSS at most
    1.05× `cte-s0` at 8 and 10 workers (else `TRANSFERS-VETOED`, naming the veto);
  - `L3-CROSSOVER`: WIN from 1 worker up to some count, not WIN from the next count on; the
    crossover is the first non-WIN count;
  - `STOP`: no WIN cell; `MIXED` otherwise.
- `E2v2` against `E1_W0` at each count is read descriptively from the same rows.

**Evidence-informed variant (registered now, chosen by this rule; within the 3600 s ceiling):**
- if any `E2v2` arm shows `L3-CROSSOVER` at 8 or 10: the same arms at 5, 6, 7, 8, 9 and 10
  workers on Wikidata only, to locate the crossover to one worker;
- if any `E2v2` arm `TRANSFERS` (vetoed or not): the best such arm (lowest 10-worker mean),
  `cte-e1w0` and the A/A pair at 12, 16 and 20 threads, where SMT siblings share each L2;
- if no `E2v2` arm qualifies above but one shows `L3-CROSSOVER` at 4 (WIN at 1 worker only):
  the same arms at 1, 2, 3 and 4 workers, to locate where the tape stops paying;
- if every candidate `STOP`s or `MIXED`: no variant; record the scoped obstruction.
(The scorer's guard handling applies only to a plan that registers a `text` corpus; none does.
There, a guard cell with invalid A/A is reported as "guard unreadable" and vetoes `TRANSFERS`.)

Diagnostic only: no production change, port or adoption follows from either experiment.
A production port would need its own C6 transfer-confirmation registration.

## Record (append-only)

- 2026-12-04: first registration (two corpora, 16 rounds, ±2% A/A) at 34070cb5. Before any
  data, independent review found its grid unverifiable (two corpora, one-hash `verify_grid`);
  revised to Wikidata only, 24 rounds, ±3% A/A, the scope note and the 1-4 worker variant
  branch. `data/vm_dry_batch0_score.tsv` was scored at the 2% bound on that earlier grid.
- 2026-12-04: registered and frozen as above; VM parity, route and dry-batch checks in `data/`. Not yet
  run on the i9.
