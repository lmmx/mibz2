# model-calibration: the scoring rule, frozen before any re-scoring

*Claim `model-calibration` (owner direction, 18 December 2026, prototype batch 2). Research only:
no decoder change, no `src/` edit. This file is committed, with the projector options and the
calibrations below, before any scored cell is projected. Nothing here is edited afterwards; a
later change of method is a new, labelled post-hoc section in README.md.*

## What is scored, and what may set a parameter

**Scored cells** (measured values, never inputs):

| id | quantity | measured (default build) | source |
|---|---|--:|---|
| W1 | Open's settled walk, 1 worker, mean over 233 Open blocks, min of 25 | 358.1 µs | research/distillate/results/i9-score.txt, m3 |
| W10 | the same, 10 workers in the real pool | 404.2 µs | same |
| R | W10 / W1 | 1.129 | same |
| S10 | v0.5.1 CPU ratio, 10 threads (10 lazy workers) | 1.104 [1.088, 1.120] | research/distillate/results/step5-comparison.tsv |
| S20 | v0.5.1 CPU ratio, 20 threads | 1.289 [1.219, 1.362] | same |
| T8, T10, T20 | v0.5.10 CPU ratios, 8, 10, 20 threads | 0.951, 0.906, 0.939 | same (secondary) |

**Parameters come only from** measurement 1 (`m1`), measurement 2 (`m2`) and the probe of the i9
run (`run-20261218T105848Z`, origin/evidence, SHA-256 `b0d5f0f3…`), from the VM timings already
in the evidence (#3674), and from instruction counts of the real code (Cachegrind). None is set
from a scored cell. The `default` build's parameters are primary; `jcc32`'s are the alignment
check.

## The three corrections (projector options; without them the projectors behave as before)

1. **Settlement and CRC as a computed stage** (`--computed settle=IPB:IPC`). The walk's `settle`
   stage leaves the memory replay and costs `bytes × IPB / IPC` cycles in sequence with the rest,
   `bytes` being the distinct 64-byte lines the stage touches (about the block's output: a pass that
   rereads or expands in place is priced once a byte).
   - IPB, instructions a settled byte: Cachegrind on the real worker route
     (`StreamDecoder::workers(1, 4, OpenCells)`, the walk's pin `9a5bb2f5`, block 85, 899,988
     bytes): `clmul_update_clean_rle1_avx2` 683,857 + `clmul_update` 46,675 + `find_runs_avx2`
     38,462 + `crc::update` 12,134 + `PageSettlement::settle` 11,181 = 792,309 → **0.8803**.
   - IPC: #3674's VM timing, 68.5 µs a full block at step 4's VM clock (3.5 GHz) over 900,000
     bytes = 0.2664 cycles a byte → 0.8803 / 0.2664 = **3.305**.
   - Composition (walk): `max(t_mem_rest, t_ins_rest) + t_settle`, `t_ins_rest` = (4.857 a
     record × records − IPB × settled bytes) at four a cycle and 4.9 GHz (step 4's and the frozen
     walk prediction's instruction model, otherwise unchanged).
   - Composition (step 5's whole-decode kernels, Lackey logs with no stage split): `max(t_mem,
     t_ins − t_settle_ins) + t_settle`, settled bytes 900,000 a block (all ten blocks are full).
2. **L3 latency against the requests in flight** (`--l3-queue L0:S`, `--queue-ipc`). A closed
   network of one delay (`L0`) and one queueing server (`S` a request), solved by exact
   mean-value analysis, fitted to m2's probe medians with the requests in flight counted by
   Little's law ([fit_queue.py](fit_queue.py); `default`: L0 10.89 ns, S 0.309 ns). Its ratio to
   one chain alone multiplies the machine's L3 latency (65 cycles), as the old rule's ratio did.
   Each core's requests in flight are `K × n3 × L / T`: `n3` its records served by L3 or DRAM,
   `T` its replayed time or its instructions at `--queue-ipc`, whichever is larger; iterated to
   a fixed point over all cores at once. `K` (`--queue-scale`) puts a decoder's demand in the
   unit the owner named, perf's `llc_ref`: m1's L3 references a decode at one worker over the
   projector's `n3` for the same blocks alone ([results/queue-scale.tsv](results/queue-scale.tsv):
   **2.722** `default`, 2.709 `jcc32`; v0.5.9 and v0.5.10 agree within 1%). The loaders' and the
   probe's demand is counted as their L2-missing chains (a random chase gives the L2 streamer
   nothing to fetch); their own `llc_ref` was not measured. K = 1 (demand misses only) is the
   alternative axis named below. `--queue-ipc`: whole decodes **1.87** (m1, `default`,
   one worker: 1.90 at v0.5.10 and 1.84 at v0.5.9, mean); the walk 4 (its own instruction
   model). Exposure is the replay's: twelve fill buffers, in-order retirement, nothing fitted.
3. **The exposed share of a spilled line** (`--dram-exposed F`): a DRAM-served access costs
   `L3 + F × (DRAM − L3)`. F is fitted on m1 alone, before scoring, by this procedure: for v0.5.9
   and v0.5.10 at n = 1, 6, 7 workers (step 5's blocks, `--passes 2 --only front`, corrections 1
   and 2 on), the model's difference in differences of per-worker cycles,
   `[T059(n) − T059(1)] − [T0510(n) − T0510(1)]`, is computed at F = 0 and F = 1 (it is linear
   in F to within the replay's rounding; checked at F = 0.5), and F minimises the squared error
   against m1's measured difference in differences of cycles a decode at n = 6 and 7 (`default`:
   0.185 M and 0.365 M cycles), clamped to [0, 1]. The measured cell is cycles, so the turbo
   clock's fall with load (5.26 → 4.89 GHz) cancels within each tag and the alone difference
   between tags cancels across them. `--prefetch stream` at F = 1 is reported beside it, as the
   validation the projectors' README asked for; it is not the primary price.

## The decision, frozen here

Primary projection: all three corrections, `default` parameters, step 5's composition
(`max`) and release model otherwise unchanged (`step5.py`'s anchoring, plans and bounds).

- **Fixed** (the walk's over-price removed): W10's projected mean within 8.5% of 404.2 µs,
  i.e. in [372.5, 438.6] µs. Supporting, reported, not deciding: W1 within 8.5% of 358.1 µs and
  R within 8.5% of 1.129 (#3672's finding that ten workers cost about 1.13 times one).
- **Right sign**: S10's and S20's projected CPU ratios both above 1.000.
- **Verdict: CALIBRATED** if fixed and right sign both hold under the primary projection.
  Otherwise **NOT CALIBRATED**, and the same rule is applied to the other admissible L3 axes
  (the queue with K = 1; the curve read at busy cores; the curve read at rate-matched busy cores
  `1 + (k − 1) × 293 / 530`), each with corrections 1 and 3, and the result records whether any
  axis holds both, with the arithmetic of why not. An axis that holds both is reported as such,
  not adopted: the primary was fixed here first.
- A correction that only fits by using a scored cell is reported as a failure of that
  correction. No parameter is revisited after the score.

Reported, deciding nothing: each correction alone and in pairs (ablation); `jcc32` parameters;
step 5's `sum` composition; T8/T10/T20 against their intervals and as gain over measured gain;
`--prefetch stream`; and the corrected figures of the 18 December screens that these
corrections move.
