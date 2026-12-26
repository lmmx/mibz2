# Whole-Call Pricing Model and Exact Composition Frontier (v0.5.38)

**Investigation:** `decoder-composition--whole-call-pricing-0538`
**Mechanism:** `whole-call-0538-composition-pricing`
**Target:** `decode_parallel` on fresh `wikidata-x4.bz2` (838,800,784 B, 204,786 4 KiB output pages, 932 Open blocks), 10 workers, Intel i9-10900K: **125.768 ms (6.669 GB/s) → 83.880 ms (10.00 GB/s)** (`-41.89 ms` gap).
**Baseline pins:** `v0.5.38` = `d89d109f5d5f`, post-`#4027` master = `a60552acc7de`.
**Active research checkpoints drawn on (not duplicated):**
- `claude/loving-goodall-dg1hv3` @ `396adb69` (`research/composition-probes/fresh-output-pay-once/`)
- `claude/quirky-hopper-j5ap9r` @ `e1a43808` (`research/explorations/compressed-front-end/`)
- `claude/focused-mayer-sr9l03` @ `b95d013c` (`research/uc-intermediate/`)

**Scope:** Research and modeling only. No release-policy changes, no reopening of held huge-page work, no hardware dispatch, no heavy CI, no production merges.

## Reproducibility

```sh
python3 research/composition-probes/whole-call-pricing-0538/model.py
python3 research/composition-probes/whole-call-pricing-0538/pareto.py
```

Outputs are written to `results/calibration.json` and `results/pareto.json`. All raw observations live in `data/archive.json` and `data/candidates.json` with exact repository/bundle provenance.

---

## 1. Contradictions Reconciled Across the Three Checkpoints

Rather than fitting coefficients to smooth over disagreements, we checked each discrepancy directly against archived i9-10900K bundles (`evidence.tar.gz` release archives `0.5.34→0.5.38`, `contended-first-touch`, `output-reuse`, `decode-into-r5`, `front-ranks-adopt`, `direct-prefault-128k-i9`, `i9-3604`):

| Disagreement | Checkpoint positions | Resolution from archived i9 data |
|---|---|---|
| **x1 → x4 marginal slope & occupancy** | `compressed-front-end` assumes `CPU/10.3`; `uc-intermediate` uses `0.385 ms wall / ms x1` (`4/10.39`); `OCCUPANCY.md` proves `0.5.38` `CPU_call >= 1190.48 ms` (proxy hole `4.948 ms`) | From `0.5.38` release `runs.jsonl`: `call_cpu_x4 ≈ 1208.32 ms`, `call_cpu_x1 ≈ 320.10 ms` → exact fixed/variable split **`C_fixed = 24.03 core-ms/call`**, **`C_var = 296.07 core-ms/x1`**. Marginal `W_eff = 10.0` (observed band `[9.80, 10.22]`), `dWall/dCPU_x1 = 0.400` (`uc-intermediate`'s `0.385` is `-3.7%` optimistic), and `gap_fresh = 4.94 ms (x4) / 4.39 ms (x1)` matches `OCCUPANCY.md`'s proxy holes (`4.948 / 4.446 ms`) to `< 0.06 ms`. |
| **DRAM traffic & hard E2 cap** | `uc-intermediate` applies a hard **102.0 ms (8.23 GB/s)** E2 cap from `0.5.35`'s `3.453 GB` (`4.117 B/B`); `fresh-output-pay-once` predicts `0.5.38` dropped to **2.70 GB [2.40, 3.30]**; `#4104` predicts **3.15 GB [2.70, 3.60]** | Unmeasured on `0.5.38` until `#4104` runs. E2 cap varies from **79.6 ms (10.53 GB/s)** at `2.70 GB` to **92.9 ms (9.03 GB/s)** at `3.15 GB` to **101.9 ms (8.23 GB/s)** at `3.453 GB` (85%-of-peak caps: `93.7 / 109.3 / 119.8 ms`). `uc-intermediate`'s 102 ms cap is stale if `#3940` cut DRAM traffic. |
| **CPU value of an evicted cache line (`3` vs `17–32 cyc/line`)** | `uc-intermediate`: `~3 cyc/line` (low-BW); `fresh-output-pay-once`: `17–32 cyc/line` (from `p4500` RFO microbenchmark and `reuse`) | **Nonlinear DRAM queueing resolves both.** In `contended-first-touch`: RFO cost/line rises smoothly with bandwidth: **`5.9–6.1 cyc/line`** at `1.0 GB/s` (w1), **`7.2–7.6`** at `3.8 GB/s` (w4), **`15.3–17.1`** at `16.3 GB/s` (w10 paced), and **`22–32+`** at `25–33 GB/s` (`decode-into` `+59.5 core-ms`, `reuse B|later` `+86.0 core-ms`). Both `low_bw` (`3–6`) and `high_bw` (`17–24`) regimes are retained as explicit bounds. |
| **Kernel fault cost `ck/flt` (`4,270` vs `5,308` cyc)** | `contended-first-touch` leaves `+1,038 cyc/flt` (`49 core-ms`) unnamed; `uc-intermediate` reports `+65–158 cyc/flt per GB/s` | **Pure linear BW scaling from `w=10` (`+90.9 cyc/flt per GB/s`) is REFUTED** by `micro-w4-sep-p0`: at `20.88 GB/s` (4 cores) it is only **`3,773 cyc/flt`** (slope `+8.1 cyc/flt per GB/s`). Fault cost is jointly governed by concurrency `W`, shared-VMA contention (`+135..+479 cyc/flt`), and DRAM saturation near peak. `insitu-8` (`189.7 ms`, `6.67 busy cores`, `st_walk/P = 26.50` vs `9.85` at 10T) is **not** a clean 8-worker cache-cliff point, explaining why `OM1`'s cache model contradicted it. |
| **Stage baseline mismatch** | `compressed-front-end/BUDGET.md` sums `par_fused_stages` (recycled output, AVX2 wiring, fused settle) + `12.5 ms` first touch | Real `0.5.38` `10t_direct` pays scalar `wire_fwd_edges_aa` (`~81.7 core-ms`), page-tape `memset` (`153.6 MB x4`), `252 core-ms` kernel faults (not `125`), and L3 displacement from fresh `0.88 MiB/block` output. |
| **Live-buffer bloat (`A2` #4104)** | `twm-LEDGER.md` counts **43 live Buffers** (`41.1 MiB` pending cap) on a 4-CPU VM running 10 threads | `fresh-output/pool-1.txt` shows 10 equal cores keep **10.5 mean / 13 max** (17 made) programs alive — cutting `A2`'s handoff-bloat relief ~2–3× relative to VM estimates, while its `153.6 MB x4` tape `memset` cut (`~1.0–1.3 ms`) remains real. |
| **Non-additivity (`worker-kernel-stack`)** | Naive addition sums single-arm gains | Measured i9 `pf_v6b` (`-2.17%`) + `pf_p6` (`-5.10%`) = `-7.27%` summed vs **`-4.71%` measured joint (`c = 0.648`)**; 4-arm sum `-13.89%` vs **`-8.65%` measured (`c = 0.623`)**. Model applies `c = 0.88` central, `[0.65, 1.00]` band for `>= 2` CPU mechanisms. |

---

## 2. Blind Calibration Results (`model.py`)

Trained **solely on 5 `0.5.35` rows** with physically constrained **`W_eff = 10.0`** (zero fitted slope DOF):
- `F = 1.142 µs/fault`, `R = 0.291 µs/populated page` (`22.2 cyc/line` at 4.89 GHz)
- `gap_base = 2.38 ms`, `gap_free = 1.93 ms` (serial scratch free), `gap_fresh_total = 4.31 ms`
- `train RMSE = 0.39 ms` (`max |err| = 0.52 ms`)
- *(Diagnostic rejected)*: unconstrained 3×3 OLS on 5 rows gave unphysical `gap_base = -4.52 ms` (`W_eff = 9.47`) from `cpu`/`keeps_scratch` collinearity and systematically missed every `#3940` and release-chain held-out row.

**Blind held-out validation — 15/16 WIN/STOP/NULL classifications correct:**

| Held-out i9 experiment | Outcome | Observed Δ (ms) | Predicted Δ (ms) | Error (ms) | OK? |
|---|---|---:|---:|---:|---|
| `front_ranks_3940_x4` | WIN | -10.30 | -10.53 | -0.23 | YES |
| `front_ranks_3940_x1` | WIN | -2.50 | -2.52 | -0.02 | YES |
| `front_ranks_3940_x8` | WIN | -21.60 | -21.65 | -0.05 | YES |
| `front_ranks_3940_distinct` | WIN | -57.40 | -56.95 | +0.45 | YES |
| `qbase_vs_fused_3604` | WIN | -13.73 | -13.46 | +0.27 | YES |
| `0.5.34 → 0.5.35` (release chain) | WIN | -5.88 | -5.95 | -0.07 | YES |
| `0.5.37 → 0.5.38` (release chain) | WIN | -10.27 | -10.13 | +0.15 | YES |
| `reuse_x4_BSW_later` | WIN | -21.58 | -21.02 | +0.56 | YES |
| `reuse_distinct_B_later` | WIN | -17.73 | -17.59 | +0.13 | YES |
| `reuse_distinct_BSW_later` | WIN | -24.00 | -22.75 | +1.25 | YES |
| `reuse_x4_B_later` | WIN | -14.56 | -17.38 | -2.82 | YES (BW ~33.2 GB/s nonlinear RFO) |
| `reuse_x4_S_later` | WIN | -5.87 | -3.57 | +2.29 | YES (kept scratch also cuts ~20 core-ms) |
| `reuse_distinct_S_first` | WIN | -6.07 | -3.13 | +2.95 | YES (same) |
| `qearly_Q3_vs_qbase_3604` | STOP | +1.32 | +1.45 | +0.13 | YES |
| `prefault_128k_stop` | STOP | +0.40 | +2.25 | +1.85 | YES |
| `width_queue_transfer_stop` | STOP | +0.23 | +0.51 | +0.28 | YES |
| `wide_symbol_front_3992_null` | NULL | 0.00 | 0.00 | 0.00 | YES |
| **`prefault_block_stop`** | **STOP** | **+5.00** | **-1.27** | **-6.27** | **NO (exposed contradiction)** |

**The 1/16 miss (`prefault_block_stop`)** is informative: unpaired median perf counters fell `-12.7 core-ms`, yet paired wall regressed `+3.4–5.0 ms` (`1.0249×` x4, `1.0312×` distinct), exposing unmodeled per-block `MADV_POPULATE_WRITE` / `mmap_lock` tail serialization. Any mechanism introducing blocking syscalls or global locks carries an unmodeled critical-path penalty outside aggregate CPU cycles.

---

## 3. Competing Controls & Quantitative Pareto Frontier (`pareto.py`)

Evaluating all 192 valid non-held, same-contract compositions (enforcing mutual exclusions `H81 ⊥ b2v9 ⊥ S_sparse`, precondition `LB64 ⇒ H81 ∨ b2v9`, overlap `c = 0.88 [0.65, 1.00]`, TAGE transfer `[0.5, 1.0] × 17.8 cyc`, and blended line cost `[3, 24] cyc/line`):

| Composition | `api_ms` | `[lo, hi]` | GB/s | ΔDRAM (GB) | E2@2.70 | E2@3.45 | `h06`% | B5? |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `0.5.38` baseline | 125.77 | — | 6.67 | 0.00 | 79.6 | 101.9 | 0.00 | no |
| Control: `#4104 A2` | 124.68 | [124.47, 124.89] | 6.73 | -0.07 | 77.4 | 99.7 | 0.00 | no |
| Control: `#4100 S_sparse` | 124.57 | [124.31, 124.83] | 6.73 | +0.01 | 79.9 | 102.2 | -1.32 | no |
| Control: `#4105 H81` | 122.80 | [122.06, 123.51] | 6.83 | -0.05 | 78.2 | 100.4 | -2.19 | no |
| Control: `#4106 b2v9` | 122.60 | [121.80, 123.39] | 6.84 | -0.01 | 79.2 | 101.4 | -2.42 | no |
| Control: `#4105 H81+LB64` | 121.94 | [120.02, 123.87] | 6.88 | +0.04 | 81.0 | 103.2 | -1.63 | YES |
| **New: `A2 + b2v9` (100% safe)** | **122.02** | **[120.50, 123.65]** | **6.87** | **-0.09** | **77.0** | **99.2** | **-2.42** | **no** |
| **New: `b2v9 + LB64` (unbuilt)** | **121.76** | **[119.76, 123.79]** | **6.89** | **+0.08** | **82.0** | **104.2** | **-1.86** | **YES** |
| **New: `A2 + b2v9 + LB64`** | **120.81** | **[118.46, 123.22]** | **6.94** | **+0.01** | **79.8** | **102.0** | **-1.86** | **YES** |
| `A2 + b2v9 + links_hosted` | 122.12 | [119.47, 124.43] | 6.87 | **-0.55** | **63.6** | **85.8** | -2.22 | YES |
| All non-held safe (no `A1`) | 120.48 | [117.45, 123.55] | 6.96 | -0.09 | 77.0 | 99.2 | -2.42 | no |
| All non-held + `A1` (no B5) | 115.33 | [110.25, 120.63] | 7.27 | -0.01 | 79.2 | 101.4 | -2.42 | no |
| MAX non-held (`+B5 +A1`) | 114.21 | [107.18, 120.98] | 7.34 | -0.38 | 68.6 | 90.8 | -1.66 | YES |
| *Counterfactual: MAX + 2 MiB (HELD)* | *98.77* | *[88.14, 113.42]* | *8.49* | *-0.03* | *78.9* | *101.1* | *-1.66* | *YES* |
| *Counterfactual: MAX + reuse API* | *95.10* | *[86.72, 109.45]* | *8.82* | *+0.60* | *97.5* | *119.7* | *-1.86* | *YES* |

**Key findings on the competing controls:**
1. **`A2 + b2v9`** matches `#4105 H81+LB64` on Wikidata x4 (`122.02` vs `121.94 ms`) with **zero new `unsafe`**, **better `h06` (`-2.42%` vs `-1.63%`)**, and **lower DRAM traffic (`-0.09` vs `+0.04 GB`)**.
2. **`LB64`** carries a hidden **`+481k DLmr` x1 (`+123 MB` x4 read misses!)** and **`+344k Bcm` x1** cost in Callgrind that narrows its incremental gain over `H81` in high-BW regimes (`-1.64 ms` low-BW → `-1.12 ms` high-BW) and regresses `h06` (`+0.56%`) without runtime gating.
3. **`links_hosted`** shrinks from `-0.9 ms` (`replay-1.txt`) to **`+0.11 ms [-1.03, +1.20]`** once `pool-1.txt` (`-2,701` DRAM lines vs `+5,636` L3 hits) and slot-prediction overhead are charged, **but** remains Pareto-optimal on the `(api_ms, dDRAM)` plane (`-0.55 GB` with `A2`, cutting `E2_3.45` from `101.9` to `85.8 ms`).
4. **`S_sparse` (`#4100`)** is strictly dominated by `H81` and `b2v9` and mutually exclusive with both.

---

## 4. Where the Remaining Gap to 83.88 ms Must Come From (Reopening Predicates)

**No composition of currently open or drafted non-held mechanisms reaches 83.88 ms:**
- Best non-held same-contract stack (`MAX non-held`): **114.21 ms [107.18, 120.98]** → leaves **30.33 ms (`303 core-ms`)**.
- Even adding owner-held `2 MiB output pages`: **98.77 ms** → leaves **14.89 ms (`149 core-ms`)**.
- Even adding contract-change `output reuse API`: **95.10 ms** → leaves **11.22 ms (`112 core-ms`)**, and hits **E2 bandwidth saturation (`+0.60 GB` RFO reads)** if `0.5.38` exceeds `2.8 GB`.

The missing **~30 ms** (`~11–15 ms` even with owner levers) **cannot** come from pure scheduling (`OCCUPANCY.md` hard ceiling `6.69 ms`), tape/memset (`~1.1 ms`), or incremental strip/wiring tuning (`~3 ms`). It requires **at least two** of:
1. **Fresh-output page cost** (`~23.4 ms` kernel faults + `~4.4 ms` fresh-line user): owner-held `2 MiB` pages (only if owner's three conditions are met AND i9 clearing rate + fragmentation are measured) OR contract-change output reuse.
2. **Compressed front end (`Huffman + MTF/rank queues`)**: `~224 core-ms` remaining after `#3940`; `A1_late_labels` targets `~58 core-ms` (`-5.9 ms`). Reaching further requires multi-stream Huffman (`E`) or removing rank emission (`uc-intermediate` frontier).
3. **Inverse-BWT + spelling + CRC (`~390+ core-ms`)**: eliminating whole stages (`arena/elim/seal/wiring/chase/spell`) via a new intermediate whose **constructor + consumer** jointly beat `~10–14 ms` (`>= 100–140 core-ms`), plus reducing DRAM reads below `2.88 B/B`.

**Specific evidence that would reopen each route:**

| Route | Status | Specific evidence that would reopen / change rank |
|---|---|---|
| `A2` (`#4104`) beyond `-1.1 ms` | Control, open PR | `#4104` i9 IMC run shows `A2 - base <= -150 MB` AND `wall <= 0.985` |
| `links_hosted` (`fresh-output`) | Sub-bar on time, Pareto on DRAM | `#4104` confirms `fresh-output` `PREDICTIONS.md` (`R4 >= +0.15 GB`) AND i9 `0.5.38` base `>= 3.1 GB` + B5 lease proof |
| `LB64` (`#4105`) | B5 + `h06` risk | Paired i9 `comb-aot / h81-aot < 0.992` in both `D` and `J` with runtime gating that keeps `h06 <= 1.005` |
| `b2v9` (`#4106`) over `H81` | Preferred strip constructor | Paired i9 `b2v9 / h81 < 1.000` in both `D` and `J` (confirming `-475k` Bcm transfers under Comet Lake TAGE) |
| `A1_late_labels` (`compressed-front-end`) | Unbuilt draft | Compiled `kern/` check passes with flat-queue pages **not** increasing `ranks.rs:342`'s 3,480 pages / L3 cliff |
| `free_scratch_workers` | Prior VM STOP (×2) | Direct i9 test showing `gap_free` (`~2.0 ms`) absorbed without raising total CPU > `+10 core-ms` |
| `2 MiB` output pages | **Owner-held / CLOSED** | Owner lifts hold + meets all 3 conditions + measured i9 2 MiB clearing rate |
| `S_sparse` (`#4100`) | Dominated | Only if both `H81` and `b2v9` fail on i9 |

## 5. Next Wave

**Wave 2 (branch `research/whole-call-a2-b2v9`)**: Compose the model's top **100%-safe-Rust, zero-B5, zero-`h06`-regression** candidate **`A2 + b2v9`** on post-`#4027` master (`a60552acc`), verify exactness on `wikidata`, `wikidata-x4`, held-out/guard corpora, and malformed inputs, and preregister its forecast (`122.02 ms [120.50, 123.65]`, `h06 -2.42%`, `dDRAM -0.09 GB`).
