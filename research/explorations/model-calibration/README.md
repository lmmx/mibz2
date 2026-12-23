# model-calibration: settlement, a loaded L3 and a spilled line's price, scored

*Claim `model-calibration` (owner direction, 18 December 2026, prototype batch 2). Research only:
no decoder change, no `src/` edit, no prototype branch. Rule frozen in [RULE.md](RULE.md) at
`6924b78c`, the last calibration (F) at `730f3ed0` (rebased onto master as `f64c1ae2` and
`5b741d56`, trees unchanged), both pushed before any scored cell was
projected.*

**Verdict: NOT CALIBRATED.** Under the frozen primary projection the ten-worker walk is
over-priced by 61% and 0.5.1's CPU ratio has the right sign (1.088 and 1.049 against measured
1.104 and 1.289). No admissible L3 axis holds both. Two of the three corrections stand on their
own: **settlement as a computed stage fixes the walk's level** at one and ten workers, and **the
spill price calibrated on measurement 1 is about an eighth of the old one** (F = 0.131). The L3
correction fails, and the arithmetic says why: at ten workers the walk and the lazy kernel put
about the same number of requests in flight, yet the walk must be charged at most 23% of the
loaded latency and the lazy kernel at least 52–72%. A latency curve on any axis, read through
the same replay, cannot do both. What differs is how much of the latency each kernel waits on.

## What was built

Three options in [research/projectors](../../projectors/README.md#calibrations-claim-model-calibration),
each off by default; every earlier figure reproduces unchanged (block 85, byte-identical
output apart from the header's new field). Five unit tests.

| correction | option | parameters, and where they come from |
|---|---|---|
| 1. settlement and CRC as a stage | `--computed settle=0.8803:3.305` | 0.8803 instructions a byte: Cachegrind on the real worker route at `9a5bb2f5`, block 85 (`clmul_update_clean_rle1_avx2` and the rest, 792,309 Ir over 899,988 bytes). IPC 3.305: #3674's 68.5 µs a full block at the VM's 3.5 GHz. 48.9 µs a full block at 4.9 GHz. |
| 2. L3 latency against requests in flight | `--l3-queue 10.89:0.309 --queue-scale 2.722` | A closed network of one delay and one queueing server, exact mean-value analysis, fitted to m2's probe ([results/queue-fit-default.tsv](results/queue-fit-default.tsv); rms error 5.7%; capacity 3.24 requests a ns). Requests in flight by Little's law, iterated to a fixed point across cores. K = 2.722 perf `llc_ref` per projected L3 record (m1, [results/queue-scale.tsv](results/queue-scale.tsv); v0.5.9 2.708, v0.5.10 2.736). |
| 3. the waiting share of a spilled line | `--dram-exposed 0.1307` | Fitted on m1 alone: the model's difference in differences of cycles (v0.5.9 against v0.5.10, 6 and 7 workers against 1) against m1's 0.185 M and 0.365 M ([results/spill-fit.tsv](results/spill-fit.tsv)). At F = 1 the model charges 1.78 M and 1.98 M. |

`--prefetch stream`, which the projectors' README said moves the price the right way but was not
validated, charges 0.87 M and 1.00 M cycles there: half of F = 1, still 3–5 times m1. It is
not a calibration of the spill price.

## The score ([results/score.tsv](results/score.tsv))

Measured (default build, minimum of 25, 233 Open blocks): W1 358.1 µs, W10 404.2 µs, R 1.129;
S10 1.104, S20 1.289. Fixed means W10 within 8.5%, [372.5, 438.6] µs; right sign means S10 and
S20 above 1.

| variant | W1 | W10 | R | S10 | S20 | T8 | T10 | T20 | fixed | sign |
|---|--:|--:|--:|--:|--:|--:|--:|--:|:-:|:-:|
| frozen (step 5, walk prediction) | 326.4 (0.91) | 350.4 (0.87) | 1.074 | 0.971 | 0.938 | 0.878 | 0.829 | 0.829 | no | no |
| settlement only | 371.2 (1.04) | 395.1 (0.98) | 1.064 | 0.971 | 0.938 | 0.860 | 0.829 | 0.829 | **yes** | no |
| spill only | 326.4 | 328.9 | 1.008 | 0.902 | 0.872 | 1.017 | 1.016 | 1.016 | no | no |
| queue only (K = 2.72) | 327.6 | 652.7 | 1.992 | 0.979 | 0.945 | 0.875 | 0.829 | 0.828 | no | no |
| settlement + spill | 371.2 | 373.6 (0.92) | 1.007 | 0.902 | 0.872 | 1.017 | 1.016 | 1.016 | **yes** | no |
| queue + spill | 327.6 | 653.5 | 1.995 | 1.077 | 1.038 | 1.017 | 1.016 | 1.016 | no | **yes** |
| **all three (primary)** | 372.2 (1.04) | **651.9 (1.61)** | 1.752 | **1.088** | **1.049** | 1.017 | 1.016 | 1.016 | **no** | **yes** |
| all three, `jcc32` parameters | 372.1 | 635.7 (1.57) | 1.708 | 0.933 | 0.901 | 1.017 | 1.016 | 1.016 | no | no |
| axis: queue with K = 1 | 371.4 | 381.9 (0.94) | 1.028 | 0.902 | 0.872 | 1.017 | 1.016 | 1.016 | **yes** | no |
| axis: curve at busy cores | 371.2 | 644.7 (1.60) | 1.737 | 1.033 | 0.996 | 1.017 | 1.011 | 1.011 | no | no |
| axis: curve at rate-matched cores | 371.2 | 411.1 (1.02) | 1.108 | 0.912 | 0.881 | 1.017 | 1.016 | 1.016 | **yes** | no |
| queue + `--prefetch stream` (F = 1) | 348.2 | 496.1 (1.23) | 1.425 | 0.941 | 0.909 | 1.001 | 0.967 | 0.967 | no | no |

The last four axis rows carry corrections 1 and 3. Fresh traces reproduce the frozen figures:
step 5's prices to 0.1 µs (S10 0.9712 against 0.9711) and the walk's means within 0.4%.

## Why both cannot hold

**The walk and the lazy kernel load the L3 alike and pay differently.** Under the primary,
each ten-walk group has 73–95 requests in flight (L3 latency × 2.0–2.6, [results/walk-all.tsv](results/walk-all.tsv));
ten lazy workers have 88 (× 2.40), and eight have 32 (× 1.08)
([results/step5-all.tsv](results/step5-all.tsv)). So in the model both kernels meet the same
loaded L3 at ten workers. Measured, they did not respond alike:

- **The walk** at ten workers costs 1.129 times one. Without the queue (settlement + spill) the
  projection is 373.6 µs; with it, 651.9, a charge of 278.3 µs. To stay inside the band
  (≤ 438.6 µs) the walk may be charged at most 65.0 µs of it: **at most 23%**.
- **0.5.1** needs the lazy kernel at ten workers to cost more than at eight. In the release
  model, CPU ratio = 0.9023 + 0.001194 × ΔW at 10 threads and 0.8718 + 0.001139 × ΔW at 20
  (ΔW in ms over 233 blocks, read off the two runs). Above 1 needs ΔW > 81.8 ms and > 112.6 ms:
  **351 and 483 µs a block**. Without the queue the kernel's price rises 3.1 µs from eight to
  ten workers; with it, 670.5. The lazy kernel must be charged **at least 52% (10 threads)
  and 72% (20 threads)** of the queue's latency.

The replay charges each kernel the latency its dependence graph and twelve fill buffers expose.
For the lazy kernel that seems about right; for the walk it charges four to eight times what the
i9 shows. #3672 measured the same from the other side: read linearly, about a tenth of the
walk's solo time is exposed to a slower L3. **The missing term is exposure, not the axis:** a
correction that prices how much of a loaded latency a kernel waits on, from the memory-level
parallelism the hardware achieves rather than the replay's.

**The unit of demand is also unresolved, and the arithmetic shows it.** With K = 2.72 the walk's
own references, if it made them in its measured 404 µs, would be about 3.6 G a second for ten
walks (2.72 × about 54,000 records a walk), more than the 3.24 G the probe-fitted server can serve. Either the walk makes fewer
hardware references per projected L3 record than a whole decode (K is a whole-decode figure),
or the probe's loaders made more references than their L2-missing loads (an adjacent-line
prefetch would double them), which would double the fitted capacity in `llc_ref` units. The
loaders' `llc_ref` was not counted. With K = 1 the walk is fixed and the lazy kernel loses its
knee (14 requests in flight, × 1.01).

**The right sign under the primary sits on a knee.** Ten lazy workers offer 2.77 G references a
second (K × n3 over their instruction time, which bounds them), 86% of the fitted capacity. Near
saturation the fixed point is steep: the `jcc32` fit (capacity 3.31 G, 2% more) moves it from 88
to 51 requests in flight and the sign is lost (0.933). The time the queue reads for a
compute-bound worker is also open-loop: a worker's request rate does not fall as its loads wait,
which a full window would force. The sign is therefore not evidence for the axis.

**0.5.10's kernel gains nothing once a spilled line is priced at m1's rate** (T8–T20 1.016–1.017
against measured 0.951, 0.906, 0.939). That is measurement 1's own finding: most of 0.5.10's
gain is not in the Open kernel.

## Corrected figures for the 18 December screens

Counts are unchanged: m1 confirmed the cache projector's spill counts (0.98–1.25 times). What
moves is the time they were priced at.

| figure (source) | as screened | corrected | what moves it |
|---|---|---|---|
| walk level, 1 / 10 workers (cache-distillate m3) | 325.8 / 351.6 µs (0.91, 0.87 of measured) | 371.2 / 395.1 µs (1.04, 0.98) | settlement computed |
| walk at 10 workers, curve at busy cores (cache-distillate post hoc) | 621 µs | 382–411 µs (queue K = 1; rate-matched); 652 µs (queue K = 2.72) | axis; exposure unresolved |
| Neon A6, 10 workers, provisional at 90–120 cycles L3 (−20.3 to −21.8%, −103.7 µs a block) | provisional on a loaded L3 | the 65-cycle figure (−18.3%, −57 µs) is the defensible one: ten walks measure 1.13 times one, and only the K = 2.72 queue, which fails the walk, puts the L3 at 2× or more. With settlement in the walk, −57 µs is −15.8% of 360 µs | settlement; queue |
| Neon B4, 3 emitters at 133.6 µs a block (22.5 blocks a ms) | spell, long, settle memory only | 182.5 µs a block (16.4 blocks a ms) | settlement's 48.9 µs a full block |
| Neon B6, `out` rotation 4 → 1 at 10 workers: walk −8.1% (338.9 → 311.3 µs) | priced at F = 1 | −0.4% (294.6 → 293.4 µs); with settlement and the queue (K = 1), −0.3%. The 13.1× fewer DRAM fills stand | spill price |
| Neon round 2, whole worker at 10 workers: `t_mem` 911.5 µs, "L3-spill memory-bound" (R2-A2 "neutral at 10W until spill relieved") | t_mem > t_issue (590.8) | 423.1 µs (F, queue K = 1): compute-bound, so R2-A2's −12% would apply at ten workers too. With K = 2.72, 1,365 µs. This trace reproduces the old figure as 866.7 µs | spill price; queue |
| #3661 c1, 10 workers: 47.2k → 12.5k DRAM lines a block | 3.36 → 0.89 B a byte | count stands. Priced at m1's measured 6.8–9.1 cycles a spilled line, the 34.7k lines are 48–64 µs a block (3–4% of a decode), not a full DRAM wait. The faults (16% of CPU) are untouched | spill price |
| #3661 b6, 10 workers: 12.5k → 1.1k DRAM lines a block | keep if LLC misses halve | count stands; 11.4k lines at 6.8–9.1 cycles are 16–21 µs a block (1.0–1.4%), under the 8.5% floor by time. Its test (LLC misses halve, CPU not up) is a count test and is unaffected | spill price |
| 0.5.10's kernel, 6 / 7 Open workers | saves 276 / 423 µs a block (step 5) | saves nothing (T ratios 1.016–1.017) | spill price |

Settlement priced per byte applies to every whole-decode figure as 48.9 µs a full block in
sequence; under `max(t_mem, t_ins)` at four instructions a cycle it was hidden.

## Limits

- The walk and whole-decode traces are recorded copies or Lackey traces of the same pins as
  cache-distillate (`9a5bb2f5`, v0.5.0, v0.5.1, v0.5.9, v0.5.10); the corpus was rebuilt from its
  windows (SHA-256 `82f65ace…`), with `bzip2` standing in for `lbzip2` in the window builder's
  second check; the corpus's own SHA-256 is checked.
- Settlement's IPC is a VM figure at the VM's assumed 3.5 GHz carried in cycles to the i9.
  It lands both walk cells within 4%, but the i9 has not timed settlement itself.
- F is fitted on four m1 cells of two Open kernels at 6 and 7 workers; its residual is 39% at six
  and 18% at seven workers. It is a price for spill that the prefetchers mostly hide, and is not
  validated for fresh-destination traffic at ten workers (c1).
- The queue fit's worst point is ten busy cores (probe 24.6 ns, fit 22.0). Its unit of demand
  (the loaders' `llc_ref`) was not measured.
- Step 5's composition (`max`, four instructions a cycle) is kept as the rule froze it; measured
  IPC is 1.8–2.0, so whole-decode levels remain half the measured time.

## Next input

One short i9 counter run would settle the unit and the exposure question together: perf
`LONGEST_LAT_CACHE.REFERENCE` on m2's loaders at k = 2–10 (the probe's demand in the decoders'
unit), and `llc_ref`, cycles and `CYCLE_ACTIVITY.STALLS_L3_MISS` / `STALLS_L2_MISS` for the walk
at 1 and 10 workers and the lazy kernel at 8 and 10 (exposure measured directly, against the
replay's). With those, the queue's K is a measurement for each kernel and its exposure a ratio
of stall cycles. It is not queued here: the verdict above does not depend on it.

## Reproduce

```sh
# corpus: python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
# walk dumps and one-block files: research/distillate/README.md (step 1; `distill_dump ... all` and `extract N`)
# whole-decode traces: research/distillate/recorder/kernel_trace.sh for 050/051 (LazyCells), 059/0510 (OpenCells), blocks 81-99
(cd research/projectors && cargo build --release) && (cd research/distillate && cargo build --release)
python3 -I fit_queue.py RUN_DIR default          # results/queue-fit-default.tsv
python3 -I rescore.py scale KLOGS results/queue-scale.tsv
python3 -I rescore.py spill KLOGS results/spill-fit.tsv
python3 -I rescore.py walk DUMPS 9a5bb2f5 VARIANT results/walk-VARIANT.tsv
python3 -I rescore.py step5 KLOGS VARIANT results/step5-VARIANT.tsv
python3 -I score.py RUN_DIR results frozen settle ... > results/score.tsv
```

RUN_DIR is the i9 bundle `distillate-i9/run-20261218T105848Z.tar.gz` on origin/evidence
(SHA-256 `b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e`, checked).
