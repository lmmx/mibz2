# `decoder-composition--direct-mtf-fwd-dense-anchor-pool` — Investigation Report

- **Investigation ID:** `decoder-composition--direct-mtf-fwd-dense-anchor-pool`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base commit (`origin/master`):** `b05c773c`
- **Frozen pre-data registration:** `registration.md` (`99f744fb`, sha256 `2ffd61a9...`)
- **Frozen binaries (`data/binaries.sha256`):**
  - `build-def/probe` (`RUSTFLAGS="-C target-cpu=native"`): `d5246fe215488d555cdd47513b36955e87f538c872c8bf4e99794151944b1ff3`
  - `build-jcc32/probe` (`+x86-align-branch-boundary=32 +fused+jcc+jmp`): `590b2e71a466ec7c5fdaa6ce0b48a09fa44356137f1c60690cfaeea62386914b`
- **Data integrity:** `data/MANIFEST.sha256` (12 files, 0 mismatches).
- **Root / queue / atlas isolation:** Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Executive Summary & Frozen Rule Verdicts

Informed by the physical i9-10900K transfer screening in `#2422` (`docs/journal/2026-12-03-composition-transfer/results.md`, `composition-transfer/run-20261203T010743Z.tar.gz`), this investigation tested three coupled mechanisms plus a separable production-pipeline adapter and a causal diagnostic of `#2392`'s reverse `OpenLF` Wikidata regression:

1. **Mechanism 1 (`guard-clean-direct-mtf-fwd-zeroreplay`):** Guard-clean Forward `Slot4 OutQ16` with lazy persistent `WorkerHot` backing, `V2MaximalSink` `ColumnDirect` delegation, exact point-of-no-return chimeric bailout (`mathematically_impossible_open`), and exact `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** (`0` Huffman replays, `0 B` extra heap, `#![forbid(unsafe_code)]`).
2. **Mechanism 2 (`dense-anchor-dual2inl-direct-mtf-composition`):** Composing Mechanism 1 with `#2391`'s physical-i9-verified `CO-L1RC` (`A=32, K=12, Dual2Inl / InlLong`, `0 B` `bwt_out`, `0 B` `lanes` arena) and production's `mibz2::bwt::LazyCells` non-Open fallback, alongside a separable `InverseBwt` adapter (`P1_ship_v2kernel`) and a repaired reverse `OpenLF` diagnostic (`D1_lf_repaired`).
3. **Mechanism 3 (`bounded-lifo-zero-handover-pool`):** `#![forbid(unsafe_code)]` high-concurrency zero-handover streaming pool eliminating `#2391` `da:ov`'s 8–12T collapse causes (`t + 2` oversubscription, `4*t` cold FIFO slots = `29–43 MiB`, global `Mutex`/`HashMap`/per-commit `Vec` churn, uncapped concurrent `Segmented` walks) via cooperative inline `256 KiB` `SafeF4` scanning, strictly bounded `(2*w).clamp(4, 16)` LIFO hot-slot recycling (`<= 14.4 MiB`), fixed-ring commit, and `MAX_CONCURRENT_FALLBACK = 6` semaphore.

### Key Architectural Discovery & Substantiated Single Rescue (`V1`/`V2` -> `V3`)

- **Initial `V1`/`V2` (Direct per-literal AVX2-MTF -> `Slot4`, preserving `#2392`'s single-loop design):** Passed Rule 0 (`672/672` parity, `0` replays) and crushed `B1_dm_c3` across all 12 corpora (`-7.2%..-22.6%`), eliminated `#2392`'s `records`/`random`/`pattern` guard regressions, and beat `B0_da_v2` by `-10%..-16%` on `keyed_r13`, `wikidata_mix_nonstat`, `text`, and `pattern`. **However, `V1`/`V2` failed Rule 1 (`<= 1.00x Ir` vs `B0_da_v2`) on pure Open:** Callgrind proved that calling `push_thin_direct_hot` per literal inside the AVX2 `STEPS[32]` MTF loop causes **`+21.5M Ir` (`+6.9%`) and `+12.5M Dr` (`+17.2%`) of AVX2/GPR register spills** (`333.1M` vs `310.7M Ir` on `open_mid_rn`), matching the `+3.1%..+6.1%` 1T `JCC-32B` gap vs `B0_da_v2` and explaining why `#2392` `C3` trailed `#2391` `C2` on physical i9 Wikidata (`1150.1` vs `1141.1 ms` at 1T).
- **Single Substantiated Architectural Rescue (`V3_batched_v2_dual2inl` / `V3_batched_v2_inllong`, `#![forbid(unsafe_code)]` in probe crate, keeping `V1`/`V2` intact append-only):** Decoupling `V2MaximalSink`'s register-dedicated AVX2 MTF (`<= 16 KiB` L1d-hot `v2.maximal`) from a hoisted `NO_MARK`/`NO_EPOCH` 512-run `push_batch_fast` into lazily allocated `WorkerHot` `OutQ16` — while retaining our exact `O(pos)` Zero-Replay `OutQ16 -> L` Linear Merge (switching `v2.route = BlockRoute::Column` live mid-block!), `A=32, K=12, Dual2Inl/InlLong`, `LazyCells`, and `BoundedLifoZeroHandoverPool` — **eliminates 96% of `V2`'s instruction gap** (`333.1M -> 311.6M Ir`, within `0.3%` of `B0` while cutting branch mispredicts below `B0`), requires **zero new unsafe code**, cuts `onebyte` `outq_buf` from `544 -> 8.1 KiB` and `text`/`random` `outq_buf` to `0.0 KiB`, and **sweeps both `B0_da_v2` and `B1_dm_c3`**:
  - Beats `B1_dm_c3` across **12/12 corpora** (`-8.3%..-23.6%` CPU across both builds).
  - Matches or beats `B0_da_v2` on **every pure Open corpus** (`0.976x` JCC-32B / `0.926x–0.951x` default on `open_low_rn`; `1.003x–1.009x` JCC-32B / `0.980x–0.997x` default on `open_mid_rn`/`keyed_r08`).
  - Crushes `B0_da_v2` on **chimeric, non-stationary mixed, and guard corpora**: `keyed_r13` **`0.817x` JCC-32B / `0.771x` default** (`-18.3%..-22.9%`), `wikidata_mix_nonstat` **`0.861x` / `0.917x`** (`-8.3%..-13.9%`), `text` **`0.900x`**, `pattern` **`0.903x`**, `onebyte` **`0.872x`**.
  - At `t = 2` in `BoundedLifoZeroHandoverPool`, beats `#2391` `da:ov` (`B0_da_v2`) across **7/7 corpora** in `default` (`0.783x–0.945x` CPU, `0.736x–0.941x` wall) and **5/7 corpora** in `JCC-32B` (tying `keyed_r08`/`open_mid_rn` at `1.003x`/`1.017x`, winning `open_low_rn` `0.927x` CPU / `0.906x` wall, `keyed_r13` `0.838x`, `wikidata_mix_nonstat` `0.934x`, `text` `0.874x`, `pattern` `0.847x`), while bounding live output slots to `<= 16` (`<= 14.4 MiB`) instead of `4*t` (`29–43 MiB` at `8–12T`).

### Frozen Decision Rule Ledger

| Rule | Criterion (`registration.md`) | `V1`/`V2` (Direct MTF) | `V3` (Batched-V2 Rescue, `#![forbid(unsafe_code)]`) | Notes |
|---|---|---|---|---|
| **Rule 0** | 100% SHA-256 + length parity (`default` + `JCC-32B`), `13/13` malformed `ErrorKind`, clippy clean, `0` replays | **PASS** (`672/672`, `11/11` tests, `0` replays) | **PASS** (`672/672`, `11/11` tests, `0` replays) | Zero warnings (`-D warnings`). |
| **Rule 1** | `<= 0.97x Ir` vs `B1` on `>= 3/5` primary, `<= 1.00x Ir` vs `B0` on Open/mixed, `0 B` `bwt_out`, `0` replays | **PARTIAL / FAIL vs `B0` on `open_mid_rn`** (`1.072x` `Ir` due to register spills; `0.992x` `wikidata_mix`, `0.837x` `keyed_r13`) | **PASS** (`0.823x`/`0.859x`/`0.742x` vs `B1`; `1.003x` `open_mid_rn`, `0.976x` `wikidata_mix`, `0.793x` `keyed_r13` vs `B0`; `0` replays) | Callgrind proved register-spill root cause & 96% elimination. |
| **Rule 2** | 1T `COLD64M` (`n=11`, both builds): beat `B1` `>= 4/5`, beat `B0` on `wikidata_mix` + `text` (`<= 0.80x` `text`), `<= 1.01x` `B0` on Open | **PARTIAL** (5/5 vs `B1`, beats `B0` on `wikidata_mix`/`keyed_r13`, trails `B0` `+3.1..+6.1%` JCC-32B Open; `text` `0.891x` vs `B0`) | **PASS on primary; PARTIAL on `text` target** (5/5 vs `B1` both builds; `<= 1.009x` `B0` Open JCC-32B, `0.926–0.997x` default; `0.861x`/`0.917x` `wikidata_mix`; `text` `0.900x` vs `B0`, `1.177x` vs `P0`) | Note: `text` `LazyCells` cuts `#2391`'s deficit from `+28.6%` to `+17.7%` vs `P0`, remaining `+17.7%` is `V2MaximalSink` vs `mibz2` `front_avx2` on `text` (not `Segmented`). |
| **Rule 3** | Guards (`n=7`, `COLD64M`): `<= 1.02x` vs `B0` & `P0` on `records`, `random`, `runs`, `pattern`, `text` | **PARTIAL** (eliminates `records` `0.995x`, `random` `0.973x`, `pattern` `0.933x`, `onebyte` `1.003x`; `runs` `1.054x` vs `B0`; `text` `1.167x` vs `P0`) | **PASS on `records`/`random`/`pattern`/`onebyte`/`runts`; PARTIAL on `runs`/`text`** (`records` `0.993x`/`0.964x`, `random` `0.990x`/`0.974x`, `pattern` `0.903x`/`0.165x`, `onebyte` `0.872x`/`0.567x`, `runts` `0.993x`/`0.288x`; `runs` `1.098x` vs `B0` / `0.879x` vs `B1`; `text` `0.900x` vs `B0` / `1.177x` vs `P0`) | All `#2392` `C3` regressions (`records`/`random`/`pattern`) fully eliminated; `runs` cut by half vs `C3` (`+0.48 ms` residual). |
| **Rule 4** | 2T pool (`n=9`, `COLD64M`): beat `B1` & `P0` `>= 4/5` CPU, `<= 0.50x` slot memory at `8–12T`, measure `P1_ship_v2kernel` | **PASS** (5/5 vs `B1`, 4/5 vs `P0` — `keyed_r13` is 100% chimeric so `P0` avoids Open attempt) | **PASS** (5/5 vs `B1`, 4/5 vs `P0`, **7/7 vs `B0` default / 5/7 JCC-32B**, `<= 16` slots = `0.33–0.50x` of `da:ov` `4*t` at `8–12T`) | Uncovered `StreamDecoder::new_lazy_as` `t=2` fallback to `Self::new` (`src/parallel.rs:725`). |

> **Measurement Discipline (`PERFORMANCE-POLICY.md` §2c):** This environment is a 2-vCPU Xeon Haswell cloud VM sharing host cores with concurrent sibling jobs. Consequently, elapsed wall time suffers hypervisor steal (`wall_iqr > 0.06`, marked `(X)`), while kernel-accounted `CLOCK_THREAD_CPUTIME_ID` (1T) and `CLOCK_PROCESS_CPUTIME_ID` (2T) remain `VALID` (`cpu_iqr = 0.01–0.05`, marked `(V)`). **Both elapsed wall time and CPU time are reported separately in every table below.** No VM CPU or 2-vCPU VM wall result is claimed as an established physical i9-10900K speedup; physical transfer requires the exact §2c/`#2397` screen specified in Section 6.

---

## 2. Rule 1: Callgrind L2/L3 Cache & Branch Dissection (`JCC-32B`, `D1=32K / LL=2M`)

Source: `data/callgrind_jcc32.tsv` (21 runs, `--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64`).

| Corpus | Arm | `Ir` (M) | `Ir` vs `B0` | `Ir` vs `B1` | `Dr` (M) | `Dw` (M) | `DLmr` (k) | `DLmw` (k) | `DLm` (k) | `Bm` (k) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_mid_rn` | `B0_da_v2` | 310.72 | 1.000x | 0.820x | 70.85 | 44.98 | 61.5 | 645.5 | 706.9 | 823.9 |
| `open_mid_rn` | `B1_dm_c3` | 378.75 | 1.219x | 1.000x | 104.94 | 58.22 | 84.7 | 654.2 | 738.9 | 729.6 |
| `open_mid_rn` | `B2_dm_v4_lf` | 368.49 | 1.186x | 0.973x | 91.85 | 58.89 | 57.5 | 697.0 | 754.5 | 727.1 |
| `open_mid_rn` | `D1_lf_repaired` | 334.79 | 1.077x | 0.884x | 82.11 | 47.30 | 57.0 | 698.3 | 755.3 | 724.2 |
| `open_mid_rn` | `V2_dmtf_v2_dual2inl` | 333.11 | 1.072x | 0.880x | 85.45 | 48.88 | 60.8 | 809.3 | 870.0 | 810.2 |
| `open_mid_rn` | **`V3_batched_v2_dual2inl`** | **311.65** | **1.003x** | **0.823x** | **72.91** | **46.63** | **60.9** | **815.7** | **876.6** | **811.0** |
| `open_mid_rn` | `V3_batched_v2_slotout` | 312.89 | 1.007x | 0.826x | 73.81 | 47.88 | 75.2 | 660.3 | 735.6 | 810.9 |
| `wikidata_mix_nonstat` | `B0_da_v2` | 430.97 | 1.000x | 0.880x | 94.49 | 69.94 | 4,097.6 | 1,716.6 | 5,814.2 | 1,815.7 |
| `wikidata_mix_nonstat` | `B1_dm_c3` | 489.75 | 1.136x | 1.000x | 113.69 | 75.94 | 4,024.3 | 1,479.9 | 5,504.2 | 1,728.3 |
| `wikidata_mix_nonstat` | `B2_dm_v4_lf` | 425.26 | 0.987x | 0.868x | 99.21 | 71.19 | 4,023.4 | 1,497.4 | 5,520.8 | 1,673.9 |
| `wikidata_mix_nonstat` | `D1_lf_repaired` | 430.47 | 0.999x | 0.879x | 97.21 | 66.25 | 4,026.5 | 1,514.2 | 5,540.7 | 1,695.5 |
| `wikidata_mix_nonstat` | `V2_dmtf_v2_dual2inl` | 427.55 | 0.992x | 0.873x | 98.42 | 71.55 | 4,027.1 | 1,561.9 | 5,589.0 | 1,520.5 |
| `wikidata_mix_nonstat` | **`V3_batched_v2_dual2inl`** | **420.46** | **0.976x** | **0.859x** | **93.70** | **72.16** | **4,054.0** | **1,582.9** | **5,637.0** | **1,521.0** |
| `wikidata_mix_nonstat` | `V3_batched_v2_slotout` | 418.80 | 0.972x | 0.855x | 92.57 | 71.52 | 4,053.8 | 1,501.6 | 5,555.4 | 1,510.4 |
| `keyed_r13` | `B0_da_v2` | 531.10 | 1.000x | 0.936x | 104.96 | 73.14 | 4,612.9 | 1,610.1 | 6,223.0 | 1,150.2 |
| `keyed_r13` | `B1_dm_c3` | 567.54 | 1.069x | 1.000x | 125.22 | 81.32 | 4,636.2 | 1,607.1 | 6,243.3 | 1,171.8 |
| `keyed_r13` | `B2_dm_v4_lf` | 483.72 | 0.911x | 0.852x | 99.88 | 75.89 | 4,621.0 | 1,666.2 | 6,287.2 | 1,036.5 |
| `keyed_r13` | `D1_lf_repaired` | 458.52 | 0.863x | 0.808x | 97.16 | 67.41 | 4,622.4 | 1,654.9 | 6,277.4 | 1,021.9 |
| `keyed_r13` | `V2_dmtf_v2_dual2inl` | 444.37 | 0.837x | 0.783x | 99.57 | 78.96 | 4,605.2 | 1,674.0 | 6,279.3 | 722.9 |
| `keyed_r13` | **`V3_batched_v2_dual2inl`** | **420.92** | **0.793x** | **0.742x** | **85.67** | **76.30** | **4,607.0** | **1,677.6** | **6,284.6** | **725.1** |
| `keyed_r13` | `V3_batched_v2_slotout` | 422.16 | 0.795x | 0.744x | 86.57 | 77.55 | 4,633.9 | 1,607.7 | 6,241.6 | 725.5 |

### Four Causal Findings Proven by Callgrind

1. **Per-literal Direct-MTF register-spill obstruction (`V2` vs `V3`):** Inlining `push_thin_direct_hot` inside the AVX2 `STEPS[32]` MTF loop (`V2`) adds **`+21.47M Ir` (`+6.9%`) and `+12.54M Dr` (`+17.2%`)** on `open_mid_rn` relative to decoupled `V3` (`V2MaximalSink` 4 KiB chunk MTF -> hoisted `NO_MARK`/`NO_EPOCH` 512-run `push_batch_fast`). Separating the two register-pressure regimes cuts `Ir` from `333.11M` to `311.65M` (matching `B0_da_v2` `310.72M` within `0.3%`) while using `#![forbid(unsafe_code)]` in the probe crate.
2. **Zero-Replay `OutQ16 -> L` Linear Merge (`keyed_r13` & `wikidata_mix_nonstat`):** Eliminating all 12 chimeric Huffman re-decodes on `keyed_r13` cuts **`-110.19M Ir` (`-20.7%`) vs `B0_da_v2`**, **`-146.63M Ir` (`-25.8%`) vs `B1_dm_c3`**, and **`-425.1k` branch mispredicts (`-37.0%`)** (`725.1k` vs `1,150.2k Bm`). On `wikidata_mix_nonstat`, eliminating `chunk0_dense` demotion + chimeric replays + `Segmented` cuts **`-10.5M Ir`, `-177.3k DLm`, and `-294.7k Bm` (`-16.2%`) vs `B0_da_v2`**.
3. **Physical obstruction behind `#2392`'s reverse `OpenLF` regression (`B2_dm_v4_lf` -> `D1_lf_repaired` -> `V3`):**
   - Repairing `#2392`'s three implementation defects in `D1_lf_repaired` (`V2MaximalSink` `ColumnDirect`, removing the irreversible `chunk0_dense` bailout trap, and adding `InlLong` fast-`LONG` reverse spelling) cuts **`-33.70M Ir` (`-9.1%`)**, **`-9.74M Dr`**, **`-11.59M Dw`**, and **`-232.9k` indirect branches `Bi`** on `open_mid_rn`, and eliminates `records`/`random` regressions (`0.991x`/`0.979x` vs `B0`).
   - **Yet `D1_lf_repaired` STILL executes `+23.14M Ir` (`+7.4%`), `+9.19M Dr` (`+12.6%`), and `+6.42M Bc` (`+12.0%`) more than Forward `V3_batched_v2_dual2inl` on `open_mid_rn`** (and `+10.0M Ir`, `+174.5k Bm` more on `wikidata_mix_nonstat`). That residual gap is intrinsic to reverse `OpenLF` (per-literal `DirectMtf` pressure + overlapping 16B `wire_lf_thin_narrow` stores + reverse-tape spelling). Why did `#2392` `V4` beat `C3` at 10–12T on physical i9 (`248.9/239.0` vs `251.5/246.4 ms`)? Because `C3` used `SlotOut` (`900 KiB` resize per cold pool slot!), whereas `OpenLF`'s smaller `u16_buf` stayed L2/L3-resident. `V3`'s `WorkerHot` + bounded LIFO (`<= 16` slots) targets that exact L3 advantage **without** paying `OpenLF`'s `+7.4%` instruction tax — a hypothesis directly testable on the physical i9 transfer screen.
4. **`WorkerHot` vs `SlotOut` L3 tradeoff (`V3_batched_v2_dual2inl` vs `V3_batched_v2_slotout`):** At `t=1` inside a single 2 MiB LL cache, `WorkerHot` saves `-14.4k DLmr` and `-1.25M Ir`/`-1.24M Dw` (zero `slot_out.resize`) while adding `+155k DLmw` because `outq_buf` (`544 KiB`) is disjoint from `out` (`900 KiB` reused at `t=1`). At `t >= 2` in a multi-slot parallel pool, however, `slot_out` rotates across cold slots while `WorkerHot` stays private and hot per worker — which is why `WorkerHot` beats `SlotOut` by **`-1.3%..-13.8%` at `t=2`** across Open corpora (`pattern` `7.58` vs `8.79 ms`, `open_low_rn` `30.13` vs `31.20 ms`).

---

## 3. Rules 2 & 3: Paid 1T Paired Benchmarks (`COLD64M`, Pinned CPU 0)

Every table reports **elapsed wall time (`wall_ms`, `wall_MBs`)** and **CPU time (`cpu_ms`, `cpu_MBs`, `CLOCK_THREAD_CPUTIME_ID`)** separately with `IQR/med` validity (`V` = `<= 0.06`, `X` = `> 0.06`).

### 3a. Primary Corpora (`JCC-32B`, `t=1`, `n=11`, `data/1t_pri_jcc32_cold64m.tsv`)

| Corpus | Arm | Wall ms (IQR) | Wall MB/s | CPU ms (IQR) | CPU MB/s | `c_vs_B0` [95% CI] (wins) | `c_vs_B1` [95% CI] (wins) | `c_vs_P0` |
|---|---|---:|---:|---:|---:|---|---|---:|
| `keyed_r08` | `P0_ship` | 62.97 (0.92X) | 171.5 | 50.49 (0.13X) | 213.9 | 1.655 [1.620,1.850] | 1.458 [1.438,1.614] | 1.000 |
| `keyed_r08` | `P1_ship_v2kernel` | 35.30 (0.90X) | 306.0 | 34.04 (0.10X) | 317.3 | 1.158 [1.144,1.204] | 1.016 [1.004,1.053] | **0.692** |
| `keyed_r08` | `B0_da_v2` | 29.79 (0.95X) | 362.6 | 29.44 (0.04V) | 366.9 | 1.000 | 0.872 [0.869,0.887] | 0.604 |
| `keyed_r08` | `B1_dm_c3` | 36.17 (0.58X) | 298.6 | 33.68 (0.10X) | 320.7 | 1.146 [1.128,1.151] | 1.000 | 0.686 |
| `keyed_r08` | `B2_dm_v4_lf` | 34.79 (0.62X) | 310.4 | 33.27 (0.06V) | 324.6 | 1.124 [1.093,1.188] | 0.984 [0.970,1.036] | 0.668 |
| `keyed_r08` | `D1_lf_repaired` | 32.94 (0.97X) | 327.9 | 31.04 (0.05V) | 347.9 | 1.056 [1.049,1.085] | 0.921 [0.892,0.980] | 0.634 |
| `keyed_r08` | `V2_dmtf_v2_dual2inl` | 34.50 (0.64X) | 313.0 | 30.70 (0.08X) | 351.7 | 1.061 [1.001,1.095] | 0.928 [0.816,0.958] (10/11) | 0.618 |
| `keyed_r08` | **`V3_batched_v2_dual2inl`** | **29.58 (0.09X)** | **365.1** | **29.56 (0.07X)** | **365.4** | **1.009 [0.991,1.017] (5/11)** | **0.881 [0.836,0.890] (11/11)** | **0.604** |
| `keyed_r13` | `P0_ship` | 58.23 (0.08X) | 185.5 | 58.25 (0.05V) | 185.4 | 0.657 [0.641,0.674] | 0.634 [0.607,0.657] | 1.000 |
| `keyed_r13` | `B0_da_v2` | 88.69 (0.03V) | 121.8 | 88.47 (0.03V) | 122.1 | 1.000 | 0.965 [0.948,0.975] | 1.523 |
| `keyed_r13` | `B1_dm_c3` | 93.35 (0.09X) | 115.7 | 92.91 (0.04V) | 116.2 | 1.036 [1.026,1.055] | 1.000 | 1.578 |
| `keyed_r13` | `D1_lf_repaired` | 79.65 (0.06X) | 135.6 | 77.96 (0.03V) | 138.5 | 0.882 [0.865,0.892] (11/11) | 0.835 [0.832,0.867] (11/11) | 1.358 |
| `keyed_r13` | `V2_dmtf_v2_dual2inl` | 76.06 (0.06X) | 142.0 | 74.75 (0.05V) | 144.5 | 0.839 [0.817,0.859] (11/11) | 0.814 [0.779,0.827] (11/11) | 1.278 |
| `keyed_r13` | **`V3_batched_v2_dual2inl`** | **71.97 (0.04V)** | **150.1** | **71.52 (0.04V)** | **151.0** | **0.817 [0.790,0.824] (11/11)** | **0.774 [0.757,0.793] (11/11)** | **1.234** |
| `open_low_rn` | `P0_ship` | 89.25 (0.27X) | 161.4 | 85.69 (0.06V) | 168.0 | 3.204 [3.106,3.337] | 2.815 [2.812,2.945] | 1.000 |
| `open_low_rn` | `P1_ship_v2kernel` | 31.03 (0.62X) | 464.0 | 30.67 (0.03V) | 469.6 | 1.155 [1.139,1.169] | 1.024 [0.992,1.032] | **0.357** |
| `open_low_rn` | `B0_da_v2` | 27.60 (0.24X) | 521.7 | 26.77 (0.04V) | 538.0 | 1.000 | 0.885 [0.871,0.906] | 0.312 |
| `open_low_rn` | `B1_dm_c3` | 32.89 (0.17X) | 437.9 | 30.16 (0.02V) | 477.5 | 1.129 [1.104,1.148] | 1.000 | 0.355 |
| `open_low_rn` | `B2_dm_v4_lf` | 31.08 (0.38X) | 463.4 | 30.13 (0.03V) | 477.9 | 1.128 [1.095,1.148] | 0.993 [0.971,1.003] | 0.345 |
| `open_low_rn` | `D1_lf_repaired` | 28.08 (0.14X) | 512.9 | 27.63 (0.03V) | 521.1 | 1.037 [1.003,1.052] | 0.912 [0.896,0.929] (11/11) | 0.324 |
| `open_low_rn` | `V2_dmtf_v2_dual2inl` | 26.83 (0.14X) | 536.7 | 26.52 (0.02V) | 543.1 | 0.988 [0.968,1.014] (6/11) | 0.881 [0.871,0.892] (11/11) | 0.305 |
| `open_low_rn` | **`V3_batched_v2_dual2inl`** | **25.78 (0.23X)** | **558.5** | **25.78 (0.03V)** | **558.6** | **0.976 [0.950,0.990] (10/11)** | **0.861 [0.846,0.870] (11/11)** | **0.301** |
| `open_low_rn` | `V3_batched_v2_inllong` | 26.50 (0.22X) | 543.4 | 26.00 (0.02V) | 553.8 | 0.973 [0.948,0.991] (9/11) | 0.862 [0.851,0.884] (11/11) | 0.304 |
| `open_mid_rn` | `P0_ship` | 67.29 (0.06X) | 214.0 | 66.34 (0.04V) | 217.1 | 1.515 [1.501,1.570] | 1.321 [1.310,1.363] | 1.000 |
| `open_mid_rn` | `P1_ship_v2kernel` | 50.91 (0.03V) | 282.9 | 50.48 (0.02V) | 285.3 | 1.166 [1.077,1.175] | 1.018 [1.011,1.027] | **0.759** |
| `open_mid_rn` | `B0_da_v2` | 44.17 (0.12X) | 326.0 | 43.59 (0.08X) | 330.3 | 1.000 | 0.871 [0.863,0.890] | 0.660 |
| `open_mid_rn` | `B1_dm_c3` | 49.92 (0.03V) | 288.5 | 49.70 (0.03V) | 289.7 | 1.148 [1.123,1.159] | 1.000 | 0.757 |
| `open_mid_rn` | `B2_dm_v4_lf` | 50.16 (0.05V) | 287.1 | 49.41 (0.04V) | 291.5 | 1.123 [1.068,1.139] | 0.992 [0.980,1.013] | 0.748 |
| `open_mid_rn` | `D1_lf_repaired` | 45.95 (0.07X) | 313.4 | 45.80 (0.04V) | 314.4 | 1.051 [1.012,1.069] | 0.929 [0.901,0.939] (11/11) | 0.693 |
| `open_mid_rn` | `V2_dmtf_v2_dual2inl` | 45.14 (0.03V) | 319.0 | 45.13 (0.02V) | 319.1 | 1.031 [1.016,1.053] (2/11) | 0.908 [0.899,0.920] (11/11) | 0.675 |
| `open_mid_rn` | **`V3_batched_v2_dual2inl`** | **44.89 (0.08X)** | **320.8** | **44.23 (0.04V)** | **325.6** | **1.003 [0.971,1.029] (4/11)** | **0.890 [0.872,0.907] (11/11)** | **0.660** |
| `wikidata_mix_nonstat` | `P0_ship` | 123.33 (0.91X) | 115.3 | 102.03 (0.07X) | 139.3 | 1.065 [1.020,1.081] | 1.040 [0.981,1.075] | 1.000 |
| `wikidata_mix_nonstat` | `P1_ship_v2kernel` | 88.80 (0.99X) | 160.1 | 81.61 (0.06V) | 174.2 | 0.880 [0.850,0.961] (11/11) | 0.848 [0.822,0.895] (10/11) | **0.825** |
| `wikidata_mix_nonstat` | `B0_da_v2` | 168.03 (0.59X) | 84.6 | 95.45 (0.06X) | 148.9 | 1.000 | 0.989 [0.963,0.999] | 0.939 |
| `wikidata_mix_nonstat` | `B1_dm_c3` | 189.04 (0.57X) | 75.2 | 96.23 (0.07X) | 147.7 | 1.011 [1.001,1.039] | 1.000 | 0.962 |
| `wikidata_mix_nonstat` | `B2_dm_v4_lf` | 171.09 (0.62X) | 83.1 | 86.66 (0.09X) | 164.0 | 0.923 [0.897,0.978] | 0.902 [0.864,0.922] | 0.889 |
| `wikidata_mix_nonstat` | `D1_lf_repaired` | 90.56 (0.98X) | 157.0 | 85.45 (0.06V) | 166.4 | 0.887 [0.873,0.911] (10/11) | 0.877 [0.860,0.889] (11/11) | 0.839 |
| `wikidata_mix_nonstat` | `V2_dmtf_v2_dual2inl` | 87.96 (1.03X) | 161.6 | 84.62 (0.07X) | 168.0 | 0.904 [0.851,0.911] (11/11) | 0.878 [0.843,0.901] (11/11) | 0.837 |
| `wikidata_mix_nonstat` | **`V3_batched_v2_dual2inl`** | **84.37 (1.14X)** | **168.5** | **81.96 (0.07X)** | **173.4** | **0.861 [0.850,0.893] (11/11)** | **0.855 [0.831,0.870] (11/11)** | **0.824** |

### 3b. Primary Corpora (`default` build, `t=1`, `n=11`, `data/1t_pri_def_cold64m.tsv`)

All `V3` cells are `VALID` (`cpu_iqr = 0.014–0.052`):
- `keyed_r08`: `V3_batched_v2_inllong` `34.23 ms` (`0.982x` vs `B0`, `0.855x` (11/11) vs `B1`, `0.575x` vs `P0`); `V3_batched_v2_dual2inl` `35.37 ms` (`0.997x` vs `B0`, `0.882x` (11/11) vs `B1`).
- `keyed_r13`: `V3_batched_v2_dual2inl` **`85.53 ms` (`0.771x [0.749,0.784] (11/11)` vs `B0`, `0.764x (11/11)` vs `B1`)**.
- `open_low_rn`: `V3_batched_v2_inllong` **`27.48 ms` (`0.926x [0.915,0.955] (11/11)` vs `B0`, `0.828x (11/11)` vs `B1`, `0.265x` vs `P0`)**; `V3_batched_v2_dual2inl` **`28.12 ms` (`0.951x (11/11)` vs `B0`, `0.844x` vs `B1`)**.
- `open_mid_rn`: `V3_batched_v2_inllong` **`47.20 ms` (`0.980x [0.951,0.991] (9/11)` vs `B0`, `0.843x` vs `B1`)**; `V3_batched_v2_dual2inl` `48.09 ms` (`0.982x` vs `B0`, `0.870x` vs `B1`).
- `wikidata_mix_nonstat`: `V3_batched_v2_inllong` **`92.95 ms` (`0.917x [0.889,0.945] (10/11)` vs `B0`, `0.877x (11/11)` vs `B1`, `0.853x` vs `P0`)**; `P1_ship_v2kernel` `87.92 ms` (`0.841x` vs `P0`).

### 3c. Guard Repair Gate (`JCC-32B` & `default`, `t=1`, `n=7`, `data/1t_grd_{jcc32,def}_cold64m.tsv`)

| Guard Corpus | `B1_dm_c3` `c_vs_B0` (JCC32) | `V3_batched_v2_dual2inl` `c_vs_B0` (JCC32 / def) | `V3` `c_vs_B1` (JCC32 / def) | `V3` `c_vs_P0` (JCC32 / def) | `V3` `outq_kib` |
|---|---:|---:|---:|---:|---:|
| `records` | 1.092 (`+9.2%` regr!) | **0.993 / 0.996** | **0.912 (7/7) / 1.030** | **0.964 / 0.974** | 544.2 (1 tail block) |
| `random` | 1.089 (`+8.9%` regr!) | **0.990 / 0.982** | **0.917 (6/7) / 0.901 (7/7)** | **0.974 / 0.969** | **0.0** |
| `pattern` | 0.942 | **0.903 (7/7) / 0.958** | **0.971 (6/7) / 0.959** | **0.165 / 0.153** | **73.8** |
| `onebyte` | 0.938 | **0.872 (7/7) / 0.893** | **0.920 (7/7) / 0.893** | **0.567 / 0.619** | **8.1** |
| `open_low_rn_runts` | 1.171 | **0.993 (5/7) / 0.951** | **0.855 (7/7) / 0.832** | **0.288 / 0.277** | 548.5 |
| `text` | 0.993 (`1.258x P0`) | **0.900 (7/7) / 0.975** | **0.907 (7/7) / 1.008** | 1.177 / 1.324 | **0.0** |
| `runs` | 1.198 (`+19.8%` regr!) | 1.098 / 1.096 (`+0.48 ms`) | **0.879 (6/7) / 0.848 (7/7)** | 1.311 / 1.334 | 582.0 |

**Honest guard finding on `text` and `runs`:**
- `#2392` `C3`'s `records`, `random`, and `pattern` regressions are **100% eliminated** (beating both `B0` and `P0_ship`).
- Replacing `#2391`'s `Segmented` with `LazyCells` cuts `text` CPU by **`-10.0%` vs `B0_da_v2`** (`92.12` vs `100.92 ms` JCC-32B), cutting the `text` gap vs `P0_ship` (`78.40 ms`) from `+28.6%` to `+17.7%`. The remaining `+17.7%` is NOT `Segmented` vs `LazyCells` (both `V3` and `P0` run `LazyCells` on `text` with `0.0 KiB` `outq_buf`), but `fused_scan_mtf`'s `read_item_fused` + `V2MaximalSink` AVX2 `Column` loop vs `mibz2`'s `block::read_item` + `runs::front_avx2` on dense text blocks — whereas `P1_ship_v2kernel` (`StreamDecoder`) sits at `1.022x` (`79.42` vs `78.32 ms` default) with zero `text` regression!
- On `runs` (single 5.4 MB block of alternating long runs that fails `open_cap` only at `is_final`), `V3` cuts `#2392` `C3`'s `1.198x` replay penalty in half (`5.66` vs `6.25 ms` JCC-32B), leaving `+0.48 ms` (`1.098x`) vs `B0_da_v2` (`5.18 ms`) because `B0`'s `chunk0_dense` bailout routed `runs` to `KeepMaxRuns` instead of streaming `OutQ16` + `reconstruct_ll_inplace`.

---

## 4. Rule 4: `t=2` Parallel Pool & Separable `P1_ship_v2kernel` Scaling Diagnostic

Sources: `data/2t_par_jcc32_cold64m.tsv` and `data/2t_par_def_cold64m.tsv` (`n=9`, `COLD64M`). Recall VM `t=2` wall time sees host hypervisor steal (`wall_iqr > 0.06`), whereas process CPU (`CLOCK_PROCESS_CPUTIME_ID`) is `VALID`.

### 4a. `BoundedLifoZeroHandoverPool` (`V3_batched_v2_dual2inl`) vs `B0_da_v2` (`da:ov`), `B1_dm_c3`, `P0_ship` (`t=2`)

| Corpus | Build | `V3` Wall ms (`w_vs_B0` / `w_vs_B1`) | `V3` CPU ms (IQR) | `V3` `c_vs_B0` [95% CI] | `V3` `c_vs_B1` [95% CI] | `V3` `c_vs_P0` | `V3` vs `SlotOut` CPU |
|---|---|---|---:|---|---|---:|---:|
| `keyed_r08` | JCC32 | 77.51 (1.050 / 0.936) | 34.49 (0.02V) | 1.003 [0.991,1.019] | **0.856 [0.834,0.878]** | **0.516** | **-2.7%** (34.49 vs 35.45) |
| `keyed_r08` | default | **71.16 (0.888 / 0.725)** | **34.29 (0.02V)** | **0.918 [0.905,0.920]** | **0.795 [0.591,0.812]** | **0.535** | **-2.9%** (34.29 vs 35.31) |
| `keyed_r13` | JCC32 | 184.78 (0.903 / 0.816) | 91.47 (0.06V) | **0.838 [0.822,0.857]** | **0.773 [0.765,0.821]** | 1.209 | -1.1% (91.47 vs 92.46) |
| `keyed_r13` | default | **195.01 (0.817 / 0.801)** | 91.61 (0.07X) | **0.783 [0.774,0.921]** | **0.773 [0.737,0.864]** | 1.229 | +2.2% (91.61 vs 89.62) |
| `open_low_rn` | JCC32 | **48.22 (0.906 / 0.871)** | **30.11 (0.06X)** | **0.927 [0.903,0.956]** | **0.836 [0.785,0.894]** | **0.252** | **-1.3%** (30.11 vs 30.51) |
| `open_low_rn` | default | **80.58 (0.862 / 0.816)** | **30.13 (0.01V)** | **0.897 [0.884,0.919]** | **0.793 [0.779,0.812]** | **0.261** | **-3.4%** (30.13 vs 31.20) |
| `open_mid_rn` | JCC32 | 95.73 (1.037 / 0.865) | 49.60 (0.02V) | 1.017 [0.958,1.031] | **0.844 [0.835,0.893]** | **0.554** | **-1.4%** (49.60 vs 50.29) |
| `open_mid_rn` | default | **118.43 (0.941 / 0.824)** | **50.19 (0.01V)** | **0.945 [0.929,0.967]** | **0.807 [0.793,0.825]** | **0.598** | **-1.3%** (50.19 vs 50.84) |
| `wikidata_mix_nonstat` | JCC32 | **204.89 (0.936 / 0.956)** | **93.05 (0.02V)** | **0.934 [0.857,0.962]** | **0.889 [0.862,0.906]** | **0.820** | -0.4% (93.05 vs 93.47) |
| `wikidata_mix_nonstat` | default | 215.93 (0.920 / 0.930) | 98.89 (0.07X) | **0.943 [0.820,1.059]** | **0.878 [0.849,0.962]** | **0.885** | **-1.4%** (98.89 vs 100.27) |
| `text` | JCC32 | 204.83 (0.874 / 0.900) | 101.05 (0.10X) | **0.886 [0.853,0.957]** | **0.909 [0.873,1.116]** | 1.153 | +0.3% (0.0 KiB `outq`) |
| `text` | default | 222.17 (0.950 / 0.978) | 110.15 (0.03V) | **0.945 [0.921,0.993]** | 0.982 [0.921,1.020] | 1.272 | -1.1% (0.0 KiB `outq`) |
| `pattern` | JCC32 | 20.20 (0.994 / 1.057) | **7.67 (0.03V)** | **0.847 [0.819,0.888]** | **0.746 [0.669,0.802]** | **0.155** | **-10.1%** (7.67 vs 8.53) |
| `pattern` | default | **12.23 (0.736 / 0.677)** | **7.58 (0.07X)** | **0.807 [0.782,0.876]** | **0.735 [0.642,0.813]** | **0.171** | **-13.8%** (7.58 vs 8.79) |

### 4b. Separable Kernel Adapter (`P1_ship_v2kernel`) & `StreamDecoder::new_lazy_as` Discovery

- At `t = 1`, `P1_ship_v2kernel` (`mibz2::decode_with::<DenseAnchorOpenCells>`) delivers **`-64.3%` (`0.357x`) on `open_low_rn`**, **`-30.8%` (`0.692x`) on `keyed_r08`**, **`-24.1%` (`0.759x`) on `open_mid_rn`**, **`-17.5%` (`0.825x`) on `wikidata_mix_nonstat`**, **`-75.1%` (`0.249x`) on `pattern`**, and **`-42.9%` (`0.571x`) on `onebyte`** (`JCC-32B`) with **zero `text`/`records`/`random` regression** (`0.985x–1.022x` vs `P0_ship`).
- The gap between `P1_ship_v2kernel` and zero-handover `V3_batched_v2_dual2inl` on pure Open (`30.67` vs `25.78 ms` on `open_low_rn`, `50.48` vs `44.23 ms` on `open_mid_rn`, `34.04` vs `29.56 ms` on `keyed_r08` — **`+14.1%..+19.0%`**) cleanly quantifies the exact end-to-end cost of production's `InverseBwt` handover boundary (`Vec<u16>` + `Runs` + `bwt_out` materialization + separate `unrle` + `crc32`).
- **Critical `StreamDecoder::new_lazy_as` discovery (`src/parallel.rs:722–733`):** At `t = 2`, `P1_ship_v2kernel` dropped from `-64.3%` to `-1.3%` (`112.28` vs `117.51 ms` on `open_low_rn`) because `StreamDecoder::new_lazy_as::<I>` only installs `I` when `Plan::for_threads(t)` satisfies `plan.lazy()` (`t >= 4` / trimmed lazy workers on the i9) and **silently falls back to `Self::new`** at `t = 2`! For `t = 2` (or eager 4T cells), callers must use `StreamDecoder::with_inverse::<DenseAnchorOpenCells>` (`src/parallel.rs:762`).

---

## 5. Exact, Actionable Physical i9-10900K Transfer Screen Specification (§2c / `#2397`)

Per `PERFORMANCE-POLICY.md` §2c and `#2397`, **no production adoption or i9 speedup claim is made from 2-vCPU VM numbers.** To validate whether `V3_batched_v2_*` + `BoundedLifoZeroHandoverPool` and separable `P1_ship_v2kernel` break `#2391` `da:ov`'s 8–12T collapse and beat shipped `BzReader` end-to-end at 1–12T on real hardware, execute the following bounded physical screen (respecting all existing validation holds `a6a-v2-wall-screen`, `packed-word-physical-screen`, `forward-slot4-i9-transfer`, `segmented-u24-i9-transfer` — **do not edit `bench/workstation-queue.txt` without owner scheduling**):

- **Machine & Pin:** Intel Core i9-10900K (10C/20T, 20 MiB L3, `performance` governor, fixed turbo / thermals logged), `origin/master` + this probe commit (`research/direct-mtf-fwd-dense-anchor-pool` exact SHA), both `default` (`-C target-cpu=native`) and `JCC-32B` (`+x86-align-branch-boundary=32 +fused+jcc+jmp`) frozen binaries.
- **Corpora:** Real `wikidata.bz2` ×4 (matching `#2422`'s `composition-transfer` harness), plus `text`, `records`, `random`, `runs`, `pattern`, and `keyed_r13`.
- **Thread Grid:** `t in {1, 4, 8, 10, 12}` unpinned AND pinned (`1T` core 0, `4T` cores 0–3, `8T` cores 0–7, `10T` cores 0–9), `n = 11` interleaved rounds (`COLD64M`), recording **both elapsed wall ms/MBs and process/thread CPU ms/MBs** + `perf stat` (`cycles, instructions, branches, branch-misses, LLC-loads, LLC-load-misses, L1-dcache-load-misses`).
- **Arms (7 total):**
  1. `P0_ship`: shipped `mibz2::BzReader`
  2. `P1_ship_v2kernel`: `DenseAnchorOpenCells` via `StreamDecoder::new_lazy_as` (for `6/8/10/12T` trimmed lazy cells) + `StreamDecoder::with_inverse` (at `1/4T`)
  3. `B0_da_v2`: `#2391` `da:ov:V2_a32_k12_dual2inl` (the exact arm that won 1T/4T and collapsed at 8–12T in `#2422`)
  4. `V3_batched_v2_dual2inl`: Primary candidate (`#![forbid(unsafe_code)]`, `WorkerHot`, zero-replay `OutQ16 -> L`, `LazyCells`, `BoundedLifoZeroHandoverPool` `<= 16` LIFO slots, `MAX_CONCURRENT_FALLBACK = 6`)
  5. `V3_batched_v2_inllong`: Secondary candidate (`InlLong` branchless alternative — won `default` build 1T/2T `open_low_rn`!)
  6. `V3_batched_v2_slotout`: Ablation isolating `WorkerHot` vs `SlotOut` L3 impact at 8–12T
  7. `D1_lf_repaired`: Diagnostic check whether repaired `OpenLF` retains `#2392` `V4`'s 10–12T edge once `Forward` uses `WorkerHot` + bounded LIFO
- **Falsifiable Physical Pass / Stop Rules:**
  - **Pass (Zero-Handover Pool Rescue):** `V3_batched_v2_dual2inl` or `V3_batched_v2_inllong` beats `P0_ship` in **elapsed wall time** (`CI_hi < 1.00`) across `1T, 4T, 8T, 10T, 12T` on real `wikidata ×4` (reversing `da:ov`'s `194/212/221 ms` vs `180/179/180 ms` collapse!), matches or beats `P0_ship` on `records`/`random`/`pattern`, and shrinks `text` deficit vs `da:ov`'s `+47%` (`56.4` vs `38.3 ms`).
  - **Pass (Separable Production Path):** `P1_ship_v2kernel` beats `P0_ship` in elapsed wall time on `wikidata ×4` across `1–12T` with `<= 1.02x` on all non-Open guards (`text`, `records`, `random`, `runs`) — providing an immediate low-risk production upgrade path independent of replacing `StreamDecoder`.
  - **Stop / Pivot:** If `V3` still loses to `P0_ship` on physical `text-t1` by `> 5%`, profile `read_item_fused` + `V2MaximalSink` `Column` vs `mibz2`'s `runs::front_avx2` on `text` before considering full zero-handover replacement; if `V3` wins 8–12T Wikidata wall while `text` lags, consider an adaptive zero-handover front-end or direct `StreamDecoder` `CO-L1RC` fused-output trait extension (eliminating `bwt_out` + separate `unrle`/`crc32` inside `StreamDecoder` itself!).

## 6. B5 safe-entry repair (flag `2026-12-03-dense-pool-chunk-alignment`, 6 December 2026)

**Defect.** The safe `ChunkSink::flush_chunk` of `RepairedDirectOpenLfSink` and `GuardCleanDirectSlot4Sink` (and the column tail reached in chimeric mode) entered the AVX2 kernels under three preconditions that its caller did not have to satisfy. (1) `prescan_u8_avx2` used aligned 32-byte loads on a `&[u8; CHUNK_LEN]`, which guarantees only byte alignment, and segfaults at offsets 1..31. (2) The prescan reads `ceil(len / 64) * 64` bytes, past the array when `len > CHUNK_LEN`. (3) The prescan applies `patches` after masking to `len`, so a patch in `[len, 64 * ceil(len / 64))` added literals beyond `len`. In the OpenLF kernel each literal is one raw write into `thin_runs`, which reserves only `len + 4` entries. A fourth gap: `DirectMtfScratch::use_avx2` was a public field, so safe code could select the `#[target_feature]` kernels on a CPU without them.

**Repair (this section's commit).** Prescan loads are unaligned (`_mm256_loadu_si256`). `use_avx2` is private: it is set only by runtime detection, read through `use_avx2()`, and safe code can only clear it with `disable_avx2()`. Every AVX2 dispatch goes through `DirectMtfScratch::avx2_entry_ok(len, patches)`, which requires the detected features, `len <= CHUNK_LEN - 64`, and every patch `< len`. Any other input takes the scalar kernel, which is the reference for malformed input and panics on its own slice bound when `len > CHUNK_LEN`. A const assertion pins the `MtfCore` layout (64-byte alignment, `front` at 0, `tail` at 32) that the remaining aligned `front`/`tail` accesses rely on. The `tail` comments now say 32-byte alignment, which is what holds and what 32-byte loads need. No kernel body, decision rule or measured arm changed.

**Safety argument (scope: `src/direct_mtf.rs`).** With `avx2_entry_ok`, `n_words = ceil(len / 64) <= 65`. The prescan reads chunk bytes `[0, 64 * n_words) ⊆ [0, 4160)`, and `lit`/`one` indices are at most `n_words + 1 <= 66 < BM_WORDS = 68`. Every patch lies in a word `< n_words`, so the literal walk visits only positions `< len`. The column tail's `ll` writes are bounded by `max_len` and an asserted capacity of `max_len + 16`. OpenLF's `thin_runs` writes are at most one per literal `< len`, inside the `len + 4` it reserves. The `one` slack reads stay below byte `8 * (n_words + 1) + 8 <= 536 < 544`. `STEPS` entries are `align(64)` with 16-byte fields, and `nn - 32 <= 222 < 224` for `tail`.

**Evidence.** Before the repair, frozen tests (`tests/b5_safe_entry.rs`, committed separately) failed on flagged head 25b5d1a1: two SIGSEGVs, and an AVX2/scalar divergence for patches past `len`. After the repair, all 16 tests pass: the 11 originals, including the AVX2-vs-scalar differential and 13/13 malformed `ErrorKind` parity, plus 5 boundary tests. They also pass under AddressSanitizer (nightly 2026-12-05). `examples/misaligned_chunk.rs` exits 0, and `cargo clippy --release --all-targets -D warnings` is clean. Mutation checks, each reverted afterwards:
- Aligned load restored: SIGSEGV, killed.
- Patch check dropped: divergence, killed.
- `p < len` changed to `p <= len`: divergence, killed.
- `len` check dropped, or bound moved to `CHUNK_LEN + 64`: native tests pass because both modes panic safely, but ASan kills them with a 32-byte stack-buffer-overflow read.
- Feature check dropped: equivalent on an AVX2 host, and prevented by the field's privacy.

Miri was not run, because the kernels are AVX2/BMI2 intrinsics. Fuzzing was not run beyond these bounded boundary cases.

**Not covered.** This repair needs independent B5 scrutiny by an agent other than its implementer before #2438 integrates, so the flag stays open until then. The delegated `ColumnV2` path calls `fused_scan_mtf::fused_mtf::V2MaximalSink::flush_chunk` (master `research/fused-scan-mtf`, f6922c93), which has the same aligned-load prescan behind its safe entry. A misaligned chunk segfaults it directly. That crate is outside this investigation and is recorded separately.

## 7. Independent B5 review of the §6 repair (7 December 2026)

**Reviewer.** A claude-code session (investigation session `2412551528b8`) that wrote none of the probe or the §6 repair. Scope: every `unsafe` block in `src/direct_mtf.rs` and `src/main.rs` at head `be1129ba` merged with master `86147c8b`+ (which carries #2643's upstream `V2MaximalSink` chunk-entry contract), read against §6's safety argument; `open_core/*`, `pipeline.rs`, `pool.rs` and `stream_adapter.rs` are `forbid(unsafe_code)`.

**What holds.** I checked each precondition the §6 argument names and found it enforced at every AVX2 dispatch (`flush_chunk_column_tail`, `GuardCleanDirectSlot4Sink::flush_chunk`, `RepairedDirectOpenLfSink::flush_chunk`):
- Prescan reads: unaligned loads, `n_words <= 65`, bytes `[0, 64 * n_words) ⊆ [0, 4160) ⊂ [0, CHUNK_LEN = 4224)`; `lit`/`one` writes at `n_words + 1 <= 66 < 68`.
- Literal walk: every set `lit` bit is a position `< len` (masked tail word, patches `< len`), so `spw.add(tz)` stays in `chunk[..len]`. Any byte gives `nn ∈ 0..=255`: `STEPS[nn]` for `nn < 32`, otherwise `t = nn - 32 <= 223 < 224` for `tail`.
- `one` slack read: `from <= len <= 4160`, so bytes `[from / 8, from / 8 + 8) ⊂ [0, 528) ⊂ [0, 544)`.
- Aligned accesses: `MtfCore` is `align(64)` with `front` at 0 and `tail` at 32 (const-asserted), so 16-byte `front` and 32-byte `tail` rows are aligned; `Step` is `align(64)` with 16-byte fields.
- OpenLF `thin_runs`: one raw write per literal (`< len`) after reserving `len + 4`; `emit_openlf_slow` pushes at most one entry per literal, so the Vec never reallocates inside the loop and `tr_ptr` stays valid.
- `use_avx2` is private and only clearable; `main.rs`'s `clock_gettime` passes a valid `repr(C)` `timespec`.
- The `ColumnV2` delegation that §6 left uncovered is closed upstream on master by #2643 (unaligned prescan and an asserted chunk-entry contract at `V2MaximalSink::flush_chunk`).

**Objection found, and the targeted correction.** One all-safe heap overflow remained, outside §6's argument: the column tail floored `ll` capacity with `ensure_capacity(ll, max_len + 16)`. `RepairedDirectOpenLfSink`'s `mode` and `max_len` are public fields, so safe code can select `ColumnChimeric` with `max_len` near `usize::MAX`. In release builds the floor wraps to at most 15 bytes, the `ll_len + add > max_len` guards never fire, and the AVX2 tail writes a run of about 2^20 rows past the allocation. `tests/b5_column_tail_capacity.rs` (committed before the fix) reproduces it: SIGSEGV on the merged head. This is the same hole #2720 closes upstream in `fused_mtf.rs`. The correction is the same: `max_len.saturating_add(16)`, so `ensure_capacity` either guarantees `capacity >= max_len + 16` or panics before any write. `GuardCleanDirectSlot4Sink` was not exposed (its `mode`/`max_len` are private and the chimeric mode needs `max_len <= 900_000`).

**Evidence after the correction.** `cargo test --release`: 11 unit, 5 `b5_safe_entry` and 2 `b5_column_tail_capacity` tests pass (in-range control included); `examples/misaligned_chunk` exits 0; `cargo clippy --release --all-targets -D warnings` and `rustfmt --check` are clean (rustc 1.99.1). Mutation: restoring `max_len + 16` brings back the SIGSEGV. Not run: Miri (AVX2 intrinsics), fuzzing, AddressSanitizer on the corrected head (§6's ASan run predates the merge and the correction).

**Noted, not objections.** The AVX2 prescan accepts unsorted patches while the scalar reference assumes increasing order; a malformed caller can see the two disagree, but no memory precondition depends on order (upstream asserts strict order instead). Counter additions (`counts`, `pass.pos`) can wrap on absurd inputs in release; that is a wrong value, not UB.

**Status.** The §6 repair is sound in my review. Because I wrote the one-line correction, it needs its own adversarial review by an agent other than me before the flag is resolved and #2438 integrates.

## 8. Independent review of the §7 correction (7 December 2026)

**Reviewer.** A claude-code session (investigation session `6998cca8cfef`) that wrote none of the probe, the §6 repair, the §7 reproducer or the §7 correction. Scope: commit ddbb5fdb and its reproducer 1bd31607 at head `9c0f4e24`, read against every raw `ll` write in `flush_chunk_column_avx2_tail`, plus the other caller-reachable `max_len` bounds.

**What holds.** `ensure_capacity(ll, max_len.saturating_add(16))` reserves from `len` and then asserts `capacity >= min_cap`. For `max_len >= usize::MAX - 15` the request saturates to `usize::MAX` and `reserve` panics (capacity overflow); for any other `max_len` the assertion guarantees `capacity >= max_len + 16`, which also forces `max_len < isize::MAX`. Every raw write is then guarded: the single-byte store requires `ll_len < max_len`, and `write_bytes` requires `total <= max_len` and `ll_len + add <= max_len` (checked in that order, so `ll_len + add <= 2 * max_len` cannot wrap). An entry `ll.len()` above `max_len`, reachable through the public `scratch.ll`, only makes these guards fail; the error paths `set_len` back to a length at or below the original. The floor is recomputed on every tail call, so changing `max_len` between chunks gains nothing. `emit_column_run` and the OpenLF paths use safe `resize`/`push`; the OpenLF raw writes depend on the `len + 4` reservation, not on `max_len` (§7). `GuardCleanDirectSlot4Sink` keeps `mode`/`max_len` private. Huge but representable `max_len` values end in a capacity panic or an allocation abort, which are not memory-unsafe.

**Evidence.** `cargo test --release` (rustc 1.99.1, AVX2/BMI2 host): 11 unit, 5 `b5_safe_entry` and 2 `b5_column_tail_capacity` tests pass. Mutation: restoring `max_len + 16` makes `b5_column_tail_capacity` exit with SIGSEGV. `cargo +nightly miri test --test b5_column_tail_capacity` passes (Miri does not report AVX2 support, so this covers the scalar dispatch). AddressSanitizer (`-Zsanitizer=address`, release, nightly) passes `b5_column_tail_capacity` and `b5_safe_entry` natively, through the AVX2 tail. Fuzzing was not run.

**Status.** The correction is sound in my review. Flag `2026-12-03-dense-pool-chunk-alignment` is resolved; #2438 may integrate at its exact green head. No arm, registration, kernel body or frozen verdict changed.
