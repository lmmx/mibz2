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
