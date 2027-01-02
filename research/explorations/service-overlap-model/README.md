# Service-Time, Working-Set, Traffic, and Overlap Research Model (`service-overlap-model`)

A separate, executable, falsifiable research model extending `0.5.43`'s physical calibration, `#4268` busy-neighbours experiment, and `#4269`/`#4270`/`#4277` cache-versus-traffic interventions.

- **Research branch:** `research/service-overlap-model` (from `master` `1da4e795`; zero edits to `src/`, `Cargo.toml`, `research/cost-map/`, or existing frozen receipts).
- **Start / reassessment timestamps (UTC):** Started `2027-01-02T14:29:48Z`. Reassessed at **~18 minutes** (`v1` -> append-only `v2` mechanistic revision) and **~28 minutes** (`v2` evaluation, VM interventions, Cachegrind simulator counters, and uncertainty-propagated optimization ranking). Hard 90-minute bound honored; no unsupported optimization claims promoted.
- **Measurement-kind separation (strictly enforced):**
  - `PHYSICAL_I9`: archived physical i9-10900K measurements (`v0.5.43` calibration/History, `#4268`, `#4269`/`#4277`, `critical-path-model`, `service-cost-transfer`, `wait-reasons`, `inmem-low-threads`, `inmem-lent-delivery`).
  - `VM_MEASURED`: controlled `vm_probe` runs on this 4-vCPU Xeon KVM devbox (38.5 MiB L3; **23.5%–74.0% wall jitter**, never mixed with `PHYSICAL_I9`).
  - `SIMULATOR_CACHEGRIND`: Valgrind Cachegrind `--cache-sim=yes` single-core LRU counts (`results/cachegrind_simulator.json`), never treated as wall time, DRAM traffic, or multi-core contention.
- **What is NOT repeated:** No inverse-BWT representation search, no `#4271` implementation, no queued i9 runs.

---

## 1. Frozen Verdicts (Append-Only `v1` & `v2`)

Both prediction bundles were **git-committed before running `evaluate.py`**:
- **`v1`:** `frozen_predictions.json` (committed at `586814bac`, `sha256=9ebc0e32da4b0d41...`) → frozen verdict: **`PARTIAL`** (`results/v1_evaluation.json`, `results/v1_report.txt`, `results/v1_counterexamples.json`).
- **`v2`:** `frozen_predictions_v2.json` (committed at `abace31c8`, `sha256=d96075a8af4feba7...`) → frozen verdict: **`NOT_SUPPORTED`** against the strict composite rule (`results/v2_evaluation.json`, `results/v2_report.txt`, `results/v2_counterexamples.json`).

We do **not** alter the pre-registered falsification rule to flip `NOT_SUPPORTED` into `SUPPORTED`. Both versions are preserved side by side below.

### Mechanistic changes from `v1` to `v2` (source-code / physics fixes only — zero holdout fitting)
1. **Exact `src/parallel.rs` pinned vs unpinned dispatch** confirmed from `0.5.43` History `runs.jsonl` `observed_threads`:
   - `decode_parallel` (`whole`) uses `direct` (10 workers) **only when unpinned and `threads >= 10`** (12/16/20T in `release-decode-parallel`). Pinned 1..10T falls back to `stream` (10T -> 6 workers, explaining the `47.13 ms @ 10T -> 30.79 ms @ 12T` jump!).
   - Pinned 1T `stream` uses `Open` (not `Cells`); pinned 4T uses 3 workers (`TRIMMED_AT_FOUR`); pinned `inmem_*` uses `pool` with `threads - 1` workers (`joined_front=True` at 3, 4 pinned).
2. **Removed ad-hoc `3.5 * (m/n - 0.35)` refused solo multiplier** in `_build_solo_blocks` (kept only `n / 850_000`).
3. **Finite-MSHR closed-queueing DRAM cap** (`u = min(0.89, BW / BW_max)`) eliminating the unbounded M/M/1 pole at `move 30` (cut `cot_fit` training loss `0.577 -> 0.318` and `ring_tax` landed on `0.092`, matching `#4269` `hold 1` `+9.2%`).
4. **Calibrated `v0.5.43` `driver` cost** for `sink="ends"` (`memory`: `0.060 ns/B`, `stream`: `0.017 ns/B`) instead of the heuristic `8.6 ms/GB`.
5. **Size-scaled startup/teardown edge** (`spawn_ms * os_threads + edge_ms_per_gb * out_gb`, fitted on training `x4` + `c05` only) instead of a flat `8.3 ms` constant applied to 2.5 MB files.

---

## 2. Four-Bucket Accounting & Why Each Mechanism Changes Service Time Differently

Every model simulation in [`models.py`](models.py) enforces three exact conservation laws (verified to `< 1e-4` in [`test_model.py`](test_model.py)):
1. `useful_work_ms + exposed_stall_ms == total_cpu_ms`
2. `total_cpu_ms + queue_wait_ms == os_threads * wall_ms`
3. `raw_mem_latency_ms == hidden_latency_ms + exposed_mem_stall_ms`

| Factor | Mechanism | Which bucket moves? |
|---|---|---|
| **Standby / spinning neighbour** (`#4268` spin) | Occupies CPU clock without issuing LLC/DRAM requests. | Zero cache/traffic load (`useful_work` and `exposed_stall` unchanged; meas `-0.8%` on `c04`, pred `0.0%`). |
| **Active memory neighbour** (`#4268` decode, `#4269` hold/move) | (a) Shared-L3 ring/port contention even at low misses (`hold 1`: `+9.2%` CPU at `0.40M` misses), (b) L3 eviction multiplying both processes' DRAM refetch traffic (`decode` beside `decode`: `2.5 -> 24.9 GB/s`), (c) non-linear DRAM queueing near saturation (`move 30`: `+68..81%` CPU). | Shifts time into **`exposed_stall_ms`** (`ring` + `evict` + `bw_queue`). |
| **Scratch footprint** (`F_live`: Open `~1.3 MiB` vs refused/Cells `~4.5 MiB`) | When `N_active(t) * F_live + B_ready(t) + F_nb > L3_eff`, eviction rises sharply. `text8` (128/128 refused blocks) jumps `4.1x` in CPU from `1T -> 10T` in `memory` (`345 -> 1424 ms`), vs only `2.0x` in `stream` (6 workers). | Drives **`raw_mem_latency_ms`** upward; stages with low MLP convert it into **`exposed_stall_ms`**. |
| **Consumer residency** (`B_ready(t)`, `ends` vs `hash`, `Read` vs `lent`) | Unread finished blocks occupy shared L3. If the caller is slow or `B_ready(t)` overflows `L3_eff`, caller reads fall from L3 to DRAM, stalling the consumer and forcing workers into **`window_unread_consumer`** standby (`queue_wait_ms`). | Trades off **`exposed_stall_ms` (`consumer_cold`)** against **`queue_wait_ms` (`window_unread_consumer`)**. |
| **Dependent inverse-BWT visits** (`chase_or_walk`, `wiring`, `spelling`, `fallback_bwt`) | Streaming stages (`huffman_scan`, `rank_front`, `crc`, `MLP ~ 7.5`) hide most L3/DRAM latency via OoO/prefetch (`hidden_latency_ms`). Dependent chase (`MLP ~ 3.15`), scatter (`~2.0`), and single-chain fallback (`~1.25`) cannot hide it and expose stalls straight onto service time. | High-MLP moves **`hidden_latency_ms`**; low-MLP moves **`exposed_stall_ms`**. |

---

## 3. Out-of-Sample Evaluation: `PHYSICAL_I9` (H1–H5)

Strictly **training-only** sources: `v0.5.43` calibration (`x1@one:1T`, `x4@10T`), `c05` `v0.5.43` walls (edge fit), `#4268 x4`, `#4269 x4`, `critical-path-model` `copies` on `x1`. Held-out workload families and concurrency regimes were **never** grouped by random repetitions.

### Wall-Time MAPE% (signed bias%) — `v2` (with `v1` `overlap_aware` shown for append-only comparison)

| Holdout Group | n | `additive` | `occupancy_only` | `ws_traffic` | `overlap_aware` (`v2`) | `overlap_aware` (`v1`) |
|---|---:|---:|---:|---:|---:|---:|
| `H1_text8` (all) | 16 | 37.0% (-31.5) | 42.8% (+17.5) | 43.6% (+15.4) | 40.6% (+20.2) | 46.5% (+39.3) |
| `H1_text8_main` (`>=2T` & `one`) | 13 | 42.1% (-42.1) | 33.0% (+1.9) | 33.2% (-1.5) | **29.9% (+4.8)** | 37.3% (+28.4) |
| `H2_december` (`c00..c06`) | 123 | 9.6% (-7.3) | 10.6% (+10.4) | 6.8% (-1.7) | **5.7% (-0.4)** | **4.6% (+0.2)** |
| `H2_cpm_ge2` (`c00,c03,c04`) | 36 | 10.1% (-7.7) | 9.0% (+8.5) | 5.3% (-5.3) | **3.7% (-3.4)** | **2.8% (-2.7)** |
| `H2_sct_ge2` | 72 | 8.9% (-6.5) | 9.7% (+9.5) | 4.7% (-4.6) | **3.7% (-3.2)** | **2.5% (-2.3)** |
| `H2_v43_c02` | 4 | 13.3% (-13.3) | 6.4% (+6.4) | 7.8% (-7.8) | **4.0% (-4.0)** | **3.6% (-3.6)** |
| `H3_diverse_inmem` (7 corpora) | 84 | 81.7% (-81.7) | 54.9% (-54.9) | **52.1% (-52.1)** | 54.3% (-54.3) | 71.8% (+58.2) |
| `H4_history_v0543` (`1..20T`) | 48 | **15.4% (-13.8)** | 19.1% (+6.5) | 18.2% (-5.5) | 17.7% (-5.0) | 18.1% (-1.1) |
| `H4_mid_8_10t` | 12 | 12.6% (-11.9) | 16.4% (+12.3) | 9.9% (-3.0) | **9.1% (-2.9)** | 11.0% (-3.5) |
| `H4_high_smt_12_20t` | 18 | 16.4% (-16.4) | 9.7% (+8.9) | 9.5% (-9.0) | **8.2% (-7.1)** | 8.9% (-2.3) |

*(Notes: `c01`/`c06` use uniform splits of exact aggregate counts from `research/cost-map/demand/frozen.json`; `c07` and `json-x16` have no block counts in repo and are excluded cleanly.)*

### Held-out `#4268` & `#4269` on `c04` (`PHYSICAL_I9`)

- **`H2_bn_c04` rise over five cores:**
  - `five beside spinning`: meas `-0.8%` | pred `0.0%` (all 4 models).
  - `five beside a decode`: meas `+18.9%` | `add 0.0%`, `occ +20.8%`, `ws_traffic +14.6%`, **`overlap_aware v2 +15.7%`** (`v1 +16.4%`).
- **`H2_cot_c04` MAE (percentage points of CPU rise over `alone`):**
  - `additive`: **20.11 pp** | `occupancy_only`: **18.34 pp** | `ws_traffic`: **5.50 pp** | **`overlap_aware v2`: 3.65 pp** (down from `12.83 pp` in `v1`!).

| `c04` arm (`#4269`) | Measured | `ws_traffic` (`v2`) | `overlap_aware` (`v2`) | `overlap_aware` (`v1`) |
|---|---:|---:|---:|---:|
| `hold 1` | +10.4% | +9.3% | +9.3% | +11.2% |
| `hold 4` | +11.6% | +11.4% | +11.7% | +13.4% |
| `hold 8` | +14.3% | +14.4% | +14.9% | +17.1% |
| `hold 12` | +19.0% | +17.5% | +18.4% | +21.4% |
| `hold 16` | +28.0% | +21.5% | +22.9% | +26.9% |
| `move 5` | +0.3% | +2.8% | +3.1% | +2.5% |
| `move 10` | +2.5% | +5.8% | +6.4% | +5.1% |
| `move 20` | +14.2% | +20.6% | +22.8% | +16.6% |
| `move 30` | +81.4% | +52.6% | **+71.4%** | +190.9% |
| `decode` | +19.3% | +14.6% | +15.7% | +16.4% |

### `H5` Causal Interventions MAE (ms, 15 interventions)
- `additive`: **14.596 ms** | `occupancy_only`: **3.732 ms** | `ws_traffic`: **3.306 ms** | **`overlap_aware v2`: 2.571 ms** (`v1`: 2.669 ms).
- `scan+100us` (`stream 10T c04`): meas `+36.99 ms`, `OA v2 +36.80 ms`.
- `work+200us` (`stream 10T c04`): meas `+0.46 ms`, `OA v2 +1.58 ms` (masked by scanner).
- `consume+100us` (`memory 10T c04`): meas `+11.51 ms`, old replay `+4.57 ms`, `OA v2 +3.95 ms` (**still under-predicts** because the benchmark's caller cost is higher than `v0.5.43`'s `driver` on `c04`).

---

## 4. Controlled VM Interventions (`VM_MEASURED`) & Cachegrind (`SIMULATOR_CACHEGRIND`)

### Controlled VM runs (`results/vm_evaluation.json` — 4-vCPU Xeon KVM devbox, `38.5 MiB` L3)
- **Host noise warning:** `wall_spread_pct` across 5 pinned rounds was **23.5%–74.0%** (`spin` measured `363.1 ms` vs `none` `267.3 ms`; `move` `244.2 ms`), proving this shared KVM VM **cannot** cleanly separate cache occupancy from memory traffic.
- **Qualitative signal preserved:** Adding `slow_hash` (`400 us/block`) hit `inmem_lent` (`230.4 -> 383.3 ms`, `+66%`) and `inmem_read` (`243.1 -> 341.9 ms`, `+41%`) far harder than `stream` (`264.8 -> 286.9 ms`, `+8%`), matching the coupled caller-decoding mechanism in `pool`.
- **Single-anchor scaling failure:** Anchoring `vm_solo_time_scale` on `records.bz2` (`m/n = 1.0`, refused=3) gave `3.30x` (`v2`) / `2.59x` (`v1`) and **45%–64% CPU MAPE** across all 4 models on `H6c`.

### Valgrind Cachegrind (`results/cachegrind_simulator.json` — `SIMULATOR_CACHEGRIND`)
Single-core deterministic LRU simulation (`--cache-sim=yes`):

| Corpus | Geometry | `Ir` | `D1mr` | `D1mw` | `DLmr` | `DLmw` |
|---|---|---:|---:|---:|---:|---:|
| `text-one-block` | `i9_ll_20mib_20way` | 27,825,047 | 793,369 | 131,664 | 3,344 | 66,169 |
| `records` | `i9_ll_20mib_20way` | 825,036,830 | 8,370,695 | 1,270,166 | 40,072 | 242,156 |
| `random` | `i9_ll_20mib_20way` | 616,916,090 | 7,002,672 | 1,087,147 | 30,337 | 240,201 |
| `runs` | `i9_ll_20mib_20way` | 17,721,467 | 419,428 | 151,935 | 2,684 | 95,300 |
| `pattern` | `i9_ll_20mib_20way` | 195,784,800 | 3,308,307 | 2,048,032 | 2,580 | 301,673 |

Changing `LL` from `20 MiB 20-way` to `32 MiB 16-way` leaves single-core `DLmr`/`DLmw` virtually identical on every corpus (e.g. `pattern`: `DLmr 2,580 -> 2,572`), confirming directly why single-core Cachegrind **cannot** capture the 12x LLC-miss spike caused by multi-core L3 eviction in `#4269` (`PHYSICAL_I9`: `0.32M` alone -> `3.84M` beside a second decode).

---

## 5. Preserved Counterexamples (`results/v1_counterexamples.json` & `results/v2_counterexamples.json`)

1. **`H3_diverse_inmem` (tiny / non-Wikidata corpora: `pattern`, `runs`, `onebyte`):**
   - `v1` flat `8.3 ms` edge gave `+250%` wall error on `2.5 ms` `runs.bz2`.
   - `v2` size-scaled edge flipped the sign to **`-54%` wall / `-67%` CPU error** (`pattern` `inmem_lent 2T`: meas `6.70 ms`, `OA v2 0.93 ms`). Open-only stage prices omit a real multi-ms fallback/RLE1/dispatch cost on non-Wikidata corpora.
2. **`H1_text8_1t_cells` (`1T` `Cells` kernel on refused prose):**
   - `OA v2` predicted `539.4 ms` vs `283.5 ms` measured (`+90%`) because `cells_ms_per_sym` borrowed Wikidata's `syms`-to-row ratio rather than `n`.
3. **`H4_low_1_4t` & `H4_whole`:**
   - `OA v2` had `32.9%` MAPE on `H4_low_1_4t` and `-24.9%` bias on `H4_whole` (non-direct `whole` copy/first-touch cost exceeds `0.16 ns/B` at low thread counts).
4. **`H5 consume+100us` & `CTRL_inmem_hash_worker_cut_15pct`:**
   - Both stem from the same parameter under-estimate: our prior `hash_l3_ms_per_gb = 72 ms/GB` (~60 ms hash on `x4`) is below `wait-reasons`'s measured **`96.2 ms` (`~115 ms/GB`)** caller hash on `x4`, so the model predicts a worker-only 15% cut on hashed 10T `inmem_lent` yields `+9.9%` instead of being masked as observed in `#4243`/`#4289`.

---

## 6. Ranked Optimizations Surviving Uncertainty (`results/optimization_ranking.json`)

Evaluated with `v2` `overlap_aware`, propagating **20 exact uncoarsened MC parameter draws + paired empirical residual sigma (`4.42%`) + `3.0%` code-layout floor** in quadrature.

| Rank | Survives 90% CI? | Save% | 90% CI% | p(win) | Optimization / Control |
|---:|---:|---:|---:|---:|---|
| 1 | **YES** | +15.4% | [+7.5, +23.2] | 1.00 | C4 whole-output 2 MiB extent admission (-60% kernel first-touch) |
| 2 | **YES** | +12.9% | [+5.1, +20.8] | 1.00 | Streaming scanner acceleration (-35% serial scan work) |
| 3 | **YES** | +9.9% | [+2.0, +17.8] | 0.98 | Worker CPU cut (-15%) on light-consumer 10T `inmem_lent` |
| 4 | **YES** | +10.0% | [+1.4, +18.6] | 0.97 | Raise refusal limit 27% -> 29% on `c02` (`whole`) |
| 5 | **YES** *(false pos. control)* | +9.9% | [+0.2, +19.6] | 0.95 | `[CONTROL]` Worker-only -15% CPU cut on hashed 10T `inmem_lent` (`#4243`/`#4289`) — **see counterexample #4** |
| 6 | no | +8.4% | [-1.4, +18.2] | 0.92 | Compact fallback working set (-50% WS on refused blocks, `text8`) |
| 7 | no | +5.5% | [-2.4, +13.5] | 0.87 | Open per-worker live scratch cut (-35% WS) on C4 `whole` |
| 8 | no | +3.6% | [-4.3, +11.6] | 0.78 | Open per-worker live scratch cut (-35% WS) on light-consumer `inmem_lent` |
| 9 | no | +1.0% | [-6.8, +8.9] | 0.59 | `[CONTROL]` Worker-only -15% CPU cut on ordinary 10T `stream` *(correctly masked)* |
| 10 | no | +1.2% | [-8.3, +10.8] | 0.59 | Streaming/fused `Read` copy (-60% copy cost & extra WS) |
| 11 | no | +0.9% | [-11.2, +13.1] | 0.55 | `[CONTROL]` Widen ready-queue window 4x on hashed 10T `inmem_lent` *(correctly rejected)* |
| 12 | no | -5.6% | [-16.4, +5.2] | 0.20 | L3-bounded consumer-coupled ready frontier (cap 8 MiB on hashed `Read` — starves workers) |

**Bottom line:** Only **C4 kernel first-touch reduction** (already backed by `decoder-composition--output-extent-admission`), **ordinary streaming scanner acceleration** (avoiding the serial bottleneck at 8–10T), **worker CPU cuts paired with light/uncoupled consumers**, and **c02-style refusal-limit relief** survive combined uncertainty cleanly. Any future `v3` should **first** measure true caller hash cost (`~115 ms/GB` on `x4`) and fallback/RLE1 per-block prices for non-Wikidata corpora (`pattern`, `runs`, `onebyte`, `Cells 1T`) rather than tuning Open-kernel parameters.

---

## 7. Reproducing

```bash
python3 -m unittest discover -s research/explorations/service-overlap-model -p "test_*.py" -v
python3 research/explorations/service-overlap-model/freeze.py --check --file research/explorations/service-overlap-model/frozen_predictions_v2.json
python3 research/explorations/service-overlap-model/evaluate.py --frozen research/explorations/service-overlap-model/frozen_predictions_v2.json --prefix v2_
```

---

## 8. Follow-Up: 6-Component Decoupled Interface (`v3` `NOT_SUPPORTED`, `v4` `SUPPORTED`)

Prior verdicts remain untouched and append-only:
- `v1`: **`PARTIAL`** (`frozen_predictions.json`, `results/v1_*`)
- `v2`: **`NOT_SUPPORTED`** (`frozen_predictions_v2.json`, `results/v2_*`)
- `v3`: **`NOT_SUPPORTED`** (`frozen_predictions_v3.json`, commit `2904c843d`, archived `24232322e`)
- `v4`: **`SUPPORTED`** (`frozen_predictions_v4.json`, commit `329649e31`, evaluated `c6453907c`)

### 8.1 Minimal 6-Component Interface (`INTERFACE.md`, `interface_v4.py`)
`v2`'s transfer failures across workloads and consumers were structural, not curve-fitting residuals:
1. **Worker service by exact `src/open.rs` route** (`open_outright`, `open_dense`, `seg_refused`, `seg_runs`, `seg_col`) with distinct `RunsFallback` (`f(n, records)`) vs `Column` (`f(n)`) solo laws and live scratch footprint `F_live` (`Open ~1.3 MiB` vs `Segmented ~4.1 MiB`).
2. **Ordered delivery & physical core sharing** (`window`, `ready_cap`, `driver` handover, pinned/SMT `core_share = avail_cores / n_active_all`, `whole::assemble` parallel copiers `copiers(20) = 4`, and fixed `release-in-memory` 1..10T pinning metadata).
3. **Actual caller byte-touch demand** priced separately for `none`, `ends`, `hash` (total L3-resident caller cost, no double-counting with `handover_pool`), and `paced`.
4. **Copying** (`inmem_read` caller copy + write-allocate traffic vs zero-copy `inmem_lent`).
5. **RLE1 expansion & refusal** (`max(0, out - n)`, `quads`, and `within_cap` probe on `seg_refused`).
6. **First-touch** (fresh-page faults in `whole`/`one` vs reused pool buffers; cold per-worker scratch first-touch for `ab` full-process spans in `H3`).

### 8.2 Why `v3` Scored `NOT_SUPPORTED` (Preserved Untouched)
`v3` passed the `#4271`/`#4289` known diagnostic (`+0.13%` wall vs `-8.3%` CPU) and improved `H4_stream` (`15.05% -> 10.31%`), `H4_whole` (`24.89% -> 12.37%`), and `H4_low_1_4t` (`32.86% -> 15.53%`), but failed overall (`62.66%` unweighted LFCO family MAPE) due to four exact accounting/physics bugs:
1. Double-counted `handover_pool` (`60 ms/GB`) on top of `c_hash_l3` (`99.4 ms/GB`).
2. `c_read_copy` clamped to `40.0 ms/GB` by mixing in worker eviction on `x4 10T` and tiny 1-block files.
3. Linearly extrapolating `Segmented::Column` (`r/n ~ 1.0`, `~15 ns/n`) down to `RunsFallback` (`pattern-gen`, `1.59 ns/n @ 2T`; `text8`, `3.00 ns/n @ 1T`), compounded by a `4.70x` eviction multiplier.
4. Inflated startup `edge_ms` on 1-block files (`onebyte`: CPU exact `6.5` vs `6.85 ms`, wall `+83%`).

### 8.3 `v4` Strict Leave-Family-and-Concurrency-Out (LFCO) Results (`results/v4_evaluation.json`)
Every cell in `H1`–`H4` was predicted using parameters fitted **strictly outside both its workload family and its concurrency regime** (`assert_fold_isolation`), with `frozen_predictions_v4.json` committed before evaluation:

| Metric | `additive` | `occupancy_only` | `ws_traffic` | **`decoupled_v4`** |
|---|---:|---:|---:|---:|
| Unweighted LFCO Family MAPE (5 families) | 63.18% | 14.57% | 16.29% | **13.45%** |
| Unweighted LFCO Concurrency MAPE (3 regimes) | 28.42% | 12.85% | 11.48% | **9.84%** |
| Blind `cot_c04` neighbour MAE (pp) | 18.28 | 16.67 | 5.00 | **3.31** |
| `H1_text8` (v2: `40.63%`, v3: `85.55%`) | 36.95% | 21.59% | 20.32% | **15.10%** (`-25.53 pp` vs v2) |
| `H3_diverse_inmem` (v2: `54.34%`, v3: `57.77%`) | 66.08% | 12.28% | 14.57% | **13.20%** (`-41.14 pp` vs v2) |
| `H4_history_v0543` (v2: `17.68%`, v3: `23.52%`) | 17.41% | 10.70% | 9.61% | **9.36%** (`-8.32 pp` vs v2) |
| `H4_whole` (v2: `24.89%`) | 28.42% | 15.40% | 11.94% | **12.79%** (`-12.10 pp` vs v2) |
| `H4_inmem_lent` (v2: `15.30%`) | 12.82% | 12.82% | 9.23% | **8.80%** (`-6.50 pp` vs v2) |
| `H4_inmem_read` (v2: `17.78%`) | 17.20% | 8.97% | 8.78% | **7.03%** (`-10.75 pp` vs v2) |
| `H4_low_1_4t` (v2: `32.86%`) | 21.67% | 12.94% | 13.54% | **11.09%** (`-21.77 pp` vs v2) |

### 8.4 `#4271` / `#4289` Known Diagnostic (`is_blind_test: false`, `results/v4_diagnostic_4271.json`)
Explicitly evaluated as a **known diagnostic, not a blind test**:
- Physical i9 (`#4289` LOSS record): `wikidata-x4 10T` `-11%` CPU, only `-1.8%` wall (`0.982 [0.972, 0.993]` lent, `0.980 [0.956, 1.005]` Read); `json-x16` `+3.2%..+8.1%` LOSS.
- `v2` prior false positive: **`+9.9%` wall saving**.
- `v4` decoupled diagnostic: **`-0.29%` wall saving** (`cpu ratio = 0.912`, i.e., `-8.8%` CPU masked by caller full-byte hash) — **PASS**.

### 8.5 Preserved Counterexamples & Honest Caveats (`results/v4_counterexamples.json`, `n=202`)
- On 3-block `F_high_entropy` (`records`/`random`), `occupancy_only` (`5.10%`) still beats `decoupled_v4` (`13.32%`) and `ws_traffic` (`22.21%`) because L3 eviction is over-penalized on tiny 3-block runs.
- On `H4_stream`, `occupancy_only` (`5.19%`) beats `decoupled_v4` (`11.71%`).
- `v4`'s `c_seg_evict_mult = 2.20` under-predicts the severe `10T` `Segmented` L3-thrashing cliff observed on physical i9 (`pattern-gen 10T 27.95 ms -> 2T 21.40 ms`; `text8 memory 10T 149.40 ms -> 4T 104.35 ms`). In `v4_optimization_ranking.json`, those two rows show `-54%..-57%` rather than the physical gain.

### 8.6 Quiet-Host `VM_MEASURED` Probes (`results/v4_vm_interventions.json`)
4-vCPU Intel Xeon KVM devbox, `text-x8.bz2` pinned `0,1` (7 calls, 1 warmup dropped):
- `inmem_lent`: `ends = 217.65 ms (424.85 cpu)`, `hash = 228.10 ms (442.41 cpu)`, `slow_hash = 251.25 ms (485.86 cpu)`.
- `inmem_read`: `ends = 221.81 ms (433.44 cpu, +8.59 ms CPU vs lent)`, `hash = 229.90 ms (448.86 cpu)`, `slow_hash = 252.12 ms (491.24 cpu)`.
- First-touch (`whole - stream_ends`, 2T pinned): **`+28.97 ms` wall**, **`+878.9 ms/GB` CPU**.

### 8.7 `v4` Optimization Ranking & Mechanism Screen (`results/v4_optimization_ranking.json`, `results/v4_mechanism_screen.json`)
Top uncertainty-surviving exposed-time reductions (20 MC draws + empirical LFCO residual sigma + `3.0%` layout floor):
1. `stream_scanner_accel_35pct`: `+14.0% [+9.3, +18.7]` — overlaps open PR `#4233` (`stream-critpath`).
2. `c4_whole_first_touch_thp_extent`: `+13.4% [+8.6, +18.3]` — unconditional `MADV_HUGEPAGE` is `STOP` (`frontier/dead-ends.tsv:197`); reusable-buffer API blocked on `needs_louis`.
3. `inmem_read_copy_reduction_60pct`: `+12.7% [+7.8, +17.6]` — zero open-PR overlap (`#![forbid(unsafe_code)]`).
4. `worker_cut_15pct_inmem_ends`: `+11.0% [+6.3, +15.7]` — endpoint-touch consumers only.
- All three controls properly rejected: `CTRL_stream_worker_cut_15pct` (`+1.1%`), `CTRL_inmem_hash_worker_cut_11pct_4271` (`-0.3%`, `KNOWN_DIAGNOSTIC`), `CTRL_widen_window_4x_hash` (`-5.9%`).

**Concrete mechanism advanced (0 new `unsafe`, zero public API change, no i9 run queued):**
- `Lent::recycle_cur()` (`src/pooled/par_fused.rs`) + eager release in `PoolRead::consume()` (`src/read.rs`) so fully copied-out blocks are returned immediately to the LIFO pool instead of staying pinned across caller work.
- Bounded fallible pre-reservation (`min(4 * compressed_len, 64 MiB)`) in `BzReader::read_to_end` (`Inner::Pool`).
- **Rust unit tests:** `cargo test --lib read` (`33 passed, 0 failed, 1 ignored`), `cargo test --lib pooled` (`34 passed, 0 failed`), including new `pool_reader_eager_recycle_and_read_to_end_parity`.
- **`SIMULATOR_CACHEGRIND` (`20 MiB`, 20-way L3, `text-x8 inmem_read 2T hash`, NOT wall time):** `Ir` `0.99987x`, `Dw` `0.99926x`, **`DLmr` `2,270,335 -> 2,124,725` (`0.93586x`, `-6.4%`)**, **`DLmw` `5,519,064 -> 4,776,153` (`0.86539x`, `-13.5%`)**.
- **`VM_MEASURED` (9 alternating paired rounds, KVM devbox, all hashes exact):** `text-x8 inmem_read 2T hash` wall ratio `1.0097` (CPU ratio `0.9805`), `inmem_lent 2T hash` wall ratio `0.9901` (CPU ratio `0.9704`), `records inmem_read 2T hash` wall ratio `1.0341` (CPU ratio `0.9920`). Shared-host KVM jitter prevents claiming a wall win on the devbox; no i9 workstation run is queued without independent review.
