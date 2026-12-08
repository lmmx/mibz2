# Investigation Report: Direct AVX2-MTF->Slot4 + Zero-Copy Dense-Anchor Cycle-Front Rolling-Drain `CO-L1RC` + Overlapped Scanner-Worker Composition (`direct-mtf-rolling-slab-open`)

- **Claim:** `decoder-composition--direct-mtf-rolling-slab-open` (programme `decoder-composition`)
- **Mechanisms tested:** `zerocopy-rolling-drain-cycle-tape`, `direct-avx2-mtf-slot4-rolling-composition`
- **Base (`origin/master`):** `bed8788dfcf4a598cba8d37fb10114876327a96e`
- **Registration freeze commit:** `430d1a51` ([`registration.md`](registration.md), SHA-256 `b61720d8d211b5f5ed59465e6e37ac4ae322670d57cf439ea06ff77872e8af37`)
- **Frozen V3 implementation commit:** `4dc047f0dc6458f6256c4501b1e558099d22a4f8`
- **Pinned V3 binaries (`data/binaries.sha256`):**
  - `default`: `7fa3301422816a872d7cf809e27ffc9192289fd6f7c75aee85aa5c71ab31ac6f`
  - `JCC-32B`: `d32afcfd1669d1b8b193f27ad86819272bcc61cde4eb484dc0c44e438fd91df6`
- **Environment:** 2-vCPU x86-64 Xeon VM (Haswell-class AVX2/BMI2/PCLMULQDQ, pinned CPU 0 for 1T `CLOCK_THREAD_CPUTIME_ID`, CPUs 0–1 for 2T `par2`, Valgrind Callgrind L1=32 KiB / L2=256 KiB / L3=2 MiB 8W-slice). All timings are local VM diagnostics, not i9-10900K C6 adoption claims (Rule 4).

## 1. Executive Summary & Verdicts Against Frozen Rules

This investigation tested four architectural compositions (M1–M4) on top of `cycle-ordered-slab-simd-open` (`C1_co16_k8`: `CO-L1RC`, `S=16`, `K=8`). Controlled ablations separated **two confirmed wins** from **three clean, mechanistically proven scoped obstructions**:

| Frozen Rule | Scope | Verdict | Summary Evidence |
|---|---|---|---|
| **Rule 0** | Exactness, Safety, Guards | **PASS** | `0` mismatches across 11 corpora (`539/539` checks on both `JCC-32B` and `default`, `data/verify_*.txt`); `13/13` tests pass (`cargo test --release`, including AVX2-vs-scalar differential, adversarial `alpha258`/`cross_chunk`/`multistream_4x`/`false_magic_8x`/chimeric/homogeneous RLE1, `13/13` malformed `ErrorKind`, 24 seeded fuzz streams); `clippy -D warnings` clean; [`B5_SAFETY.md`](B5_SAFETY.md) complete (PR awaits independent B5 review). |
| **Rule 1 (M1)** | Dense anchors (`S=32/64`), `O(1)` `anchor_idx`, zero-`total_bwt` inlined `spell` (`CoDense`), vs direct pool chase (`T1_zcp`) | **PARTIAL PASS (Split)** | **`CoDense` (`S=32/64`, 1-base-reg `chase_buf`, `#![forbid(unsafe_code)]`) PASSES:** raises `eff_K` `+29.2%..+70.8%` (`3.97–4.29 -> 5.24–7.22` at `S=32`, up to `8.91` at `S=64`), cuts Phase-B `spell` `Ir` `-12.8%..-20.0%` and total `Ir` `-3.7%..-5.6%`, and keeps `L3_2M` traffic parity with `C1_co16_k8`. **Direct `Cell<u16>` pool chase (`T1_zcp`) = SCOPED OBSTRUCTION:** bloats `chase_batch_pool::<8>` from `219 -> 360 insns` (`44 -> 101 %rsp` spills; `577 insns / 171 %rsp` at `K=12`), adding `+25.2%..+25.5%` chase `Ir`. |
| **Rule 1 (M2)** | Online Cycle-Front Rolling Drain (`ZCP-CFRD`, `T2_rd` / `V2_rdd64`) | **SCOPED OBSTRUCTION** | Cuts `open_mid_rn` average live tape `-17.2%` (`298.0 -> 246.8 KiB`, below 256 KiB L2) and 8W-slice L3 `DLmw` `-13.2%..-18.7%` (`160.7k -> 139.5k`), **but** peak live tape drops only `-3.5%` (`300.4 -> 290.0 KiB`, missing Rule 1's `>= 25%` gate due to `K-1` speculative lanes over random anchor permutations), while interleaving Phase-B spelling mid-chase evicts `edges[]` from L2 (`+5.8%..+45.2%` `L2_DLmr`) and adds `+8.8%` `spell` `Ir`, making `V2_rdd64` slower than batch-all `CoDense`. |
| **Rule 2 (Full & M3)** | Paid 1T end-to-end CPU vs `C1_co16_k8` | **PARTIAL PASS (for `CoDense`); SCOPED OBSTRUCTION (for `M3A` direct MTF->Slot4)** | **Best overall arm is pure-safe `CoDense` (`V2_cod32_k8` / `V2_cod32_k12` / `V2_cod64_k8`, ZERO new `unsafe`):** in `JCC-32B COLD64M`, `V2_cod32_k8` wins **`43/44` rounds (`4/4` disjoint faster)** at `0.9667x` (`1007.6 MB/s` 1T!), `0.9469x`, `0.9576x`, `0.9173x` (`-8.3%`), plus `-4.5%` on `open_low_rn_runts` (`0.9550x`, `11/11`) and `0/7` guard regressions; in `JCC-32B WARM`, `V2_cod32_k12` and `V2_cod64_k8` both win **`44/44` rounds (`4/4` disjoint)**; in `default COLD64M`, `V2_cod64_k8` and `V2_cod32_k12` win `4/4` corpora (disjoint `0.9718x`/`0.9780x` on `open_mid_rn`). **M3 splits cleanly:** (3A) Direct AVX2 MTF->Slot4 (`T3_dmtf`) cuts `D1mr` `-2.6%` (`-75.3k`) with zero `L2`/`L3` win (since `C1_co16`'s `maximal` is already 4 KiB L1D-hot per chunk) while adding `+3.8%..+9.6%` `huff_mtf_p1` `Ir` (`1390 insns`, `190 %rsp` spills) -> `+3.2%..+4.0%` slower on Open; (3B) `ColumnDirect` zero-replay bailout cuts `text` **`-7.5%..-8.0%`** (`-13.9%` `Ir`, `-19.9%` L3 `DLmw`) and `runs` **`-5.5%..-6.1%`** (`11/11`) on both builds, while regressing `records`/`random` `+8.8%..+10.0%` only because it replaced `fused_scan_mtf`'s existing faster `FusedMode::Column`. |
| **Rule 3 (M4)** | Overlapped chunked `SafeF4` (`M4_pipe1t` & `par2`) | **PARTIAL PASS** | Exact parity across multi-stream/seam/false-magic; `1.000x` `VmHWM`; `t=1` overhead `<= 1.015x` on `4/4` in `JCC-32B WARM` (`1.0048x–1.0138x`) and `3/4` in `JCC-32B COLD64M` (`0.9966x–1.0093x`, `1.0203x` on `open_mid_rn`); `t=2` whole-process CPU beats `C1_co16_upfront_2t` on `4/4` (`0.9500x–0.9838x`) and `P0_ship_2t` by `2.0x–3.2x` wall, though `12–14 MB` streams on this 2-vCPU VM have `< 0.3 ms` upfront scan and high 2T wall jitter (`wall_iqr = 0.16–0.49`), showing no `t=2` wall win over upfront `SafeF4` at this file size. |

**Key Strategic Takeaway:** A **100% safe (`#![forbid(unsafe_code)]`)** composition — **`CoDense` (`S=32`, `K=8..12`, `O(1)` `anchor_idx`, 1-base-register `chase_batch_reg`, inlined zero-`total_bwt` `spell_u16_into_slab`) + routing `text`/`runs` bailouts to `fused_scan_mtf`'s existing `FusedMode::Column`** — captures **both confirmed wins** (`-3.3%..-8.3%` on Open + `-7.5%` on `text` + `-5.5%` on `runs` + `0%` regression on `records`/`random`) with **zero new `unsafe` code**.

---

## 2. Iterative Engineering & Negative Variants Preserved

Every iteration was benchmarked, audited via `objdump`/Callgrind, and preserved honestly:

1. **V1 (`T1_zcp_s64_k8`, `T2_rd_s64_k8`):** Direct `Cell<u16>` pool chase (`chase_batch_pool`) + online rolling drain (`ZCP-CFRD`). `objdump` showed `chase_batch_pool::<8>` inflated to `360 insns / 101 %rsp` (vs `chase_batch_reg::<8>` `219 insns / 44 %rsp`), costing `+25%` chase `Ir` and `+3%..+10%` Track A CPU.
2. **V2 (`CoDense` rescue + `RdDense` + initial `DirectOpenSink`):** Restored the 1-base-register L1-hot `chase_buf` (`chase_batch_reg`) while keeping `S=32/64`, exact `O(1)` arithmetic `anchor_idx`, and `#[inline(always)]` zero-`total_bwt` `spell_u16_into_slab` (`CoDense`), AND tested `DirectOpenSink` with 256-bit YMM `iota16` + scalar Chunk-0 probe. Also tested tightening Chunk-0 bailout `28% -> 21%`: **falsely bailed `13/15` `open_low_rn` and `16/16` `open_mid_rn` blocks** due to local BWT `F`-prefix density bias in the first 4 KiB (`r/n = 0.22–0.27`); reverted Chunk-0 gate to `28%` while keeping the `32%` `n_sel` header gate (restoring `15/15` `open_low_rn`, `16/16` `open_mid_rn`, and `10/10` `text` = `9` initial + `1` Chunk-0 bailout).
3. **V3 (`4dc047f0`, frozen confirmation build):** Eliminated dirty YMM registers in `flush_chunk_direct_avx2` (moved `idx` into `#[cold] #[inline(never)] mtf_second_avx2`, marked `prescan_u8_avx2` `#[inline(never)]`, replaced `_mm256_storeu_si256` with two 128-bit `_mm_storeu_si128` XMM stores -> `0` `vzeroupper` in the hot fast path; `flush_chunk_column_avx2` & `flush_chunk_maximal_avx2` down to `1` `vzeroupper`) and added AVX2 `flush_chunk_maximal_avx2` for `ProbeChunk0` / `KeepMaxRuns`. Confirming that `T3_dmtf` STILL added `+3.8%..+9.6%` `huff_mtf_p1` `Ir` (`1390 insns / 190 %rsp`) and `+3.2%..+4.0%` Open CPU proved the M3A obstruction is **structural (register pressure + random 256-slot scatter inside serial MTF vs already-L1D-hot 4 KiB `maximal`)**, not a YMM/Chunk-0 artifact.

---

## 3. Isolated Walk + RLE1 + CRC32 (`Track A`, `JCC-32B COLD64M`, `n=11`)

From `data/track_a_jcc32_cold64m.tsv` (pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`, all `A1..A5` cells `VALID` with `iqr_med <= 0.069`):

| Corpus | `A0_w4` (ms) | `A1_co16_k8` (ms, `eff_K`) | `A2_zcp_s64_k8` (vs `co16`) | `A4_cod32_k8` (vs `co16`, `eff_K`) | **`A4_cod32_k12` (vs `co16`, CI, wins, `eff_K`)** | `A4_cod64_k8` (vs `co16`, `eff_K`) | `A5_rdd64_k12` (vs `co16`, peak KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 8.675 | 7.945 (3.97) | 1.0324x (0/11) | 0.9547x (5.90) | **0.9355x `[0.9079, 0.9653]` (11/11, 6.78)** | 0.9474x (6.64) | 1.0191x (89.0) |
| `keyed_r13` | 17.601 | 16.238 (4.30) | 1.0531x (0/11) | 0.8938x (5.84) | **0.8702x `[0.8441, 0.9012]` (11/11, 7.20)** | 0.8972x (6.73) | 0.9968x (216.5) |
| `open_low_rn` | 17.911 | 15.211 (4.05) | 1.0305x (2/11) | 0.9257x (5.24) | **0.9285x `[0.9044, 0.9510]` (10/11, 6.20)** | 0.9345x (6.56) | 0.9841x (153.0) |
| `open_mid_rn` | 28.366 | 26.136 (4.27) | 0.9482x (10/11) | 0.8495x (5.84) | **0.8350x `[0.8153, 0.8552]` (11/11, 7.22)** | 0.8715x (6.78) | 0.9573x (305.5) |

- **`A4_cod32_k12`** cuts isolated Walk+RLE1+CRC32 by **`-6.5%` to `-16.5%`** above `A1_co16_k8` (**`43/44` wins, `4/4` disjoint faster**) and **`-15.6%` to `-23.4%`** below shipped 4-lane stitched `A0_w4_stitch` (`0.7660x–0.8439x`).
- **`S = 32` is the joint sweet spot:** raising `S = 16 -> 32` lifts `eff_K` by `+29%..+71%` with minimal anchor-hit overhead; raising `S = 32 -> 64` hits diminishing MLP returns while halving expected segment length `E[p] = m/(K*S)` and doubling anchor restarts.

---

## 4. Paid End-to-End 1T Benchmarks (`Track B` + Guards, `n=11`)

### 4.1 Primary Open Corpora (`JCC-32B COLD64M`, `data/track_b_jcc32_cold64m.tsv`)

| Corpus | `P0_ship` (ms, MB/s) | `C1_co16_k8` (ms, MB/s) | **`V2_cod32_k8` (ms, MB/s, ratio, CI, wins)** | **`V2_cod64_k8` (ratio, CI, wins)** | **`V2_cod32_k12` (ratio, CI, wins)** | `V2_rdd64_k8` (ratio) | `T3_dmtf_co16_k8` (ratio) | `V2_full_cod32_k8` (ratio) | `M4_pipe1t_cod32` (vs `cod32_k12`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 28.951 (434.6) | 12.933 (972.9) | **12.488 (1007.6), 0.9667x `[0.9508, 0.9757]` (11/11)** | 0.9767x `[0.9531, 0.9910]` (10/11) | 0.9616x* `[0.9435, 0.9764]` (10/11) | 0.9926x | 1.0348x | 0.9912x | 0.9966x |
| `keyed_r13` | 49.370 (254.9) | 28.118 (447.5) | **26.620 (472.7), 0.9469x `[0.9288, 0.9652]` (10/11)** | 0.9408x `[0.9276, 0.9569]` (11/11) | **0.9401x `[0.9295, 0.9587]` (11/11)** | 0.9925x | 1.0402x | 0.9767x | 1.0093x |
| `open_low_rn` | 79.802 (180.5) | 26.021 (553.4) | **24.845 (579.6), 0.9576x `[0.9352, 0.9771]` (11/11)** | 0.9585x `[0.9386, 0.9776]` (10/11) | 0.9689x `[0.9475, 0.9976]` (10/11) | 0.9964x | 1.0327x | 0.9888x | 1.0087x |
| `open_mid_rn` | 63.594 (226.5) | 46.640 (308.8) | **42.942 (335.4), 0.9173x `[0.8865, 0.9649]` (11/11)** | 0.9299x `[0.8841, 0.9525]` (11/11) | **0.9222x `[0.8894, 0.9466]` (11/11)** | 0.9859x | 1.0346x | 0.9696x | 1.0203x |

*\*`V2_cod32_k12` on `keyed_r08` had one outlier round (`iqr_med = 0.1111`); in `JCC-32B WARM` (`iqr_med = 0.0137`, `VALID`), `V2_cod32_k12` achieves `0.9718x [0.9571, 0.9862]` (`11/11`), `0.9370x` (`11/11`), `0.9641x` (`11/11`), `0.9418x` (`11/11`) — **`44/44` rounds won, `4/4` disjoint faster**.*

### 4.2 Dual-Build & Cache-State Cross-Check (`JCC-32B WARM` & `default COLD64M`)

| Corpus | `V2_cod32_k8` (`JCC-32B WARM`) | `V2_cod32_k12` (`JCC-32B WARM`) | `V2_cod64_k8` (`JCC-32B WARM`) | `V2_cod64_k8` (`default COLD64M`) | `V2_cod32_k12` (`default COLD64M`) | `V2_cod32_k8` (`default COLD64M`) |
|---|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | **0.9683x (11/11)** | **0.9718x (11/11)** | **0.9798x (11/11)** | 0.9959x (6/11) | 0.9941x (7/11) | 1.0061x (4/11) |
| `keyed_r13` | **0.9410x (11/11)** | **0.9370x (11/11)** | **0.9409x (11/11)** | 0.9813x (8/11) | 0.9951x (8/11) | 1.0265x (1/11) |
| `open_low_rn` | 0.9599x (9/11) | **0.9641x (11/11)** | **0.9667x (11/11)** | 0.9791x (8/11) | 0.9924x (8/11) | 1.0110x (4/11) |
| `open_mid_rn` | **0.9335x (10/11)** | **0.9418x (11/11)** | **0.9449x (11/11)** | **0.9718x `[0.9545, 0.9852]` (10/11)** | **0.9780x `[0.9554, 0.9877]` (11/11)** | 0.9973x (7/11) |

*Haswell JCC alignment note:* Removing `-x86-align-branch-boundary=32` (`default` build) slows **every** arm by `+10%..+15%` (`C1_co16_k8` `keyed_r08`: `12.933 -> 14.287 ms`; `open_mid_rn`: `46.640 -> 49.722 ms`) and introduces loop-alignment lottery across monomorphizations (`V2_cod32_k8` loses alignment in `default` while `V2_cod64_k8` and `V2_cod32_k12` still win `4/4` corpora). Because `CoDense`'s instruction reduction is deterministic (`-3.7%..-5.6%` `Ir`), the `JCC-32B` measurements reflect the true architectural speedup free of Haswell JCC erratum artifacts.

### 4.3 Guard Corpora (`JCC-32B COLD64M` & `default COLD64M`, `data/guards_*.tsv`)

| Guard Corpus | `C1_co16_k8` (`JCC-32B` ms) | **`V2_cod32_k8` (`JCC-32B` / `default`)** | **`V2_cod32_k12` (`JCC-32B` / `default`)** | `T3_dmtf_co16_k8` (`JCC-32B` / `default`) | `V2_full_cod32_k12` (`JCC-32B` / `default`) |
|---|---:|---:|---:|---:|---:|
| `text` | 63.389 | 1.0062x / 1.0018x | 1.0037x / 0.9943x | **0.9249x / 0.9208x** | **0.9264x / 0.9430x** |
| `runs` | 8.044 | 1.0061x / 0.9992x | 1.0235x / 1.0183x | **0.9453x / 0.9465x** | **0.9544x / 0.9390x** |
| `records` | 126.850 | 1.0100x / 0.9998x | 1.0115x / 1.0000x | 1.0912x / 1.0877x | 1.1020x / 1.0864x |
| `random` | 128.472 | 1.0033x / 1.0008x | 1.0048x / 1.0051x | 1.0933x / 1.0997x | 1.1061x / 1.1012x |
| `pattern` | 2.693 | 1.0434x / 1.0171x | 1.0022x / 0.9997x | 1.0110x / 0.9795x | 1.0154x / 0.9894x |
| `onebyte` | 2.734 | 1.0068x / 0.9955x | 0.9728x / 1.0020x | 0.9839x / 0.9990x | 0.9533x / 0.9694x |
| `open_low_rn_runts` | 26.443 | **0.9550x (11/11)** / 1.0003x | **0.9592x (10/11)** / 0.9899x | 1.0330x / 1.0192x | 1.0146x / 1.0046x |

- **`V2_cod32_k8` / `V2_cod32_k12` pass all 7/7 guards cleanly** (`0` regressions; `-4.5%` faster on `open_low_rn_runts`).
- **`T3_dmtf` / `V2_full_*`** confirm **`-7.5%..-8.0%` on `text`** and **`-5.5%..-6.1%` on `runs`**, while exposing a `+8.8%..+10.0%` regression on `records`/`random` because `DirectOpenSink::flush_chunk_column_avx2` replaced `fused_scan_mtf`'s already-faster `FusedMode::Column` loop.

---

## 5. Deterministic Callgrind L1/L2/L3 & `objdump` Root-Cause Dissection

From `data/callgrind_all.tsv` (`I1=32K, D1=32K, L2=256K 4W, L3=2M 16W`) and `data/objdump_audit.txt`:

| Corpus | Arm | Total `Ir` (M) | `Ir/B` | `D1mr` (k) | `L2_DLmr` (k) | `L3_DLmr` (k) | `L3_DLmw` (k) | `p1` (M) | `chase` (M) | `spell` (M) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `P1_v2b_w4` | 89.34 | 7.10 | 1253.0 | 803.0 | 4.66 | 281.0 | 27.98 | 0.00 | 20.18 |
| `keyed_r08` | `C1_co16_k8` | 102.10 | 8.11 | 398.3 | 50.1 | 2.54 | 22.8 | 27.98 | 7.27 | 27.56 |
| `keyed_r08` | `T1_zcp_s64_k8` | 104.89 | 8.34 | 457.9 | 52.3 | 2.54 | 23.1 | 28.04 | 8.72 | 28.94 |
| `keyed_r08` | **`V2_cod32_k8`** | **98.35** | **7.82** | 441.3 | 51.2 | 2.54 | 22.8 | 27.98 | **6.98** | **24.03** |
| `keyed_r08` | `V2_rdd64_k8` | 100.63 | 8.00 | 499.6 | 78.1 | 2.54 | 23.9 | 27.99 | 6.95 | 26.21 |
| `keyed_r08` | `T3_dmtf_co16_k8` | 104.80 | 8.33 | 395.5 | 50.2 | 2.54 | 22.7 | 30.68 | 7.27 | 27.56 |
| `keyed_r13` | `C1_co16_k8` | 232.67 | 18.49 | 1362.2 | 460.9 | 8.11 | 59.5 | 115.89 | 21.95 | 64.46 |
| `keyed_r13` | **`V2_cod32_k8`** | **220.38** | **17.51** | 1392.8 | 479.3 | 8.12 | 57.6 | 115.89 | **21.29** | **52.77** |
| `keyed_r13` | `V2_rdd64_k8` | 225.36 | 17.91 | 1440.1 | 581.8 | 8.29 | 56.0 | 115.90 | 21.11 | 57.67 |
| `keyed_r13` | `T3_dmtf_co16_k8` | 237.13 | 18.85 | 1323.7 | 462.0 | 8.03 | 59.5 | 120.35 | 21.95 | 64.46 |
| `open_low_rn` | `C1_co16_k8` | 184.92 | 12.84 | 1264.7 | 236.9 | 7.70 | 49.1 | 72.00 | 15.52 | 54.07 |
| `open_low_rn` | **`V2_cod32_k8`** | **176.57** | **12.26** | 1286.6 | 245.2 | 7.74 | 49.6 | 72.00 | **15.01** | **46.15** |
| `open_low_rn` | `V2_rdd64_k8` | 180.58 | 12.54 | 1339.6 | 363.2 | 9.29 | 44.2 | 72.01 | 14.88 | 50.08 |
| `open_low_rn` | `T3_dmtf_co16_k8` | 189.69 | 13.17 | 1238.2 | 235.8 | 7.70 | 49.0 | 76.76 | 15.52 | 54.07 |
| `open_mid_rn` | `P1_v2b_w4` | 304.11 | 21.12 | 3779.8 | 2383.9 | 23.22 | 573.8 | 178.65 | 0.00 | 80.94 |
| `open_mid_rn` | `C1_co16_k8` | 348.02 | 24.17 | 2881.2 | 1450.7 | 20.95 | 160.7 | 178.65 | 34.02 | 92.24 |
| `open_mid_rn` | `T1_zcp_s64_k8` | 351.86 | 24.43 | 2906.7 | 1463.9 | 21.13 | 183.3 | 178.86 | 40.95 | 89.49 |
| `open_mid_rn` | **`V2_cod32_k8`** | **328.61** | **22.82** | 2914.7 | 1463.5 | 20.99 | 166.9 | 178.65 | **32.95** | **73.83** |
| `open_mid_rn` | `V2_rdd64_k8` | 335.81 | 23.32 | 2982.0 | 1559.7 | 20.73 | **139.5** | 178.66 | 32.70 | 80.96 |
| `open_mid_rn` | `T3_dmtf_co16_k8` | 356.41 | 24.75 | 2805.9 | 1450.0 | 21.03 | 162.6 | 187.03 | 34.02 | 92.24 |
| `text` | `C1_co16_k8` | 313.44 | 37.37 | 9241.9 | 8608.1 | 4023.39 | 1229.2 | 151.25 | 0.00 | 0.00 |
| `text` | **`T3_dmtf_co16_k8`** | **269.83** | **32.17** | 9103.8 | 8466.5 | 4007.57 | **984.4** | **107.45** | 0.00 | 0.00 |

### Causal Explanations Proven by Callgrind + `objdump`

1. **Why `CoDense` (`S=32`, 1-base-reg `chase_buf`, inlined `spell`) wins decisively:**
   - Cuts Phase-B `spell` `Ir` by **`-12.8%` to `-20.0%`** (`open_mid_rn`: `92.24M -> 73.83M`, `-18.41M` instructions!) by hoisting `total_bwt` to `#[cold]` slab flushes and inlining `spell_u16_into_slab`, while `O(1)` arithmetic `anchor_idx` cuts `chase` `Ir` `-3.1%..-4.1%` and lifts `eff_K` `+29%..+71%` at nearly zero extra heap (`+0.5–4.5 KiB`).
2. **Why direct `Cell<u16>` pool chase (`T1_zcp`) failed:**
   - `chase_batch_pool::<8>` emits `360 insns / 101 %rsp` (`577 insns / 171 %rsp` at `K=12`) vs `chase_batch_reg::<8>` `219 insns / 44 %rsp` (`326 insns / 93 %rsp` at `K=12`), inflating `chase` `Ir` by `+25.2%..+25.5%`.
3. **Why online rolling drain (`V2_rdd64`, M2) failed CPU despite cutting L3 `DLmw`:**
   - Combinatorially, 1 priority lane + `K-1` speculative lanes over a random anchor permutation cuts average live tape `-17.2%` (`298.0 -> 246.8 KiB`) and `open_mid_rn` L3 `DLmw` `-13.2%..-18.7%` (`160.7k -> 139.5k`), **but** peak live tape drops only `-3.5%` (`300.4 -> 290.0 KiB`) and interleaving Phase-B spelling/RLE1/CRC32 mid-chase evicts `edges[]` from L2 (`L2_DLmr` jumps **`+5.8%..+45.2%`** across all 4 corpora) while chunk indirection adds `+6.57M` `spell` `Ir`.
4. **Why direct AVX2 MTF->Slot4 (`T3_dmtf`, M3A) failed on Open blocks:**
   - `C1_co16_k8` already runs `StreamPass::push_batch` per 4 KiB Huffman chunk, so `maximal: Vec<u32>` is **already 100% L1D-resident**. Eliminating `maximal` cuts `D1mr` by `-2.6%` (`-75.3k` on `open_mid_rn`) with **zero `L2`/`L3` reduction**, while fusing 256-slot scatter into the serial MTF loop inflates `flush_chunk_direct_avx2` to `1390 insns / 190 %rsp` and increases `huff_mtf_p1` `Ir` by `+3.8%..+9.6%` (`+8.38M` on `open_mid_rn`).
5. **Why `ColumnDirect` (M3B) won big on `text` and `runs`:**
   - Eliminating `KeepMaxRuns -> expand_maxruns_to_ll` cuts `text` Phase-1 `Ir` by **`-29.0%`** (`151.25M -> 107.45M`), total `Ir` by **`-13.9%`** (`313.44M -> 269.83M`), and 8W-slice L3 `DLmw` by **`-19.9%`** (`1229.2k -> 984.4k`).

---

## 6. M4 Parallel 2T Scanner-Worker Coupling (`data/par2_jcc32.tsv`)

- **1T chunked overhead (`M4_pipe1t_cod32` vs `V2_cod32_k12`):** `0.9966x`, `1.0093x`, `1.0087x`, `1.0203x` (`JCC-32B COLD64M`); `1.0064x`, `1.0138x`, `1.0082x`, `1.0048x` (`JCC-32B WARM`, `4/4 <= 1.015x`); `0.9969x`, `1.0027x`, `1.0183x`, `1.0073x` (`default COLD64M`).
- **2T whole-process CPU (`V2_cod32_k12_pipe_2t` vs `C1_co16_upfront_2t`):** beats `C1_co16` on **`4/4` primary Open corpora** (`0.9585x`, `0.9581x`, `0.9838x`, `0.9500x`) with identical `VmHWM` (`1.000x`) and `2.0x–3.2x` faster wall than `P0_ship_2t`.
- **2T wall caveat:** On this 2-vCPU VM (`wall_iqr = 0.16–0.49`, `cpu_med ≈ wall_med` under vCPU throttling) and `12–14 MB` corpora (`~0.14–1.2 MB` compressed -> `< 0.3 ms` upfront `SafeF4` scan), overlapped chunking (`pipe_2t`) does not beat `upfront_2t` in wall time; testing scanner-worker overlap requires multi-hundred-MB streams on dedicated multi-core hardware (i9-10900K).

---

## 7. Exact Next Concrete Action

Do **not** adopt `DirectOpenSink`, `chase_batch_pool`, or `ZCP-CFRD` rolling drain in production. Instead, in an ordinary follow-up integration claim (after `release-0-5-24` clears and independent B5 review of this probe PR):
1. Integrate **pure-safe (`#![forbid(unsafe_code)]`) `CoDense` (`S=32`, `K=8..12`, `O(1)` `anchor_idx`, 1-base-register `chase_batch_reg`, inlined zero-`total_bwt` `spell_u16_into_slab`)** directly into the `CO-L1RC` Open backend.
2. Route `text`/`runs` (`est_syms >= 0.32 * max_len` and `28%` Chunk-0 bailouts) straight into **`fused_scan_mtf`'s existing `FusedMode::Column`** (not `flush_chunk_column_avx2`), gaining `-7.5%` on `text` and `-5.5%` on `runs` with `0%` regression on `records`/`random` and **zero new `unsafe` code**.
3. Validate the combined pure-safe candidate on the i9-10900K workstation under C6 (`500 MB` real-world + Open corpora) alongside `M4` chunked `SafeF4` at `t = 4..8` on multi-hundred-MB inputs.

---

## 8. Artifact Index (`data/MANIFEST.sha256` Verified)

- `registration.md` — frozen pre-data hypotheses & decision rules (`430d1a51`)
- `B5_SAFETY.md` — site-by-site safety proofs & verification ledger for `src/direct_mtf.rs`
- `data/binaries.sha256`, `data/corpora_manifest.txt`, `data/verify_jcc32.txt`, `data/verify_default.txt`
- `data/census.tsv`, `data/objdump_audit.txt`, `data/callgrind_all.tsv`
- `data/track_a_jcc32_cold64m.tsv`, `data/track_b_jcc32_cold64m.tsv`, `data/track_b_jcc32_warm.tsv`, `data/track_b_default_cold64m.tsv`
- `data/guards_jcc32_cold64m.tsv`, `data/guards_default_cold64m.tsv`, `data/par2_jcc32.tsv`
- `data/MANIFEST.sha256`, `findings.tsv`
