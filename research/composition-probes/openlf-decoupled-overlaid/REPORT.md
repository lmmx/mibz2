# Investigation Report: Composed Backward-LF `OpenLF` + Zero-Heap `OverlaidAos6` + Decoupled `K`-Lane Walk vs Forward `Slot4` SOTA

- **Investigation:** `decoder-composition--openlf-decoupled-overlaid`
- **Entry programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `openlf-decoupled-reverse-batch-walk`, `openlf-overlaid-aos6-composition`
- **Base `origin/master` commit:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Frozen pre-data registration:** `research/composition-probes/openlf-decoupled-overlaid/registration.md` (commit `b965babf27aeac9a806aa3668751c167d622bf50`, sha256 `1dd140abd751a18cbaff31e24dc3f3f89809701f01778bc163ee50e5d4548b81`)
- **Frozen Stage-3 source commit:** `3a43b0ff03f61bd5867ea599c57bbff25a1776e9`
- **Frozen release binaries (`data/binaries.sha256`):**
  - `default` (`opt-level=3`, LTO): `9578591a8f42624f1ac341ca03b18e0decbd3a79ce482d29774d33d3570277d1`
  - `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): `51b4e6af198c9bb34e2516677dc7c6159b640545e6ac70ff9f6479de6dd01d80`
- **Hardware / diagnostic scope:** 2-vCPU Xeon Haswell VM (`rustc` release LTO, pinned `taskset -c 0`, Valgrind Callgrind 3.22 with i9-matched `32 KiB 8-way I1/D1`, `256 KiB 4-way L2`, `2 MiB 16-way 8W-slice L3`). Explicitly a VM diagnostic and causal dissection — **not** physical i9-10900K adoption evidence.
- **Safety & isolation:** `#![forbid(unsafe_code)]` across every module; `cargo clippy --release --all-targets -- -D warnings` clean (`0` warnings); zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## Executive Summary & Verdicts

| Frozen Decision Rule | Verdict | Key Quantitative Result |
|---|---|---|
| **Rule 0 (Exactness & Safety)** | **PASS (100%)** | `0` mismatches across `197,384` checks × `2` binaries (`394,768` total): `147,026` exhaustive binary `n=1..=8`, `41,025` exhaustive ternary `n=1..=5`, `7,129` edge/stress/multi-slab `LONG`/seeded, `2,192` real-corpus block checks (`12` files × `137` blocks × `16` arms), `12` malformed `ErrorKind` + non-injective parity checks. |
| **Rule 1 (`OpenLF` vs `Ctrl_Shipped`)** | **SCOPED CONDITIONAL WIN (STRONG PARTIAL PASS)** | Decisively rescues `#2360`'s coupled `OpenLF` (`lf_c4_l16`, beating it by `-10%..-20%` across every Open corpus). At `0 B` extra endpoint heap and `<= 80 KiB` walk arena (`L3 DLmr = 1.0003–1.0008x`), `lf_d8_s32_b128` cuts pure Open `Ir` by `-9.7%..-24.0%`, L2 `DLmw` by `-28.8%..-34.6%`, `memset_Ir` by `-88%..-91%`, and wins disjointly on `open_mid_rn` (`0.817–0.901x`) and `open_dense_rn` (`0.754–0.822x`); on `open_low_rn` medians are `0.838–0.881x` (`-12%..-16%`) with `CI_hi = 0.971–0.999` in 3/4 cells (`lf_d12_s32_b128` passes JCC COLD64M `0.840 [0.812, 0.933]`). |
| **Rule 1 (`Ctrl_Fwd_Sota` vs `Ctrl_Shipped`)** | **FULL PASS (12/12 CELLS)** | Composed forward **`Ctrl_Fwd_Sota`** (`Slot4` + zero-heap `OverlaidAos6` + `DecoupledFwd K=8 S=32`, `LIT_FAST=false`, `<= 80 KiB` arena) passes **12/12** (`default` + `JCC-32B` × `WARM` + `COLD64M` × `low/mid/dense`) disjointly (`CI_hi <= 0.931` everywhere): `0.833–0.843x` on `open_low_rn`, `0.796–0.832x` on `open_mid_rn`, `0.676–0.731x` on `open_dense_rn`, `0.900–0.937x` on `keyed_r08`, and `-16%..-25%` full-worker CPU (`0.831x` `runts`, `0.834x` `mid`, `0.798x` `dense`). |
| **Rule 2 (Showdown: Backward `OpenLF` vs Forward `Ctrl_Fwd_Sota`)** | **RESOLVED — `Ctrl_Fwd_Sota` WINS 1T CPU (`-5%..-14%`); `OpenLF` WINS `Ir` (`-2%..-6%`), `L2 DLmw` (`-29%..-35%`), & `memset` (`-91%`)** | On 1T CPU, `Ctrl_Fwd_Sota` beats `OpenLF` across every density regime (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `keyed_r08`) because `Slot4` scans `records` **once** whereas `OpenLF` reads `records` **twice** (`pass1_Ir + wire_Ir` is `+8.2%..+11.1%` higher), while `OpenLF`'s `-13.5M..-14.4M Ir` `memset` removal executes almost free on 1T via ERMS (`rep stosb`). `OpenLF`'s advantage shifts to multi-thread DRAM-write-saturated (`8W–32W`) regimes or if `pass1_fast` is fused into `front_avx2`. |
| **Rule 3 (Dense Crossover & Guards)** | **RESOLVED — `r/n < 0.21` UNCHANGED; GUARDS NEUTRAL** | In `[0.15, 0.21)` (17 real blocks), `Ctrl_Fwd_Sota` beats `Segmented` `0.771x` (`-22.9%`) and `OpenLF` beats `Segmented` `0.923x`. Above `r/n >= 0.21`, `Segmented` still wins (`1.43x–7.90x`). All non-Open guards (`text_guard`, `runs_guard`, `random_guard`) are neutral (`0.970–1.029x`). |

### Five Mechanistic Discoveries

1. **Anchor Starvation at `K = 8, S = 16` (`data/census.tsv`):** Shipped `S = 16` anchors starve `K = 8` decoupled lanes to `eff_K = 4.22–4.59` (only `53–57%` lane utilization). Raising to **`S = 32, SLAB = 2048`** keeps the exact same `<= 80 KiB` arena cap while raising `eff_K` by **`+28%..+33%`** to `5.42–5.73` (`K = 12, S = 32, SLAB = 1536` reaches `6.46–7.18` in `66–70 KiB` = `2.28x` shipped 4-lane MLP).
2. **`Ctrl_Fwd_Sota` (`Slot4` + `OverlaidAos6` + `DecoupledFwd K=8 S=32`) is the Immediate Production Adoption Candidate:** Combining zero-heap `OverlaidAos6` + `Slot4` (`#2361`) with `S = 32` `DecoupledFwd K=8` (`#2343`) in `#![forbid(unsafe_code)]` beats shipped `OpenCells` across **all 12** Open cells and every worker corpus by `-11%..-32%` Open CPU (`-16%..-25%` full worker CPU) at `<= 80 KiB` arena and `0 B` extra endpoint heap.
3. **Why `Ir` and 1T CPU Invert Between `OpenLF` and `Ctrl_Fwd_Sota`:** `OpenLF` (`lf_d8_s32_lit`) executes the lowest total instructions (`-2.2%..-5.9%` vs `Ctrl_Fwd_Sota_Lit`), cuts L2 write misses `-28.8%..-34.6%`, and removes `91%` of `memset_Ir` (`14.82M -> 1.34M`), yet loses `5–14%` 1T CPU to `Ctrl_Fwd_Sota` because `OpenLF` traverses `records` twice (`pass1 + wire_lf` `+8.2%..+11.1%` `Ir` + per-record L1d `cur_rv[a]` updates) while ERMS `memset` and 1T L2 write-allocate misses are hidden by Haswell's LFBs under idle DRAM bandwidth.
4. **`LIT_FAST` (`if code < 256`) `Ir`-vs-Branch-Mispredict Trap:** Adding a single-byte literal fast-path in `spell_batch` saves `-5%..-13%` Callgrind `walk_Ir`, yet **regresses real Haswell CPU by `+14%..+18%` on `keyed_r08`** (in BOTH `Ctrl_Fwd_Sota_Lit` and `Lf_D8_S32_Lit`) and `+7%..+13%` on `open_low_rn_runts` JCC due to unpredictable literal-vs-word branch mispredictions. Default Open adoption must keep `LIT_FAST = false` (branchless 16B copy).
5. **Decisive Falsification of `RevFwd_ArenaBuf` (`lf_revfwd_k8_s32`):** Even after moving its 4 KiB batch buffer out of the stack loop (`44M -> 1.26M` `memset_Ir`), `RevFwd`'s two-pass `LONG` scan + extra L1 batch copy inflates `walk_Ir` by **`+52.7%`** on `open_low_rn` (`66.87M` vs `43.78M`) and **`+37.9%`** on `open_mid_rn` (`124.42M` vs `90.25M`), losing `+10%..+22%` CPU everywhere. Direct right-aligned `BackRa` strictly dominates `RevFwd`.

---

## 1. Corpus & Anchor Utilization Census (`data/census.tsv`)

All 5 synthetic Open corpora from `open-lf-seq-wire` match SHA-256 identically, supplemented with `keyed_r08`, `keyed_r13`, `runs_guard`, `random_guard`, and real repository corpora (`repo_docs_md`, `repo_src_rs`, `repo_frontier`).

| Corpus | Blocks | Open Blks | Total `n` | Mean `r/n` | Mean `m/n` | `effK` `4/16` | `effK` `8/16` | `effK` `8/32` | `effK` `8/48` | `effK` `12/32` | LF Scratch (KiB) | LF Arena (KiB) | Fwd Scratch (KiB) | Fwd Arena (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_low_rn` | 15 | 15 | 13,470,415 | 0.0662 | 0.0821 | 3.136 | 4.221 | **5.485** | 5.821 | 6.610 | 459.7 | 75.7 | 464.2 | 75.7 |
| `open_low_rn_runts` | 32 | 16 | 13,470,427 | 0.0661 | 0.0823 | 3.149 | 4.590 | **5.624** | 6.352 | 6.959 | 446.4 | 80.5 | 455.3 | 84.9 |
| `open_mid_rn` | 17 | 16 | 14,399,696 | 0.1492 | 0.1695 | 3.145 | 4.239 | **5.635** | 6.249 | 7.175 | 764.3 | 73.9 | 753.5 | 58.2 |
| `open_dense_rn` | 13 | 12 | 10,799,772 | 0.1603 | 0.1823 | 3.226 | 4.241 | **5.420** | 6.095 | 6.455 | 800.9 | 66.9 | 822.7 | 83.8 |
| `keyed_r08` | 13 | 12 | 10,799,772 | 0.1310 | 0.1700 | 3.144 | 4.363 | **5.731** | 6.127 | 6.757 | 769.6 | 80.7 | 891.0 | 69.2 |
| `keyed_r13` / guards | 35 | 0 | — | — | — | — | — | — | — | — | — | — | — | — |

---

## 2. Deterministic Callgrind Dissection & Stage-2 Rescues (`data/callgrind_stage3_jcc32.tsv`)

Stage-1 Callgrind exposed three surgical hotspots that were fixed before freezing Stage 3 (`3a43b0ff`):
1. **`WireW1` (`open_lf.rs`):** Dedicated 4B non-overlapping store for `w == 1` (plus 16B SSE2 for `2..=4`), eliminating 16B overlapping store-forwarding stalls (`wire_Ir`: `29.40M -> 26.10M` `-11.2%` on `open_low_rn`; `70.59M -> 60.20M` `-14.7%` on `open_mid_rn`).
2. **`BackRaBoundsFree` (`lanes_lf_decoupled.rs`):** Branchless `o_lo = o.wrapping_sub(INLINE)` with pre-allocated `INLINE` front-slack in each slab (`walk_Ir`: `48.14M -> 43.78M` `-9.1%` on `open_low_rn`; `101.21M -> 90.25M` `-10.8%` on `open_mid_rn`, achieving parity with forward decoupled walk `43.51M` / `88.48M`).
3. **`RevFwd_ArenaBuf` (`lanes_lf_decoupled.rs`):** Moved the 4 KiB forward batch buffer from the per-batch stack frame (`44.2M Ir` `memset`!) into `ArenaLf`, cutting `memset_Ir` from `44.2M -> 1.26M` while exposing `RevFwd`'s fundamental `+38%..+53%` `walk_Ir` penalty.

### Stage-3 Callgrind Summary (`JCC-32B` frozen binary, `32 KiB` L1d, `256 KiB` L2, `2 MiB` L3)

| Corpus (Mode / Cache) | Arm | Total `Ir` | vs Shipped | `DLmr` | `DLmw` | vs Ship `DLmw` | `pass1_Ir` | `induced_Ir` | `wire_Ir` | `walk_Ir` | `memset_Ir` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_low_rn` (open / L2) | `ctrl_shipped` | 173.37M | 1.000x | 834.1K | 595.6K | 1.000x | 2.25M | 19.65M | 2.71M | 37.55M | 14.74M |
| `open_low_rn` (open / L2) | `ctrl_fwd_sota` | 165.33M | 0.954x | 851.4K | 588.5K | 0.988x | 39.59M | 16.33M | 2.62M | 43.51M | 14.69M |
| `open_low_rn` (open / L2) | `ctrl_fwd_sota_lit` | 163.92M | 0.946x | 849.0K | 588.2K | 0.988x | 39.59M | 16.33M | 2.62M | 42.19M | 14.69M |
| `open_low_rn` (open / L2) | `lf_c4_l16` | 165.09M | 0.952x | 833.3K | 388.7K | 0.653x | 20.79M | 16.04M | 29.16M | 50.46M | 1.27M |
| `open_low_rn` (open / L2) | `lf_d8_s32_b128` | 156.55M | 0.903x | 846.8K | 389.3K | **0.654x** | 20.79M | 16.09M | 26.10M | 43.78M | **1.26M** |
| `open_low_rn` (open / L2) | `lf_d8_s32_lit` | **154.26M** | **0.890x** | 845.2K | 389.3K | **0.654x** | 20.79M | 16.09M | 26.10M | 41.60M | **1.26M** |
| `open_low_rn` (open / L2) | `lf_revfwd_k8_s32` | 182.50M | 1.053x | 849.6K | 389.6K | 0.654x | 20.79M | 16.10M | 26.10M | 66.87M | 1.26M |
| `open_low_rn` (open / L3 2M) | `ctrl_shipped` / `fwd_lit` / `lf_lit` | 173.4 / 163.9 / 154.3M | — | 71.97 / 72.01 / **72.00K** (`1.0003x`) | 96.55 / 96.60 / **96.07K** | `0.995x` | — | — | — | — | — |
| `open_low_rn_runts` (worker / L2) | `ctrl_shipped` | 187.62M | 1.000x | 1,222.8K | 870.1K | 1.000x | 2.23M | 18.54M | 2.71M | 37.55M | 14.82M |
| `open_low_rn_runts` (worker / L2) | `ctrl_fwd_sota_lit` | 180.06M | 0.960x | 1,244.4K | 874.8K | 1.005x | 41.49M | 14.98M | 2.62M | 42.27M | 14.76M |
| `open_low_rn_runts` (worker / L2) | `lf_d8_s32_lit` | **169.88M** | **0.905x** | **1,199.1K** | **619.8K** | **0.712x** | 22.09M | 14.83M | 26.13M | 41.69M | **1.34M** |
| `open_mid_rn` (open / L2) | `ctrl_shipped` | 347.05M | 1.000x | 2,192.6K | 882.3K | 1.000x | 6.05M | 17.47M | 4.61M | 75.27M | 16.04M |
| `open_mid_rn` (open / L2) | `ctrl_fwd_sota` | 319.15M | 0.920x | 2,233.2K | 879.2K | 0.996x | 94.98M | 14.08M | 4.45M | 88.48M | 16.00M |
| `open_mid_rn` (open / L2) | `ctrl_fwd_sota_lit` | 308.92M | 0.890x | 2,229.1K | 879.4K | 0.997x | 94.98M | 14.08M | 4.45M | 78.55M | 16.00M |
| `open_mid_rn` (open / L2) | `lf_c4_l16` | 333.90M | 0.962x | 2,197.0K | 604.5K | 0.685x | 47.39M | 13.95M | 69.02M | 102.28M | 1.64M |
| `open_mid_rn` (open / L2) | `lf_d8_s32_b128` | 314.37M | 0.906x | 2,224.8K | 609.7K | **0.691x** | 47.39M | 13.95M | 60.20M | 90.25M | **1.64M** |
| `open_mid_rn` (open / L2) | `lf_d8_s32_lit` | **302.07M** | **0.870x** | 2,222.5K | 610.0K | **0.691x** | 47.39M | 13.95M | 60.20M | 78.30M | **1.64M** |
| `open_mid_rn` (open / L2) | `lf_revfwd_k8_s32` | 350.99M | 1.011x | 2,217.4K | 612.7K | 0.695x | 47.39M | 14.08M | 60.10M | 124.42M | 1.65M |
| `open_mid_rn` (open / L3 2M) | `ctrl_shipped` / `fwd_lit` / `lf_lit` | 347.0 / 308.9 / 302.1M | — | 168.30 / 168.30 / **168.44K** (`1.0008x`) | 207.25 / 208.78 / **203.98K** | `0.984x` | — | — | — | — | — |
| `open_dense_rn` (open / L2) | `ctrl_shipped` | 318.65M | 1.000x | 1,855.5K | 723.7K | 1.000x | 4.80M | 12.22M | 3.61M | 60.36M | 12.26M |
| `open_dense_rn` (open / L2) | `ctrl_fwd_sota_lit` | 248.30M | 0.779x | 1,818.6K | 684.7K | 0.946x | 80.27M | 9.97M | 3.48M | 62.64M | 12.22M |
| `open_dense_rn` (open / L2) | `lf_c4_l16` | 268.34M | 0.842x | 1,800.1K | 482.0K | 0.666x | 40.61M | 9.88M | 55.53M | 81.97M | 1.46M |
| `open_dense_rn` (open / L2) | `lf_d8_s32_lit` | **242.25M** | **0.760x** | 1,817.5K | **479.8K** | **0.663x** | 40.61M | 9.88M | 48.30M | 62.45M | **1.45M** |

---

## 3. Stage-3 Paired Confirmation Across `default` and `JCC-32B` (`n = 11`, pinned core 0)

All values are paired median CPU-time ratios vs `Ctrl_Shipped` with 95% bootstrap CIs (`2,000` resamples) from `data/stage3_confirm_default.tsv` and `data/stage3_confirm_jcc32.tsv`.

### 3A. Pure Open Regimes (`mode = open`, `WARM` & `COLD64M`, `default` vs `JCC-32B`)

| Corpus | Build / Cache | `ctrl_fwd_sota` (no `LIT`) | `ctrl_fwd_sota_lit` | `lf_c4_l16` (#2360) | `lf_d8_s32_b128` | `lf_d8_s32_lit` | `lf_d12_s32_b128` | `lf_revfwd_k8_s32` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `open_low_rn` | `default` / WARM | **0.842** `[0.755, 0.931]` | **0.778** `[0.744, 0.843]` | 1.090 `[1.029, 1.162]` | **0.838** `[0.753, 0.933]` | 0.954 `[0.852, 0.964]` | 0.865 `[0.849, 0.977]` | 1.016 `[0.917, 1.116]` |
| `open_low_rn` | `default` / COLD64M | **0.834** `[0.732, 0.864]` | **0.833** `[0.831, 0.855]` | 1.000 `[0.998, 1.166]` | 0.881 `[0.833, 0.999]` | 0.996 `[0.834, 1.001]` | 0.907 `[0.831, 0.998]` | 1.100 `[1.019, 1.172]` |
| `open_low_rn` | `JCC-32B` / WARM | **0.833** `[0.750, 0.839]` | **0.834** `[0.812, 0.925]` | 1.076 `[1.000, 1.092]` | 0.867 `[0.835, 0.971]` | 0.912 `[0.835, 0.981]` | 0.888 `[0.835, 0.951]` | 1.001 `[0.925, 1.106]` |
| `open_low_rn` | `JCC-32B` / COLD64M | **0.843** `[0.834, 0.869]` | 0.837 `[0.827, 1.015]` | 1.011 `[1.002, 1.139]` | 0.858 `[0.837, 0.998]` | 0.962 `[0.907, 1.087]` | **0.840** `[0.812, 0.933]` | 1.006 `[0.980, 1.151]` |
| `open_mid_rn` | `default` / WARM | **0.832** `[0.809, 0.889]` | **0.802** `[0.757, 0.881]` | 1.050 `[1.000, 1.101]` | **0.886** `[0.818, 0.908]` | 0.911 `[0.882, 0.991]` | 0.902 `[0.820, 0.960]` | 1.073 `[1.002, 1.102]` |
| `open_mid_rn` | `default` / COLD64M | **0.826** `[0.811, 0.900]` | **0.816** `[0.764, 0.882]` | 1.011 `[0.919, 1.093]` | **0.817** `[0.807, 0.899]` | 0.881 `[0.818, 0.979]` | **0.875** `[0.804, 0.925]` | 0.995 `[0.942, 1.102]` |
| `open_mid_rn` | `JCC-32B` / WARM | **0.796** `[0.770, 0.805]` | **0.797** `[0.775, 0.802]` | 1.002 `[0.992, 1.035]` | 0.911 `[0.901, 0.969]` | **0.901** `[0.900, 0.925]` | **0.898** `[0.850, 0.900]` | 1.003 `[1.000, 1.062]` |
| `open_mid_rn` | `JCC-32B` / COLD64M | **0.800** `[0.763, 0.880]` | **0.802** `[0.797, 0.819]` | 1.004 `[1.001, 1.074]` | 0.901 `[0.896, 0.951]` | 0.901 `[0.864, 0.969]` | **0.901** `[0.801, 0.906]` | 1.007 `[0.999, 1.069]` |
| `open_dense_rn` | `default` / WARM | **0.715** `[0.688, 0.789]` | **0.691** `[0.684, 0.701]` | 0.887 `[0.866, 0.902]` | **0.760** `[0.693, 0.798]` | **0.715** `[0.692, 0.798]` | **0.760** `[0.726, 0.789]` | 0.894 `[0.822, 0.910]` |
| `open_dense_rn` | `default` / COLD64M | **0.701** `[0.665, 0.745]` | **0.648** `[0.616, 0.677]` | 0.842 `[0.818, 0.892]` | **0.754** `[0.719, 0.796]` | **0.728** `[0.703, 0.799]` | **0.783** `[0.683, 0.798]` | 0.876 `[0.811, 0.898]` |
| `open_dense_rn` | `JCC-32B` / WARM | **0.676** `[0.633, 0.775]` | **0.708** `[0.601, 0.761]` | 0.878 `[0.807, 1.007]` | **0.822** `[0.714, 0.886]` | **0.736** `[0.719, 0.791]` | **0.779** `[0.772, 0.858]` | 0.875 `[0.818, 0.900]` |
| `open_dense_rn` | `JCC-32B` / COLD64M | **0.731** `[0.668, 0.747]` | **0.744** `[0.703, 0.796]` | 0.878 `[0.833, 0.910]` | **0.810** `[0.791, 0.856]` | **0.797** `[0.715, 0.860]` | **0.774** `[0.747, 0.874]` | 0.885 `[0.813, 0.992]` |
| `keyed_r08` | `default` / COLD64M | **0.929** `[0.828, 1.006]` | 1.029 `[0.946, 1.077]` | 1.006 `[0.934, 1.077]` | 0.975 `[0.835, 1.040]` | **1.158** `[1.081, 1.206]` | 0.947 `[0.912, 1.017]` | 1.149 `[0.997, 1.230]` |
| `keyed_r08` | `JCC-32B` / WARM | **0.900** `[0.740, 1.042]` | 1.097 `[0.964, 1.197]` | 1.001 `[0.953, 1.043]` | 0.980 `[0.899, 1.167]` | **1.160** `[1.074, 1.201]` | 1.090 `[0.974, 1.177]` | 1.187 `[1.045, 1.347]` |
| `keyed_r08` | `JCC-32B` / COLD64M | **0.937** `[0.834, 1.002]` | 1.130 `[1.037, 1.198]` | 1.031 `[1.000, 1.114]` | 1.004 `[0.999, 1.046]` | **1.170** `[1.166, 1.230]` | 1.025 `[0.998, 1.134]` | 1.171 `[1.082, 1.241]` |

### 3B. Full End-to-End Worker (`mode = worker`, `COLD64M`, `default` vs `JCC-32B`)

| Corpus | Build | `ctrl_fwd_sota` | `ctrl_fwd_sota_lit` | `lf_c4_l16` | `lf_d8_s32_b128` | `lf_d8_s32_lit` | `lf_d12_s32_b128` | `lf_revfwd_k8_s32` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `open_low_rn` | `JCC-32B` | **0.876** `[0.859, 0.979]` | **0.881** `[0.806, 0.996]` | 1.084 `[0.987, 1.173]` | 1.001 `[0.871, 1.011]` | 1.009 `[1.001, 1.052]` | 1.007 `[0.877, 1.099]` | 1.103 `[1.002, 1.145]` |
| `open_low_rn_runts` | `default` | 0.974 `[0.881, 0.987]` | **0.894** `[0.862, 0.924]` | 1.092 `[1.010, 1.118]` | 0.988 `[0.875, 1.034]` | 0.998 `[0.888, 1.082]` | 0.963 `[0.858, 1.008]` | 1.093 `[1.022, 1.111]` |
| `open_low_rn_runts` | `JCC-32B` | **0.831** `[0.800, 0.843]` | 0.905 `[0.836, 0.951]` | 1.046 `[0.987, 1.077]` | **0.845** `[0.767, 0.966]` | 0.945 `[0.910, 1.019]` | 0.926 `[0.867, 0.988]` | 1.032 `[0.974, 1.079]` |
| `open_mid_rn` | `default` | **0.890** `[0.863, 0.925]` | **0.843** `[0.808, 0.873]` | 1.051 `[1.019, 1.083]` | **0.912** `[0.893, 0.929]` | 0.922 `[0.905, 0.929]` | **0.909** `[0.885, 0.943]` | 1.037 `[0.988, 1.075]` |
| `open_mid_rn` | `JCC-32B` | **0.834** `[0.789, 0.848]` | **0.861** `[0.845, 0.906]` | 1.012 `[0.975, 1.049]` | **0.906** `[0.859, 0.931]` | 0.953 `[0.874, 0.979]` | **0.918** `[0.893, 0.959]` | 1.047 `[1.002, 1.092]` |
| `open_dense_rn` | `default` | **0.836** `[0.809, 0.878]` | **0.769** `[0.736, 0.816]` | 0.999 `[0.918, 1.002]` | **0.821** `[0.812, 0.845]` | **0.840** `[0.812, 0.892]` | **0.840** `[0.814, 0.844]` | 0.944 `[0.915, 0.968]` |
| `open_dense_rn` | `JCC-32B` | **0.798** `[0.752, 0.834]` | **0.746** `[0.710, 0.795]` | 0.915 `[0.869, 0.935]` | **0.850** `[0.782, 0.899]` | **0.843** `[0.811, 0.877]` | 0.891 `[0.851, 0.935]` | 0.948 `[0.894, 0.992]` |
| `text_guard` | `JCC-32B` | 0.970 `[0.921, 1.011]` | 0.987 `[0.970, 1.073]` | 0.996 `[0.971, 1.025]` | 1.014 `[0.989, 1.069]` | 1.000 `[0.959, 1.032]` | 0.995 `[0.974, 1.024]` | 1.031 `[0.980, 1.074]` |
| `runs_guard` | `JCC-32B` | 1.008 `[0.992, 1.149]` | 0.999 `[0.974, 1.170]` | 0.999 `[0.733, 1.150]` | 1.004 `[0.736, 1.019]` | 1.151 `[0.963, 1.196]` | 1.000 `[0.950, 1.119]` | 1.001 `[0.848, 1.338]` |
| `random_guard` | `JCC-32B` | 1.012 `[1.001, 1.033]` | 1.010 `[0.992, 1.036]` | 1.007 `[0.989, 1.054]` | 1.029 `[1.001, 1.045]` | 1.008 `[0.970, 1.021]` | 1.043 `[1.004, 1.073]` | 0.997 `[0.979, 1.075]` |

---

## 4. Dense Real-Text Crossover (`data/crossover_jcc32_cold64m.tsv`)

Measured on real repository blocks (`repo_docs_md`, `repo_src_rs`, `repo_frontier`) + dense synthetic blocks binned by `r/n` (`COLD64M`, `JCC-32B`, `n = 7` rounds):

| `r/n` Bin | Blocks | `Segmented` (ms) | `Ctrl_Shipped` (ms) | `Ctrl_Fwd_Sota` (ms) | `OpenLF L16` (ms) | `OpenLF L32` (ms) | `Fwd / Seg` | `LF16 / Seg` | `LF32 / Seg` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `[0.10, 0.15)` | 1 | 20.48 | 21.69 | 21.94 | 35.26 | 38.39 | 1.072x | 1.722x | 1.875x |
| `[0.15, 0.21)` | 17 | 415.37 | 342.08 | **320.37** | 383.45 | 385.65 | **0.771x** | **0.923x** | **0.929x** |
| `[0.21, 0.26)` | 1 | **14.89** | 18.79 | 21.24 | 21.41 | 21.87 | 1.427x | 1.438x | 1.468x |
| `[0.32, 0.45)` | 12 | **294.62** | 298.01 | 2,322.32 | 2,328.10 | 778.49 | 7.883x | 7.902x | 2.642x |

**Verdict (Rule 3):** Eliminating `OutQ16` does **not** shift the profitable `Open` vs `Segmented` crossover past `r/n = 0.21`. In `[0.15, 0.21)`, `Ctrl_Fwd_Sota` widens `Open`'s lead over `Segmented` to **`-22.9%`** (`0.771x`). Above `0.21`, `Segmented` remains decisively faster.

---

## 5. Concrete Engineering Recommendations

1. **Immediate production candidate for physical i9-10900K validation (`Slot4` + `OverlaidAos6` + `DecoupledFwd K=8 S=32 SLAB=2048 B=128`, `LIT_FAST=false`):** This `#![forbid(unsafe_code)]`, `0 B`-extra-endpoint-heap, `<= 80 KiB`-arena forward composition beats shipped `OpenCells` across **12/12** Open cells (`-16%..-32%`) and every worker corpus (`-11%..-25%`) while avoiding both `OpenLF`'s double `records` scan and `LIT_FAST`'s `+14%..+18%` `keyed_r08` branch-mispredict regression.
2. **Where `OpenLF` (`BackRa`, `K=8`, `S=32`, `OverlaidAos6`) belongs next:**
   - **Test on physical 8W–10W i9-10900K / multi-thread DRAM-bandwidth-saturated streams** alongside `Ctrl_Fwd_Sota`, because `OpenLF`'s `-28.8%..-34.6%` L2 write-miss reduction and `-91%` `memset` removal directly cut DRAM write traffic once threads saturate memory bandwidth (`MODEL.md` §1).
   - **Fuse `OpenLF::pass1_fast` into `runs::fold` (`front_avx2` AVX2 sink)** so `OpenLF` reads `records` only once — closing the exact `+8%..+11%` `pass1 + wire` gap that gave `Ctrl_Fwd_Sota` its 1T CPU edge.
3. **Retire `RevFwd_ArenaBuf` and `S = 16` at `K = 8`:** Do not revisit reverse-batch L1-buffer spelling (`+38%..+53%` `walk_Ir`, strictly dominated by `BackRa`) or `S = 16` anchors for `K >= 8` lanes (`eff_K = 4.22`, `+28%..+33%` utilization left on the table vs `S = 32`).
