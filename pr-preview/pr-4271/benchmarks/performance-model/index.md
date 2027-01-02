# Performance model

Loading the build-generated performance model readout from [performance-model.json](<https://lmmx.github.io/mibz2/pr-preview/pr-4271/assets/performance-model.json>). Without JavaScript, every generated figure and its source lineage appears in the summary below.

## How this page is generated

This page is rendered from a single build-generated JSON file conforming to [`perf-model-readout/v1`](<https://lmmx.github.io/mibz2/pr-preview/pr-4271/assets/data/performance-model-schema.json>), produced by `docs/scripts/performance_model.py` from versioned repository artifacts with no network calls. The tables and charts are parsed from those artifacts. Scope descriptions, notes and snapshot summaries are written in the script, from the records they cite.

The format keeps four invariants explicit:

- **Scope isolation:** every evaluation, projection, hardware counter table and station breakdown references a declared `scope_id` naming machine, corpus, route, workers/threads, build, placement and exact commit/trace identity. Incomparable CPU-ratio, wall-ratio, trace-count and VM timing results are never averaged into one leaderboard.
- **Unit separation:** relative change accuracy reports MAE in percentage points (`pp`); absolute timing accuracy reports MAE and RMSE in time units (`µs` or `ms`); PMU slots stay in slot percentages (`pmu_slot_pct`); station accounting residuals stay labelled as accounting residuals.
- **Validation class and oracle separation:** every model revision tags `frozen_prediction`, `held_out_evaluation`, `retrospective_replay`, `post_hoc_variant`, `calibration_fit`, `oracle_characterisation` or `measured_reference`. Ideal-parts oracle contrasts remain counterfactual opportunity, never predicted implementation cost or measured speedup.
- **The latest measured release comes first:** after a release its work is counted, and what it invalidated is measured again on the i9 ([how](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/recalibration/README.md>)). The page opens on the newest release measured this way. A release that has only been counted is labelled *not measured*, and older figures are kept under *Earlier model records*. The 17 prices registered by hand before that have all lapsed. The `plan.py` cost planner now uses the release's measured stages, and refuses to price a changed decoder.
- **Frozen is not measured:** a prediction without a measured time beside it has no error, and the page says so.
- **Live invalidation without fabricated coverage:** price provenance checks the actual git diff and `Cargo.toml` build configuration against `HEAD`. Rebuilding the documentation site never marks invalidated prices current, and unmeasured terms stay listed in `missing_coverage` rather than appearing as zero.

## Generated evidence summary (no-JavaScript fallback)

Generated deterministically from pinned versioned artifacts against **v0.5.43** (`a635008e`, inputs digest `314e2a0cd0cd`). **Status:** 17 of 17 registered cost-map prices (v0.5.35) are invalidated on `HEAD` and 0 could not be checked; the v0.5.24 ideal-parts oracle receipt is `stale`.

### Latest measured release: v0.5.42

v0.5.43, the current release, is **not measured**.

Measured 2026-12-31 on an i9-10900K, Wikidata. The same sampling of v0.5.33 agreed with the counters read inside that release.

| Route | Time (ms) | GB/s | Processors busy | Largest stage |
| --- | ---: | ---: | ---: | --- |
| decode, 1 thread | 228.3 | 0.92 | 1.00 | Expanding byte runs (20%) |
| decode\_parallel, 10 threads | 104.0 | 8.07 | 9.64 | Spelling the output (34%) |
| BzReader::parallel, 10 threads | 137.9 | 6.08 | 6.21 | Move-to-front, zero runs and ranks (20%) |
| BzReader::parallel\_in\_memory, 10 threads | 104.2 | 8.05 | 9.47 | Move-to-front, zero runs and ranks (17%) |

Two files from another Wikidata dump were predicted before they were timed. The mean absolute error was **9.0%** and the worst 20.6%. Assuming the same speed for every file gives 39.7%. Signed bias was -9.0% (prediction minus observation). Same machine, day and release.

A second model replays how each route shares its blocks among threads, instead of dividing processor time. On three more files at 2 to 20 threads its bias was +0.3%, its mean absolute error **4.2%** and its worst 27.4%. At ten threads its mean error was 2.2%, where dividing processor time gave 13.0%. Verdict under the rule written before the run: PARTIAL.

Costs it does not price well:

- Starting and ending a call: Fitted to two files as 4 to 6 ms a call. What it is made of is unknown.
- A block the fast kernel refuses: Its extra processor time is 0.8 ms on one thread and 3.8 to 9.8 ms at ten, fitted to two files' 30 such blocks. They are rare: none in 9,849 full blocks sampled across a whole dump.
- Threads slowing each other down: Taken as a straight line from one thread to ten, which is wrong. The in-memory reader takes 16% to 22% more processor time on ten cores than on five. About 85% of that appears on five cores too when a separate decode runs on the others, and none when they only spin, so the cost is in the shared cache or memory. A test could not separate the two. Two decodes side by side move about five times the memory of two apart, and traffic costs little until memory is nearly full.
- The calling thread of the in-memory reader: Everything waits for it. At ten threads a caller that hashes every byte spends 86 of 109 ms hashing, and the model has no price for what a caller does with the bytes.
- Text from another source: Processor time carries over between files of one Wikidata dump, to within 1.6% on average at ten threads. A file from another dump missed by up to 8.8% in memory, and other text by far more.
- Memory shared between a slow block and its neighbours: Not in the model.
- Copying and fresh memory in decode\_parallel below ten threads: Not in the model.
- One requested worker: Runs an older kernel, whose price is borrowed from an earlier release's run. Predictions were 31% too slow on average.

No reviewed predictive account matches this checkout. Older measurements remain historical.

### A. Forecast accuracy (five matched historical i9 CPU-ratio cells)

Archived worked example from `step5-comparison.tsv` (not a claim about v0.5.43): Old R4 MAE is **30.854 pp**; the frozen distillate projector MAE is **14.876 pp** (51.8% lower). Neither correctly predicted the CPU-cost increase on 0.5.1 lazy workers. Frozen before scoring, not blind: the releases had already been measured, their ratios were known in outline when the projector's prediction was committed, and R4 is a replay of known outcomes.

| Cell | Workers | Measured (95% CI) | Old R4 | Projector | Direction (Projector) |
| --- | --- | ---: | ---: | ---: | --- |
| 0.5.10 · 8T | 6 Open | 0.9510 \[0.9464, 0.9556\] | 0.6185 | 0.8783 | match |
| 0.5.10 · 10T | 7 Open | 0.9064 \[0.8987, 0.9142\] | 0.5253 | 0.8293 | match |
| 0.5.10 · 20T | 7 Open | 0.9389 \[0.8970, 0.9828\] | 0.5240 | 0.8288 | match |
| 0.5.1 · 10T | 10 lazy | 1.1038 \[1.0881, 1.1197\] | 1.0068 | 0.9711 | wrong sign |
| 0.5.1 · 20T | 10 lazy | 1.2886 \[1.2190, 1.3622\] | 0.9714 | 0.9374 | wrong sign |

### B. Static computation projections (VM archive and block 85 combine)

- **VM settled walk (233 Open blocks, warm, 1T):** core issue floor 272.7 µs, memory replay 266.5 µs, dependent span 26.5 µs, full-overlap estimate 275.7 µs, no-overlap bound 539.1 µs; measured minimum 354.6 µs (MAE **78.9 µs**; phase-aware replay 1.30× → 1.028×). The phase-aware figure is post hoc: written after the walk was timed, with no fitted parameter; not part of the frozen prediction.
- **Archived block 85 combined projector, retrospective replay (Skylake dispatch 4 @ 3.5 GHz):** core 282.9 µs, memory replay 254.0 µs, miss penalty 99.1 µs (replay minus all-L1), overlap 282.9 µs, core plus miss penalty 381.9 µs (core (misses not hidden would add \>25%)). Separate observed VM block 85 walk: min 310.6 µs, p25 381.0 µs, median 405.3 µs. Post hoc: the observed walk timings (walktime-vm.tsv) predate this projection (docs/journal/2026-12-19-core-projector.md, Combining with memory).

### C. Hardware stage slots and station accounting (v0.5.33, i9, Wikidata ×4, 10T streaming)

- **Worker station accounting (8 workers):** average timed stages **107.89 ms** (73.0%) and `other_overhead` accounting residual **39.85 ms** (mean worker span 147.75 ms; scanner service 147.37 ms, binding station: Scanner). This residual is an accounting residual attributed to waiting on the scanner, not a directly measured memory stall.

Stage times are summed over all threads, so a stage can exceed the elapsed time.

| Stage | Summed time, median (ms) | Retiring % | Front-end % | Back-end % | Bad spec % | IPC |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Huffman | 145.5 | 46.3% | 4.7% | 36.0% | 13.0% | 1.92 |
| MTF / RLE2 | 123.1 | 77.7% | 3.2% | 7.2% | 12.0% | 2.81 |
| Pass 1 | 123.9 | 66.3% | 3.4% | 12.0% | 18.4% | 2.79 |
| Induction | 189.2 | 54.8% | 3.6% | 14.2% | 27.4% | 2.59 |
| Wiring | 48.2 | 36.9% | 5.4% | 18.3% | 39.3% | 1.55 |
| Walk / chase | 147.9 | 38.6% | 1.2% | 56.2% | 4.0% | 1.27 |
| Spell + settle | 232.6 | 52.2% | 4.0% | 18.0% | 25.8% | 2.19 |

### D. Held-out count calibration, oracle contrasts and source lineage

- **Count calibration (29 Dec, disjoint w00–05 → w06–11, 115 blocks):** Correct the work description (+341 missed long visits); keep published prices unchanged because held-out RMSE shifts are nanosecond-scale and flip sign across targets.
- **Ideal-parts oracle screen (v0.5.24, `ebaec663`, status `stale`):** 12 paired rounds; complementary oracle interactions on C×S (I = -0.266), M×S (I = -0.079). Oracle room is counterfactual opportunity, not a predicted implementation cost.

| Section | Rendered fields | Versioned source | Producing command |
| --- | --- | --- | --- |
| Latest measured release | Counted work, stage times and prices, held-out predictions, method check, by release and route | `research/cost-map/calibrations/v*/{ledger,calibration,validation}.json` | `just recalibrate-ledger TAG; just bench-recalibrate-model-i9 …; just recalibrate-publish BUNDLE EVIDENCE` |
| A · Forecast accuracy (5-cell CPU &amp; wall ratios) | Old R4 vs Distillate projector MAE (30.854 → 14.876 pp), 95% CIs, 0.5.1 sign errors | `research/distillate/results/step5-comparison.tsv` | `python3 research/distillate/step5.py (predictions frozen at ef1670ce)` |
| A · Chronological model revisions | R4 v1, frozen projector, post-hoc L3/DRAM/prefetch variants, model-calibration variants | `research/distillate/results/step5-posthoc-i9-summary.tsv; research/explorations/model-calibration/results/score.tsv` | `python3 research/distillate/i9/posthoc.py; python3 research/explorations/model-calibration/score.py` |
| A · Disjoint held-out count calibration | 341 missed long visits, 3,094 EVAC store records, disjoint w00–05 → w06–11 RMSE (us) | `docs/journal/2026-12-29-count-calibration/results.txt` | `python3 docs/journal/2026-12-29-count-calibration/calibration.py` |
| A · Retrospective cost-map &amp; OOS core projector | 18 cost-map validation cases; frozen Emerald Rapids OOS Huffman &amp; MTF scores | `research/cost-map/results/retrospective-validation.json; research/explorations/core-projector/oos/SCORE.md` | `python3 research/cost-map/plan.py validate; python3 research/explorations/core-projector/oos/score.py` |
| A · Ideal-parts oracle contrasts | v0.5.24 paired oracle log-wall savings (S, C, M, R, D) and C×S / M×S interactions | `frontier/model/receipt.json; frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl` | `frontier/tools/model_pressure.py (contrasts, opportunities, snapshot)` |
| B · Static projection (VM 233-block settled walk) | Core issue floor 272.7 us, memory replay 266.5 us, span 26.5 us, measured min 354.6 us, MAE 78.9 us | `research/distillate/results/prediction-vm-walk.tsv; research/distillate/results/walktime-vm.tsv` | `research/projectors (latency + compute) on 233 Open-block distillates (9a5bb2f5)` |
| B · Combined core/memory projector (block 85) | Skylake core 282.9 us, mem 254.0 us, miss penalty 99.1 us, overlap 282.9 us, serial 381.9 us (+ stages &amp; Emerald Rapids) | `research/explorations/core-projector/combine/walk-block85.txt` | `bash research/explorations/core-projector/combine/walk-block85.sh` |
| B · Footprint, Cachegrind validation &amp; i9 spill check | 233/233 byte-exact coverage, 1,382 KiB footprint, D1 +0.014% / LL −0.41%, i9 m1 spill 0.98–1.25x | `research/distillate/checks.tsv; footprint-233.tsv; footprint-block85.tsv; validation-block85.tsv; i9-score.txt` | `research/projectors (footprint, cache) & research/distillate/i9/score.py` |
| B · Stage core bottlenecks &amp; static assembly hazards | 1T stage cyc/B calibration, loop bottleneck mechanisms, partial store-forwarding &amp; loop spills | `research/explorations/core-projector/calibration/i9-1t-default.txt; audit-47b4dd2d91.md` | `python3 research/explorations/core-projector/calibration/calibrate.py; python3 research/projectors/tools/hot_loop_audit.py` |
| C · Hardware top-down CPU slots (v0.5.33 i9) | Retiring / Front-end / Back-end / Bad-speculation % per stage (10T stream, 10T direct, 1T) | `research/cost-map/results/i9-stage-counters.json` | `just bench-stage-counters-i9 (bundle stage-counters-i9/run-20261219T092751Z.tar.gz)` |
| C · Station accounting (v0.5.33 i9 10T stream) | 8 workers: 107.89 ms timed stages (73.0%) + 39.85 ms other\_overhead residual; scanner 147.37 ms binding | `research/cost-map/results/i9-prices.json` | `python3 research/cost-map/calibrate_i9.py` |
| D · Provenance, invalidation &amp; missing coverage | 17 registered prices checked against REF; oracle receipt fingerprint check; unmeasured gaps | `research/cost-map/price-provenance.json; research/cost-map/results/release-prices.json; frontier/model/receipt.json` | `python3 research/cost-map/plan.py provenance --ref HEAD` |
