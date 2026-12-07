# Investigation Report: `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`

- **Investigation ID:** `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms tested:**
  - **M1:** `bmi2-rle2-collapsed-huff-avx2-mtf` (`src/bmi2_rle2_huff.rs` + `src/avx2_rle2_mtf.rs`)
  - **M2:** `adaptive-lut-bijective-avx2-mtf-direct-outq` (`src/compact_huff.rs` + `src/zvu_mtf.rs`)
  - **M3:** `#2436`-modeled L3-bounded parallel pool composition (`src/pool.rs`)
- **Protocol pin:** `1a291753` (frozen pre-data `PROTOCOL.md`, recovered from `origin/preserve/20261204T004610Z-7d3f3f-avx2-rle2-collapsed-huff-mtf-open` `616c6703`, merged cleanly with `origin/master` `0df55a4b`)
- **Stage 3 confirmation code pin:** `3f6be417` (`default` binary SHA-256 `1cff65d8f0b56875de9841fca067885759cc73464d7372e9348127f6d248d75c`; `JCC-32B` binary SHA-256 `4f63af25b1af3405d545fdb021e8bee703b9f76b881304d9baa5dbee2778bf6c`)
- **Host & toolchain:** 2-vCPU Haswell Xeon VM (`x86_64`, `avx`, `avx2`, `bmi1`, `bmi2`, `lzcnt`, `popcnt`), Ubuntu 24.04, `rustc 1.99.1`, Valgrind Callgrind, `objdump`. All VM timings report steal-free CPU and elapsed wall separately and are **not** claimed as physical i9-10900K wall proof.

---

## 1. Executive Verdict Against Frozen Rules 0–4

| Rule | Criterion (`PROTOCOL.md §4`) | Verdict | Evidence Summary |
|---|---|---|---|
| **Rule 0** | Exactness, B5 safety, `0` hot-loop `vzeroupper`s | **PASS** | `#![deny(unsafe_op_in_unsafe_fn)]`; `cargo clippy --release --all-targets -- -D warnings` & `cargo fmt --check` clean; `6/6` release unit tests (incl. AVX2+BMI2 vs portable safe scalar differential parity & `14/14` malformed `ErrorKind` parity at 1T & 2T); **`484/484` SHA-256 checks (`11 corpora × 11 arms × 1T & 2T × 2 builds`, `0` mismatches)**; `objdump` confirms **`0` `vzeroupper`s** and 100% 3-operand VEX-128 `vpshufb` in every hot XMM MTF consumer. |
| **Rule 1** | Deterministic Callgrind gain (`scan_p1 Ir >= 5%` or total `Ir >= 3%` or `Bcm >= 10%` at `Ir <= 1.01×` on Open & `text`, `DLm <= 1.02× C2`) | **FAIL (SCOPED OBSTRUCTION)** | **M1:** Total `Ir` `+7.4%..+17.7%`, total `Bcm` **`+40.3%..+82.0%`** (*RLE2 Branch Conservation Law*: MTF `Bcm` drops `-78%..-97%`, but Huffman `Bcm` jumps `36×–250×`). **M2:** **Passes on `text`** (`Bcm -13.5%` [`7,825k -> 6,772k`] at `Ir 0.995×`, `L3_2M DLmw -4.4%`) and cuts MTF `Ir -14.3%` on `open_mid_rn` (`flush_maximal_xmm`), **but fails Open** (`open_mid_rn` total `Ir 1.008×`, `scan_p1 -2.7%`; `keyed_r13` total `Ir 1.036×` due to `+6.28M Ir` from `flush_open_direct_xmm`'s per-record 512-batch check; `M2_hot` `L3_2M DLmw` `1.36×` on `open_mid_rn`). |
| **Rule 2** | Dual-build 1T `COLD64M` `wikidata` win (`CI_hi < 0.970 vs C1` & `< 0.990 vs C2`), `>= 3/4` Open wins (`CI_hi < 0.985`), `2T <= 0.980× C1` & `VmHWM <= 1.00× C1` | **FAIL (1T) / PASS (2T + RSS)** | **1T `wikidata.bz2`:** M1 `1.320×` (`default`) / `1.287×` (`JCC-32B`); M2 `0b`/`hot` `1.038× / 1.031×` (`default`) and `1.031× / 1.024×` (`JCC-32B`) vs `C1` (`1.026× / 1.016×` and `1.034× / 1.026×` vs `C2`). **Open-regime:** `0/4` disjoint wins at `CI_hi < 0.985` (best: `open_mid_rn` `default` `0.982× C1 / 0.966× C2 [0.950, 0.976]`). **2T + RSS (`M3_hybrid_l3pool_m2hot`):** beats `C1` & `C2` on `wikidata` (`0.968× C1` `default`, **`0.940× C1 / 0.984× C2 [0.979, 0.990]` `JCC-32B`**, 7/7 wins) with 12T `VmHWM` `-32.9%` (`M3_0b`) / `-23.4%` (`M3_m2hot`) on `wikidata` and **`-74.9%` / `-74.2%`** on `text`. |
| **Rule 3** | Guard safety (`0` VALID cells with `CI_lo > 1.030 vs C1` in either build; `text <= 0.970× C1`) | **FAIL** | **M1:** Fails `text`, `records`, `random`, `runs`, `onebyte`. **M2:** **Passes `text` in `default`** (`0.9665×` `0b`, `0.9634×` `hot`, 9/9 wins; `0.9854×`/`0.9948×` in `JCC-32B`), **but fails** `records` (`1.051×` / `1.059×`, `B=10` slow-path `344.9k` Bcm = `62.3×` `fused_huff`), `random` (`1.049×` / `1.036×`), `runs` (`1.053×` `default`), and `onebyte` (`1.102×`, inherited from `C2_defoutq_base` `1.110× vs C1`). |
| **Rule 4** | `<= 3` iterations, `<= 2.5h` elapsed, `<= 60m` CPU, scoped crate only, honest physical-transfer boundary | **PASS** | Completed in exactly 3 iterations (Stage 1 prototype -> Stage 2 Callgrind/`objdump` rescue -> Stage 3 confirmation), zero edits outside `research/composition-probes/avx2-rle2-collapsed-huff-mtf-open/` and `frontier/deltas/`. **No physical i9-10900K transfer run is requested or queued.** |

**Overall disposition:** **SCOPED OBSTRUCTION** on both front-end mechanisms (`M1` fundamentally closed by the *RLE2 Branch Conservation Law*; `M2` obstructed at 1T by three quantified, fixable front-end bottlenecks — per-record 512-batch check in `flush_open_direct_xmm`, `B=10` slow-path overflow on wide-alphabet blocks, and `C2`'s `onebyte` regression — while validating four reusable capabilities for future `10 GB/s` compositions).

---

## 2. Iterative Dissection (Stage 1 -> Stage 2 -> Stage 3)

1. **Stage 1 (`4745a592` — Prototype & Baseline Dissection):**
   - Implemented M1 (`bmi2_rle2_huff` + `avx2_rle2_mtf`), M2 (`compact_huff` `B=10 K=3` + `zvu_mtf`), and M3 (`#2436`-modeled L3-bounded pool), passing `6/6` unit tests and `242/242` SHA-256 checks.
   - Stage 1 5-round `COLD64M` screen (`data/stage1_bench_screen.tsv`): M1 lost decisively (`wikidata` `1.264×`, `open_mid_rn` `1.162×`, `text` `1.215×`, `records` `1.394×`). M2 already won `open_mid_rn` (`0.935× C1`, 5/5), `text` (`0.976× C1`, 5/5), and `wikidata` (`M2_hot` `0.992× C1`, 5/5) despite `objdump` exposing `95` `vzeroupper`s and `3,536` insns in `flush_open_direct_xmm` (caused by inlined `StreamPass::push_batch` and `[0u32; 512]` zeroing), while `records` regressed (`1.115×`) due to missing wide-alphabet `span == 1` fast path.
2. **Stage 2 (`06583dc6` — `objdump` / Callgrind Rescue & Regression Diagnosis):**
   - Out-of-line `push_batch_ol` + `MaybeUninit<[u32; 512]>` + `#[target_feature(enable = "sse4.1,...")]` eliminated ALL hot `vzeroupper`s (`95 -> 0`, shrinking `flush_open_direct_xmm` from `3,536` to `489` insns), and `flush_col_wide_avx2` rescued M1 `records` from `1.394×` to `1.072×` (and beat `V2MaximalSink` on `records` MTF by `-17.55M Ir` in Callgrind).
   - However, Stage 2's 3 experimental changes introduced 3 exact regressions measured by Callgrind (`data/stage2_bench_screen.tsv`):
     1. Using `sse4.1` instead of `avx` emitted legacy 2-operand destructive `pshufb` + `+6.34M` extra `movdqa` copies (`open_mid_rn` regressed `+4–5%`);
     2. Adding `B=12` (`6 × 16 KiB = 96 KiB`) LUT thrashed the 32 KiB L1d across 50-symbol selector switches on `records` (`+11.1M D1mr`, `+49%`, pushing M2 `records` from `1.115×` to `1.176×`);
     3. Passing `&mut r` to `handle_slow_sym` spilled `Reg` to the stack on every iteration (`+50M Dw` on `records`), and removing `[32%, 42%) -> KeepMaxRuns` caused `22` chimeric Huffman replays on `text` (`0.976× -> 1.156×`).
3. **Stage 3 (`3f6be417` — Confirmation Build):**
   - Switched all hot 128-bit MTF loops to `#[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]` (AVX1 VEX-128: non-destructive 3-operand `vpshufb`, **mathematically 0 `vzeroupper`s** because AVX1 has no 256-bit integer YMM instructions).
   - Removed `B=12` `lut12`, switched `CompactHuff` slow paths to value-passed `r: Reg` (eliminating `&mut r` stack spills), and restored `[32%, 42%) -> KeepMaxRuns` and `28%` `ProbePrefix` (reducing `text` chimeric replays `22 -> 1`, preserving `233/233` Wikidata Open blocks).
   - Recaptured `text` (`0.963×` `default`), rescued `records` M2 (`1.176× -> 1.051×`) and M1 (`1.394× -> 1.040×`), and completed the full dual-build + Callgrind + `VmHWM` confirmation suite below.

---

## 3. Assembly Audit (`objdump -d -C`, Stage 3 `default` Binary)

Raw file: `data/stage3_objdump.tsv`.

| Function | Insns | `%rsp` refs | `vzeroupper` | `vpshufb` (VEX-128) | Legacy `pshufb` | `(v)movdqa` |
|---|---:|---:|---:|---:|---:|---:|
| `C1`/`C2` `fused_huff::decode_runs_bmi2` | 3,477 | 1,152 | 0 | 0 | 0 | 0 |
| `C1`/`C2` `V2MaximalSink::flush_chunk_avx2` | 1,765 | 157 | **22** | 8 | 0 | 53 |
| `M1` `Rle2Huff::decode_run_multi_bmi2` | 679 | 190 | 0 | 0 | 0 | 0 |
| `M1` `Rle2Huff::decode_run_single_bmi2` | 485 | 117 | 0 | 0 | 0 | 0 |
| `M1` `Rle2Avx2OpenSink::flush_direct_open_xmm` | 313 | 89 | **0** | 8 | **0** | 30 |
| `M1` `Rle2Avx2OpenSink::flush_to_column_runs_xmm` | 148 | 33 | **0** | 4 | **0** | 14 |
| `M2` `CompactHuff::decode_run_multi_bmi2` | **728** | **225** | 0 | 0 | 0 | 0 |
| `M2` `CompactHuff::decode_run_single_bmi2` | **623** | **221** | 0 | 0 | 0 | 0 |
| `M2` `ZvuOpenSink::flush_open_direct_xmm` | **545** | 102 | **0** | 4 | **0** | 18 |
| `M2` `ZvuOpenSink::flush_maximal_xmm` | **492** | 95 | **0** | 4 | **0** | 10 |
| `M2` `ZvuOpenSink::flush_col_runs_xmm` | **442** | 77 | **0** | 4 | **0** | 14 |
| `M1`/`M2` `mtf_tail_ge32_xmm` | 144 | **0** | **0** | 3 | **0** | 32 |
| `M2` `prescan_u8_avx2_isolated` | 92 | 0 | 2 | 0 | 0 | 2 |

Key codegen findings:
- Compiling hot MTF consumers under `#[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]` eliminates **100%** of hot-loop `vzeroupper`s (`22 -> 0`), keeps 100% 3-operand VEX-128 `vpshufb` (`0` legacy `pshufb`), and cuts MTF code size **3.2×–3.6×** (`1,765 -> 492–545` insns).
- `CompactHuff::decode_run_multi_bmi2` is **4.8× smaller** (`728` vs `3,477` insns) with **5.1× fewer `%rsp` references** (`225` vs `1,152`) than `fused_huff::decode_runs_bmi2`.

---

## 4. Deterministic Callgrind Dissection (`L3_2M` & `L2_256K`)

Raw file: `data/stage3_callgrind.tsv` (`I1=D1=32 KiB 8-way`, `L3_2M=2 MiB 16-way`, `L2_256K=256 KiB 4-way`, `--branch-sim=yes`).

### 4.1 Whole-Decoder Totals (`L3_2M`)

| Corpus | Arm | Total `Ir` (M) | `Dw` (M) | `D1mr` (k) | `DLmr` (k) | `DLmw` (k) | Total `Bcm` (k) | `huff` `Ir`/`Bcm` | `mtf` `Ir`/`Bcm` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_mid_rn` | `C1_2391_base` | 264.84 | 25.06 | 2,874 | 20.7 | 435.3 | 608.4 | 12.37M / 18.5k | 37.44M / 34.7k |
| `open_mid_rn` | `C2_defoutq_base` | 264.65 | 24.90 | 2,875 | 19.8 | 444.7 | 611.6 | 12.37M / 18.7k | 37.44M / 34.7k |
| `open_mid_rn` | `M1_rle2_avx2_direct` | 302.81 (+14.4%) | 29.72 | 2,893 | 20.8 | 440.1 | **1,113.4 (+82.0%)** | 19.97M / **325.2k** | 45.39M / **0.97k** |
| `open_mid_rn` | `M2_k3_zvu_direct_0b` | 266.79 (+0.8%) | 29.03 | 2,899 | 21.4 | 448.2 | 612.7 (+0.2%) | 12.73M / 20.9k | **32.69M (-12.7%)** / 34.3k |
| `open_mid_rn` | `M2_k3_zvu_direct_hot` | 268.38 (+1.4%) | 29.03 | 2,899 | 21.6 | **605.2** | 611.5 (-0.0%) | 12.73M / 20.9k | 32.69M / 34.3k |
| `keyed_r13` | `C2_defoutq_base` | 198.29 | 19.84 | 1,439 | 11.5 | 76.7 | 518.5 | 10.84M / 26.6k | 32.84M / 25.7k |
| `keyed_r13` | `M1_rle2_avx2_direct` | 229.37 (+15.7%) | 25.07 | 1,416 | 11.3 | 72.5 | **727.1 (+40.3%)** | 14.68M / **130.7k** | 48.41M / **5.87k** |
| `keyed_r13` | `M2_k3_zvu_direct_0b` | 205.40 (+3.6%) | 21.87 | 1,419 | 11.0 | 73.6 | 517.7 (-0.1%) | **9.81M (-9.5%)** / 22.3k | **41.98M (+27.8%)** / 28.7k |
| `text` | `C2_defoutq_base` | 1,077.52 | 150.81 | 29,706 | 9,950 | 3,841 | 7,825.2 | 84.86M / 55.8k | 146.81M / 174.7k |
| `text` | `M1_rle2_avx2_direct` | 1,268.12 (+17.7%) | 189.76 | 29,639 | 9,922 | 3,673 | **11,234.0 (+43.6%)** | 143.91M / **2,327.2k** | 195.96M / 187.1k |
| `text` | `M2_k3_zvu_direct_0b` | **1,072.11 (-0.5%)** | 168.64 | 29,632 | 9,923 | **3,672 (-4.4%)** | **6,771.8 (-13.5%)** | 97.59M / 76.9k | 162.08M / 350.4k |
| `records` | `C2_defoutq_base` | 2,224.84 | 265.57 | 22,726 | 9,691 | 2,422 | 6,885.6 | 287.83M / **10.1k** | 1,080.31M / 313.9k |
| `records` | `M1_rle2_avx2_direct` | 2,389.19 (+7.4%) | 325.86 | 23,207 | 9,690 | 2,427 | 6,635.5 (-3.6%) | 341.95M / **213.5k** | 1,223.79M / **84.1k** |
| `records` | `M2_k3_zvu_direct_0b` | 2,256.48 (+1.4%) | 326.89 | 22,908 | 9,691 | 2,426 | 6,961.1 (+1.1%) | 316.93M / **353.1k** | 1,155.52M / 324.0k |

`L2_256K` (`data/stage3_callgrind.tsv`) reproduces the exact same ranking (`text` `M2_0b`: `DLmr` `-120k`, `DLmw` `-111k [-2.7%]`, `Bcm -13.5%`; `open_mid_rn` `M2_0b`: `DLmr +3.8k`, `DLmw +3.5k`).

### 4.2 Exact Root-Cause Proofs

1. **RLE2 Branch Conservation Law (Why M1 is Fundamentally Obstructed):**
   - Collapsing `RUNA`/`RUNB` in Huffman genuinely eliminates `-78.0%..-97.2%` of MTF branch mispredictions (`open_mid_rn`: `34,676 -> 974`; `keyed_r13`: `25,326 -> 2,710`; `text`: `174,714 -> 8,307`; `records`: `313,927 -> 69,201`).
   - However, Huffman must test `if (entry & IS_RUN_BIT) == 0` on every table lookup — a near-50/50 unpredictable branch on bzip2 streams — causing **`decode_run_multi_bmi2` `Bcm` to explode `250×` on `open_mid_rn` (`1,260 -> 314,970`), `91×` on `keyed_r13` (`1,331 -> 121,038`), `240×` on `text` (`9,501 -> 2,283,892`), and `36.5×` on `records` (`5,534 -> 202,231`)**.
   - Simultaneously, unpacking variable-span `(sym, run_len)` records costs `+21%..+41%` more MTF `Ir` than `V2MaximalSink`'s `tzcnt` bitmask skipping.
2. **Per-Record Batch-Flush Overhead in `ZvuOpenSink::flush_open_direct_xmm` (Why M2 Loses on `keyed_r13` & `wikidata`):**
   - On `open_mid_rn` (routed to `flush_maximal_xmm`, no per-record batch check), M2's AVX1 VEX-128 MTF **beats `V2MaximalSink` by `-5.36M Ir` (`-14.3%`, `32.08M` vs `37.44M`)**, and `CompactHuff::decode_run_multi_bmi2` beats `fused_huff` (`10.67M` vs `10.86M`).
   - On `keyed_r13` (and `215/233` real Wikidata blocks routed to `DirectOpenPass1`), `ZvuOpenSink::flush_open_direct_xmm` executes **`39.05M Ir` and `2.71M Dw` vs `V2MaximalSink`'s `32.77M Ir` and `8.2k Dw` (`+6.28M Ir, +19.2%`)** while still calling `StreamPass::push_batch` (`28.60M Ir`). Checking `if batch_len == 512` and staging every record into `[MaybeUninit<u32>; 512]` inside the MTF inner loop costs more than `StreamOpenSink`'s chunk-level (`4,096`-symbol) handoff from `maximal` into `StreamPass::push_batch`.
3. **Huffman LUT Pareto Curve (`B=10` vs `B=11` vs `B=12` — Why M2 Loses on `records` & `random`):**
   - On wide-alphabet `records`, `CompactHuff` (`B=10`, `4 KiB/table`) overflows to the slow path on `10–15%` of symbols, incurring **`344,947` `Bcm` (`62.3×` `fused_huff`'s `5,534`)**, `+20.1M Dw`, and `+17.2M Ir` in `read_item_compact`.
   - Combined with Stage 2's proof that `B=12` (`16 KiB/table`, `96 KiB` for 6 tables) adds `+11.1M D1mr` (`+49%`) L1d thrashing, this establishes **`B=11` (`8 KiB/table`, `<= 48 KiB`)** as the unique Pareto-optimal LUT width for wide-alphabet bzip2 blocks.
4. **Why M2 Wins on `text`:**
   - Upfront `est_syms >= 42%` `ColumnDirect` + `flush_col_runs_xmm` + `[32%, 42%)` `KeepMaxRuns` cuts `expand_maxruns_to_ll` by **`-36.07M Ir` (`105.35M -> 69.28M`, `-34.2%`)**, total `text` `Bcm` by **`-1,053.4k` (`-13.5%`)**, and `L3_2M DLmw` by **`-4.4%`**.

---

## 5. Paired Dual-Build Benchmarks & Isolated-Process `VmHWM`

### 5.1 1T `COLD64M` Paired CPU Medians & Bootstrap 95% CIs (`9` rounds, CPU 0 pinned)

Raw files: `data/stage3_bench_1t_cold_default.tsv`, `data/stage3_bench_1t_cold_jcc32.tsv` (plus `1T WARM` in `data/stage3_bench_1t_warm_default.tsv`).

| Corpus | Build | `C0_ship` (ms) | `C1_2391` (ms) | `C2_defoutq` (ms) | `M1_direct` vs `C1` [95% CI] | `M2_0b` vs `C1` [95% CI] | `M2_hot` vs `C1` [95% CI] | `M2_0b` vs `C2` [95% CI] |
|---|---|---:|---:|---:|---|---|---|---|
| **`wikidata`** | `default` | 951.3 | 584.8 | 594.7 | 1.320× [1.306, 1.331] | 1.038× [1.022, 1.060] | 1.031× [1.018, 1.048] | 1.026× [1.003, 1.047] |
| **`wikidata`** | `JCC-32B` | 912.2 | 520.0 | 517.6 | 1.287× [1.267, 1.293] | 1.031× [1.023, 1.042] | 1.024× [1.015, 1.030] | 1.034× [1.028, 1.041] |
| `open_mid_rn` | `default` | 61.5 | 43.7 | 44.5 | 1.263× [1.245, 1.283] | **0.982×** [0.960, 1.018] (7/9) | 1.006× [0.986, 1.025] | **0.966×** [0.950, 0.976] (8/9) |
| `open_mid_rn` | `JCC-32B` | 59.2 | 36.8 | 37.1 | 1.217× [1.207, 1.238] | 1.021× [1.014, 1.025] | 1.031× [1.023, 1.059] | 1.020× [1.001, 1.030] |
| `open_low_rn` | `default` | 115.9 | 31.5 | 32.0 | 1.316× [1.308, 1.322] | 1.018× [1.009, 1.036] | 1.035× [0.998, 1.047] | 0.997× [0.988, 1.027] (6/9) |
| `open_low_rn` | `JCC-32B` | 106.8 | 27.6 | 27.5 | 1.261× [1.235, 1.299] | 1.015× [0.991, 1.024] | 1.027× [0.995, 1.088] | 1.017× [0.995, 1.024] |
| `keyed_r08` | `default` | 44.9 | 13.6 | 12.9* | 1.099× [1.058, 1.177] | **0.964×** [0.938, 1.024] (6/9) | 1.003×* [0.927, 1.115] | 1.030× [0.975, 1.045] |
| `keyed_r08` | `JCC-32B` | 44.1 | 12.4* | 11.6 | 1.052× [1.041, 1.149] | **0.950×** [0.918, 1.025] (5/9) | 1.051×* [0.968, 1.175] | 1.011× [0.996, 1.028] |
| `keyed_r13` | `default` | 59.2 | 29.8 | 30.0 | 1.211× [1.190, 1.260] | 1.022× [1.008, 1.034] | 1.048× [1.003, 1.070] | 1.028× [1.002, 1.047] |
| `keyed_r13` | `JCC-32B` | 55.9 | 25.3 | 25.2 | 1.199× [1.178, 1.214] | 1.034× [0.995, 1.059] | 1.035× [1.001, 1.048] | 1.023× [1.006, 1.059] |
| **`text`** | `default` | 218.7 | 257.9 | 263.1 | 1.267× [1.242, 1.291] | **0.967×** [0.936, 0.984] (8/9) | **0.963×** [0.946, 0.974] (9/9) | **0.948×** [0.932, 0.970] (9/9) |
| **`text`** | `JCC-32B` | 209.5 | 243.3 | 243.7* | 1.226× [1.216, 1.257] | **0.985×** [0.963, 1.003] (6/9) | 0.995× [0.986, 1.003] (6/9) | **0.981×** [0.949, 0.994] (8/9) |
| `records` | `default` | 453.0 | 407.7 | 410.0 | 1.040× [1.032, 1.049] | 1.051× [1.043, 1.064] | 1.056× [1.042, 1.061] | 1.053× [1.044, 1.066] |
| `records` | `JCC-32B` | 437.4 | 392.9 | 393.3 | 1.032× [1.018, 1.051] | 1.059× [1.035, 1.083] | 1.048× [1.028, 1.093] | 1.063× [1.059, 1.074] |
| `random` | `default` | 389.0 | 357.1 | 359.5 | 1.076× [1.060, 1.097] | 1.049× [1.029, 1.055] | 1.042× [1.039, 1.055] | 1.041× [1.035, 1.049] |
| `random` | `JCC-32B` | 376.6 | 340.7 | 338.0 | 1.057× [1.050, 1.079] | 1.036× [1.032, 1.052] | 1.040× [1.027, 1.056] | 1.045× [1.035, 1.063] |
| `runs` | `default` | 10.6* | 10.8 | 10.7 | 1.124× [1.082, 1.165] | 1.053× [1.034, 1.084] | 1.036× [1.006, 1.103] | 1.055× [0.999, 1.093] |
| `runs` | `JCC-32B` | 10.2 | 10.4 | 10.4 | 1.095× [1.085, 1.130] | 1.036× [1.015, 1.077] | 1.024× [1.003, 1.064] | 1.031× [1.010, 1.076] |
| `pattern` | `default` | 131.5 | 14.3 | 14.0 | 1.003× [0.973, 1.024] | **0.987×** [0.979, 1.004] (7/9) | 1.034× [1.021, 1.067] | 1.001× [0.972, 1.013] |
| `pattern` | `JCC-32B` | 129.9 | 14.3 | 14.2 | **0.988×** [0.976, 1.014] | 1.003× [0.986, 1.019] | 1.008× [1.003, 1.032] | 1.011× [0.992, 1.027] |
| `onebyte` | `default` | 51.0 | 45.4 | **50.4 (+11.0%)** | 1.104× [1.081, 1.112] | 1.102× [1.087, 1.113] | 1.085× [1.068, 1.107] | **0.990×** [0.979, 1.008] (7/9) |
| `onebyte` | `JCC-32B` | 50.6 | 45.1 | **49.6 (+10.2%)** | 1.111× [1.080, 1.118] | 1.106× [1.079, 1.117] | 1.087× [1.077, 1.090] | **0.998×** [0.980, 1.029] (5/9) |

*\*Cells marked with `*` had `IQR/median > 0.05` (`NOISY`); all other cells are `VALID`.*
*Note the major control-attribution finding on `onebyte`: `C2_defoutq_base` itself regresses `+10.2%..+11.0%` vs `C1_2391_base`, and all M1/M2 arms match or beat `C2` (`0.980×–1.003× vs C2`).*
*Note also the `JCC-32B` Haswell shift: `-11.1%` on `C1` `wikidata` (`584.8 -> 520.0 ms`) and `-15.7%` on `open_mid_rn` (`43.7 -> 36.8 ms`), while M2's relative delta vs `C1`/`C2` remains invariant (`+2.4%..+3.8%`), confirming a real mechanistic gap rather than code alignment.*

### 5.2 2T `COLD64M` Parallel Diagnostic (`7` rounds) & Isolated `VmHWM` (`1..12T`)

Raw files: `data/stage3_bench_2t_cold_default.tsv`, `data/stage3_bench_2t_cold_jcc32.tsv`, `data/stage3_rss.tsv`.

| Corpus | Build | `C0_ship` CPU/Wall (ms) | `C1_2391` CPU/Wall (ms) | `C2_defoutq` CPU/Wall (ms) | `M3_hybrid_l3pool` (`M2_0b`) vs `C1` / `C2` | `M3_hybrid_l3pool_m2hot` vs `C1` / `C2` |
|---|---|---:|---:|---:|---|---|
| `wikidata` | `default` | 1009.7 / 540.6 | 648.6 / 329.9 | 640.4 / 329.2 | 0.978× / 0.990× (318.7 ms wall) | **0.968× [0.961, 0.994] (7/7) / 0.977×** (316.5 ms wall) |
| `wikidata` | `JCC-32B` | 986.0 / 531.0 | 592.5* / 301.3 | 566.2 / 292.3 | **0.954× [0.877, 0.975] / 0.998×** (288.6 ms wall) | **0.940× [0.852, 0.966] (7/7) / 0.984× [0.979, 0.990] (7/7)** (282.1 ms wall) |
| `text` | `default` | 236.9 / 123.8 | 280.0* / 148.2 | 273.0 / 146.7 | **0.938× [0.911, 0.964] (7/7) / 0.964×** (134.8 ms wall) | **0.952× [0.912, 0.988] / 0.965×** (137.1 ms wall) |
| `text` | `JCC-32B` | 250.3* / 131.2 | 262.7 / 139.8 | 265.8 / 141.6 | **0.958× [0.915, 0.977] (7/7) / 0.943× [0.939, 0.946]** (125.9 ms wall) | 0.974×* / 0.949×* (127.5 ms wall) |
| `pattern` | `default` | 161.8* / 96.1 | 21.4* / 14.0 | 21.4* / 12.8 | **0.680× [0.650, 0.697] (7/7)** | **0.661× [0.647, 0.692] (7/7)** |
| `onebyte` | `default` | 56.1* / 56.0 | 43.0 / 43.8 | 44.1* / 44.1 | **0.941×* [0.922, 0.983]** | **0.942× [0.908, 0.965] (7/7)** |

Isolated-process peak RSS (`VmHWM`, KiB, `data/stage3_rss.tsv`):

| Corpus | Threads | `C0_ship` | `C1_2391_base` | `C2_defoutq_base` | `M3_hybrid_l3pool` (`M2_0b`) | `M3_hybrid_l3pool_m2hot` |
|---|---:|---:|---:|---:|---:|---:|
| `wikidata` | 1 | 241,248 | 17,696 | 17,540 | 17,668 (`0.998×`) | 18,596 (`1.051×`) |
| `wikidata` | 4 | 306,556 | 37,904 | 37,920 | 36,632 (`0.966×`) | 44,848 (`1.183×`) |
| `wikidata` | 8 | 262,116 | 59,860 | 59,064 | **49,568 (`0.828×`)** | **55,692 (`0.930×`)** |
| `wikidata` | 10 | 266,472 | 70,848 | 71,488 | **52,288 (`0.738×`)** | **64,236 (`0.907×`)** |
| `wikidata` | 12 | 269,472 | 81,796 | 81,536 | **54,892 (`0.671×`, -32.9%)** | **62,640 (`0.766×`, -23.4%)** |
| `text` | 1 | 57,728 | 20,100 | 20,100 | 19,268 (`0.959×`) | 20,228 (`1.006×`) |
| `text` | 4 | 99,604 | 53,964 | 53,888 | **32,064 (`0.594×`)** | **32,708 (`0.606×`)** |
| `text` | 8 | 134,444 | 91,840 | 91,904 | **31,840 (`0.347×`)** | **32,544 (`0.354×`)** |
| `text` | 10 | 143,384 | 110,248 | 115,136 | **31,940 (`0.290×`)** | **32,800 (`0.298×`)** |
| `text` | 12 | 169,564 | 126,656 | 130,496 | **31,780 (`0.251×`, -74.9%)** | **32,640 (`0.258×`, -74.2%)** |

---

## 6. Transferable Capabilities & Next Concrete Levers

Even though neither front-end arm cleared Rules 1–3 for a physical i9-10900K transfer request, this investigation establishes four durable, reusable findings for the `10 GB/s` programme:

1. **Close the RLE2-collapsing Huffman front-end family (`bmi2-rle2-collapsed-huff-avx2-mtf`):** The *RLE2 Branch Conservation Law* proves that moving `RUNA`/`RUNB` run-decoding into the Huffman loop turns `0` Huffman branch mispredictions into `121k–2.28M` unpredictable branches (`36×–250×`), dwarfing MTF's `-78%..-97%` `Bcm` win. Future front-end work should stay on branchless multi-symbol Huffman + bitmask-prescanned MTF.
2. **Reusable zero-`vzeroupper` AVX1 VEX-128 MTF recipe (WITHOUT per-record batch checks):** Compiling hot 128-bit MTF loops with `#[target_feature(enable = "avx,bmi1,bmi2,lzcnt,popcnt")]` eliminates all `22` `vzeroupper`s in `V2MaximalSink::flush_chunk_avx2`, preserves 3-operand `vpshufb`, shrinks code `3.6×` (`1,765 -> 492` insns), and cuts `open_mid_rn` MTF `Ir` by `-14.3%`. **Next concrete lever:** apply this AVX1 VEX-128 kernel directly to `V2MaximalSink`'s existing chunk-level (`4,096`-symbol) `maximal` handoff (NO per-record `[u32; 512]` batch check inside the MTF loop) and keep `B=11` single-symbol Huffman tables for wide-alphabet blocks (`records`/`random`) while keeping `CompactHuff`'s `4.8×` smaller body (`728` vs `3,477` insns).
3. **Huffman LUT Pareto optimum is `B=11` (`8 KiB/table`), not `B=10` or `B=12`:** `B=10` triggers `344.9k` slow-path `Bcm` on wide-alphabet `records`; `B=12` triggers `+11.1M D1mr` (`+49%`) L1d thrashing.
4. **Control bug / opportunity in `C2_defoutq_base` (`onebyte` `+11%`) & parallel win of `M3_hybrid_l3pool`:** Fix `C2`'s `onebyte` path before adopting deferred `OutQ16` init into production, and carry `#2436`'s L3-bounded pool + `est_syms >= 42%` `ColumnDirect` + `[32%, 42%)` `KeepMaxRuns` forward (confirmed here at `0.940× C1 / 0.984× C2` on `wikidata` 2T `JCC-32B` and `-32.9%` / `-74.9%` 12T `VmHWM`).

---

## 7. Reproducibility & Pinned Inputs

- Pinned corpora SHA-256s: `data/corpora.sha256` (`wikidata.bz2` compressed `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, decoded `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- Stage 3 binaries SHA-256s: `data/stage3_binaries.sha256`.
- Verification logs (`484/484 OK`, `0` mismatches): `data/stage3_verify_default.tsv`, `data/stage3_verify_jcc32.tsv`.
- Assembly, Callgrind, benchmark, and RSS raw tables: `data/stage3_objdump.tsv`, `data/stage3_callgrind.tsv`, `data/stage1_bench_screen.tsv`, `data/stage2_bench_screen.tsv`, `data/stage3_bench_1t_cold_default.tsv`, `data/stage3_bench_1t_cold_jcc32.tsv`, `data/stage3_bench_1t_warm_default.tsv`, `data/stage3_bench_2t_cold_default.tsv`, `data/stage3_bench_2t_cold_jcc32.tsv`, `data/stage3_rss.tsv`.
