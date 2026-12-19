# A Cost-Map Performance Planner on i9-10900K: Prices, Floors, Headroom, and Ranked Next Steps

*19 December 2026. Research study only — zero `src/` changes (the model-suggested scheduling idea screened below the 2% prototyping threshold, so no prototype or i9 test was queued). Built on top of the merged cost map (`#3756`: `research/cost-map/`, `research/lean-bwt/LeanBwt/Cost.lean`, `docs/journal/2026-12-19-cost-map.md`) and calibrated directly from physical Intel Core i9-10900K evidence (`#3718` stage counters, `#3733` kernel bench, `#3747` V6 in context, `distillate-i9` `m3`, `i9-l3-curve.tsv`, and the `core-projector` `llvm-mca` calibration).*

**Bottom line.** Joining the 233-block Lean-verified abstract counts with physical i9-10900K stage prices produces a fast, falsifiable pre-implementation planner (`research/cost-map/plan.py`) that predicts in-context whole-decode changes to **0.1–0.3 percentage points** when every touched stage is priced, exposes why isolated kernel or batch-count projections fail, reproduces the measured `LIMIT = 16` / `INLINE = 16` optima once cache boundaries are included, and screens out both cost-aware 10T block scheduling (`+0.00%` realistic, `+0.39%` global unbounded LPT ceiling vs a `2.0%` gate) and per-block strategy choice (`< 1%` net oracle headroom). Toward **10 GB/s on Wikidata ×4** (`83.88 ms` wall on `838.80 MB`), the single largest architectural move is breaking the single-threaded scanner (`147.4 ms` wall in `10t_stream`) while keeping L1-tiled `spell_settle` and recycled buffers (**`5.62 → 7.62–7.93 GB/s`** with zero new per-stage kernels), after which `219–261 ms` of 10-core CPU cuts across `spell_settle`, `elimination`, `pass1`, `huffman_scan`, `chase_or_walk`, or an algorithmic cut in `m` cross **10 GB/s**.

---

## 1. Calibrated i9-10900K Price Table (1T and 10T, with 95% CIs)

All prices are extracted reproducibly from immutable repository evidence by `research/cost-map/calibrate_i9.py` (`research/cost-map/results/i9-prices.json`).

- **Corpus scaling:** `stage-counters-i9` (`#3718`) decodes **Wikidata ×4** (`838,800,784 B`, `1,724` total blocks, `932` Open blocks = `4×` the 233 Open blocks in `block-costs.tsv`). `#3733` kernel bench, `#3747` `elimination-chain-i9`, and `distillate-i9` `m3` run on **1× Wikidata** (`209,700,196 B`, `431` total / `233` Open blocks; Open blocks hold `99.996%` of output bytes, `99.968%` of `huff_syms`, `99.963%` of `mtf_runs`, and `100.000%` of `m`, `steps`, `strips`, `bands`, `long_spells`).
- **Clock regimes (measured `cycles / ns` in `#3718` and `i9-l3-curve.tsv`):** `1t` runs at **5.29 GHz** single-core turbo; `10t_stream` and `10t_direct` run at **4.89 GHz** all-core turbo (`+8.2%` ns/cycle purely from frequency droop before L3 contention).
- **Confidence intervals:** For `#3718` stage counters, 95% CIs are deterministic percentile bootstrap CIs around the median across all `21` timing runs (`7 reps × 3 PMU passes`; for `10t_stream`, the `18` steady-state runs excluding the rep-0 cold-start spike of `300 ms` vs `148–150 ms` steady state). For `#3733` (`15` interleaved rounds), intervals report the exact `15`-round `[min, max]` range (a conservative `>99.9%` nonparametric interval on the median). For `distillate-i9` `m3` (`25` reps, `233` blocks), intervals report both 25-rep bootstrap CIs and exact classical 95% OLS slope CIs. For `#3747` (`16` paired rounds), intervals are 95% t-intervals on log wall ratios.

### 1.1 Whole-decoder stage prices (`#3718` `stage-counters-i9`, `default` build; `jcc32` noted where it differs)

| Stage | Abstract unit | Count (×4) | `1t` direct `ns/unit` [95% CI] | `1t` `ms` (×4) | `10t_stream` `ns/unit` [95% CI] | `10t_stream` CPU `ms` | `10t_direct` `ns/unit` [95% CI] | `10t_direct` CPU `ms` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `magic_scan` | `out_byte` | 838.80M | — | 0.00 | — | 0.00 | `0.029` [`0.028, 0.029`] | 23.93 |
| `huffman_scan` | `huff_sym` | 99.92M | `1.270` [`1.269, 1.271`] | 126.91 | `1.449` [`1.447, 1.454`] | **144.78** *(1 core)* | `1.425` [`1.424, 1.427`] | 142.42 |
| `mtf_rle2` | `mtf_run` | 65.31M | `1.683` [`1.683, 1.685`] | 109.93 | `1.880` [`1.869, 1.888`] | 122.78 | `1.993` [`1.972, 2.015`] | 130.15 |
| `pass1` | `mtf_run` | 65.31M | `1.817` [`1.810, 1.834`] | 118.67 | `1.872` [`1.858, 1.894`] | 122.29 | `2.115` [`2.103, 2.130`] | 138.14 |
| `induction` (total) | `step` | 10.68M | `15.858` [`15.830, 15.887`] | 169.30 | `17.707` [`17.669, 17.734`] | 189.04 | `19.952` [`19.873, 19.987`] | 213.00 |
| &nbsp;&nbsp;`elim_construct` *(18.4%)* | `strip` | 3.02M | `10.338` [`10.320, 10.357`] | 31.22 | `11.544` [`11.519, 11.561`] | 34.86 | `13.007` [`12.956, 13.030`] | 39.28 |
| &nbsp;&nbsp;`elimination` *(61.3%)* | `step` | 10.68M | `9.727` [`9.710, 9.745`] | 103.85 | `10.862` [`10.838, 10.878`] | 115.96 | `12.239` [`12.190, 12.260`] | 130.65 |
| &nbsp;&nbsp;`elim_seal` *(20.2%)* | `band` | 3.31M | `10.336` [`10.318, 10.355`] | 34.23 | `11.542` [`11.517, 11.559`] | 38.22 | `13.005` [`12.953, 13.028`] | 43.06 |
| `wiring` | `row` (`m`) | 106.27M | `0.390` [`0.389, 0.392`] | 41.42 | `0.453` [`0.451, 0.453`] | 48.09 | `0.771` [`0.766, 0.776`] | 81.92 |
| `chase_or_walk` | `row` (`m`) | 106.27M | `1.251` [`1.241, 1.329`] | 132.96 | `1.390` [`1.383, 1.394`] | 147.74 | `1.605` [`1.597, 1.617`] | 170.57 |
| `spelling` (unfused) | `row` (`m`) | 106.27M | `1.418` [`1.416, 1.422`] | 150.67 | — | 0.00 | `4.195` [`4.186, 4.213`] | 445.80 *(page faults)* |
| `rle1` (unfused) | `out_byte` | 838.80M | `0.227` [`0.225, 0.229`] | 190.71 | `0.001` [`0.001, 0.001`] | 0.56 | `0.017` [`0.017, 0.017`] | 14.51 |
| `crc` (unfused) | `out_byte` | 838.80M | `0.048` [`0.048, 0.049`] | 40.36 | `0.000` [`0.000, 0.000`] | 0.10 | `0.061` [`0.060, 0.061`] | 51.01 |
| `spell_settle` (fused) | `row` (`m`) | 106.27M | *(1T fused: `2.010`)* | *(213.6)* | `2.180` [`2.176, 2.183`] | 231.66 | — | 0.00 |
| `fallback_bwt` | `out_byte` | 838.80M | `0.001` [`0.001, 0.001`] | 0.58 | `0.001` [`0.001, 0.001`] | 0.89 | `0.001` [`0.001, 0.001`] | 0.78 |
| `other_overhead` *(active)* | `out_byte` | 838.80M | `0.045` [`0.043, 0.045`] | 37.35 | `0.034` *(28.6 ms CPU)* | 580.9 *(incl. idle)* | `0.085` [`0.081, 0.086`] | 71.29 |
| **Full decode wall (×4)** | — | 838.80 MB | **`1120.16 ms`** [`1115.8, 1126.6`] | **0.75 GB/s** | **`149.16 ms`** [`148.8, 149.8`] | **5.62 GB/s** | **`193.56 ms`** [`192.2, 194.6`] | **4.33 GB/s** |

*Notes:*
1. `jcc32` prices match `default` within `0.1–1.2%` on every stage (`1t` wall `1119.89 ms [1117.4, 1126.8]`; `10t_stream` `149.45 ms [149.1, 150.4]`; `10t_direct` `191.35 ms [187.3, 193.8]`). The `1t` `default` `core` pass had `+10 ms` higher `chase_or_walk` (`143.5 ms` vs `132.9 ms` across `td_l1a`/`td_l1b` and `jcc32`), which is captured inside the `[131.9, 141.3] ms` CI.
2. `induction` sub-stage shares (`18.44%` `elim_construct` / `61.34%` `elimination` / `20.22%` `elim_seal`) come directly from `#3747`'s 6-round VM stage-counter brackets (`stage-wall-base-v6-v6b.jsonl`, matching `#3733`'s `25.67 / 42.43 = 60.5%` and `#3696` Callgrind `59.5%`).
3. **Station accounting in `10t_stream` closes to `<1 ms`:** `10t_stream` spawns `1` scanner (`144.8 ms` `huffman_scan` + `2.6 ms` scanner overhead = **`147.4 ms`**), `8` workers (`862.9 ms / 8` = **`107.9 ms/worker`**, plus `319.6 ms / 8 = 40.0 ms/worker` idle waiting on the scanner = **`147.9 ms`**), `1` feeder, and `1` reader. **In `10t_stream` today, the single scanner binds (`κ = ∂wall/∂W = 0`).**

### 1.2 Per-implementation prices (`#3733` kernel bench, `#3747` in-context, `distillate-i9` `m3`, `#3696` Zorich)

| Stage | Implementation | Source | Path / Build | Unit | Price `ns/unit` [interval] | Ratio vs baseline | IPC / TD-L1 (`Ret/BS/BE%`) |
|---|---|---|---|---|---:|---:|---|
| `elimination` | `A` (verbatim copied kernel) | `#3733` | 1T `default` / `jcc32` | `step` | `9.617` [`9.613, 9.748`] / `9.806` | `1.0000×` | `2.50` (`55.1/26.1/15.8`) |
| `elimination` | `B` (unchecked indexing) | `#3733` | 1T `default` / `jcc32` | `step` | `8.757` [`8.752, 8.824`] / `8.764` | `0.9104×` / `0.8937×` | `1.72` (`39.4/29.9/26.6`) |
| `elimination` | `V1` (16b links + cold `put_slow`) | `#3733` | 1T `default` / `jcc32` | `step` | `7.532` [`7.529, 7.555`] / `7.533` | `0.7830×` / `0.7683×` | `1.85` (`43.7/35.3/16.7`) |
| `elimination` | `V3` (reg-hoist + direct eq) | `#3733` | 1T `default` / `jcc32` | `step` | `6.880` [`6.877, 6.968`] / `6.882` | `0.7154×` / `0.7018×` | `1.96` (`44.6/33.4/16.2`) |
| `elimination` | `V6` (spill-minimal reg-hoist) | `#3733` | 1T `default` / `jcc32` | `step` | `7.026` [`7.015, 7.156`] / `6.975` | `0.7303×` / `0.7113×` | `1.97` (`46.2/31.6/16.7`) |
| `elimination` | `V6_in_ctx` (in-context loop) | `#3747` | 1T / 10T `default` | `step` | `7.587` / `8.472` | `0.7800×` *(−22%)* | `ld_blocks.store_forward 0.39×` |
| `elimination` | `Z` (Zorich batching vs `B`) | `#3696` + `cost-map` | scaled via i9 `B` | `step` (`batch`) | `10.99` (`17.83 / batch`) | `1.255×` vs `B` | `−33%` insns, `+51%` BrMiss |
| `elim_construct` | `master` / `V6` / `V6b` / `V6c` | `#3747` | 1T `default` | `strip` | `10.34` / `16.80` / `13.02` / `10.57` | `1.00` / `1.625` / `1.259` / `1.022` | `V6`: `1.80M` `memset@GLIBC` calls |
| `spelling` | `P0` (`Program::spell` base) | `#3733` | 1T `default` / `jcc32` | `row` | `1.599` / `1.590` | `1.0000×` | `1.44` (`31.0/38.4/25.7`) |
| `spelling` | `P6` (2× in-loop + AVX2 LONG) | `#3733` | 1T `default` / `jcc32` | `row` | `1.378` [`1.367, 1.387`] / `1.428` | `0.8621×` / `0.8986×` | `1.78` (`41.5/30.4/24.8`) |
| `spelling` | `P7` (2× in-loop + SSE2 LONG) | `#3733` | 1T `default` / `jcc32` | `row` | `1.491` [`1.476, 1.522`] / `1.462` | `0.9327×` / `0.9197×` | `1.79` (`41.8/29.6/25.4`) |
| `spelling` | `T0` (`out_tail_tour` base) | `#3733` | 1T `default` / `jcc32` | `row` | `1.542` / `1.553` | `1.0000×` | `2.05` (`48.1/30.1/18.9`) |
| `spelling` | `T5` (outlined LONG + AVX2) | `#3733` | 1T `default` / `jcc32` | `row` | `1.407` [`1.371, 1.419`] / `1.407` | `0.9125×` / `0.9053×` | `1.92` (`46.1/30.9/20.2`) |
| `settled_walk` | `m3` 1T (`chase+spell_settle`) | `distillate-i9` | 1T `default` (25 reps) | `row` (`m, long`) | `3.273` [`3.242, 3.292`] *(min `3.141`)* | OLS `R² = 0.9883` | `2.111 ± 0.076` `/row` + `15.67 ± 1.81` `/long` |
| `settled_walk` | `m3` 10T (`chase+spell_settle`) | `distillate-i9` | 10T `default` (25 reps) | `row` (`m, long`) | `4.490` [`4.442, 4.545`] *(min `3.545`)* | OLS `R² = 0.9838` | `2.577 ± 0.103` `/row` + `14.11 ± 2.45` `/long` |

---

## 2. Floor Prices, Headroom Table, and Paths to 10 GB/s

For each major stage we estimate the **lowest plausible microarchitectural floor price at fixed abstract counts** on the i9-10900K (Skylake/Comet Lake 4-wide core, `5.294 GHz` 1T / `4.881 GHz` 10T) from three independent physical bounds:
1. **`llvm-mca` / core projector** (`research/explorations/core-projector/calibration/i9-1t-default.txt` and the 2026-12-19 hot-loop-chain screens): Skylake port RThroughput, loop-carried register/dependency chains, and irreducible branch mispredictions.
2. **Measured kernel benches** (`#3733`: `V3` `6.88 ns/step`, `P6` `1.38 ns/row`, `hot-loop-chain-settle-crc` Skylake Port-5 `14.0 cyc / 64 B`).
3. **i9 latency curve + cache footprint** (`research/distillate/results/i9-l3-curve.tsv` and `footprint-233.tsv`): for `chase_or_walk`, `1.158 loads/row` with `miss@32KiB = 37.63%`, `miss@256KiB = 14.99%` gives serial load latency `3.11 ns/row` (1T, `L2 = 2.27 ns`, `L3 = 10.7 ns`) and `5.60 ns/row` (10T, `L2 = 3.91 ns`, `L3 = 22.9 ns`); divided by `6` effective LFB lanes (near Skylake's 12-LFB ceiling) gives `0.52 ns/row` (1T, tying the `2.71 cyc/row = 0.51 ns/row` port-6 core floor) and `0.93 ns/row` (10T, L3-latency-bound).

### 2.1 Stage-by-stage headroom table: `count × (price − floor)` on Wikidata ×4 (`838.80 MB`)

| Stage | Unit | 1T price / floor (`ns`) | **1T headroom** (`ms` / share of `1120.2 ms`) | 10T price / floor (`ns`) | **10T CPU headroom** (`ms` / share of `1036.8 ms`) | Floor derivation (core projector / kernel / latency curve) |
|---|---|---:|---:|---:|---:|---|
| **`spell_settle_bundle`** | `row` (`m`) | `3.59` / `1.09` | **265.7 ms (23.7%)** | `2.19` / `1.18` | **106.5 ms (10.3%)** | L1-tiled `spell_settle` (`-169 ms` on 1T alone) + `P6`/`T5` spelling (`4.05 cyc/row` incl. `LONG` branch; `llvm-mca` `2.05`) + Skylake p5 settle-CRC (`14 cyc/64 B = 1.73 cyc/row`) |
| **`elimination`** | `step` | `9.73` / `4.91` | **51.4 ms (4.6%)** | `10.86` / `5.33` | **59.1 ms (5.7%)** | `#3733` `V3` already `6.88 ns/step`; `llvm-mca` `V6` RThroughput `13.0 cyc` + `~13 cyc` irreducible mispredicts = `26.0 cyc/step` |
| **`pass1`** | `mtf_run` | `1.82` / `0.98` | **54.5 ms (4.9%)** | `1.87` / `1.07` | **52.7 ms (5.1%)** | `llvm-mca` thin path `4.28 cyc/iter` (`3.97 cyc/run`) + inlined `5%` thick runs, dropping `out.resize` zero-fill (`5.20 cyc/run`) |
| **`huffman_scan`** | `huff_sym` | `1.27` / `0.85` | **41.5 ms (3.7%)** | `1.45` / `0.93` | **52.2 ms (5.0%)** | Core projector `0.539 cyc/B = 4.53 cyc/sym` (hard 4-lookup chain `29 cyc / 8.32 syms = 3.49 cyc/sym`; `+22–30%` run boundary) |
| **`chase_or_walk`** | `row` (`m`) | `1.25` / `0.51` | **78.6 ms (7.0%)** | `1.39` / `0.93` | **48.6 ms (4.7%)** | Core projector p6 `2.71 cyc/row` (`0.51 ns` 1T) vs `i9-l3-curve` (`miss@256K = 15.0%`, `5.60 ns/row / 6` LFB lanes = `0.93 ns` 10T) |
| **`mtf_rle2`** | `mtf_run` | `1.68` / `1.27` | **27.0 ms (2.4%)** | `1.88` / `1.38` | **32.9 ms (3.2%)** | Already `80.3%` Retiring / `5.1%` BE on i9; Skylake `llvm-mca` 3-shuffle `V3` `7.24 cyc/lit = 6.72 cyc/run` (hard p5 `4.45 cyc/run`) |
| **`wiring`** | `row` (`m`) | `0.39` / `0.20` | **20.3 ms (1.8%)** | `0.45` / `0.22` | **25.2 ms (2.4%)** | `42.0%` BadSpec (`12.5%` BrMiss) on i9; removing mispredict stall leaves `1.05 cyc/row` |
| **`elim_seal`** | `band` | `10.34` / `5.46` | **16.1 ms (1.4%)** | `11.54` / `5.92` | **18.6 ms (1.8%)** | Core projector `Narrow>@49e3a` `28.9 cyc/band` register-chain bound |
| **`elim_construct`** | `strip` | `10.34` / `7.18` | **9.5 ms (0.9%)** | `11.54` / `7.79` | **11.3 ms (1.1%)** | Core projector `60.4 cyc/strip` (`9.4 cyc` mispredicts); fill-free direct-store arena floor `38 cyc/strip` |
| **Total (fixed counts)** | — | — | **564.8 ms (50.4%)**<br>Floor: **554.1 ms (1.51 GB/s)** | — | **407.1 ms (39.3%)**<br>Floor: **653.3 ms CPU (12.84 GB/s ideal)** | Overhead + `fallback_bwt` held fixed (`37.9 ms` 1T; `29.5 ms` + `23.9 ms` `magic_scan` 10T) |

### 2.2 What combination of stages reaches 10 GB/s on Wikidata ×4?

**Target:** `838.80 MB / 10 GB/s = 83.88 ms` wall time on the 10-core i9-10900K.

1. **Step 0 (mandatory architectural precondition): Parallelize scanning + keep L1-tiled `spell_settle` and recycled buffers.**
   - In shipped `10t_stream` (`149.16 ms`, `5.62 GB/s`), the single scanner core takes `147.4 ms` wall. Even at its hard core-projector floor (`92.5 ms`), a single scanner thread **cannot** reach `83.88 ms`.
   - Conversely, shipped `10t_direct` (`193.56 ms`, `4.33 GB/s`) already parallelizes scanning (`magic_scan 23.9 ms + huffman_scan 142.4 ms` across 10 cores) but pays `+214 ms` extra in `spelling` and `+34 ms` in `wiring` from demand-zeroing fresh output pages and unfused `rle1`/`crc`.
   - **Composing `10t_direct`'s parallel scan with `10t_stream`'s fused `spell_settle` + recycled worker buffers (`10t_par_fused`)** gives **`1,058.1 ms` active CPU → `105.8 ms` ideal wall (`110.0 ms` at 4% tail/sync = `7.62–7.93 GB/s`)** with **zero new per-stage kernels**.

2. **Closing the remaining `219–261 ms` CPU gap (`1,058.1 ms → ≤ 838.8 ms` ideal / `≤ 796.9 ms` with 5% tail/sync margin):**
   - **Path A (Pure fixed-count microarchitecture — feasible in theory, very tight in practice):** Requires capturing **64% of all fixed-count headroom simultaneously** — e.g. hitting the floor on the top 4–5 stages (`spell_settle` `106.5` + `elimination` `59.1` + `pass1` `52.7` + `huffman_scan` `52.2` = **`270.5 ms`** → `787.6 ms` CPU → `82.7 ms` wall = **`10.14 GB/s`**). Known implemented kernels alone (`V6b` + `P6`/`T5` + `settle V6` ≈ `40 ms` CPU) only reach **`~8.2 GB/s`** on `10t_par_fused`.
   - **Path B (Hybrid microarchitecture + algorithmic reduction in `m` — the realistic path to `≥ 10 GB/s`):** Because `m` (`tour_len`) drives `wiring` (`48.1 ms`) + `chase_or_walk` (`147.7 ms`, superlinearly via L2→L3 spill) + `spell_settle` (`231.7 ms`) = **`427.5 ms` of 10T CPU (40.4%)**, any **cheap** algorithmic cut of `−35%` to `m` (costing `≤ 25 ms` extra CPU, i.e., NOT naive `LIMIT < 16` or strip-exploding fanout-1!) saves **`~155 ms` of 10T CPU** (including L3 relief). Combined with **achievable microarchitectural wins** (~50% of headroom on `spell_settle` via `P6` + literal-streak fusion `55 ms`, `V6b`+hoisted `elimination` `35 ms`, zero-fill-free `pass1` `30 ms`, `wiring` BadSpec fix `15 ms` = `135 ms`), total CPU drops by **`265 ms`** to **`793 ms` → `83.3 ms` wall (`10.07 GB/s`)**.

---

## 3. Planner Tool (`research/cost-map/plan.py`) and Retrospective Validation

`research/cost-map/plan.py` implements the calibrated i9-10900K planner across all five execution modes (`1t`, `1t_fused`, `10t_stream`, `10t_direct`, `10t_par_fused`) and both builds (`default`, `jcc32`).

- **Inputs:**
  - Count deltas via CLI (`--delta m=-20% --delta steps=+30%`), a 233-block count-harness TSV (`--counts-tsv`), or a Lean `Cost.lean` JSON export (`--lean-json`).
  - Price deltas via CLI (`--price-delta elimination=0.78x`), absolute prices (`--price-abs`), or calibrated named implementations (`--impl elimination=V6_in_ctx --impl elim_construct=V6b --impl spelling=P6`).
- **Outputs:** Predicted full-decode wall time with 95% CI, predicted GB/s, per-stage diff, binding station (`scanner` vs `workers` vs `all_cores`) with `κ = ∂wall/∂W`, and for every count-changing idea the **break-even price ratio** (`S_gross / C_added` for count tradeoffs, or `old_count / new_count` maximum unit-price multiplier for pure count reductions).
- **Verification:** `python3 research/cost-map/test_plan.py` passes all 6 unit/CLI checks.

### Retrospective validation (`plan.py validate`)

| Measured change | Mode / Scope | Predicted ratio | Actual measured ratio | Break-even / Diagnosis | Verdict |
|---|---|---:|---:|---|---|
| **Zorich (`#3696`) — naive batch count** | elim kernel (`Z / B`) | `0.6162×` *(−38.4%)* | **`1.246×`** (VM) / **`1.273×` def, `1.254×` jcc32** (`#3696`) | Break-even: new batch price must be **`≤ 1.623×`** step price; actual batch is **`2.02–2.07×`** (unchanged `puts` + `prev` scans + `+0.246/step` mispredicted run exits) | **Expected naive failure; break-even flags why** |
| **Zorich (`#3696`) — calibrated `Z` impl** | elim kernel (`Z / B`) | `1.2550×` | `1.2640×` *(def/jcc32 mid)* | Captures actual binding-resource cost (`+0.7 pp` error) | **MATCH** |
| **V6 (`#3733` kernel-only → 1T decode)** | `1t_fused` wall (i9) | `0.9706×` *(−2.9%)* | `0.9939×` [`0.9842, 1.0036`] wall / `0.9974×` cyc | Overpredicts by **2.3 pp** because isolated kernel bench omitted `elim_construct` (`+62.5%` from `1.80M` `memset` calls + asserts) | **Exposes kernel-bench blind spot** |
| **V6 in context (`#3747`, loop + construct)** | `1t_fused` (i9 def) | **`0.9965×`** | **`0.9974×`** [`0.9955, 0.9994`] cyc / **`0.9939×`** wall | Loop `−22.0%` + `elim_construct +62.5%`; break-even construct tax is `+57%` | **MATCH (0.09 pp vs i9 cycles)** |
| **V6 in context (`#3747`, 10T stream)** | `10t_stream` wall (i9) | **`1.0000×`** | **`0.9958×`** [`0.9577, 1.0353`] wall (`0.9981×` CPU) | Scanner binds (`κ = 0`); worker cut cannot reach wall | **MATCH (0 inside CI)** |
| **V6b direct stores (`#3747`, loop + construct)** | `1t_fused` | **`0.9845×`** | **`0.9860×`** VM stage net (`0.970× [0.951, 0.991]` wall) | Direct stores drop construct tax `+62.5% → +25.9%` | **MATCH (0.15 pp vs stage net)** |
| **Fused settle (`1t` → `1t_fused`)** | 1T decode (i9) | **`0.8502×`** | **`0.8473×`** (`m3`-anchored) / **`0.8626×`** (`#3747` cyc) | L1-tiled `spell_settle` cuts `spelling+rle1+crc` by `−44%` cycles | **MATCH (0.29 pp vs `m3`)** |
| **Spelling `T5` (`#3733` → 1T decode)** | `1t_fused` | **`0.9851×`** | **`0.9790×`** [`0.957, 1.001`] (VM def; `~1.00` jcc32) | Within VM CI; confirms placement sensitivity caveat | **MATCH** |
| **Idea 4 fanout-1 (`#3654` actual counts)** | `1t_fused` | **`1.200×` SLOWER** | **LOST** decisively (`#3654` readback) | `m −18.5%`, `strips +150%`, `steps +150%`; added work must be `≤ 0.25×` base price to break even | **MATCH DIRECTION** |
| **Residual elim `LIMIT 1→0` (row 140)** | `1t_fused` C+E | **`2.41×`** (cost/saving `13.7×`) | **`1.59×`** C+E (cost/saving **`8.26×`**) | Break-even: construction must be `≤ 0.073×` base price | **MATCH (STOP)** |

**Lesson from validation:** Whenever an idea is described by its complete multi-stage count and price changes, the planner matches physical i9 measurements to **0.1–0.3 pp**. Both historical failures (`Zorich` and `V6` naive kernel projection) come from pricing a *partial* proxy (batch count instead of binding work; loop kernel without arena construction), and the planner's break-even output flags both before implementation.

---

## 4. Parameter Sweep on Paper: `LIMIT` (Elimination Depth) × `INLINE` (Inline Limit)

Using a throwaway worktree (`research/cost-map/sweep_params.py`, zero `src/` edits), we ran `Kernel::construct_capped` across all **233 Open Wikidata blocks** for all `13` settings of `LIMIT ∈ {2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 32, 48, 64}` and recorded exact per-code word-length histograms for all `8` settings of `INLINE ∈ {4, 8, 12, 16, 24, 32, 48, 64}` (`104` grid points, `3,029/3,029` exact `sum(word_len) == n` checks; `L=16, I=16` matches `block-costs.tsv` to the exact integer on `m = 26,567,581`, `strips = 755,021`, `steps = 2,668,970`, `bands = 827,858`, `bands_long = 106,866`).

### 4.1 Elimination-depth sweep (`LIMIT` at `INLINE = 16`, Wikidata ×4)

We evaluate both pure linear count scaling and the **physically calibrated model** that adds `cost-map`'s measured `chase_or_walk` L2→L3 working-set elasticity (`m^1.42` on 1T from `cost-map`'s `−42.1%` intercept, `m^1.60` on 10T under shared L3 contention, confirmed by `packed32-limit-l2-overlay-open`'s Callgrind `L2 DLmr` rising `+74.8%` from `L=16` to `L=32` while `m` rises only `+27.4%`):

| `LIMIT` | `m` (M) | `strips` (k) | `steps` (M) | `long%` (`I=16`) | `1t_fused` (`ms`) | `10t_par_fused` (`ms`) | Pred `C+E` (`1t_fused`) | Measured `rauzy-census` (Nov 24 bidi) | Measured `packed32` (Dec 4 fwd 1T) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 14.06 | 2,688.2 | 9.01 | 8.43% | 1,331.1 | 153.40 | `1.562×` | `1.308×` | — |
| 4 | 17.06 | 1,814.3 | 6.20 | 7.67% | 1,131.0 | 130.42 | `1.266×` | `1.096×` | `1.180×` (`900.3 ms`) |
| 8 | 20.39 | 1,285.9 | 4.37 | 7.22% | 1,019.7 | 117.66 | `1.101×` | `1.018×` | `1.071×` (`817.0 ms`) |
| 12 | 24.02 | 931.8 | 3.26 | 6.76% | 969.6 | 112.03 | `1.027×` | `1.005×` | `1.015×` (`774.1 ms`) |
| **16 (shipped)** | **26.57** | **755.0** | **2.67** | **6.43%** | **951.3** | **110.04** | **`1.000×`** | **`1.000×` (opt)** | **`1.000×` (`762.7 ms`, 10T L3 opt)** |
| **20** | 28.65 | 641.9 | 2.30 | 6.13% | **944.8** *(−0.69%)* | **109.41** *(−0.57%)* | **`0.990×`** | — | `1.008×` (`768.9 ms`) |
| 24 | 30.78 | 547.5 | 2.00 | 5.81% | 945.1 | 109.62 | `0.991×` | `1.038×` | `0.997×` (`760.7 ms`) |
| 32 | 33.85 | 437.9 | 1.64 | 5.33% | 949.7 | 110.37 | `0.998×` | `1.071×` | `0.989×` (`754.2 ms`, 1T opt) |
| 48 | 38.41 | 322.8 | 1.22 | 4.78% | 971.0 | 113.41 | `1.029×` | — | — |
| 64 | 41.57 | 266.0 | 1.01 | 4.43% | 993.0 | 116.52 | `1.062×` | `1.169×` | — |

### 4.2 Inline-limit sweep (`INLINE` at `LIMIT = 16`, Wikidata ×4)

| `INLINE` | `long_spells` (M) | `long%` | Mean `inline+lens` KiB | Mean `spelling` KiB | `1t_fused` pure count (`ms`) | `1t_fused` L1d+width (`ms`) | `10t_par_fused` L1d+width (`ms`) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 4 | 3.222 | 12.13% | 8.1 | 32.8 | 1,023.4 | 1,010.5 | 116.11 |
| 8 | 2.287 | 8.61% | 14.6 | 31.2 | 979.5 | 966.5 | 111.16 |
| 12 | 2.015 | 7.58% | 21.0 | 30.0 | 965.8 | 960.6 | 110.66 |
| **16 (shipped)** | **1.708** | **6.43%** | **27.5** *(med 18.0)* | **28.7** | **951.3** | **951.3** | **`110.04` (opt)** |
| 24 | 1.347 | 5.07% | 40.4 *(>32K L1d)* | 27.7 | 934.8 | **948.4** *(−0.31%)* | 110.26 |
| 32 | 1.242 | 4.67% | 53.4 *(>32K L1d)* | 27.0 | 929.7 | 949.9 | 110.73 |
| 48 | 0.952 | 3.58% | 79.3 *(2.5× L1d)* | 25.3 | 916.1 | 960.0 | 112.05 |
| 64 | 0.661 | 2.49% | 105.2 *(3.3× L1d)* | 23.5 | 902.8 | 961.9 | 112.34 |

### 4.3 Does the predicted optimum match the measured sweeps?

**Yes — with two sharp architectural insights:**
1. **`LIMIT = 16` matches both measured sweeps, and the planner explains why the optimum shifted slightly right between Nov 24 and Dec 4.** On modern forward-chase + fused-settle i9 prices, the planner puts the continuous trough at `LIMIT = 16..24` (`L=20` is `−0.57%` on 10T, `−0.69%` on 1T — inside measurement noise). Crucially, `pass1`'s `process_chunk_slot8_avx2` relies on `w <= 16` fitting in a single 32-byte AVX2 store (`16 × u16`); raising `LIMIT` above `16` breaks that single-YMM store and erases the sub-1% paper gain. Meanwhile, lowering `LIMIT < 16` loses steeply on both paper and hardware (`L=8`: `+7.2%`, `L=4`: `+18.9%`), matching `rauzy-census/results-2`, `opencells-text-rn-dissection`, and `packed32-limit-l2-overlay-open`.
2. **`INLINE = 16` is the exact 10T optimum once L1d capacity is priced (and a pure-count model misses it!).** Without L1d spill and copy-width pricing, a pure-count model picks `INLINE = 64` (`−5.1%`). Including Skylake's 32 KiB L1d (`20 KiB` available for `inline+lens` alongside the 8 KiB settle tile and stack) and SIMD copy width (`16 B` = one XMM `movups`, `32 B` = one YMM, `64 B` = two YMMs) moves the optimum squarely back to **`INLINE = 16`** on 10T (`110.04 ms`, where mean `inline+lens` is `27.5 KiB` / median `18.0 KiB`, right under L1d, vs `53.4 KiB` spilling L1d at `INLINE = 32`) and flat within `0.3%` across `16..24` on 1T.

---

## 5. Model-Suggested Ideas: Cost-Aware 10T Scheduling and Per-Block Strategy Choice

Both ideas were evaluated directly on the 233 Open / 431 total Wikidata blocks (`1,724` blocks on Wikidata ×4) using calibrated per-block i9 10T timings anchored to `distillate-i9` `m3` `default-w10` (`research/cost-map/simulate_scheduling.py`, `research/cost-map/results/scheduling-and-strategy.json`).

### 5.1 Cost-aware block scheduling (costliest first within the reorder window)

Across the 233 Open blocks on 10T `10t_par_fused`, per-block total time is **`min = 0.660 ms`, `median = 1.023 ms`, `mean = 1.103 ms`, `p90 = 1.490 ms`, `max = 1.940 ms` (`max/mean = 1.76×`, `CV = 0.218`)**, interspersed with 198 tiny non-Open runts (`~0.001 ms`). Discrete-event simulation of the actual production reorder windows (`SLOTS_PER_THREAD * 10 = 40` in `src/parallel.rs`; `WINDOW_PER_WORKER * 10 = 40` in `src/placed/contiguous.rs`):

| Mode & Corpus | Policy | Window `W` | Makespan (`ms`) | Ideal `sum/P` (`ms`) | Tail (`ms` / `%`) | **Gain vs FIFO** |
|---|---|---:|---:|---:|---:|---:|
| **`10t_stream`** (×4, 1 scan + 8 wkr) | FIFO / LPT whole / 2-phase LPT(`m`) | 40 | `145.78` / `145.78` / `145.78` | `107.9` (wkr) | `1.00` (after scan) | **`+0.000%`** |
| **`10t_direct`** (×4, `placed::contiguous`) | FIFO vs LPT(`m`) on `Work::Finish` | 40 | `131.49` vs `131.48` | `130.84` | `0.65` → `0.64` | **`+0.008%`** |
| **`10t_par_fused`** (×4, 10 cores) | FIFO | 40 | `103.70` | `102.88` | `0.82` (`0.79%`) | baseline |
| **`10t_par_fused`** (×4, 10 cores) | 2-phase LPT using `m` after elim | 40 | `103.70` | `102.88` | `0.82` (`0.79%`) | **`+0.000%`** |
| **`10t_par_fused`** (×4, 10 cores) | Whole-block LPT (costliest first in `W`) | 40 | `106.03` | `102.88` | `3.16` (`2.98%`) | **`−2.254%` (WORSE: HoL stalls!)** |
| **`10t_par_fused`** (×4, 10 cores) | **Global unbounded LPT ceiling** | `∞` | `103.29` | `102.88` | `0.41` (`0.40%`) | **`+0.390%` (hard ceiling)** |
| `10t_par_fused` (×4, ±15% MC jitter, 200×) | 2-phase LPT(`m`) / whole LPT vs FIFO | 40 | FIFO tail med `0.69%` (p95 `0.91%`) | — | — | **`+0.00%`** / **`−4.05%`** |
| `10t_par_fused` (**1×**, 431 blks) | 2-phase LPT(`m`) / global LPT ceiling | 40 / `∞` | `26.55` / `26.16` | `25.72` | `0.83` / `0.44` | `+0.000%` / `+1.473%` |
| `10t_par_fused` (**`w00`**, 37 blks) | 2-phase LPT(`m`) / whole LPT | 40 | `3.026` / `2.882` | `2.216` | `0.81` / `0.67` | `+0.000%` / `+4.750%` |

**Why cost-aware scheduling fails the 2% gate (three independent reasons):**
1. **Hard mathematical ceiling:** On Wikidata ×4 (`932` Open blocks = `93` blocks/core), the *entire* FIFO makespan tail above the lower bound `sum/10` is only **`0.82 ms` (`0.79%`)** (`0.69%` median under ±15% jitter), and even an omniscient unbounded global LPT oracle saves at most **`+0.39%` (`0.40 ms`)**.
2. **Two-phase `m`-based scheduling has zero queue depth to reorder:** When a worker finishes elimination on block `i`, its own Phase 2 (`wiring + chase + spell_settle`) is immediately runnable; without artificially stalling workers to batch a queue of post-elimination blocks, `p2_ready` never accumulates multiple blocks, yielding **`+0.000%`** (`+0.008%` in `placed::contiguous`).
3. **Naive LPT inside a finite ordered window regresses (`−2.25%` to `−4.05%`):** Picking heavy blocks ahead of `front` inside `[front, front + 40)` starves `front`, causing head-of-line window stalls! (Only tiny `~20`-Open-block streams like `w00` have a `~4.7%` whole-block LPT tail, and even there `m`-based post-elimination LPT saves `0.0%`.)

**Gate decision (Owner Item 5):** Predicted 10T gain on Wikidata ×4 is **`0.00%` realistic (`≤ 0.39%` theoretical ceiling) < `2.0%`**. **Not prototyped in `src/`, no i9 test queued.**

### 5.2 Per-block strategy choice headroom

| Per-block choice | Zero-cost oracle gain vs shipped `(L=16, I=16)` | Oracle gain vs best fixed setting | Why headroom is small |
|---|---:|---:|---|
| Per-block `LIMIT ∈ {2..64}` at `I=16` | `1.44%` (1T) / `1.57%` (10T CPU) | **`0.78%` (1T) / `0.96%` (10T CPU)** | Most blocks cluster in `L=20..32` (`203/233` blocks); breaking `w <= 16` AVX2 `pass1` + dispatch cost erases the `< 1%` gain. Matches `rauzy-census/results-2`'s measured `1.45%` fixed-forward oracle (STOP). |
| Per-block 2D `(LIMIT, INLINE)` | `2.77%` (1T) / `1.79%` (10T CPU) | **`~0.8–1.2%`** before dispatch/table overhead | On 10T, L1d pressure pins `160/233` blocks to `INLINE = 16` anyway; maintaining multi-width spellers adds I-cache and branch tax. |
| Per-block routing (`Open` vs `Segmented`) | **`< 0.1%`** | **`< 0.1%`** | Only `2/233` Open blocks have `m/n >= 0.25` (max `0.2573`, median `0.1133`); `232/233` exceed `256 KiB` L2, so Open wins uniformly across the admitted 233 blocks. |
| Per-block spelling kernel by `long%` | **`< 0.2%`** | **`< 0.2%`** | `long_spells / m` has narrow spread (`4.25%–8.60%`, CV `0.187`); `P6`/`T5` dominate uniformly. |

**Conclusion:** Per-block strategy choice has **`< 1%` net headroom** on Wikidata Open blocks — not worth pursuing.

---

## 6. Ranked List: Where to Work Next (Ordered by Path to 10 GB/s on Wikidata ×4)

Ranked strictly by **predicted 10T wall-time impact on Wikidata ×4** (`5.62 → 10.0+ GB/s`), with 1T impact and feasibility from the price/floor/headroom tables:

| Rank | Direction | Mechanism / Lever | Predicted 10T ×4 impact (`GB/s` / wall) | Predicted 1T ×4 impact | Why it ranks here |
|---:|---|---|---:|---:|---|
| **1** | **Parallel scan + fused `spell_settle` + recycled buffers (`10t_par_fused`)** | Combine `10t_direct`'s parallel scanning (`magic_scan` + `huffman_scan` on 10 cores) with `10t_stream`'s L1-tiled `spell_settle` and zero-page-fault buffer recycling (eliminating both the `147.4 ms` single-scanner wall and `10t_direct`'s `+214 ms` page-fault tax). | **`5.62 → 7.62–7.93 GB/s`** (**`−39 to −43 ms`**, **`−26%` to `−29%`** wall) | n/a *(1T fused below)* | **Single biggest lever in the entire repo** — unlocks `κ = 0 → 0.104` so every worker optimization reaches 10T wall, using already-shipped per-stage kernels. |
| **2** | **1T fused `spell_settle` (`1t` → `1t_fused`)** | Route `mibz2::decode` (1T) through L1-tiled `spell_settle` instead of separate `spelling + rle1 + crc` (cold 900 KiB L3/DRAM re-streams). | `0%` *(already in `10t_stream`)* | **`−169 ms` (`−15.1%`, `0.75 → 0.88 GB/s`)** | Largest single 1T gain (`265.7 ms` total bundle headroom); zero change to abstract counts. |
| **3** | **Cheap algorithmic cut in `m` (`tour_len`)** | Reduce retained rows `m` by `25–40%` **without** exploding `strips`/`steps` (planner break-even: added construction CPU must stay **`≤ 0.35–0.50×`** the `m`-side savings; rules out `LIMIT < 16` and naive fanout-1). Targets `wiring + chase + spell_settle` (`427.5 ms` = `40.4%` of 10T CPU) + L3 pressure. | **`+1.0 to +1.8 GB/s`** on `10t_par_fused` (`−100 to −160 ms` CPU at `−30..40% m`) | **`−10%` to `−16%`** | **Only algorithmic lever large enough to carry `10t_par_fused` comfortably past 10 GB/s** without hitting 65% of theoretical floor on every stage simultaneously. |
| **4** | **Spelling & `spell_settle` microarchitecture (`P6` / `T5` + literal-streak reduction)** | Land `P6` (`0.862×` default / `0.899×` jcc32 on `#3733`) inside `spell_settle` (keeping loop alignment fixed per `#3747`), plus attack the `15.7 ns/long_spell` and `81.6%` 1-byte literal storm (`106.5 ms` 10T CPU headroom — #1 per-stage floor gap). | **`+0.3 to +0.8 GB/s`** on `10t_par_fused` (`−25 to −80 ms` CPU) | **`−2.5%` to `−8%`** | Largest per-stage fixed-count headroom (`106.5 ms` on 10T); `P6` is already `#3733`-confirmed on i9. |
| **5** | **Elimination `V6b` + hoisted construction asserts** | Land `V6b` (direct stores instead of `memset`, pending `#3747` i9 readback) + hoist construction asserts (`V6c` ceiling: `−22%` loop, `+2%` construct); `59.1 ms` 10T CPU headroom. | **`+0.2 to +0.4 GB/s`** on `10t_par_fused` (`−20 to −35 ms` CPU) | **`−1.5%` to `−2.5%`** | Already implemented & verified (`#3747` B5-reviewed core); clean low-risk stackable win once `κ > 0`. |
| **6** | **Drop `pass1` buffer zero-fill + inline common thick runs** | Remove `out.resize(n + 16, 0)` zero-fill (`~23%` of `pass1` = `~28 ms` 10T CPU) and tighten `take_thick` call boundary (`52.7 ms` 10T CPU headroom). | **`+0.2 to +0.4 GB/s`** on `10t_par_fused` (`−25 to −40 ms` CPU) | **`−2.5%` to `−4%`** | Clean constant-overhead removal (`out` bytes are overwritten before read in Open). |
| **7** | **Wider-MLP `chase_or_walk` / L2-resident `links` + `wiring` BadSpec** | Push chase from 4 lanes (`3.15` eff.) toward 6–8 lanes / shrink `links` below 256 KiB L2 (`48.6 ms` 10T headroom), and cut `wiring`'s `42%` BadSpec (`25.2 ms` 10T headroom). | **`+0.2 to +0.5 GB/s`** on `10t_par_fused` (`−25 to −55 ms` CPU) | **`−3%` to `−7%`** | Directly attacks the `56%` BE chase stall and `42%` BS wiring stall; stacks directly with any `m` cut. |
| **— (Skip)** | **Cost-aware 10T scheduling, per-block `LIMIT`/`INLINE` strategy, `mtf_rle2` micro-tuning, single-stream Huffman tweaks, Zorich batching** | All screened by planner & hardware evidence. | **`< +0.05 GB/s`** (`0.0%`–`0.4%`, or regressions) | **`< 1%`** or negative | Screened out: `mtf_rle2` is `80.3%` Retiring; single-stream Huffman sits on its bit-buffer chain; scheduling tail is `< 0.8%`; per-block oracle is `< 1%`. |

---

## 7. Artifacts and Reproducibility

- **Calibration script & tables:** `research/cost-map/calibrate_i9.py` → `research/cost-map/results/{i9-prices.json,i9-floors.json}`.
- **Planner tool & tests:** `research/cost-map/plan.py`, `research/cost-map/test_plan.py` → `research/cost-map/results/retrospective-validation.json`.
- **233-block `LIMIT` × `INLINE` parameter sweep:** `research/cost-map/sweep_params.py` (throwaway worktree only; zero `src/` edits) → `research/cost-map/results/{param-sweep-blocks.tsv,param-sweep-grid.tsv,param-sweep-summary.json}`.
- **10T scheduling & per-block strategy simulation:** `research/cost-map/simulate_scheduling.py` → `research/cost-map/results/scheduling-and-strategy.json`.
