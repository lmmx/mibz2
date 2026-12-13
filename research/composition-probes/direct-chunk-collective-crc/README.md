# Direct-Chunk Collective Verification, Selector Co-Design, and Sparse Relocation-Delta CRC

- **Investigation:** `decoder-composition--direct-chunk-collective-crc`
- **Frozen protocol:** [PROTOCOL.md](PROTOCOL.md) (frozen before any timed measurement; continued and completed from `preserve/20261212T171702Z-b6e122/direct-chunk-collective-crc` @ `c684615785`, re-verified and extended on `master` @ `a61c06378`)
- **Standing:** Research probe only (`research/composition-probes/direct-chunk-collective-crc/`). Zero production `src/` modifications, zero workstation queue spend, no i9 or production claim.

## Executive Verdict

All three frozen collective verification mechanisms pass 100% exactness (all 431 Wikidata blocks, all 12 stream combined CRCs, exact `Fold`, all 65,536 RLE1 `(byte, count)` run polynomials, all 16 pointer alignments, scalar-vs-SIMD parity, and adversarial bit-flip/piece-swap detection) and every frozen performance bar, while uncovering two sharp structural obstructions that connect directly to `#3178` (physical i9 deferred-placement reversal) and `#3183`:

| Mechanism / Workload | Frozen Pass Bar | Measured Result (Local 2-vCPU Xeon VM, Full Acquisition Charged) | Verdict |
|---|---|---|---|
| **M1b** (`direct-chunk-phys-order`) on **W1** (`#3103` Priority-N, 3,992,660 pieces, `Storage::Row`) | 0 errors; `>= 99.9%` lookup cut; `>= 2.0x` vs `A1` & `>= 1.25x` vs `A2` | **0** table lookups (`191,735,268 -> 0`, 100.00%); **72.11 ms** (2.91 GB/s) vs `A1` **261.53 ms** (**3.63x**), `A2` **253.34 ms** (**3.51x**), `A3_gather` **128.74 ms** (**1.79x**) | **PASS (CRC-only)**; **SCOPED OBSTRUCTION (joint CRC+Fold)**: gather-once (`135.98 ms`) beats physical-order joint `M1b+Fold` (`149.74 ms`) |
| **M3a** (`sparse-relocation-delta`) on **W2** (`#3102` dual-order, 12,068 pieces, 11,319 moved) | 0 errors (CRC + Fold, both orders); `>= 95%` Order-1 cut | Order-1 exact CRC + Fold in **0.953 ms** (220.1 GB/s effective; **96.8% cut** vs 29.77 ms single-order shipped); dual-order total **40.99 ms** vs **59.54 ms** shipped (**1.45x**) and **92.00 ms** gather (**2.24x**); 588.8 KiB summaries | **PASS** |
| **M3b** (`direct-chunk` + closed-form RLE1 `a(x)*REP_Q[c]`) on **W3** (Persistent III `weighted.hpp`, 24,643,809 pieces, mean 8.51 B) | 0 errors on all 431 blocks, 12 streams, 12,029 count vertices (344 at piece front); `>= 2.0x` vs `A1` & `>= 1.25x` vs `A2` | Exact integer match on all 17 `weighted.txt` metrics; **0** trimming, **0** RLE1 expansion; **370.31 ms** physical-order (`M3b_phys`, **2.27x** vs `A1` 840.07 ms & `A2` 841.51 ms, **5.84x** vs `MatrixShifter` 2,163.61 ms, **1.64x** vs gather 607.55 ms); expanded `M1b_phys` **331.22 ms** (**2.54x** vs `A1/A2`, **6.53x** vs `MatrixShifter`) | **PASS**, with **SCOPED FLOOR OBSTRUCTION**: still `12.69x` slower than whole-block `A0` (`26.10 ms`) due to ~492 MB metadata traffic |
| **M2** (`selector-boundary-codesign`, 15 header-only policies) | Quantify escape from `#3103` cliff or prove obstruction | **Structural BWT obstruction**: `ContiguousWin` collapses early mass to **0.00%**; `SwitchDP`/`DominantTables`/`Clustered` lose mass monotonically while keeping 2.76M–3.99M pieces at `>= 30%` early mass; `min_span=128` collapses early mass to **4.94%**; even 75% selector budget leaves **1,825,679 pieces** (avg 114.9 B) | **STRUCTURAL OBSTRUCTION** (answers `#3103` Q.III & `#3178` open question) |

## Exactness & B5 Memory-Safety Audit

- **Unit tests ([simd_crc.rs](simd_crc.rs)):** 0 mismatches across:
  - Single-piece lengths `0..=1024`, standard CRC-32/BZIP2 check vector `b"123456789" == 0xFC891918`, and all 16 byte alignments `0..16`.
  - All **65,536** (`256 x 256`) `(byte, count)` RLE1 run polynomials `a(x) * REP_Q[c] mod P(x)`.
  - 300 randomized multi-piece permutations across ultra-short (`1..16 B`), Priority-N (`1..96 B`), and mixed (`1..700 B`) regimes, checking `A2`, `M1a`, `M1a-u32`, `M1b`, `M1b-coal`, `M1b-u32`, `M1b-joint`, `M3a`, `M3b`, `M3b-phys`, and `MatrixShifter`.
  - Parity between `Kernels::detect()` (PCLMULQDQ/SSE4.1/SSSE3/SSE2) and `Kernels::scalar()` safe fallbacks on every mechanism.
  - Adversarial corruption sensitivity: single-bit flips at random positions and bit indices across every arm produce the exact mutated CRC of `mibz2::crc::update_bytewise`; swapping two unequal pieces produces the exact mutated CRC.
- **B5 memory safety:** All three drivers ([bench_w1_w2.rs](bench_w1_w2.rs), [selector_codesign.rs](selector_codesign.rs), [bench_w3.rs](bench_w3.rs)) compile under `#![forbid(unsafe_code)]` and `-D warnings`. All `unsafe` SIMD intrinsics live inside `simd_crc::x86` with runtime `k.clmul()` dispatch, explicit `assert_red_zone(buf, data_len)` (`buf.len() >= data_len + 16`), runtime span/atom bounds `assert!(start + len <= data_len)`, runtime order-sum conservation (`checked_sub` and `assert_eq!(suf, 0)`), and safe scalar fallbacks.
- **Pinned corpus:** `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes). Every driver asserts 431/431 block CRCs, 12/12 stream combined CRCs, and exact `Fold` where applicable.

## W1: Priority-N Fragmentation Dissection (`#3103`, 3,992,660 Pieces)

Full raw results: [results/w1_w2.txt](results/w1_w2.txt) (`N = 11` interleaved rounds after 1 warmup, 209.70 MB full-corpus streaming > 45 MiB L3, 2-vCPU Intel Xeon @ 2.30 GHz). Exact census: `2,162,394` early + `1,830,266` late = `3,992,660` pieces (mean 52.5 B), `191,735,268` shipped lookups vs `28,004` whole-block lookups; `M1a`/`M1b` perform **0** table lookups, `28,849,098` `pclmulqdq`s (`M1a`), and `862` Barrett reductions (`2` per block).

### Full-Corpus Streaming (209.70 MB, 431 Blocks)

| Arm | `Natural` med ms | `Stable` med ms | `Row` med ms (IQR) | `Row` GB/s | `Row` vs `A1` | `Row` vs `A2` |
|---|---:|---:|---:|---:|---:|---:|
| `A0_whole_crc` (contiguous floor) | 25.23 | 24.95 | 25.22 (0.34) | 8.32 | 10.37x | 10.05x |
| `A1_shipped_crc` (`src/crc.rs`, 191.7M lookups) | 174.34 | 175.76 | 261.53 (6.64) | 0.80 | 1.00x | 0.97x |
| `A2_short16_barrett_crc` (16B CLMUL + per-piece Barrett) | 147.19 | 148.72 | 253.34 (3.29) | 0.83 | 1.03x | 1.00x |
| `A3_gather_clmul_crc` (gather `memcpy` + whole `crc32`) | 62.69 | 61.35 | 128.74 (7.07) | 1.63 | 2.03x | 1.97x |
| `M1a_direct_chunk_log` (95b local-group, logical) | 81.12 | 80.94 | 141.48 (5.38) | 1.48 | 1.85x | 1.79x |
| **`M1b_direct_chunk_phys`** (physical, 0 scatter, suffix charged) | 71.54 | 73.47 | **72.11 (1.15)** | **2.91** | **3.63x** | **3.51x** |
| **`M1b_coal_phys`** (physical + co-shifted run coalescing) | **37.02** | 76.87 | 78.03 (0.93) | 2.69 | 3.35x | 3.25x |
| `Fold_whole` (contiguous floor) | 19.56 | 19.57 | 19.64 (0.64) | 10.68 | — | — |
| `Fold_log_only` (`#3102` `Fold::feed`) | 108.38 | 111.12 | 172.56 (5.46) | 1.22 | — | — |
| `Fold_phys_only` (physical 8-lane phase-shifted) | 110.14 | 111.67 | 106.24 (2.51) | 1.97 | — | — |
| `Joint_A1_Fold_log` (`A1` + `Fold::feed`) | 262.29 | 265.21 | 355.84 (9.96) | 0.59 | — | — |
| **`Joint_A3_gather_CRC_Fold`** (gather + whole CRC + whole Fold) | **66.51** | **66.11** | **135.98 (2.96)** | **1.54** | — | — |
| `Joint_M1a_Fold_log` (`M1a` + `Fold::feed`) | 186.01 | 188.81 | 263.22 (6.49) | 0.80 | — | — |
| `Joint_M1b_phys_CRC_Fold` (single physical pass, CRC + Fold) | 149.94 | 153.96 | 149.74 (3.01) | 1.40 | — | — |

Key lessons from W1:
1. **Accelerating individual short-piece calls (`A2`) fails on scattered memory:** `A2` achieves only `1.032x` over `A1` on `Row` (`253.34` vs `261.53 ms`), and `1.184x` on `Natural`. Per-piece Barrett latency + logical-order cache-line scatter across 900 KiB blocks dominate.
2. **Physical-order collective verification (`M1b`) eliminates both table lookups and payload scatter:** on `Row`, `M1b` cuts `A1` by **3.63x** (`72.11 ms`) and beats `A3_gather` by **1.79x**, even while paying the full `suffix_scratch` acquisition scan (`16.0 MB` writes + `16.0 MB` reads across 3.99M pieces, `31.9 MB` `spans` + `8.0 MB` `order` = `71.9 MB` metadata + `209.7 MB` sequential payload vs `A3_gather`'s `209.7 MB` scattered read + `209.7 MB` write + `209.7 MB` CRC read = `629.1 MB` payload traffic).
3. **Hot-L2 per-block screen** (top-5 most fragmented blocks, 4.50 MB, 109,383 pieces, `Row`, 40x): `A0 = 13.75 ms` (13.09 GB/s), `A1 = 171.62 ms`, `A2 = 150.14 ms`, `A3 = 61.61 ms`, `M1a = 69.30 ms`, **`M1b = 60.37 ms`** (2.98 GB/s, **2.84x vs A1**).
4. **Why `Joint_A3_gather` beats `Joint_M1b` on `Row` (135.98 vs 149.74 ms):** `Fold_phys_only` alone takes `106.24 ms` across 3.99M tiny pieces because each piece must compute an 8-lane byte-residue sum and rotate 8 lanes by `log_start & 7`. Gathering once pays the scatter cost once and reduces both whole-block CRC (`25.2 ms`) and whole-block `Fold` (`19.6 ms`) to sequential bulk loops. This matches `#3178`'s physical i9 reversal directly.

## W2: Dual-Order Sparse Relocation-Delta Verification (`#3102`, 12,068 Pieces)

Full raw results: [results/w1_w2.txt](results/w1_w2.txt) (`431` blocks, `233` changed with `12,068` pieces, `198` trivial = `12,266` total, `11,319` moved pieces, `588,768 B` summaries, `N = 11` interleaved rounds).

| Arm | Median ms | IQR ms | Effective GB/s | Speedup vs `A1` both |
|---|---:|---:|---:|---:|
| `W2_A1_shipped_CRC_Fold_both_orders` (419.4 MB logical) | 59.54 | 0.62 | 7.04 | 1.00x |
| `W2_A3_gather_CRC_Fold_both_orders` | 92.00 | 5.18 | 4.56 | 0.65x |
| `W2_M1b_phys_joint_both_orders` | 72.91 | 0.53 | 5.75 | 0.82x |
| `W2_M3a_pass1_summaries_and_order0` (209.7 MB + 588.8 KiB summaries) | 40.61 | 0.92 | 5.16 | 1.47x |
| **`W2_M3a_pass2_order1_sparse_delta_ONLY`** (zero payload reads!) | **0.953** | **0.017** | **220.07** | **62.48x** |
| **`W2_M3a_total_both_orders`** | **40.99** | **0.72** | **10.23** | **1.45x** |

Notice that at coarse cuts (~52 pieces/changed block), `W2_A3_gather` loses badly (`92.00` vs `59.54 ms`, mirroring `#3178`'s `J = 50.90 ms` vs `W = 31.90 ms`), while `M3a` verifies both Order 0 and Order 1 in **40.99 ms** (10.23 GB/s effective), cutting Order 1 verification to **0.953 ms** (**96.8%** reduction vs 29.77 ms single-order shipped scan) with exact CRC-32/BZIP2 and exact phase-rotated 8-byte `Fold`.

## M2: Header-Only Selector & Boundary Co-Design (`#3103` Q.III & `#3178` Open Question)

Full raw results: [results/m2_selector_codesign.txt](results/m2_selector_codesign.txt) (all 15 policies exact CRC + `Fold` on 431/431 blocks, `Storage::Row`, `N = 5` interleaved rounds).

| Policy | Early % | Total Pieces | Avg B | `< 128 B` Pieces | Shipped Lookups | `A1` ms | `M1b` ms | `FoldLog` ms | `FoldPhys` ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `P0_PriorityN_50pct_min32` | 59.68% | 3,992,660 | 52.5 | 3,810,930 | 191,735,268 | 263.59 | 70.16 | 170.05 | 105.83 |
| `P1_ContiguousWin_50pct_min32` | **0.00%** | 759 | 276,284.8 | 359 | 49,636 | 23.81 | 24.73 | 18.79 | 23.35 |
| `P2a_SwitchDP_pen1M_50pct_min32` | 42.36% | 3,521,347 | 59.6 | 3,282,411 | 162,483,812 | 210.71 | 62.34 | 143.36 | 91.17 |
| `P2b_SwitchDP_pen8M_50pct_min32` | 10.44% | 1,141,458 | 183.7 | 659,211 | 72,647,716 | 79.21 | 37.58 | 47.11 | 45.70 |
| `P3_DominantTables_50pct_min32` | 47.17% | 3,204,066 | 65.4 | 3,022,141 | 150,813,668 | 208.30 | 62.12 | 147.21 | 89.82 |
| `P3a_ClusteredR8_50pct_min32` | 30.18% | 2,757,265 | 76.1 | 2,375,618 | 143,336,356 | 170.57 | 56.05 | 113.58 | 78.26 |
| `P3b_ClusteredR32_50pct_min32` | 1.74% | 153,541 | 1,365.8 | 108,222 | 9,409,764 | 34.77 | 28.35 | 24.52 | 28.51 |
| `P4_InverseLowRun_50pct_min32` | 0.70% | 79,223 | 2,647.0 | 39,602 | 5,262,628 | 30.11 | 27.45 | 21.57 | 27.03 |
| `P0_PriorityN_50pct_min64` | 23.91% | 1,047,925 | 200.1 | 669,496 | 84,313,316 | 98.97 | 38.47 | 53.53 | 52.11 |
| `P0_PriorityN_50pct_min128` | **4.94%** | 126,543 | 1,657.1 | 7,103 | 11,087,332 | 35.43 | 27.72 | 22.83 | 27.86 |
| `P0_PriorityN_50pct_min128_snap64` | 4.31% | 128,093 | 1,637.1 | 7,408 | 9,862,308 | 34.66 | 27.33 | 22.84 | 27.34 |
| `P0_PriorityN_50pct_min256` | **0.31%** | 4,546 | 46,128.5 | 270 | 400,292 | 25.31 | 25.76 | 19.46 | 24.70 |
| `P0_PriorityN_25pct_min32` | 5.29% | 534,875 | 392.1 | 375,205 | 31,855,396 | 52.27 | 31.44 | 33.53 | 34.56 |
| `P0_PriorityN_65pct_min32` | 81.00% | 3,309,640 | 63.4 | 2,990,834 | 176,872,164 | 259.06 | 64.50 | 170.52 | 98.36 |
| `P0_PriorityN_75pct_min32` | 91.68% | 1,825,679 | 114.9 | 1,302,750 | 112,729,828 | 179.94 | 48.23 | 103.24 | 67.47 |

**Why this is a structural BWT obstruction:** An early span of length `>= L` requires `L` consecutive `psi` steps to stay inside the bought BWT row set `S`. Because `psi` mixes rapidly across the 256-letter alphabet, contiguous selector intervals (`P1_ContiguousWin`) stay inside `S` for `>= 32` steps almost never (**0.00%** early mass). `P0_PriorityN` maximizes edge-buy density (`p = 185.06M / 209.71M = 0.8825` at 50% selectors), yet the remaining 11.75% missing edges cut the text into an almost geometric run-length distribution (mean `8.51 B` untrimmed; trimmed `>= 32 B` early mean `57.9 B`). Every clustering/smoothing/gating variant destroys early coverage long before piece count reaches `#3178`'s admissible ~193 pieces/large block regime (~83,000 pieces total at 431 blocks, or ~45,000 pieces at 233 large blocks).

## W3: Persistent III Weighted Relocation (24,643,809 Pieces, Mean 8.51 B)

Full raw results: [results/w3_weighted.txt](results/w3_weighted.txt) (`N = 7` interleaved rounds after 1 warmup). [bench_w3.rs](bench_w3.rs) independently reconstructs `weighted.hpp`/`weighted.cpp` (`4adb502cb6d6cc07d4b7cf35431b9bbb1fb19459`) from `corpora/wikidata.bz2` and matches every single one of `weighted.txt`'s verified aggregates to the exact integer (`n = 209,706,557`, `decoded = 209,700,196`, `pieces = 24,643,809`, `max_blk_pcs = 186,672`, `accept = 12,029`, `edited = 11,985`, `atfront = 344`, `one = 463`, `zero = 10,752`, `lf_probes = 84,203`, `slack = 4,391`, `needs = 813`, `shipped_lookups = 204,743,012`, `431/431` block CRCs, `12/12` combined stream CRCs).

| Arm | Median ms | IQR ms | Eff. GB/s | vs `A0` | vs `A1` | vs `A2` | vs `Shifter` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `A0_whole_crc` (contiguous floor, 28,004 lookups) | 26.10 | 1.90 | 8.035 | 1.00x | 32.19x | 32.24x | 82.90x |
| `C_shifter_full_crc_plus_combine` (`weighted.hpp` 32x32 GF(2)) | 2,163.61 | 60.67 | 0.097 | 82.90x | 0.39x | 0.39x | 1.00x |
| `C_shifter_combine_only` (combine alone, precomputed CRCs) | 1,675.96 | 74.09 | 0.125 | 64.22x | 0.50x | 0.50x | 1.29x |
| `A1_shipped_expanded_log` (`src/crc.rs`, 204.7M lookups) | 840.07 | 13.63 | 0.250 | 32.19x | 1.00x | 1.00x | 2.58x |
| `A2_short16_barrett_expanded_log` (16B CLMUL + Barrett) | 841.51 | 24.19 | 0.249 | 32.24x | 1.00x | 1.00x | 2.57x |
| `A3_gather_clmul_expanded` (gather + whole `crc32`) | 607.55 | 19.93 | 0.345 | 23.28x | 1.38x | 1.39x | 3.56x |
| `M1a_direct_chunk_expanded_log` (95b local-group, logical) | 426.38 | 23.01 | 0.492 | 16.34x | 1.97x | 1.97x | 5.07x |
| **`M1b_direct_chunk_expanded_phys`** (physical, suffix charged) | **331.22** | **10.66** | **0.633** | **12.69x** | **2.54x** | **2.54x** | **6.53x** |
| `M3b_raw_weighted_atoms_log` (zero RLE1 expand, pre-ordered) | 355.48 | 19.66 | 0.590 | 13.62x | 2.36x | 2.37x | 6.09x |
| `M3b_raw_weighted_charged_build_log` (atom-reorder + verify) | 768.04 | 57.24 | 0.273 | 29.43x | 1.09x | 1.10x | 2.82x |
| **`M3b_raw_weighted_phys`** (zero RLE1 expand, physical, suffix charged) | **370.31** | **36.80** | **0.566** | **14.19x** | **2.27x** | **2.27x** | **5.84x** |

Key lessons from W3:
1. **Zero-expansion exactness works cleanly across all 12,029 count vertices (including all 344 count-at-front pieces):** `M3b_raw_weighted_phys` verifies exact expanded CRC-32/BZIP2 directly from descending-root raw pieces + sparse `WeightedAtom::run(label, count)` entries (`24,663,493` total atoms, only `+19,684` over `24,643,809` pieces) in **370.31 ms** (**5.84x** faster than Persistent III's `MatrixShifter`, **2.27x** faster than `A1`/`A2`, **1.64x** faster than gather).
2. **Physical order beats materializing logical atoms by 2.07x (`370.31` vs `768.04 ms`):** copying 24.6M 8-byte atoms into logical order alone costs ~412 ms.
3. **Metadata-traffic floor at 8.51 B/piece:** Even `M1b_phys` (`331.22 ms` = `13.4 ns/piece`) remains `12.69x` slower than whole-block `A0` (`26.10 ms`) because `spans` (197 MB) + `order` (98.6 MB) + `suffix_dist` read/write (197 MB) = **492 MB** of descriptor traffic alone (`2.35x` the entire 209.7 MB output).

## Premise Reassessment After `#3173`, `#3174`, `#3178`, and `#3183`

1. **What `#3178` (physical i9) changed:** On the i9-10900K, splitting worker CRC across 3.99M fine pieces costs `K - E = +39.37 ms` (9 workers), whereas splitting the single reader's `Fold` costs `U - E = +184.36 ms` (4.7x larger). At ~193 pieces/large block (`#3102` coarse cuts), direct split `W = 31.90 ms` matches unsplit `E = 31.75 ms`.
2. **What M2 + W1 + W2 + W3 together establish:**
   - Collective CRC (`M1b` / `M3b`) **does** eliminate the 191.7M/204.7M lookup cliff (`3.63x` on W1 `Row`, `2.54x`/`2.27x` on W3, `5.84x`–`6.53x` over `MatrixShifter`), whereas accelerating individual short-piece calls (`A2`) achieves almost nothing (`1.03x` on W1 `Row`, `1.00x` on W3).
   - However, **header-only selector subsets cannot reach `#3178`'s coarse-cut regime** (M2 obstruction), and at fine cuts a consumer that needs ordered words (`Fold` or contiguous delivery) still prefers gathering into an ordered loan (`A3` / `#3178` `T`/`G`).
   - Meanwhile, at coarse cuts where deferred placement *is* admissible (`#3102` / `#3178` `W`), **`M3a` sparse relocation-delta** makes multi-order re-verification virtually free (**0.953 ms** for 209.7 MB, 62.5x vs full re-scan).
3. **Workstation spend decision:** **No i9 workstation run is justified** at this stage (matching `PROTOCOL.md` §5 and `#3183`'s acquisition discipline). `#3182` showed Priority-N strip acquisition runs `3.28x` slower than stock `Cells::invert`, and M2 proves header-only selector policies cannot produce coarse cuts cheaply. The audited `simd_crc` kernels (`M1a`, `M1b`, `M3a`, `M3b`) stand ready as a verified, B5-hardened capability whenever an economical coarse-cut or multi-order deferred-placement consumer exists.

## Reproduction

From repository root with pinned `corpora/wikidata.bz2`, toolchain, and locked dependencies:

```sh
bash research/composition-probes/direct-chunk-collective-crc/verify.sh
```
