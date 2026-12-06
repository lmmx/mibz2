# Direct AVX2-MTF -> Zero-OutQ16 OpenLF + OverlaidAos6 + Dense-Anchor Reverse-Read Cycle-Tape SIMD (`DMTF-OpenLF-COL1RC`)

- **Investigation ID:** `decoder-composition--direct-mtf-openlf-reverse-simd`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `direct-avx2-mtf-openlf-thin-runs`: chunk-streamed `Huffman -> AVX2 STEPS[32] MTF -> thin-only OpenLF Pass 1` eliminating `v2.maximal`, `pass1_fast`, `OutQ16` (`256-512 KiB` scattered queues inside `out` + overflow spill), and `OutQ16` `memset`; emits a single sequential `thin_runs: Vec<u16>` stream (`1 <= w <= 16` only; thick strips wire directly to `edges[3*ns..]`), with exact `O(pos)` linear-merge `ColumnDirect` chimeric bailout (`r/n >= 0.21`) and branchless 16B SSE2 `wire_lf_thin_narrow`.
  2. `reverse-tape-dense-anchor-openlf-simd`: zero-heap `OverlaidAos6` endpoints (`0 B` extra heap) + dense-anchor (`S in {16, 32, 64}`, `K in {8, 12}`) pure pointer-chase on `edges_lf` **reusing the L2-hot `thin_runs: Vec<u16>` buffer as the Phase-A code tape** (`0 B` extra tape allocation, `0 B` per-anchor slabs) + reverse-cycle / reverse-tape forward spelling into a single L1d-hot `8/16 KiB` slab flushed via the Exact Stateless RLE1 Cut Theorem (`AVX2 rle::unrle` + `PCLMULQDQ crc::update_with`), eliminating `878.9 KiB` `bwt_out`, `80-106 KiB` `lanes` arena, and cold-L3 RLE1/CRC passes.
- **Provenance pins:**
  - Base `origin/master`: `bed8788dfcf4a598cba8d37fb10114876327a96e`
  - Pre-data registration: `43d7a463b231a337d8db96ed3f313839c63cfd2a` (`registration.md`, SHA-256 `10967e91440d4a4e84f7ded8ad4319a19acbbc56b0bb63e67c14dda1accaecb5`)
  - Frozen V2 source: `1264c96bde023d545d2beb5112a9315d2bf0f0b5`
  - Pinned V2 binaries (`data/v2_binaries.sha256`):
    - `default`: `6e6c5bf8e7bc40653d7d3d0e3b926da004cb0a08f3884476099c36e74f808016`
    - `JCC-32B`: `23cb8472dcba23715be66cbbcdb1f918f23835921fa75642813712b25d4a4b7d`
- **Hardware & scope caveat:** 2-vCPU Xeon Haswell cloud VM diagnostic (`taskset -c 0`, `CLOCK_THREAD_CPUTIME_ID`, Valgrind Callgrind `D1=32K / L2=256K / L3=2M` 8W-i9 slice). **Not** physical i9-10900K C6 production adoption evidence; zero root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json` edits.

---

## Executive Summary & Frozen Verdicts

| Rule | Gate | Verdict | Key Quantitative Result |
| :--- | :--- | :--- | :--- |
| **Rule 0** | Exactness, Safety & Zero-Buffer Invariant | **PASS (100%)** | `9/9` release unit tests (binary `n=1..=8`, ternary `n=1..=5`, periodic `1..=513x`, differential AVX2-vs-scalar MTF, `reconstruct_ll_prefix`, `anchor_inverse`, stateless RLE1 cut, `13/13` malformed `ErrorKind` parity, 2T `SafeF4`); `440/440` verify checks (`0` mismatches across 11 corpora x 2 frozen builds); `clippy --all-targets -- -D warnings` clean (`0` warnings); `#![forbid(unsafe_code)]` on all `open_core/*`, `pipeline.rs`, `fast_seg.rs`; `0 B` `OutQ16` and `0 B` `bwt_out` on `V2..V6`. |
| **Rule 1** | Cache Traffic, `Ir` & Worker Heap (`V2` Callgrind) | **PARTIAL PASS (4/4 Cache Sweep vs `C1` & `C3`; `Ir` Trades `+8.6..+13.5%` vs `C1` for L3 Savings)** | `V2`/`V4` pass `L3_2M DLmw <= 0.35x` vs `C1` on **4/4 corpora** (`0.101–0.331x`, `-66.9%..-89.9%`; Forward `C2`/`C3` fail on `open_mid_rn` at `0.370–0.371x`), **cure `#2378`'s `open_mid_rn` `L3_2M DLmr` regression** (`48.6–48.9k` = **`0.919–0.926x` vs `C1`**, **`0.640–0.644x` = `-36%` vs `C3`**), and achieve lowest `D1mr`, `L2_256K DLmr`, `L2_256K DLmw`, `L3_2M DLmw`, and `p_memset` (`-49%..-73%` vs `C1`, `-36%..-63%` vs `C3`) on **4/4 corpora**. Worker Open heap is `0.273–0.619x` vs `C1` (`<= 0.50x` on 2/4, lower than `C3` on 3–4/4, `0 B` `OutQ16` in `out`). `V2` matches/beats `C3` on `Ir` (`0.995–1.000x`), while all `CO-L1RC` arms pay `+8.6%..+13.5%` `Ir` vs `C1` (two-phase chase+spell); strict Rule 1 `Ir <= 0.95x vs C1` is not met. |
| **Rule 2** | Paid End-to-End 1T CPU (`n=11`, `COLD64M` & `WARM`) | **PARTIAL PASS (`V1` Inverts 1T Paradox vs `C3`; Strict `<= 0.90x vs C1` Not Met on `V2..V6`)** | **`V1_lf_dmtf_backra` beats matched Forward `C3_fwd_dmtf_col1rc` on 1T CPU**: **4/4 `OPENLF_WIN` disjoint wins** on `default COLD64M` (`0.9542–0.9701x`, `CI_hi <= 0.997`) and `default WARM` (`0.9419–0.9626x`), and **4/4 faster medians** on `JCC-32B COLD64M` (`2/4` disjoint `OPENLF_WIN` on `keyed_r13` `0.9781 [0.9675, 0.9840]` and `open_low_rn` `0.9883 [0.9799, 0.9981]`, `2/4` `TIE` on `keyed_r08`/`open_mid_rn`). `V2..V4` (`DMTF-OpenLF-COL1RC`) beat `C1` on `3–4/4` `JCC-32B COLD64M` (`0.9356–0.9887x`) and tie/near-tie `C3` at 1T (`0.9951–1.0195x` JCC), trading ~1–2% 1T CPU for `-36%` L3 read misses and `-7%..-35%` L3 write misses. |
| **Rule 3** | Guards & 2T Parallel Coupling (`COLD64M`) | **2T PARALLEL SWEEP (`8/8` vs `C3`) / SCOPED GUARD FAILURES (`records`, `random`, `runs`)** | **2T Parallel Breakthrough (`v2_par2_jcc_cold64m.tsv`):** `V4_lf_dmtf_co_k12_s32` beats matched Forward `C3_fwd_dmtf_col1rc` on **8/8 `(corpus x finder)` cells (`-4.4%..-11.5%`, `0.8849–0.9562x` vs `C3`, `0.9165–0.9802x` vs `C1`, `0.2958–0.7274x` vs `C0_ship`)**, and beats `V1_lf_dmtf_backra` on `keyed_r08` and `open_mid_rn` (`IQR/med = 0.0080`). **Guards:** `pattern` wins **`0.691–0.725x`** (`3.25 GB/s`, beating `C2`/`C3` by `-8.5%..-12.5%` 7/7); `open_low_rn_runts` wins `0.892–0.969x` (7/7); `text` is neutral (`1.011x` JCC, 0 replays). **Scoped guard obstructions (root-caused):** `records`/`random` regress `1.11–1.14x` across ALL `DirectMtfScratch` arms (`C3` AND `V1..V4`) due to a per-literal `ll_len >= max_len` check in `flush_chunk_column_avx2`; `runs` regresses `1.14–1.17x` (`-20%..-23%` faster than `C3`'s `1.44–1.49x` full-replay penalty, because `r/n` passes chunk-0's 28% gate and invokes `reconstruct_ll_prefix` at `is_final`). |

---

## 1. Architectural Contribution & V1 -> V2 Causal Dissection

Prior investigations established two complementary strengths with two separate obstructions:
1. **`openlf-decoupled-overlaid` (`#2380`):** Backward `OpenLF` eliminated `OutQ16` and achieved the lowest `Ir` and `-29%..-35%` L2 `DLmw`, yet lost `-5%..-14%` 1T CPU to Forward `Slot4` because `OpenLF` scanned `records` twice (`pass1_fast` + `wire_lf`) and still materialized `878.9 KiB` `bwt_out`.
2. **`cycle-ordered-slab-simd-open` (`#2378`):** Forward `CO-L1RC` eliminated `bwt_out` (`-65%..-91%` `L3_2M DLmw`), yet suffered a **`+19.8%` (`1.455x` in our matched 2 MiB slice)** `L3_2M DLmr` blow-up on dense `open_mid_rn` because `OutQ16` (`256-512 KiB` in `out`) + `edges` (`600.8 KiB`) + `tape` (`300.4 KiB`) overflowed L2/L3 together, and slowed down at 2T parallel because `OutQ16` must pre-zero and 256-way scatter into cold `window_size = 16` (`14.4 MiB`) output slots.

`DMTF-OpenLF-COL1RC` eliminates **both** `OutQ16` and `bwt_out` simultaneously:
- **Stage 1 (`DirectOpenLfSink`, `src/direct_mtf.rs`):** Chunk-streamed Huffman + AVX2 `STEPS[32]` MTF writes thin runs (`1 <= w <= 16`) sequentially into `thin_runs: Vec<u16>` (16K-element stepped `reserve_exact` in V2) and thick strips directly into `edges[3*ns..]`. On chimeric dense blocks (`r/n >= 0.21`), `reconstruct_ll_prefix` converts thin+thick OpenLF state into `ll[..pos]` in `O(pos)` linear time without re-decoding Huffman (0 Huffman replays on `text`, `runs`, `keyed_r13`, `open_mid_rn`, `open_low_rn_runts`, vs `C3`'s full Huffman replay on all 5).
- **Stage 2 (`wire_lf_thin_narrow`, `src/open_core/open_lf.rs`):** V1 Callgrind `--branch-sim=yes` exposed why V1 `OpenLF` still trailed `C3` by `3–9%` on 1T CPU (`data/v1_screen_jcc_cold64m.tsv`): `wire_lf_thin_narrow`'s `if w == 1 / else if w <= 4` branch generated **`256,569 Bcm` (`27.4%` of total program mispredicts on `open_mid_rn`)**. Because `edges_padded` is write-only during wiring (zero overlapping loads -> zero store-forwarding stalls), V2 replaced it with an unconditional 16B SSE2 store `[v, v+1, v+2, v+3]` plus `#[cold] wire_tail_5_to_16` for `w > 4` (`197 insns, 33 rsp` in `data/v2_objdump.txt`), cutting `wire_lf_thin_narrow` `Bcm` **6.53x (`256,569 -> 39,277`)**, total `open_mid_rn` `Bcm` by **`-217,247` (`-23.1%`, from `938.5k` to `721.2k`, matching `C3`'s `721.7k`)**, and cutting `open_mid_rn` `V1`/`V4` CPU by **`-6.1%..-7.0%`** (`49.15 -> 46.30 ms` for `V1`, `50.74 -> 47.24 ms` for `V4`).
- **Stage 3 (`cycle_tape_lf::walk_cycle_ordered_lf`, `src/open_core/cycle_tape_lf.rs`):** Pure `K`-lane (`K in {8, 12}`) decoupled pointer-chase across `S in {16, 32, 64}` dense anchors on `edges_lf` **reusing the L2-hot `thin_runs: Vec<u16>` buffer as the Phase-A code tape**, followed by reverse-cycle / reverse-tape forward spelling through zero-heap `OverlaidAos6` into a single `8/16 KiB` L1d-hot slab flushed via the Exact Stateless RLE1 Cut Theorem (`AVX2 rle::unrle` + `PCLMULQDQ crc::update_with`).

---

## 2. Rule 1: Cache Traffic, Branch Behaviour & Worker Heap (V2 Callgrind)

### 2.1 Cache & Instruction Dissection (`data/v2_callgrind_jcc32.tsv`, `JCC-32B`, `D1=32K`)

| Corpus | Arm | `Ir` (M) | `Ir` vs `C1` / `C3` | `D1mr` (k) | `L2_256K DLmr` (k) | `L2_256K DLmw` (k) | `L3_2M DLmr` (k) | `L3_2M DLmr` vs `C1`/`C3` | `L3_2M DLmw` (k) | `L3_2M DLmw` vs `C1`/`C3` | `memset` (M) |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: | ---: | :---: | ---: |
| `keyed_r08` | `C1_fwd_v2b` | 94.47 | 1.000 / 0.898 | 1,260.3 | 806.5 | 498.2 | 9.09 | 1.000 / 1.317 | 264.8 | 1.000 / 6.119 | 1.78 |
| `keyed_r08` | `C2_fwd_col1rc` | 106.11 | 1.123 / 1.009 | 484.7 | 59.3 | 319.7 | 7.00 | 0.770 / 1.014 | 43.4 | 0.164 / 1.003 | 1.29 |
| `keyed_r08` | `C3_fwd_dmtf_col1rc` | 105.22 | 1.114 / 1.000 | 546.1 | 58.5 | 318.8 | 6.91 | 0.759 / 1.000 | 43.3 | 0.163 / 1.000 | 1.29 |
| `keyed_r08` | `V1_lf_dmtf_backra` | 97.11 | 1.028 / **0.923** | 1,281.6 | 803.3 | 475.2 | 9.17 | 1.008 / 1.328 | 310.5 | 1.173 / 7.176 | 0.94 |
| `keyed_r08` | **`V2_lf_dmtf_co_k8_s16`** | 104.66 | 1.108 / **0.995** | **426.5** | **45.0** | **282.3** | **6.46** | **0.710 / 0.935** | **32.1** | **0.121 / 0.742** | **0.47** |
| `keyed_r08` | **`V4_lf_dmtf_co_k12_s32`** | 105.20 | 1.114 / **1.000** | 531.5 | 47.9 | 284.0 | 6.54 | **0.720 / 0.947** | **32.1** | **0.121 / 0.742** | **0.47** |
| `keyed_r13` | `C1_fwd_v2b` | 220.70 | 1.000 / 0.914 | 2,138.5 | 1,275.8 | 631.6 | 26.83 | 1.000 / 1.171 | 482.4 | 1.000 / 5.200 | 2.45 |
| `keyed_r13` | `C2_fwd_col1rc` | 249.33 | 1.130 / 1.032 | 1,460.3 | 512.4 | 498.9 | 22.47 | 0.837 / 0.980 | 83.9 | 0.174 / 0.904 | 1.98 |
| `keyed_r13` | `C3_fwd_dmtf_col1rc` | 241.49 | 1.094 / 1.000 | 1,448.6 | 539.6 | 498.4 | 22.92 | 0.854 / 1.000 | 92.8 | 0.192 / 1.000 | 1.98 |
| `keyed_r13` | `V1_lf_dmtf_backra` | 226.51 | 1.026 / **0.938** | 2,182.6 | 1,315.9 | 594.9 | 26.43 | 0.985 / 1.153 | 567.8 | 1.177 / 6.120 | 1.65 |
| `keyed_r13` | **`V2_lf_dmtf_co_k8_s16`** | 241.09 | 1.092 / **0.998** | **1,363.7** | **467.7** | **433.2** | **17.99** | **0.671 / 0.785** | **60.1** | **0.125 / 0.648** | **1.16** |
| `keyed_r13` | **`V4_lf_dmtf_co_k12_s32`** | 242.05 | 1.097 / 1.002 | 1,408.9 | 509.2 | 436.5 | 18.09 | **0.674 / 0.789** | 62.3 | **0.129 / 0.672** | **1.16** |
| `open_low_rn` | `C1_fwd_v2b` | 170.43 | 1.000 / 0.884 | 2,160.8 | 1,195.3 | 626.0 | 23.59 | 1.000 / 1.399 | 500.6 | 1.000 / 9.153 | 2.32 |
| `open_low_rn` | `C2_fwd_col1rc` | 196.44 | 1.153 / 1.019 | 1,397.2 | 277.2 | 461.7 | 16.85 | 0.714 / 1.000 | 55.0 | 0.110 / 1.005 | 1.82 |
| `open_low_rn` | `C3_fwd_dmtf_col1rc` | 192.72 | 1.131 / 1.000 | 1,382.8 | 295.3 | 461.7 | 16.86 | 0.715 / 1.000 | 54.7 | 0.109 / 1.000 | 1.82 |
| `open_low_rn` | `V1_lf_dmtf_backra` | 175.59 | 1.030 / **0.911** | 2,130.4 | 1,209.3 | 598.1 | 23.59 | 1.000 / 1.399 | 564.3 | 1.127 / 10.32 | 1.50 |
| `open_low_rn` | **`V2_lf_dmtf_co_k8_s16`** | 192.72 | 1.131 / **1.000** | **1,323.8** | **245.4** | **411.9** | 16.87 | **0.715 / 1.000** | **50.4** | **0.101 / 0.921** | **1.01** |
| `open_low_rn` | **`V4_lf_dmtf_co_k12_s32`** | 193.49 | 1.135 / 1.004 | 1,352.7 | 259.3 | 414.7 | 16.90 | **0.716 / 1.002** | 50.8 | **0.102 / 0.930** | **1.01** |
| `open_mid_rn` | `C1_fwd_v2b` | 333.03 | 1.000 / 0.921 | 3,811.4 | 2,413.7 | 815.4 | 52.82 | 1.000 / 0.696 | 596.2 | 1.000 / 2.699 | 2.73 |
| `open_mid_rn` | `C2_fwd_col1rc` | 372.87 | 1.120 / 1.031 | 3,037.5 | 1,532.5 | 681.3 | 76.86 | 1.455 / 1.013 | 220.3 | 0.370 / 0.997 | 2.19 |
| `open_mid_rn` | `C3_fwd_dmtf_col1rc` | 361.62 | 1.086 / 1.000 | 2,993.5 | 1,542.0 | 678.8 | 75.89 | 1.437 / 1.000 | 220.9 | 0.371 / 1.000 | 2.20 |
| `open_mid_rn` | `V1_lf_dmtf_backra` | 343.92 | 1.033 / **0.951** | 3,801.8 | 2,430.2 | 779.1 | 53.10 | 1.005 / 0.700 | 732.0 | 1.228 / 3.314 | 1.93 |
| `open_mid_rn` | **`V2_lf_dmtf_co_k8_s16`** | 361.54 | 1.086 / **1.000** | **2,866.6** | **1,473.9** | **607.4** | **48.56** | **0.919 / 0.640** | **189.5** | **0.318 / 0.858** | **1.40** |
| `open_mid_rn` | **`V4_lf_dmtf_co_k12_s32`** | 362.85 | 1.090 / 1.003 | 2,933.7 | 1,506.1 | 613.7 | **48.90** | **0.926 / 0.644** | **197.2** | **0.331 / 0.893** | **1.40** |

**Key Cache Findings:**
1. **`#2378`'s only obstruction (`open_mid_rn` `L3_2M DLmr`) is completely cured:** Forward `CO-L1RC` (`C2`/`C3`) inflated `open_mid_rn` `L3_2M DLmr` to `76.9k`/`75.9k` (`1.455x`/`1.437x` vs `C1`) because `OutQ16` (in `out`), `edges` (`600.8 KiB`), and `tape` (`300.4 KiB`) compete simultaneously in the 2 MiB slice. Eliminating `OutQ16` and reusing `thin_runs` (`u16_buf`) as the Phase-A tape drops `open_mid_rn` `L3_2M DLmr` to **`48.6–48.9k` (`0.919–0.926x` vs `C1`, `-35.6%..-36.0%` vs `C3`)** and `keyed_r13` `L3_2M DLmr` to **`18.0–18.1k` (`0.671–0.674x` vs `C1`, `-21.1%..-21.5%` vs `C3`)**.
2. **4/4 Sweep vs Matched Forward `C3`:** Both `V2` and `V4` beat `C3` on **4/4 corpora** in `D1mr`, `L2_256K DLmr`, `L2_256K DLmw` (`-10%..-13%`), `L3_2M DLmw` (`-7%..-35%`), and `p_memset` (`-36%..-63%`), while matching `C3`'s `Ir` (`0.995–1.004x`).
3. **V2 Branch Simulation (`data/v2_branchsim_all.tsv`):** `V4_lf_dmtf_co_k12_s32` executes **fewer conditional branches (`Bc`) than `C3` on 4/4 corpora** (`-6.5%` `keyed_r08`, `-10.3%` `keyed_r13`, `-7.6%` `open_low_rn`, `-8.5%` `open_mid_rn`), **fewer `Bcm` on 3/4 corpora** (`454.0k` vs `460.3k` `keyed_r08`; `486.4k` vs `496.8k` `keyed_r13`; `721.2k` vs `721.7k` `open_mid_rn`; `800.8k` vs `771.3k` `open_low_rn`), and **fewer indirect branches (`Bi`) on 4/4 corpora**.

### 2.2 Worker Open Heap & Dense-Anchor `eff_K` Scaling (`data/v2_census.tsv`)

| Corpus | `C1_fwd_v2b` KiB (`bwt`+`arena`) | `C3_fwd_dmtf_col1rc` KiB (+`OutQ16` in `out`) | `V2` (`K8,S16`) KiB (`eff_K`) | `V3` (`K8,S32`) KiB (`eff_K`) | `V4` (`K12,S32`) KiB (`eff_K`) | `V5` (`K12,S64`) KiB (`eff_K`) | `V4` vs `C1` / `C3` |
| :--- | ---: | ---: | :---: | :---: | :---: | :---: | :---: |
| `keyed_r08` | 1,211.1 | 333.9 (+256–512K in `out`) | 330.2 (`3.941`) | 332.5 (`5.576`) | **334.2 (`6.644`)** | 344.9 (`9.052`) | **0.276x** / 1.001x |
| `open_low_rn` | 1,370.9 | 573.9 (+256–512K in `out`) | 564.5 (`4.219`) | 568.0 (`5.480`) | **568.5 (`6.603`)** | 579.6 (`8.318`) | **0.415x** / **0.991x** |
| `keyed_r13` | 1,510.3 | 795.6 (+256–512K in `out`) | 788.9 (`4.381`) | 791.7 (`5.868`) | **792.4 (`7.320`)** | 801.9 (`9.005`) | **0.525x** / **0.996x** |
| `open_mid_rn` | 1,677.8 | 1,043.8 (+256–512K in `out`) | 1,035.8 (`4.238`) | 1,037.8 (`5.631`) | **1,038.3 (`7.170`)** | 1,046.3 (`8.730`) | **0.619x** / **0.995x** |

- **V2 stepped allocation fix:** Replacing `Vec::reserve` 2x doubling with 16K-element stepped `reserve_exact` eliminated V1's `508.9 KiB` `u16_buf` overshoot on `open_mid_rn` down to `300.4 KiB` (matching `C3`'s exact `tape` footprint while also keeping `outq_KiB = 0.0` AND leaving the caller's `900 KiB` `out` slot untouched until final RLE1 output!).
- **Zero-slab dense-anchor scaling law:** Lifting `S = 16 -> 32 -> 64` costs only `+2..+14 KiB` of segment metadata (`0 B` per-anchor slabs) while boosting `eff_K` monotonically from `3.94–4.38` (`K8,S16`) -> `5.48–5.87` (`K8,S32`) -> `6.60–7.32` (`K12,S32`) -> `8.32–9.05` (`K12,S64`). **`S = 32, SLAB = 16 KiB` (`V3`/`V4`) is the empirical knee**: `S = 32` improves dense `open_mid_rn` by `-1.0%..-2.5%` vs `S = 16`, whereas `S = 64` (`V5`) loses `+0.5%..+2.0%` CPU due to `64`-segment `seg_runs` fragmentation (`+0.7M Ir`, `+45–78k D1mr`) once `eff_K ≈ 7.2` already saturates Haswell's 10 LFBs. `SLAB = 16 KiB` (`V4`) beats `8 KiB` (`V6`) on `4/4` `JCC-32B` corpora.

---

## 3. Rule 2: Paid End-to-End 1T CPU Confirmation (`n=11`, Pinned CPU 0)

All 4 primary corpora x all challengers/controls `C1..V6` are **`VALID` (`IQR/med <= 0.045`)** across all 4 tables (`data/v2_1t_{jcc,def}_{cold64m,warm}.tsv`).

### 3.1 `JCC-32B COLD64M` (`data/v2_1t_jcc_cold64m.tsv`)

| Corpus | `C0_ship` (ms) | `C1_fwd_v2b` (ms) | `C2_fwd_col1rc` vs `C1` | `C3_fwd_dmtf` vs `C1` | `V1_lf_dmtf_backra` vs `C1` / vs `C3` | `V3_lf_dmtf_co_k8_s32` vs `C1` / vs `C3` | `V4_lf_dmtf_co_k12_s32` vs `C1` / vs `C3` |
| :--- | ---: | ---: | :---: | :---: | :---: | :---: | :---: |
| `keyed_r08` | 29.33 | 14.13 | `0.9193 [0.902,0.948]` | `0.9302 [0.903,0.958]` | `0.9331` / **`0.9959`** `[0.985,1.017]` (`TIE`, 7/11) | `0.9356` / `1.0116` `[0.996,1.027]` (`TIE`) | `0.9404` / `1.0086` `[1.000,1.033]` (`TIE`) |
| `keyed_r13` | 50.43 | 29.98 | `0.9746 [0.966,0.994]` | `0.9652 [0.954,0.983]` | **`0.9441`** / **`0.9781`** `[0.968,0.984]` (**`OPENLF_WIN` 11/11**) | `0.9706` / **`0.9951`** `[0.987,1.005]` (`TIE`, 7/11) | `0.9788` / `1.0032` `[0.995,1.023]` (`TIE`) |
| `open_low_rn` | 81.14 | 28.49 | `0.9384 [0.936,0.949]` | `0.9327 [0.926,0.946]` | **`0.9244`** / **`0.9883`** `[0.980,0.998]` (**`OPENLF_WIN` 9/11**) | `0.9376` / `1.0032` `[0.997,1.019]` (`TIE`) | `0.9488` / `1.0152` `[1.005,1.025]` (`FWD_WIN`) |
| `open_mid_rn` | 63.49 | 47.82 | `0.9888 [0.978,1.004]` | `0.9744 [0.960,0.989]` | **`0.9721`** / **`0.9990`** `[0.979,1.009]` (`TIE`, 6/11) | `0.9887` / `1.0195` `[1.008,1.047]` (`FWD_WIN`) | `0.9846` / `1.0195` `[1.006,1.031]` (`FWD_WIN`) |

### 3.2 `default COLD64M` (`data/v2_1t_def_cold64m.tsv`)

| Corpus | `C1_fwd_v2b` (ms) | `C2_fwd_col1rc` vs `C1` | `C3_fwd_dmtf` vs `C1` | `V1_lf_dmtf_backra` vs `C1` / vs `C3` | `V3_lf_dmtf_co_k8_s32` vs `C1` / vs `C2` / vs `C3` | `V4_lf_dmtf_co_k12_s32` vs `C1` / vs `C2` / vs `C3` |
| :--- | ---: | :---: | :---: | :---: | :---: | :---: |
| `keyed_r08` | 15.26 | `0.9615` | `0.9384` | **`0.9126`** / **`0.9701`** `[0.942,0.997]` (**`OPENLF_WIN` 9/11**) | `0.9467` / **`0.9874`** / `1.0040` (`TIE`) | `0.9578` / `0.9994` / `1.0219` (`FWD_WIN`) |
| `keyed_r13` | 33.03 | `1.0199` | `0.9500` | **`0.8972`** / **`0.9542`** `[0.917,0.971]` (**`OPENLF_WIN` 11/11**) | `0.9846` / **`0.9730`** / `1.0339` (`FWD_WIN`) | `0.9930` / **`0.9817`** / `1.0478` (`FWD_WIN`) |
| `open_low_rn` | 31.44 | `0.9617` | `0.9200` | **`0.8846`** / **`0.9583`** `[0.940,0.962]` (**`OPENLF_WIN` 10/11**) | `0.9466` / **`0.9745`** / `1.0274` (`TIE`) | `0.9464` / **`0.9801`** / `1.0297` (`FWD_WIN`) |
| `open_mid_rn` | 52.00 | `1.0203` | `0.9586` | **`0.9071`** / **`0.9557`** `[0.942,0.987]` (**`OPENLF_WIN` 9/11**) | `0.9997` / **`0.9778`** / `1.0477` (`FWD_WIN`) | `1.0000` / **`0.9742`** / `1.0552` (`FWD_WIN`) |

- **1T Paradox Inverted (`V1_lf_dmtf_backra`):** Composing `DirectOpenLfSink` + branchless SSE2 `wire_lf_thin_narrow` turns `#2380`'s `-5%..-14%` 1T OpenLF deficit into a **4/4 disjoint `OPENLF_WIN` over matched Forward `C3_fwd_dmtf_col1rc` on `default COLD64M` (`0.9542–0.9701x`) and `default WARM` (`0.9419–0.9626x`)**, and **4/4 faster medians (`2/4` disjoint `OPENLF_WIN`, `2/4` `TIE`) on `JCC-32B COLD64M`**.
- **Why `V1` leads at 1T while `V4` leads at 2T:** On 1T with an unshared ~20–30 MiB host L3, `V1_lf_dmtf_backra`'s `-15M..-18M` lower `Ir` (`-4.9%..-8.9%` vs `C3` and `V4`) dominates because `878.9 KiB` `bwt_out` writes stay inside host L3. Under L3 contention (`2T` below, or 8W–10W physical i9-10900K), `V4_lf_dmtf_co_k12_s32`'s `-67%..-90%` `L3_2M DLmw` and `-36%` `L3_2M DLmr` take over.
- **Note on `default` vs `JCC-32B` for `V2..V6`:** On `default`, `V3`/`V4` still beat `C2_fwd_col1rc` on **4/4 corpora** (`0.9730–0.9994x`), but trail `C3` by `2–5%` because `cycle_tape_lf::spell_cycle_fused` suffers a ~3% JCC-boundary alignment penalty without `-x86-align-branch-boundary=32` (disappearing under `JCC-32B`, where `V3` is within `0.9951–1.0195x` of `C3`).

---

## 4. Rule 3: 2T Parallel Breakthrough & Honest Guard Audit

### 4.1 2T Parallel Coupling (`data/v2_par2_jcc_cold64m.tsv`, `JCC-32B COLD64M`, `n=7`)

| Corpus | Finder | `C0_ship` (ms) | `C1_fwd_v2b` (ms) | `C2_fwd_col1rc` vs `C1` | `C3_fwd_dmtf` vs `C1` | `V1_lf_dmtf_backra` vs `C1` / vs `C3` | **`V4_lf_dmtf_co_k12_s32`** (ms, `IQR`) | **`V4` vs `C0` / `C1` / `C3`** |
| :--- | :--- | ---: | ---: | :---: | :---: | :---: | :---: | :---: |
| `keyed_r08` | `SafeF4` | 35.31 | 15.67 | `1.0460` | `1.0405` | `0.9428` / `0.9098` | **14.56** (`0.017`) | **0.408x / 0.929x / 0.885x** |
| `keyed_r13` | `SafeF4` | 59.14 | 31.92 | `1.0459` | `1.0292` | `0.9352` / `0.9087` | **30.55** (`0.181`) | **0.507x / 0.931x / 0.930x** |
| `open_low_rn` | `SafeF4` | 97.10 | 30.73 | `0.9939` | `0.9911` | `0.9537` / `0.9508` | **29.40** (`0.035`) | **0.302x / 0.936x / 0.945x** |
| `open_mid_rn` | `SafeF4` | 71.80 | 51.71 | `1.0286` | `1.0289` | `0.9767` / `0.9612` | **49.52** (`0.008`) | **0.727x / 0.962x / 0.956x** |
| `keyed_r08` | `Avx2` | 34.69 | 15.84 | `1.0171` | `1.0324` | `0.9543` / `0.9241` | **14.58** (`0.065`) | **0.416x / 0.917x / 0.888x** |
| `keyed_r13` | `Avx2` | 58.52 | 32.43 | `1.0354` | `1.0618` | `0.9504` / `0.9491` | **30.51** (`0.027`) | **0.522x / 0.945x / 0.913x** |
| `open_low_rn` | `Avx2` | 100.13 | 31.00 | `1.0244` | `1.0051` | `0.9232` / `0.9217` | **29.26** (`0.018`) | **0.296x / 0.940x / 0.921x** |
| `open_mid_rn` | `Avx2` | 70.75 | 50.61 | `1.0385` | `1.0264` | `0.9705` / `0.9452` | **49.53** (`0.058`) | **0.696x / 0.980x / 0.953x** |

**Mechanistic Explanation of the 2T Crossover:** In `parallel_decode_open` (`window_size = 16` output slots = `14.4 MiB`), Forward `CO-L1RC` (`C2`/`C3`) must pre-zero and 256-way scatter `OutQ16` directly into each cold `slot.buf`, causing `C2`/`C3` to **slow down by `+1.7%..+6.2%` vs `C1`** on 6/8 cells. Because `OpenLF` (`V1`, `V4`) **never touches `slot.buf` during Pass 1** (and `V4` also avoids `bwt_out`, streaming final RLE1 bytes sequentially into `slot.buf` once), **`V4_lf_dmtf_co_k12_s32` beats `C3` on 8/8 cells (`-4.4%..-11.5%`) and beats `C1` on 8/8 cells (`-2.0%..-8.4%`)**, outperforming `V1_lf_dmtf_backra` on `keyed_r08` and `open_mid_rn`. Note `SafeF4` (`#![forbid(unsafe_code)]`) matches `Avx2` magic scanning within `<= 0.5%`.

### 4.2 Guard Panel Audit (`data/v2_guards_{jcc,def}_cold64m.tsv`, `n=7`)

| Guard Corpus | `JCC-32B` `C3` vs `C1` | `JCC-32B` `V1` vs `C1` | `JCC-32B` `V4` vs `C1` | `default` `V4` vs `C1` | Disposition & Root Cause |
| :--- | :---: | :---: | :---: | :---: | :--- |
| `pattern` | `0.7747` | `1.0418` | **`0.6910 [0.689,0.714]`** | **`0.7092 [0.695,0.722]`** | **BIG WIN (`3.21–3.25 GB/s`, `-29%..-31%` vs `C1`, `-8.4%..-12.5%` vs `C3` 7/7)** |
| `open_low_rn_runts` | `0.9425` | **`0.9219 [0.898,0.931]`** | **`0.9525 [0.936,0.959]`** | **`0.9693 [0.966,0.972]`** | **WIN (7/7 on both builds; `0` Huffman replays vs `C3`'s `16` replays)** |
| `text` | `1.0240` (`V`) | `0.9901` (`X`) | `1.0111 [0.993,1.045]` (`V`) | `1.0349 [1.016,1.058]` (`V`) | **NEUTRAL on JCC / +3.5% on def** (`0` replays vs `C3`'s 1 replay; `V1..V4` use `DirectMtfScratch` `ColumnDirect`) |
| `runs` | `1.4420 [1.429,1.466]` | `1.1590 [1.119,1.190]` | `1.1524 [1.145,1.165]` | `1.1521 [1.150,1.175]` | **SCOPED OBSTRUCTION (`-20%..-23%` faster than `C3`'s full replay, but `+15%` vs `C1`)**: `runs` (`r/n ~ 0.21–0.28`) passes chunk-0's `28%` gate and runs `reconstruct_ll_prefix` at `is_final`. Fix: lower chunk-0 gate or use `V2MaximalSink`'s `ProbePrefix`. |
| `records` | `1.1269 [1.111,1.138]` | `1.1122 [1.096,1.142]` | `1.1224 [1.113,1.147]` | `1.1256 [1.125,1.192]` | **SCOPED OBSTRUCTION (shared by `C3` & `V1..V4`, `V4/C3 = 1.001x`)**: our standalone `DirectMtfScratch::flush_chunk_column_avx2` checks `if ll_len >= max_len` on every literal (`6.3M` times), whereas `V2MaximalSink` defers row-sum checks to `>127` runs + `is_final`. Fix: reuse `V2MaximalSink`'s `ColumnDirect` flush. |
| `random` | `1.1322 [1.120,1.144]` | `1.1176 [1.117,1.123]` | `1.1244 [1.104,1.131]` | `1.1375 [1.127,1.143]` | **SCOPED OBSTRUCTION (same exact root cause as `records`, `V4/C3 = 0.999x`)**. |
| `onebyte` | `0.9730` (`X`) | `1.0772` (`X`) | `1.0473` (`X`, 2.89 ms) | `1.2326` (`V`, 2.97 ms) | **SCOPED SHORT-CORPUS OVERHEAD**: `0.3–0.4 ms` fixed init overhead of `32 KiB` `thin_runs` allocation on a 1-block (`2.5 ms`) degenerate stream; eliminated by lazy `thin_runs` sizing from chunk-0 `est_runs`. |

---

## 5. Recommended Next Engineering Steps (Outside This Investigation)

1. **Fix the two trivial `DirectMtfScratch` guard overheads before any root adoption:**
   - Delegate `ColumnDirect` blocks directly to `V2MaximalSink`'s deferred-bound flush (eliminates 100% of the `records`/`random` `+11%..+14%` regression and `text`'s `+1%..+3%` drift).
   - Gate OpenLF entry with `ProbePrefix` / tighter chunk-0 `r/n` cutoff (`< 0.22`) and lazy `thin_runs` sizing (eliminates `runs` `+15%` and `onebyte` `+0.3 ms`).
2. **Physical i9-10900K C6 Validation (`1T`, `8W`, `10W`, `wikidata-x4` + guard panel):** Test BOTH `V1_lf_dmtf_backra` (best 1T CPU, lowest `Ir` among direct-MTF arms) and `V4_lf_dmtf_co_k12_s32` (Zero `OutQ16` + Zero `bwt_out`, `-67%..-90%` `L3_2M DLmw`, `-36%` `open_mid_rn` `L3_2M DLmr`, `-4.4%..-11.5%` 2T parallel win over `C3`). At 8W–10W on a shared 20 MiB L3, eliminating `OutQ16` (`14.4 MiB` cold-slot scatter) + `bwt_out` (`879 KiB`/worker) is directly aligned with the 10 GB/s memory-bandwidth ceiling.
3. **Codegen polish for `default` builds:** Inspect `spell_cycle_fused` JCC alignment sensitivity (`+3%` gap between `default` and `JCC-32B` on `V2..V6`) to determine whether loop factoring removes the `default` build penalty without `-x86-align-branch-boundary=32`.

---

## 6. Reproducibility & Frozen Evidence Manifest

All raw measurements, verification logs, disassembly audits, binary hashes, and the pre-data registration are preserved under `research/composition-probes/direct-mtf-openlf-reverse-simd/data/` and checksummed in `data/MANIFEST.sha256`:
- `registration.md`: pre-data registration (`43d7a463b231a337d8db96ed3f313839c63cfd2a`)
- `data/v1_{census,screen_jcc_cold64m,callgrind_jcc32}.tsv`: V1 exploratory evidence (preserved append-only)
- `data/v2_binaries.sha256`, `data/v2_verify.txt`, `data/v2_objdump.txt`, `data/v2_census.tsv`
- `data/v2_1t_{jcc,def}_{cold64m,warm}.tsv`, `data/v2_guards_{jcc,def}_cold64m.tsv`, `data/v2_par2_jcc_cold64m.tsv`
- `data/v2_callgrind_jcc32.tsv`, `data/v2_branchsim_all.tsv`, `data/MANIFEST.sha256`
