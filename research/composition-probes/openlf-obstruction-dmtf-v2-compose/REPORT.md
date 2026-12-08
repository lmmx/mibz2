# Report: Real-Wikidata `OpenLF` Obstruction Dissection & Guard-Clean `Direct-MTF` / V2 Composition

- **Investigation ID:** `decoder-composition--openlf-obstruction-dmtf-v2-compose`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base `origin/master`:** `f1305143b45f7908dfe1228e57b6df4bf294ed36`
- **Pre-Data Protocol Commit:** `02c8e5b25edf83a75c390ab169b57de85c593833` (`PROTOCOL.md`)
- **Hardware & Environment:** 2-vCPU Haswell Xeon VM (`rustc 1.100.0`, AVX2/BMI2, Valgrind Callgrind `D1=32K / L2=256K / L3=2M`). **VM CPU/wall timings and Callgrind simulations are diagnostic and screening evidence, not physical i9-10900K adoption evidence (§2c/#2397).**
- **Safety:** `#![forbid(unsafe_code)]` across 100% of library modules (`src/lib.rs`, `src/dissect.rs`, `src/cycle_v2.rs`, `src/openlf_v2.rs`, `src/pipeline_v2.rs`; zero new `unsafe` in library code; `unsafe` strictly limited to `clock_gettime` in `src/main.rs`).

---

## Executive Summary & Frozen Verdicts

Cross-auditing the physical i9-10900K results in `#2422` (`docs/journal/2026-12-03-composition-transfer/results.md`, bundle `origin/evidence 1d0747fb`) against instrumented runs on **real pinned Wikidata** (`bench/wikidata.json`, 431 blocks, 209.70 MB, 12 streams) resolved both architectural questions:

1. **Exact Root Cause of `#2392` Reverse `OpenLF` (`V1`/`V4`) Physical i9 1T/4T Regression (`+6.5%` / `+4.3%`):**
   - Real Wikidata consists of **230–233 full Open blocks** (98.7% of output bytes, `m/n = 0.126`, `26.02M` rows, `avg_ns = 3,253`) plus **198 tiny runt blocks** (~13.6 KiB avg).
   - Across those 230 Open blocks, `V4_orig_openlf` executes `14.06M` thin runs where **`7.4%` (`1.04M` thin runs, `35.9%` of all `m` rows!) have width `w = 5..16` and hit `#[cold] #[inline(never)] wire_tail_5_to_16`**, and **`5.49%` (`771,658` calls, `3,355/block`) hit `#[cold] wire_cross_rv`**. Together with `Orig` Phase-B spelling (`tape_long = 6.5%` -> `1.68M` cold slab calls, despite **`dual_fast = 89.1%`**), this inflicted **`+198k` extra branch mispredicts** on `w00` (`1,434.3k` vs `C2_co16`'s `1,236.2k`) and **`+38.0M` extra instructions** vs `#2391` `C2_v2_dual2inl` (`346.32M` vs `308.34M`).
   - Meanwhile, `V1_orig_backra` exploded L3 write traffic (`L3_2M DLmw = 1,228.9k` vs `C2_co16`'s `698.0k`, `+76%`) and L2 read misses (`2.16×`) from `878.9 KiB` `bwt_out` stitching, explaining its physical i9 collapse from `1.065x` (1T) to `1.225x` (10T).
   - Conversely, `V4` cut `memset` `Ir` by `-89%` (`14.89M -> 1.61M`) and `L2_256K DLmw` by `-17.5%` (`1,374.6k -> 1,134.4k`) by eliminating `OutQ16` and `bwt_out`, explaining its physical i9 `+7.5pp` concurrency swing from `1.043 HARM` (1T) to `0.968 WIN` (12T).

2. **M2 (`openlf-wikidata-obstruction-inllong`) — STRONG RESCUE OVER `V4_orig_openlf` + GUARD CLEAN PASS + SCOPED 1T OBSTRUCTION vs `C2_v2_dual2inl` (Actionable §2c/#2397 Physical i9 High-Concurrency Candidate):**
   - `M2_lf_w8inl_dual2inl` (guard-clean `V2MaximalSink` `ColumnDirect` delegation + inline branchless SIMD `wire_lf_w8_inl` + branchless `wire_cross_rv_simd` + `#2391` V2 single-load `chase_batch` + reverse `rchunks_exact(2)` `Dual2Inl` spelling, zero `OutQ16`, zero `bwt_out`):
     - **Rule 0:** `168/168` exact SHA-256 parity on both `default` and `JCC-32B`, `13/13` malformed `ErrorKind` parity (seq + par), `clippy -D warnings` clean, zero new `unsafe`.
     - **Rule 1 (Callgrind `w00`):** Cuts `V4`'s `Ir` by **`-23.31M` (`-6.7%`, `346.32M -> 323.01M`, beating `C2_co16`'s `339.46M`)**, cuts `Bcm` by **`-123.0k` (`1,311.3k`, beating `C2_v2_dual2inl`'s `1,314.4k`; `M2_lf_w8inl_inllong` cuts `-187.7k` to `1,246.6k` matching `C2_v2_inllong`'s `1,243.1k`)**, and preserves `V4`'s **`-17.5% L2_256K DLmw`** (`1,133.5k` vs `1,374.6k`). Fails the strict 1T Rule 1 L3 predicate vs `C2_v2_dual2inl` (`77.8k` vs `51.3k L3_DLmr`, `821.0k` vs `698.8k L3_DLmw`) because `thin_runs` + `run_pool` spill a 2 MiB slice at 1T.
     - **Rule 2 (1T Real Wikidata `COLD64M`, `n=7`):** Beats `V4_orig_openlf` **7/7 on both builds** (`0.9249 [0.888, 0.948]` `-7.5%` default; `0.9513 [0.947, 0.965]` `-4.9%` JCC-32B), erasing `V4`'s deficit vs `C3_orig_dmtf` (`1.009x` / `0.998x`) and beating `C2_co16` and `C1_v2b`. Retains an irreducible, JCC-invariant **`+7.0%–7.5%` 1T CPU gap vs `C2_v2_dual2inl`** (`1.0751` def; `1.0701` JCC) — **SCOPED 1T OBSTRUCTION** caused by `DirectOpenLfSink::flush_chunk_openlf_avx2` (`61.55M Ir`) + `wire_lf_w8_inl` (`26.66M Ir`) = `88.21M Ir` vs `C2_v2`'s unfused `V2MaximalSink` + `push_batch_slot8` + `memset` + `wire_fwd_edges` (`78.9M Ir`).
     - **Rule 3 (6-Guard Panel, both builds):** **GUARD CLEAN PASS (12/12 cells clean)** — eliminates ALL four `#2392` guard regressions (`records` `0.992/0.996x`, `random` `0.993/1.008x`, `runs` `0.982/0.939x`, `pattern` `0.923/0.927x`) and beats `C2_v2_inllong` on `text` (`-7.2%` to `-8.5%`), `pattern` (`-7.3%` to `-7.8%`), `runs` (`-1.8%` to `-6.1%`), and `onebyte` (`-3.3%` to `-4.4%`).
     - **Rule 3 (2T Parallel Wikidata, persistent worker pool + multi-stream cache reuse):** Beats `V4_orig_openlf` **7/7 on both builds** (`0.9198` `-8.0%` def; `0.9708` `-2.9%` JCC), **flips to beat `C3_orig_dmtf` on both builds** (`0.9327 7/7` `-6.7%` def; `0.9527 6/7` `-4.7%` JCC), and **narrows the gap to `C2_v2_dual2inl` from `+7.5%` (1T) to `+1.55%` (`1.0155 [0.974, 1.019]`) on `default` and from `+7.0%` to `+5.4%` (`1.0540 [0.993, 1.092]`) on `JCC-32B`**, motivating a direct **§2c/#2397 physical i9-10900K transfer screen at `1/4/8/10/12T`**.

3. **M1 (`guard-clean-dmtf-forward-v2-compose`) — DECISIVE SCOPED OBSTRUCTION (Do Not Fuse Direct AVX2 MTF into Forward `Slot4`):**
   - Even `#2392`'s own `C3_orig_dmtf` executes `+13.3M` MORE instructions (`352.75M` vs `339.46M`) and `1.95×` MORE `L3_2M DLmr` (`100.1k` vs `51.3k`) than unfused `C2_co16` (`V2MaximalSink + Slot8`), because holding 8× YMM MTF registers and 256-bucket `OutQ16` `Slot4` pointers simultaneously in `flush_chunk_slot4_avx2` (`63.90M Ir`) spills registers and halves `OutQ16` batching capacity vs `Slot8` (`52.4M Ir`).
   - Adding a chunk-0 `DirectOpenLf` probe (`M1_clean_dmtf_fwd`) eliminated `C3`'s `records`/`random`/`pattern`/`text` regressions and its 198 Wikidata Huffman replays, **but** regressed Wikidata `1.045–1.062x` vs `C3` (`1.126–1.152x` vs `C2_v2_dual2inl`) from chunk-0 replay overhead on all 219 Open blocks and still regressed `runs` (`1.067–1.101x`, `rep=1` on chunk-1+ `open_cap` overflow).
   - **Architectural conclusion:** For Forward `CO-L1RC`, keep **unfused `V2MaximalSink` + `Slot8` + `#2391` V2 `Dual2Inl`/`InlLong`** (`C2_v2_dual2inl`: `-23.2%` vs `C0_ship`, `-6.7%` vs `C3_orig_dmtf` at 1T); do not fuse Direct AVX2 MTF into Forward `Slot4`.

---

## Stage 1: Real-Wikidata Causal Dissection

Raw receipt: `data/stage1_dissect.txt` (pinned `wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 decoded bytes).

| Property (230 Open blocks = 98.7% of decoded bytes) | Measured Real Wikidata | Architectural Consequence |
|---|---:|---|
| Total blocks / Open blocks / Runt (`chim_final`) blocks | 431 / 230 / 198 (+3 `chim_chunk`) | `#2392` `C3` ran **198 full Huffman replays** + 198 wasted 900 KiB `out` memsets (178 MB/1×, 713 MB/4×) on ~13.6 KiB runts |
| Open geometry (`rows`, `m`, `m/n`, `ns`, `avg_ns`, `wide`) | 207.0M / 26.02M (`0.126`) / 748,078 (`3,253`) / 0 | Dense strips (`avg_ns = 3,253`); 0 wide-block fallbacks |
| Thin runs (`total = 14,063,968`) width histogram | `w=1`: 75.4%, `w=2..4`: 17.2%, **`w=5..8`: 3.7%, `w=9..16`: 3.7%** | **`7.4%` (`1.04M` thin runs, `35.9%` of all `m` rows!) hit `#[cold] wire_tail_5_to_16`** in `#2392` `V4` |
| `wire_cross_rv` calls | **771,658 (`5.49%` of thin runs, `3,355/block`)** | Hot on Wikidata, yet marked `#[cold]` with branchy scalar loop in `#2392` `V4` |
| Word dictionary / tape spelling | `dict_long = 26.1%`, `tape_long = 6.5%` (`1.68M` calls), **`dual_fast = 89.1%`** | `V4` used unoptimized `Orig` spelling (1.68M cold slab calls); `dual_fast = 89.1%` exceeds synthetic `open_mid_rn` (`82.7%`), making `#2391` V2 `Dual2Inl` highly effective in reverse |

---

## Rule 0: Exactness & Safety

- `cargo clippy --manifest-path research/composition-probes/openlf-obstruction-dmtf-v2-compose/Cargo.toml --release --all-targets -- -D warnings`: **PASS (0 warnings)**
- `cargo test --manifest-path research/composition-probes/openlf-obstruction-dmtf-v2-compose/Cargo.toml --release`: **PASS (2/2, including synthetic `WireMode × SpellMode` exact parity and `13/13` malformed `ErrorKind` parity on seq + par across all 6 V2 engines)**
- Exact SHA-256 parity across `wikidata` + 6 guards × `t=1,2`:
  - `default` build (`data/verify_default.txt`): **`VERIFY PASS: 168/168 exact SHA-256 parity checks`**
  - `JCC-32B` build (`data/verify_jcc32.txt`): **`VERIFY PASS: 168/168 exact SHA-256 parity checks`**
- Zero new `unsafe` in library modules (`#![forbid(unsafe_code)]` on all 5 library files).

---

## Rule 1: Deterministic Callgrind Cache & Branch Simulation (`wikidata_w00`, 37 blocks, 19.80 MB)

Raw receipt: `data/callgrind_w00_def.tsv` (`--cache-sim=yes --branch-sim=yes --D1=32768,8,64`, run at both `L2=262144,8,64` and `L3=2097152,16,64`).

| Arm | `Ir` (M) | vs `V4` | `D1mr` (k) | `L2_DLmr` (k) | `L2_DLmw` (k) | `L3_DLmr` (k) | `L3_DLmw` (k) | `Bcm` (k) | vs `V4` `Bcm` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C2_co16` | 339.46 | -2.0% | 3,502.3 | 1,199.2 | 1,372.7 | 51.3 | 698.0 | 1,236.2 | -198.1k |
| `C2_v2_inllong` | 313.44 | -9.5% | 3,562.9 | 1,228.5 | 1,374.4 | 51.3 | 698.7 | 1,243.1 | -191.2k |
| `C2_v2_dual2inl` | **308.34** | **-11.0%** | 3,564.6 | 1,228.6 | 1,374.6 | **51.3** | **698.8** | 1,314.4 | -119.9k |
| `C3_orig_dmtf` | 352.75 | +1.9% | 3,555.3 | 1,282.9 | 1,426.2 | 100.1 | 735.7 | 1,272.0 | -162.3k |
| `V1_orig_backra` | 338.06 | -2.4% | 4,789.8 | 2,586.3 | 1,378.1 | 47.0 | 1,228.9 | 1,507.5 | +73.2k |
| `V4_orig_openlf` | 346.32 | base | 3,485.1 | 1,214.4 | 1,134.4 | 78.0 | 820.9 | 1,434.3 | base |
| `M1_clean_dmtf_fwd` | 354.26 | +2.3% | 3,569.6 | 1,288.0 | 1,409.4 | 99.6 | 734.6 | 1,275.8 | -158.5k |
| `M2_lf_w4cold_inllong` | 331.14 | -4.4% | 3,535.2 | 1,213.5 | 1,133.4 | 77.9 | 820.9 | 1,430.0 | -4.3k |
| `M2_lf_w4inl_inllong` | 324.53 | -6.3% | 3,535.2 | 1,213.5 | 1,133.5 | 77.8 | 820.7 | 1,322.2 | -112.1k |
| `M2_lf_w8inl_inllong` | 327.26 | -5.5% | 3,535.2 | 1,213.5 | **1,133.5** | 77.8 | 820.7 | **1,246.6** | **-187.7k** |
| `M2_lf_w8inl_dual2inl` | **323.01** | **-6.7%** | 3,536.2 | 1,213.5 | **1,133.5** | 77.8 | 821.0 | 1,311.3 | -123.0k |
| `M2_lf_w16bl_dual2inl` | 327.03 | -5.6% | 3,536.2 | 1,213.6 | 1,133.4 | 77.8 | 821.1 | 1,273.3 | -161.0k |

**Per-function attribution of the remaining `+14.67M Ir` gap (`M2_lf_w8inl_dual2inl` 323.01M vs `C2_v2_dual2inl` 308.34M):**
- `chase_batch::<12>` (`21.42M Ir`, `968 Bcm`) and `spell_cycle_dual2inl::<true>` (`26.70M Ir`) match Forward `C2_v2_dual2inl` (`26.7M Ir`) identically.
- `wire_lf_w8_inl` dropped wiring cost from `V4`'s `36.9M Ir / 253k+ Bcm` to `26.66M Ir / 123.3k Bcm` (`-10.2M Ir`, `-130k Bcm`).
- The residual `+14.7M Ir` sits structurally in `DirectOpenLfSink::flush_chunk_openlf_avx2` (`61.55M Ir`) + `wire_lf_w8_inl` (`26.66M Ir`) = `88.21M Ir` vs `C2_v2`'s `V2MaximalSink` (`27.9M`) + `push_batch_slot8_nm_ne` (`31.0M`) + `memset` (`14.8M`) + `wire_fwd_edges` (`5.2M`) = `78.9M Ir`, plus `M2`'s `28.85M Ir` `memcpy` (slightly higher due to reverse-run slab population).
- **Peak worker Open heap:** `M2` retains `V4`'s zero `OutQ16` and zero `bwt_out` layout (`~2.0 MiB` active Open buffers vs `~3.0 MiB` for Forward `CO-L1RC` with `OutQ16`, and `~3.9 MiB` for `V1_orig_backra` with `bwt_out`).

---

## Rule 2: Paired 1T Confirmation on Real Pinned Wikidata (`209.70 MB`, `n=7`, `COLD64M`, `taskset -c 0`)

Raw receipts: `data/wikidata_1t_def_cold64m.tsv`, `data/wikidata_1t_jcc_cold64m.tsv`.
**Important separation of metrics:** Both thread CPU time (`CLOCK_THREAD_CPUTIME_ID`) and elapsed wall time (`Instant`) are reported separately. On this shared 2-vCPU VM, hypervisor steal inflated 1T elapsed wall by `2.2–3.1×` (`iqr_w = 0.12–0.55`); thread CPU is used for VM arm-to-arm screening, while physical i9-10900K elapsed wall remains mandatory for adoption (§2c/#2397).

### Default Build (`RUSTFLAGS=""`)

| Arm | `cpu_ms` | `iqr_c` | `MB/s_c` | `wall_ms` | `iqr_w` | `MB/s_w` | vs `C2_v2_dual2inl` (CPU) | vs `V4_orig_openlf` (CPU) | vs `C3_orig_dmtf` (CPU) |
|---|---:|---:|---:|---:|---:|---:|---|---|---|
| `C0_ship` | 865.33 | 0.113 | 242.3 | 2811.17 | 0.497 | 74.6 | `1.3018 [1.275,1.347] 0/7` | `1.1018 [1.097,1.174] 0/7` | `1.2051 [1.180,1.271] 0/7` |
| `C1_v2b` | 729.74 | 0.053 | 287.4 | 2227.67 | 0.545 | 94.1 | `1.1214 [1.096,1.129] 0/7` | `0.9427 [0.938,0.971] 7/7` | `1.0331 [1.017,1.057] 0/7` |
| `C2_co16` | 703.32 | 0.059 | 298.2 | 2338.05 | 0.507 | 89.7 | `1.0658 [1.046,1.088] 0/7` | `0.9297 [0.902,0.941] 7/7` | `1.0013 [0.975,1.027] 3/7` |
| `C2_v2_inllong` | 682.92 | 0.042 | 307.1 | 2046.75 | 0.221 | 102.5 | `1.0388 [1.016,1.081] 0/7` | `0.9083 [0.865,0.930] 7/7` | `0.9667 [0.948,0.997] 6/7` |
| **`C2_v2_dual2inl`** | **646.99** | 0.054 | **324.1** | 1972.56 | 0.221 | 106.3 | `1.0000 (base)` | **`0.8602 [0.835,0.862] 7/7`** | **`0.9426 [0.915,0.950] 7/7`** |
| `C3_orig_dmtf` | 709.80 | 0.052 | 295.4 | 2069.80 | 0.364 | 101.3 | `1.0609 [1.053,1.093] 0/7` | `0.9127 [0.911,0.934] 7/7` | `1.0000 (base)` |
| `V4_orig_openlf` | 764.08 | 0.046 | 274.4 | 2279.04 | 0.118 | 92.0 | `1.1626 [1.160,1.198] 0/7` | `1.0000 (base)` | `1.0957 [1.071,1.097] 0/7` |
| `M1_clean_dmtf_fwd` | 738.16 | 0.023 | 284.1 | 2116.59 | 0.260 | 99.1 | `1.1258 [1.100,1.153] 0/7` | `0.9661 [0.946,0.975] 7/7` | `1.0446 [1.028,1.069] 0/7` |
| `M2_lf_w4inl_inllong` | 721.05 | 0.036 | 290.8 | 2193.02 | 0.237 | 95.6 | `1.1130 [1.090,1.125] 0/7` | `0.9573 [0.937,0.968] 7/7` | `1.0503 [1.004,1.060] 0/7` |
| `M2_lf_w8inl_inllong` | 723.66 | 0.023 | 289.8 | 2243.03 | 0.286 | 93.5 | `1.1207 [1.095,1.130] 0/7` | `0.9613 [0.931,0.977] 7/7` | `1.0514 [1.020,1.056] 1/7` |
| **`M2_lf_w8inl_dual2inl`** | **698.17** | 0.050 | **300.4** | 2112.49 | 0.371 | 99.3 | `1.0751 [1.051,1.080] 0/7` | **`0.9249 [0.888,0.948] 7/7`** | `1.0089 [0.971,1.019] 3/7` |
| `M2_lf_w16bl_dual2inl` | 714.20 | 0.085 | 293.6 | 2278.14 | 0.444 | 92.0 | `1.1050 [1.074,1.157] 0/7` | `0.9505 [0.924,0.978] 7/7` | `1.0428 [1.012,1.062] 1/7` |

### JCC-32B Build (`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`)

| Arm | `cpu_ms` | `iqr_c` | `MB/s_c` | `wall_ms` | `iqr_w` | `MB/s_w` | vs `C2_v2_dual2inl` (CPU) | vs `V4_orig_openlf` (CPU) | vs `C3_orig_dmtf` (CPU) |
|---|---:|---:|---:|---:|---:|---:|---|---|---|
| `C0_ship` | 782.65 | 0.069 | 267.9 | 1615.75 | 0.368 | 129.8 | `1.3025 [1.287,1.350] 0/7` | `1.1539 [1.129,1.240] 0/7` | `1.1974 [1.190,1.279] 0/7` |
| `C1_v2b` | 632.39 | 0.051 | 331.6 | 1559.43 | 0.167 | 134.5 | `1.0905 [1.038,1.123] 0/7` | `0.9633 [0.923,0.981] 6/7` | `1.0081 [0.994,1.024] 2/7` |
| `C2_co16` | 628.47 | 0.057 | 333.7 | 1385.96 | 0.289 | 151.3 | `1.0539 [1.040,1.093] 1/7` | `0.9313 [0.905,0.971] 7/7` | `0.9764 [0.958,1.032] 4/7` |
| `C2_v2_inllong` | 587.24 | 0.075 | 357.1 | 1387.25 | 0.298 | 151.2 | `1.0187 [0.998,1.021] 2/7` | `0.9066 [0.886,0.914] 7/7` | `0.9507 [0.915,0.969] 6/7` |
| **`C2_v2_dual2inl`** | **577.92** | 0.055 | **362.9** | 1402.99 | 0.367 | 149.5 | `1.0000 (base)` | **`0.8902 [0.888,0.896] 7/7`** | **`0.9333 [0.917,0.947] 7/7`** |
| `C3_orig_dmtf` | 627.33 | 0.048 | 334.3 | 1541.25 | 0.292 | 136.1 | `1.0715 [1.056,1.091] 0/7` | `0.9537 [0.919,0.973] 7/7` | `1.0000 (base)` |
| `V4_orig_openlf` | 650.48 | 0.059 | 322.4 | 1562.05 | 0.234 | 134.2 | `1.1233 [1.116,1.126] 0/7` | `1.0000 (base)` | `1.0486 [1.028,1.088] 0/7` |
| `M1_clean_dmtf_fwd` | 666.13 | 0.043 | 314.8 | 1685.83 | 0.257 | 124.4 | `1.1516 [1.131,1.177] 0/7` | `1.0250 [1.006,1.044] 1/7` | `1.0622 [1.052,1.077] 0/7` |
| `M2_lf_w4inl_inllong` | 636.58 | 0.074 | 329.4 | 1518.77 | 0.342 | 138.1 | `1.1014 [1.067,1.121] 0/7` | `0.9777 [0.940,0.987] 7/7` | `1.0223 [1.002,1.028] 1/7` |
| `M2_lf_w8inl_inllong` | 631.31 | 0.026 | 332.2 | 1462.88 | 0.223 | 143.3 | `1.0930 [1.059,1.095] 0/7` | `0.9585 [0.947,0.975] 7/7` | `1.0051 [1.002,1.040] 1/7` |
| **`M2_lf_w8inl_dual2inl`** | **627.96** | 0.022 | **333.9** | 1453.82 | 0.285 | 144.2 | `1.0701 [1.062,1.084] 0/7` | **`0.9513 [0.947,0.965] 7/7`** | `0.9975 [0.978,1.012] 4/7` |
| `M2_lf_w16bl_dual2inl` | 635.03 | 0.055 | 330.2 | 1550.94 | 0.215 | 135.2 | `1.0918 [1.067,1.104] 0/7` | `0.9710 [0.956,0.974] 7/7` | `1.0123 [1.002,1.024] 1/7` |

---

## Rule 3: Guard Panel (All 6 `ab gen` Scale-4 Guards) & 2T Parallel Coupling

### 3A. Guard Panel (`n=7`, `COLD64M`, `taskset -c 0`, Paired CPU Ratio vs `C2_v2_inllong`)

Raw receipts: `data/guards_1t_def_cold64m.tsv`, `data/guards_1t_jcc_cold64m.tsv`.

| Guard | Build | `C3_orig_dmtf` | `V4_orig_openlf` | `M1_clean_dmtf_fwd` | `M2_lf_w8inl_inllong` | **`M2_lf_w8inl_dual2inl`** |
|---|---|---:|---:|---:|---:|---:|
| `text` (15.88 MB) | def | `0.9484 [0.902,1.067]` | `0.9300 [0.884,0.956]` | `0.9205 [0.881,0.946]` | `0.9153 [0.871,0.921]` | **`0.9276 [0.904,1.001]`** |
| `text` (15.88 MB) | JCC | `0.9594 [0.922,0.977]` | `0.9257 [0.903,0.991]` | `0.9338 [0.904,0.964]` | `0.9280 [0.898,0.984]` | **`0.9211 [0.895,0.931]`** |
| `records` (9.60 MB) | def | **1.0822 HARM** | **1.0899 HARM** | `0.9844 [0.981,1.000]` | `0.9921 [0.980,1.005]` | **`0.9916 [0.987,1.005]`** |
| `records` (9.60 MB) | JCC | **1.1024 HARM** | **1.0978 HARM** | `1.0014 [0.988,1.020]` | `0.9880 [0.979,0.995]` | **`0.9960 [0.984,1.034]`** |
| `random` (8.00 MB) | def | **1.1100 HARM** | **1.0981 HARM** | `0.9886 [0.957,1.027]` | `1.0009 [0.982,1.049]` | **`0.9932 [0.987,1.021]`** |
| `random` (8.00 MB) | JCC | **1.1252 HARM** | **1.1506 HARM** | `1.0000 [0.978,1.031]` | `1.0024 [0.975,1.031]` | **`1.0075 [0.959,1.041]`** |
| `runs` (10.00 MB) | def | **1.0719 HARM** | `0.9966 [0.964,1.002]` | **1.0667 HARM** | `0.9869 [0.974,0.992]` | **`0.9824 [0.959,1.000]`** |
| `runs` (10.00 MB) | JCC | `1.1004 [0.982,1.305]` | `0.9841 [0.857,1.038]` | `1.1013 [0.940,1.158]` | `0.9592 [0.897,0.995]` | **`0.9392 [0.873,0.997]`** |
| `pattern` (19.60 MB) | def | `0.9260 [0.905,0.949]` | `0.9204 [0.905,0.930]` | `0.9262 [0.897,0.954]` | `0.9327 [0.910,0.939]` | **`0.9225 [0.913,0.965]`** |
| `pattern` (19.60 MB) | JCC | `0.9302 [0.911,0.948]` | `0.9067 [0.903,0.940]` | `0.9026 [0.886,0.918]` | `0.9129 [0.881,0.932]` | **`0.9266 [0.916,0.937]`** |
| `onebyte` (20.00 MB) | def | `0.9884 [0.983,1.012]` | `0.9878 [0.970,1.013]` | `0.9658 [0.955,0.978]` | `0.9614 [0.945,0.973]` | **`0.9565 [0.944,0.999]`** |
| `onebyte` (20.00 MB) | JCC | `0.9953 [0.982,1.003]` | `0.9700 [0.957,0.977]` | `0.9721 [0.952,0.986]` | `0.9691 [0.948,0.983]` | **`0.9670 [0.946,0.979]`** |

**Verdict:** Both `M2_lf_w8inl_inllong` and `M2_lf_w8inl_dual2inl` are **12/12 GUARD CLEAN** (zero regressions, beating `C2_v2_inllong` on `text`, `pattern`, `runs`, `onebyte`, and matching it on `records` and `random` — completely eliminating `#2392`'s `8–15%` `records`/`random` regressions via `V2MaximalSink` delegation).

### 3B. 2T Parallel Coupling on Real Pinned Wikidata (`209.70 MB`, `n=7`, `COLD64M`, Persistent Worker Pool + Multi-Stream Cache Preservation)

Raw receipts: `data/wikidata_2t_def_cold64m.tsv`, `data/wikidata_2t_jcc_cold64m.tsv`.
*(Note on pipeline engineering: Initial 2T runs exposed two parallel-harness pitfalls on 12-stream `wikidata.bz2` — per-window `V2Worker` re-allocation and `cache.clear()` discarding prefetched blocks across stream boundaries. Fixing both to match `dm_decode_par`'s persistent worker pool and `assign_candidate_levels` eliminated `~105 ms` of wasted 2T CPU.)*

| Arm | Build | `cpu_ms` (proc) | `iqr_c` | `MB/s_c` | `wall_ms` | `iqr_w` | `MB/s_w` | vs `C2_v2_dual2inl` (CPU) | vs `V4_orig_openlf` (CPU) | vs `C3_orig_dmtf` (CPU) |
|---|---|---:|---:|---:|---:|---:|---:|---|---|---|
| `C0_ship` | def | 874.09 | 0.010 | 239.9 | 1279.13 | 0.356 | 163.9 | `1.2816 [1.225,1.319] 0/7` | `1.1425 [1.088,1.187] 0/7` | `1.1787 [1.142,1.204] 0/7` |
| `C2_v2_inllong` | def | 678.75 | 0.032 | 309.0 | 1038.99 | 0.412 | 201.8 | `0.9937 [0.949,1.000] 6/7` | `0.8939 [0.841,0.910] 7/7` | `0.9092 [0.885,0.923] 7/7` |
| `C2_v2_dual2inl` | def | 681.28 | 0.073 | 307.8 | 998.38 | 0.446 | 210.0 | `1.0000 (base)` | `0.9105 [0.842,0.914] 7/7` | `0.9180 [0.894,0.933] 7/7` |
| `C3_orig_dmtf` | def | 741.74 | 0.037 | 282.7 | 1092.10 | 0.383 | 192.0 | `1.0893 [1.072,1.118] 0/7` | `0.9801 [0.954,0.992] 6/7` | `1.0000 (base)` |
| `V4_orig_openlf` | def | 760.08 | 0.066 | 275.9 | 1174.46 | 0.413 | 178.6 | `1.0983 [1.094,1.188] 0/7` | `1.0000 (base)` | `1.0203 [1.008,1.048] 1/7` |
| `M1_clean_dmtf_fwd` | def | 785.94 | 0.055 | 266.8 | 1223.30 | 0.153 | 171.4 | `1.1677 [1.139,1.202] 0/7` | `1.0371 [1.023,1.057] 1/7` | `1.0667 [1.032,1.116] 0/7` |
| `M2_lf_w8inl_inllong` | def | 713.95 | 0.037 | 293.7 | 1274.41 | 0.457 | 164.5 | `1.0542 [0.976,1.065] 2/7` | `0.9393 [0.892,0.957] 7/7` | `0.9641 [0.927,0.969] 6/7` |
| **`M2_lf_w8inl_dual2inl`** | def | **690.24** | 0.042 | **303.8** | 1106.73 | 0.235 | 189.5 | **`1.0155 [0.974,1.019] 2/7`** | **`0.9198 [0.856,0.942] 7/7`** | **`0.9327 [0.896,0.972] 7/7`** |
| `C0_ship` | JCC | 836.24 | 0.038 | 250.8 | 687.17 | 0.697 | 305.2 | `1.3152 [1.262,1.333] 0/7` | `1.2093 [1.196,1.237] 0/7` | `1.1966 [1.189,1.238] 0/7` |
| `C2_v2_inllong` | JCC | 646.18 | 0.062 | 324.5 | 618.28 | 0.450 | 339.2 | `1.0114 [0.991,1.029] 2/7` | `0.9357 [0.916,1.005] 5/7` | `0.9355 [0.887,0.983] 6/7` |
| `C2_v2_dual2inl` | JCC | 638.87 | 0.043 | 328.2 | 371.57 | 0.970 | 564.4 | `1.0000 (base)` | `0.9057 [0.897,0.944] 6/7` | `0.9098 [0.882,0.929] 6/7` |
| `C3_orig_dmtf` | JCC | 704.43 | 0.055 | 297.7 | 422.03 | 0.622 | 496.9 | `1.0992 [1.077,1.133] 1/7` | `1.0173 [0.992,1.038] 2/7` | `1.0000 (base)` |
| `V4_orig_openlf` | JCC | 690.58 | 0.017 | 303.7 | 417.99 | 0.676 | 501.7 | `1.1041 [1.059,1.115] 1/7` | `1.0000 (base)` | `0.9830 [0.963,1.008] 5/7` |
| `M1_clean_dmtf_fwd` | JCC | 738.16 | 0.057 | 284.1 | 467.25 | 0.677 | 448.8 | `1.1432 [1.135,1.176] 0/7` | `1.0660 [1.042,1.085] 0/7` | `1.0479 [1.033,1.093] 1/7` |
| `M2_lf_w8inl_inllong` | JCC | 668.01 | 0.013 | 313.9 | 633.71 | 0.395 | 330.9 | `1.0550 [0.999,1.085] 2/7` | `0.9719 [0.956,0.977] 7/7` | `0.9531 [0.916,0.979] 7/7` |
| **`M2_lf_w8inl_dual2inl`** | JCC | **667.70** | 0.049 | **314.1** | 465.10 | 0.577 | 450.9 | **`1.0540 [0.993,1.092] 2/7`** | **`0.9708 [0.945,0.979] 7/7`** | **`0.9527 [0.910,0.978] 6/7`** |

Notice the concurrency trajectory: even moving from 1T to 2T on shared L3, `C2_v2_dual2inl` inflated `+5.3%` (def) / `+10.5%` (JCC) in total process CPU, whereas `M2_lf_w8inl_dual2inl` inflated `-1.1%` (def) / `+6.3%` (JCC), cutting its gap vs `C2_v2_dual2inl` from `+7.5% -> +1.55%` (def) and `+7.0% -> +5.4%` (JCC) and flipping to beat `C3_orig_dmtf` by `-4.7%` to `-6.7%`!

---

## Actionable §2c/#2397 Physical i9-10900K Transfer Continuation

Because VM elapsed wall (`iqr_w = 0.24–0.97`) suffers `2–3×` hypervisor steal and cannot model 10-core / 20-thread Comet Lake 20 MiB L3 saturation, **do not claim adoption from VM data alone**. Instead, queue a single bounded physical i9-10900K transfer screen (outside this VM session; do not edit `bench/workstation-queue.txt` here):

- **Arms (4):** `C0_ship`, `C2_v2_dual2inl`, `V4_orig_openlf`, `M2_lf_w8inl_dual2inl` (optionally `M2_lf_w8inl_inllong`).
- **Thread Grid:** `1T, 4T, 8T, 10T, 12T` (pinning `1T` to core 0, full physical elapsed wall `wall_ms` + `MB/s` primary; `COLD64M`, `n=7`, both `default` and `JCC-32B`).
- **Corpora:** Real pinned Wikidata ×4 (`838.8 MB`, 1,724 blocks) + 6 `ab gen` scale-4 guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`).
- **Hypothesis & Decision Rule:** In `#2422`, unoptimized `V4_orig_openlf` swung `+7.5pp` from `1.043x` (1T) to `0.968x` WIN (12T) vs `C3`. With `M2_lf_w8inl_dual2inl` adding a `-4.9%` to `-8.0%` speedup over `V4` and curing all 4 guard regressions while preserving zero `OutQ16` / `-17.5% L2_DLmw`, test whether `M2_lf_w8inl_dual2inl` beats `C2_v2_dual2inl` on elapsed wall at `10T–12T` on physical i9 while staying within `<= 1.03x` at `1T–4T` and `<= 1.02x` across all 6 guards.
  - **If `M2_lf_w8inl_dual2inl` wins at `10T–12T` cleanly:** pursue production integration as a zero-`unsafe` high-concurrency Open backend (or thread-count-aware dispatch with `C2_v2_dual2inl` at `1–4T` and `M2_lf_w8inl_dual2inl` at `>= 8T`).
  - **If `C2_v2_dual2inl` holds at `10T–12T`:** retire Reverse `OpenLF` on Wikidata and focus production integration squarely on `#2391` Forward V2 `Dual2Inl`/`InlLong` (zero Direct-MTF fusion).
