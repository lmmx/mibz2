# Zero-Hash Side-1 Covering Acquisition and 32-Byte Guarded-Pool Evaluation

**Investigation:** `decoder-composition--side1-covering-guarded-pool`  
**Mechanisms:** `endpoint-side1-covering-pool`, `flat-cover-guarded32-eval`  
**Preserved origin snapshot:** `origin/research/side1-covering-guarded-pool` @ `31a2a9865228` (protocol freeze `acd41572e`, recovered and completed on current `origin/master` `a61c0637` / Amendment 1 frozen at `21b26e411`)  
**Safety & isolation:** `#![forbid(unsafe_code)]` across all probe modules (`track1_island_origin.rs`, `flat_arena.rs`, `side1_induce.rs`, `lanes_g32.rs`, `side1_control.rs`, `driver_track2.rs`, `driver_rescue.rs`); zero modifications to repository `src/`, `Cargo.toml`, public APIs, or production defaults. All Track II overlays compile into `target/side1-track2/` (`rustc 1.100.0`, `-Copt-level=3 -Ccodegen-units=1 -Ctarget-cpu=native`).  
**Host:** 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, PCLMULQDQ). VM-only constructive cost ledger; no physical i9 claim and no workstation queue entry created here.

---

## Executive Verdict

1. **Frozen M1 (Zero-Hash Side-1 Completeness & Compaction) — Track I PASS (`0` missed), Track II Frozen FAIL on `Side1-Cover*` -> Amendment 1 `R1` PASS:**
   - **Exact completeness theorem verified across all 431 Wikidata blocks (Track I):** Zero-hash Side-1 U-order equality achieves **`0` missed duplicates** vs a `HashMap` oracle, and two-neighbor Side-1 monotone-stack covering achieves **`0` missed covered prefixes** vs an exact Prefix-Trie oracle at all four tested configurations (`H ∈ {8, 16}`, `min_len ∈ {1, 8}`), shrinking the excursion pool by **`-36.53%`** at `H=8` (`13,756,884 -> 8,732,015 B`) and **`-41.64%`** at `H=16` (`6,944,766 -> 4,053,306 B`) while staying 100% byte-exact on `200/200` adversarial non-BWT columns.
   - **Frozen Track II bug diagnosed and fixed (`R1` PASS):** Frozen `Side1-Cover-Lanes` (`3,613` max codes) and `Side1-Cover-G32` (`5,997` max codes) failed M1's `<= 1.00× ExprStore` (`1,712`) code-count gate because prefix-covered short words were dropped from the monotone stack, causing subsequent equal words to receive duplicate `eq_class` IDs. Pairing `last_of_len[len]` with the monotone stack (`Side1-CoverFix-Lanes`, `Side1-CoverFix-G32-Tour`) restored exact **`1,711` max codes (`0.999× Stock`, `mean = 1,058.5`)** alongside **`34,491 B` (`-89.0%` vs `Flat`, `0.492× Stock`)** max node pool and **`36,592 B`** max band pool.

2. **Frozen M2 (Track I — Island Programme Constructive Origin) — PASS, WITH PR #3183 TOTAL-COST CONSERVATION:**
   - `Open-Side1-Cover` (`H=8, min=8`) builds a byte-exact `island-loans-i9` (`#3053`) `Tape + Cursor` programme in **`2,133.6 ms` vs `17,418.4 ms` CPU (`0.1206×` `[0.1153, 0.1552]`, `8.29×` faster than `Dense-HashMap`)**, shrinks the excursion pool by **`-36.53%`** (`total_prog_B = 70.26 MB` vs `75.29 MB`), and preserves `Cursor::direct` evaluation (`44.07` vs `44.15 ms`, **`0.9998×`**), clearing every M2 gate.
   - **Total-cost reality check (confirming PR #3183):** Even `8.29×` faster than `Dense-HashMap`, materializing a separate `70.26 MB` (`281 MB` ×4) intermediate tape + `209.7 MB` `Cursor::classify` still costs `~8,534 ms` CPU for ×4 — **`3.57×` slower than shipped `OpenCells` decoding the entire ×4 stream (`2,380.9 ms` CPU)**. Economical transfer therefore requires emitting and consuming the 32-byte guarded pool **directly during `Open::induce` without an intermediate tape**.

3. **Frozen M3 (Track II Paid End-to-End Decoder) — FAIL on frozen `Side1-Cover*`, REVEALING `G32-Tour`'s `-90 ms` WALK WIN -> Amendment 1 `R2`/`R3`:**
   - Frozen `Side1-Cover-Lanes` (`1.0127× Stock` `seq` CPU, `0/7`) and `Side1-Cover-G32-Lanes` (`1.0670×`, `0/7`) failed M3. Yet frozen `Side1-Cover-G32-Tour` slashed `Open Walk` to `644.0 ms` (`-12.2%` vs `Flat-Tour`'s `733.8 ms`, `-14.4%` vs `Stock`'s `752.3 ms`) despite `+175.6 ms` Mode-4 band-level induction overhead and `5,997` codes.
   - **Amendment 1 Rescue (`Flat-G32-Tour` — PAID END-TO-END WINNER OVER BOTH `Stock` AND `Flat-Tour`, STRICTLY PARTIAL ON `R2` `Stock` THRESHOLD):**
     - Emitting surviving multi-byte bands directly into a 32-byte guarded pool (`4 B/code` `g32_desc`, zero `inline16`, zero `lens`, zero Side-1 pass, dropping dead `FlatElim` intermediates so `max_pool_B` shrinks **`313.4 -> 77.9 KiB`, `-75.2%`**) adds only **`+20.2 ms`** to `Open Induce` (`389.6 -> 409.9 ms`) while capturing **`92.4%` (`-71.4 ms` / `-9.9%` vs `Flat-Tour`; `-114.4 ms` / `-15.0%` vs `Stock`)** of the entire guarded-pool `Tour` walk speedup (`719.5 -> 648.1 ms`).
     - Across 7 paired shuffled rounds on full Wikidata ×4 (`838,800,784 B`):
       - **`Flat-G32-Tour` vs `Flat-Tour` (prior best-on-record arm):** **`0.9657×` `[0.9090, 1.0154]` (`6/7` wins)** `seq` CPU and **`0.9792×` `[0.9398, 1.0289]` (`6/7` wins)** `bz_w2` CPU — **CLEARS EVERY `Flat-Tour` CPU GATE** (`<= 0.985× seq`, `<= 0.990× bz_w2`, `>= 6/7`)!
       - **`Flat-G32-Tour` vs `Stock`:** **`0.9301×` `[0.9105, 0.9377]` (`7/7` wins, `-7.0%` CPU; `0.8747×` wall `7/7`)** on `seq` and **`0.9370×` `[0.9173, 0.9651]` (`7/7` wins, `-6.3%` CPU)** on `bz_w2` — real disjoint paid speedup, strictly short of R2's aggressive `<= 0.90×` / `<= 0.92×` thresholds due to the fixed ~47% non-`Open(Induce+Walk)` Amdahl floor (Scan/MTF + Pass 1 + Wire + Segmented + RLE1 + CRC).
       - **`Side1-Eq-G32-Tour`** delivers **`0.9477×` `seq` (`7/7`)** and **`0.9442×` `bz_w2` (`7/7`, `0.9835× Flat-Tour`, `bz_w2` wall `0.9482×`)** while keeping `bz_w2` RSS at **`1.0354× Stock` / `1.0031× Flat-Tour`** (vs `Flat-G32-Tour`'s `1.0622× Stock` / `1.0203× Flat-Tour`).
   - **Obligation Conservation Law for Zero-Hash Side-1 Compaction (`R3` SCOPED NEGATIVE for `lanes::walk`):**
     - Once `Flat-G32` eliminates dead intermediates (`77.9 KiB` max pool) and uses `4 B/code` + unconditional 32-byte AVX2 copies, further zero-hash Side-1 deduplication (`Side1-Eq-G32`, `3,891 -> 1,711` codes) pays **`+42.8 ms`** `induce_ms` to save only **`-3.4 ms`** `walk_ms` (**`12.6:1` cost-to-benefit**), and prefix covering (`Side1-CoverFix-G32`, `77.9 -> 36.6 KiB` pool) pays another **`+54.8 ms`** to save **`-2.5 ms`** (**`21.9:1` cost-to-benefit**).
     - On stock `lanes::walk` (`R3`), `Flat-G32-Lanes` (`0.9862× seq`, `0.9800× bz_w2`) trims `-19.4 ms` off `Flat-Lanes`'s walk penalty (`797.3 -> 777.9 ms`), but remains `+15.4 ms` (`1.020×`) slower than `Stock`'s `762.5 ms` walk, and `Side1-CoverFix-Lanes` regresses to `1.0236×` (`0/7`). `Tour`'s phase separation (96 coarse ordered fragments/block, matching PR #3178's free-to-reader coarse-cut regime) is what turns `G32` from a `+15 ms` L1d-contended indirection penalty on `lanes::walk` into a `-114 ms` (`-15.0%`) walk win.

---

## Exactness & Safety Gate (100% PASS Before Any Timing)

- **Pinned corpus:** `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed, 12 streams, 431 blocks, 209,700,196 B decoded; ×4 = 1,724 blocks, 838,800,784 B decoded, exact fold `2207528678264994632`).
- **Track I independent re-verification:** `adversarial_non_bwt_200=PASS`; all 4 oracle configurations exact (`missed_eq = 0`, `missed_cover = 0`); all 7 programme builders match `mibz2::decode` byte-for-byte, every block CRC, combined stream CRC, and exact ×1 fold `9775254206421024466`.
- **Track II frozen verify (`track2_verify.tsv`):** `adversarial_corrupted_40=PASS open_hits=219`; 7/7 arms × 2 routes (`seq`, `bz_w2`) exact byte-for-byte on ×4 (`838,800,784 B`, fold `2207528678264994632`, `932` Open admissions, `0` overflows).
- **Amendment 1 rescue verify (`rescue_verify.tsv`):**
  - `adversarial_corrupted_40=PASS open_hits=219` (bit-flips and truncations match `Stock` Ok/Err exactly across all 9 arms)
  - `forced_flat_overflow_fallback=PASS arms=8` (`set_flat_cap(4096)` triggers `overflows > 0` and falls back cleanly to stock `ExprStore` with exact bytes on all 8 non-Stock arms)
  - `synthetic_edge_suite=PASS cases=37 open_hits=32` (exact lengths `1, 2, 15, 16, 17, 31, 32, 33, 64, 256, 8192` pattern & monochromatic; RLE1 `aaaa+0/1/2/255`, `aaaaa`, `aaaabbbb`, mixed counts; periodic `ab` 100k & 300k; Fibonacci 260k; structured Open JSON 350k; all-256-byte 200k; multi-stream; empty; truncated & bad-CRC error streams)
  - 9/9 arms × 2 routes (`seq`, `bz_w2`) exact byte-for-byte on ×4 Wikidata (`18/18` decodes, `932` Open admissions, `0` overflows).

---

## Measured Results

### 1. Track I — Zero-Hash Side-1 Completeness & Island Programme Origin (431 Wikidata Blocks, ×1, 7 Paired Rounds)

#### Part A: Oracle Completeness Census (`0` Missed Duplicates & `0` Missed Covered Prefixes)

| `H` | `min_len` | Blocks | `missed_eq` | `missed_cover` | `flat_arena_B` | `eq_pool_B` (`HashMap`) | `cover_pool_B` (Side-1) | `oracle_cover_B` (Trie) | `cover/eq` | Unique words |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 1 | 431 | **0** | **0** | 70,433,367 | 13,972,813 | **8,846,067** | 8,846,067 | **0.6331** | 186,388 |
| 8 | 8 | 431 | **0** | **0** | 70,433,367 | 13,756,884 | **8,732,015** | 8,732,015 | **0.6347** | 122,643 |
| 16 | 1 | 431 | **0** | **0** | 32,908,223 | 7,125,753 | **4,145,962** | 4,145,962 | **0.5818** | 135,213 |
| 16 | 8 | 431 | **0** | **0** | 32,908,223 | 6,944,766 | **4,053,306** | 4,053,306 | **0.5836** | 82,200 |

#### Part B & C: Programme Footprint and 7-Round Paired Acquisition / Evaluation CPU (×1, 209.7 MB)

| Arm | `H` | Pool B (Literal + Exc) | Ops B (`ops`) | Stops B | Total Prog B | Build CPU med ms (vs Dense) | Eval CPU med ms (vs Dense) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `Dense-HashMap` (`#3053` ref) | 8 | 39,103,923 (25.33M + 13.76M) | 36,091,424 | 96,232 | 75,291,579 | 17,418.40 (1.0000) | 44.15 (1.0000) |
| `Open-Side1-Eq` | 8 | 39,103,923 (25.33M + 13.76M) | 36,084,120 | 96,232 | 75,284,275 | 2,122.25 (`0.1236` `[0.1203,0.1340]`) | 44.01 (`0.9460`) |
| **`Open-Side1-Cover`** | 8 | **34,079,054** (25.33M + **8.73M**) | 36,084,120 | 96,232 | **70,259,406** | **2,133.59 (`0.1206` `[0.1153,0.1552]`)** | **44.07 (`0.9998`)** |
| `Open-Side1-InlineFirst` | 8 | 39,103,923 (39.09M + 0) | 35,355,396 | 96,232 | 74,555,551 | 2,150.96 (`0.1235` `[0.1133,0.1559]`) | 44.16 (`0.9510`) |
| `Open-Side1-Eq` | 16 | 41,211,132 (34.25M + 6.94M) | 37,696,324 | 96,232 | 79,003,688 | 2,233.89 (`0.1310`) | 46.98 (`0.9976`) |
| `Open-Side1-Cover` | 16 | 38,319,672 (34.25M + **4.05M**) | 37,696,324 | 96,232 | 76,112,228 | 2,197.38 (`0.1279`) | 45.84 (`1.0008`) |
| `Open-Side1-InlineFirst` | 16 | 41,211,132 (41.20M + 0) | 37,230,928 | 96,232 | 78,538,292 | 2,182.39 (`0.1300`) | 44.06 (`0.9572`) |

---

### 2. Track II — Frozen Protocol (7 Arms, Wikidata ×4 = 838.8 MB, 7 Paired Rounds + Stage Diag)

| Arm | Quiet `diag` CPU / Induce / Walk ms | Max / Mean codes | Max / Mean pool B | `seq` CPU med ms (vs Stock, wins) | `bz_w2` CPU med ms (vs Stock, wins) | `seq` / `bz_w2` RSS (vs Stock) |
|---|---:|---:|---:|---:|---:|---:|
| `Stock` | 2,425.9 / 510.3 / 752.3 | 1,712 / 1,058.7 | 70,159 / 43,457 | 2,390.0 (1.0000) | 2,590.0 (1.0000) | 64.3 / 98.9 MiB (1.000 / 1.000) |
| `Flat-Lanes` | 2,316.1 / 379.1 / 782.5 | 3,891 / 1,839.1 | 313,398 / 141,493 | 2,291.1 (`0.9663`, 7/7) | 2,490.0 (`0.9574`, 7/7) | 64.6 / 99.5 MiB (1.005 / 0.998) |
| `Side1-Eq-Lanes` | 2,368.0 / 443.0 / 774.5 | **1,711** / 1,058.5 | 60,853 / 30,583 | 2,350.6 (`0.9848`, 7/7) | 2,600.0 (`0.9845`, 5/7) | 65.1 / 100.1 MiB (1.012 / 1.009) |
| `Side1-Cover-Lanes` (frozen) | 2,469.9 / 492.7 / 800.7 | 3,613† / 1,671.6 | **34,491** / 17,794 | 2,415.7 (`1.0127`, 0/7) | 2,600.0 (`1.0078`, 3/7) | 65.1 / 99.8 MiB (1.012 / 1.010) |
| `Side1-Cover-G32-Lanes` (frozen) | 2,507.6 / 563.2 / 778.5 | 5,997† / 3,044.2 | 35,771 / 19,293 | 2,537.0 (`1.0670`, 0/7) | 2,770.0 (`1.0568`, 2/7) | 65.1 / 100.4 MiB (1.012 / 1.013) |
| `Flat-Tour` | 2,282.9 / 388.9 / 733.8 | 3,891 / 1,839.1 | 313,398 / 141,493 | 2,179.8 (`0.9201`, 6/7) | 2,420.0 (`0.9255`, 6/7) | 66.2 / 102.3 MiB (1.030 / 1.025) |
| `Side1-Cover-G32-Tour` (frozen) | 2,373.2 / 564.5 / **644.0** | 5,997† / 3,044.2 | 35,771 / 19,293 | 2,344.0 (`0.9882`, 6/7) | 2,540.0 (`0.9767`, 6/7) | 66.9 / 103.0 MiB (1.041 / 1.044) |

*† Stack-drop duplicate `eq_class` bug diagnosed in §5.1 and fixed in Amendment 1.*

---

### 3. Amendment 1 Rescue — Factorial Separation of Guarded-32, Side-1 Equality, and Fixed Covering (9 Arms, Wikidata ×4 = 838.8 MB)

#### A. Quiet Per-Stage Dissection (`rescue_diag.tsv`, quietest round per arm, ms)

| Arm | CPU ms | Induce ms | Wire ms | **Walk ms** (vs FT / Stock) | Max / Mean codes | Max / Mean pool B |
|---|---:|---:|---:|---:|---:|---:|
| `Stock` | 2,387.9 | 512.8 | 89.9 | 762.5 (1.060 / 1.000) | 1,712 / 1,058.7 | 70,159 / 43,457 |
| `Flat-Lanes` | 2,293.0 | 396.1 | 91.9 | 797.3 (1.108 / 1.046) | 3,891 / 1,839.1 | 313,398 / 141,493 |
| `Flat-G32-Lanes` | 2,286.1 | 401.3 | 90.0 | 777.9 (1.081 / 1.020) | 3,891 / 1,839.1 | 77,873 / 50,100 |
| `Side1-Eq-G32-Lanes` | 2,342.2 | 451.9 | 90.6 | 776.5 (1.079 / 1.018) | **1,711** / 1,058.5 | 62,757 / 32,437 |
| `Side1-CoverFix-Lanes` | 2,434.2* | 536.4* | 93.2* | 806.0* | **1,711** / 1,058.5 | **34,491** / 17,794 |
| `Flat-Tour` | 2,232.8 | **389.6** | 91.6 | 719.5 (1.000 / 0.944) | 3,891 / 1,839.1 | 313,398 / 141,493 |
| **`Flat-G32-Tour`** | **2,175.8** | **409.9** (+20.2) | 92.1 | **648.1** (**0.901** / **0.850**) | 3,891 / 1,839.1 | **77,873** / 50,100 |
| **`Side1-Eq-G32-Tour`** | **2,200.4** | 447.4 (+57.8) | 90.5 | **640.3** (**0.890** / **0.840**) | **1,711** / 1,058.5 | **62,757** / 32,437 |
| `Side1-CoverFix-G32-Tour` | 2,271.7 | 507.5 (+117.9) | 91.8 | **642.2** (**0.893** / **0.842**) | **1,711** / 1,058.5 | **36,592** / 19,828 |

*\* Round 2 for `Side1-CoverFix-Lanes` (round 3 had brief host slowdown).*

#### B. 7-Round Shuffled Paired Benchmarks (`rescue_seq.tsv` and `rescue_bz_w2.tsv`, Wikidata ×4 = 838,800,784 B)

| Arm | `seq` CPU ms | `seq` vs Stock `[min, max]` (wins) | **`seq` vs Flat-Tour `[min, max]` (wins)** | `seq` Wall ms (vs Stk) | `bz_w2` CPU ms | `bz_w2` vs Stock `[min, max]` (wins) | **`bz_w2` vs Flat-Tour `[min, max]` (wins)** | `seq` / `bz_w2` RSS (vs Stk) |
|---|---:|---|---|---:|---:|---|---|---|
| `Stock` | 2,380.9 | 1.0000 | 1.0485 (1/7) | 2,485.0 (1.000) | 2,520.0 | 1.0000 | 1.0496 (0/7) | 64.3 / 98.3 MiB (1.000 / 1.000) |
| `Flat-Lanes` | 2,335.8 | 0.9854 `[0.966,1.028]` (5/7) | 1.0334 (1/7) | 2,370.4 (0.977) | 2,480.0 | 0.9803 `[0.972,1.031]` (6/7) | 1.0252 (1/7) | 64.7 / 99.7 MiB (1.006 / 1.016) |
| `Flat-G32-Lanes` | 2,345.9 | 0.9862 `[0.951,1.020]` (4/7) | 1.0345 (1/7) | 2,368.5 (0.953) | 2,480.0 | 0.9800 `[0.965,1.004]` (6/7) | 1.0289 (1/7) | 64.8 / 99.5 MiB (1.008 / 1.019) |
| `Side1-Eq-G32-Lanes` | 2,384.4 | 0.9998 `[0.971,1.031]` (4/7) | 1.0459 (1/7) | 2,411.8 (1.003) | 2,510.0 | 0.9882 `[0.980,1.012]` (5/7) | 1.0372 (1/7) | 65.0 / 99.1 MiB (1.011 / 1.014) |
| `Side1-CoverFix-Lanes` | 2,437.0 | 1.0236 `[1.015,1.038]` (0/7) | 1.0714 (0/7) | 2,460.9 (0.991) | 2,620.0 | 1.0315 `[1.016,1.060]` (0/7) | 1.0826 (0/7) | 63.4 / 99.8 MiB (0.987 / 1.014) |
| `Flat-Tour` | 2,275.9 | 0.9537 `[0.924,1.002]` (6/7) | 1.0000 | 2,293.4 (0.927) | 2,410.0 | 0.9528 `[0.938,0.992]` (7/7) | 1.0000 | 66.3 / 102.2 MiB (1.031 / 1.037) |
| **`Flat-G32-Tour`** | **2,176.5** | **0.9301 `[0.911,0.938]` (7/7)** | **0.9657 `[0.909,1.015]` (6/7)** | **2,208.6 (0.875, 7/7)** | **2,350.0** | **0.9370 `[0.917,0.965]` (7/7)** | **0.9792 `[0.940,1.029]` (6/7)** | 66.7 / 104.6 MiB (1.037 / 1.062) |
| **`Side1-Eq-G32-Tour`** | 2,256.3 | **0.9477 `[0.935,0.987]` (7/7)** | 0.9894 `[0.946,1.035]` (4/7) | 2,320.9 (0.960) | 2,380.0 | **0.9442 `[0.923,0.988]` (7/7)** | 0.9835 `[0.952,1.038]` (5/7) | 66.5 / **102.1 MiB** (1.035 / **1.035**) |
| `Side1-CoverFix-G32-Tour` | 2,310.6 | 0.9637 `[0.949,1.548]` (6/7) | 1.0134 (1/7) | 2,394.0 (0.961) | 2,450.0 | 0.9685 `[0.961,1.004]` (6/7) | 1.0083 (1/7) | 66.4 / 103.0 MiB (1.033 / 1.056) |

---

### 4. Unified Acquisition-to-Delivery Cost Ledger (Wikidata ×4 Equivalent, 838,800,784 B, 1T VM CPU)

| Strategy | Scan+MTF | Acquisition / Induce + Wire | Walk / Eval + RLE1 + CRC + Fold | **Total Paid 1T CPU (×4)** | Programme / Dict Working Set |
|---|---:|---:|---:|---:|---|
| `#3053` `Dense-HashMap` + `Cursor::direct` | ~281 ms | ~69,674 ms (`4 × 17,418 ms`) | ~177 ms (`4 × 44.15 ms`, supplied eval floor) | **~70,132 ms** (`29.46× Stock`) | 301.3 MB persistent tape |
| Track I `Open-Side1-Cover` + `Cursor::direct` | ~281 ms | ~8,534 ms (`4 × 2,134 ms`, `8.29×` faster) | ~176 ms (`4 × 44.07 ms`) | **~8,991 ms** (`3.78× Stock`) | 281.0 MB persistent tape (`-36.5%` exc pool) |
| Shipped `Stock` (`OpenCells` + `lanes::walk`) | ~281 ms | ~876 ms (`Pass1 283 + Induce 513 + Wire 90`) | ~1,224 ms (`Walk 763 + Other 461`) | **2,380.9 ms** (`1.000×`) | 70.2 KiB max `spelling` + 27.4 KiB `inline16` |
| `Flat-Tour` (`flat-spelling-tour-factorial` best) | ~285 ms | ~767 ms (`Pass1 286 + Induce 390 + Wire 92`) | ~1,224 ms (`Walk 720 + Other 494`) | **2,275.9 ms** (`0.954×`, 6/7) | 313.4 KiB `flat` + 62.3 KiB `inline16` + 2.1 MiB tour |
| **`Flat-G32-Tour` (Amendment 1 winner)** | ~280 ms | **~779 ms** (`Pass1 277 + Induce 410 + Wire 92`) | **~1,118 ms** (`Walk 648 + Other 470`) | **2,176.5 ms** (**`0.930×`**, **7/7 vs Stk, 6/7 vs FT**) | **77.9 KiB max guarded pool + 15.6 KiB `g32_desc`** + 2.1 MiB tour |
| `Side1-Eq-G32-Tour` (low-RSS G32) | ~277 ms | ~811 ms (`Pass1 273 + Induce 447 + Wire 91`) | ~1,120 ms (`Walk 640 + Other 480`) | **2,256.3 ms** (`0.948×`, 7/7 vs Stk) | **62.8 KiB max guarded pool + 6.8 KiB `g32_desc`** + 2.1 MiB tour |

---

## Reconsideration Against #3178 & #3183 and Next Handoff

1. **Direct synthesis with PR #3183:** Separate island-programme acquisition (`Open-Side1-Cover`) achieves an `8.29×` constructive speedup over `#3053`'s `Dense-HashMap` and proves zero-hash Side-1 covering is 100% oracle-exact, yet still loses `3.78×` on total paid work to shipped `OpenCells`. Moving the **32-byte guarded pool directly into `Open::induce` (`Flat-G32-Tour`)** eliminates the separate tape pass entirely and yields a **real paid end-to-end speedup (`-7.0%` vs `Stock`, `-3.4%` vs `Flat-Tour`)**.
2. **Alignment with PR #3178 (coarse cuts):** `Tour` naturally partitions each Open block into **96 coarse ordered fragments** (well inside #3178's free-to-reader `<= 193`-piece coarse-cut regime) and decouples pointer chasing from sequential `spell_g32` emission, allowing the 32-byte guarded copy (`4 B/code` descriptor + `77.9 KiB` dead-intermediate-free pool) to run `-15.0%` faster than `Stock`'s `lanes::walk`.
3. **Why no physical i9 run is queued yet:** Before proposing a production adoption candidate on the i9 workstation, two concrete engineering steps remain: (a) replace `Tour`'s `2.1 MiB/worker` 96-`Vec<u16>` tape with a bounded flat arena and drop/reuse `scratch_flat_buf` vs `spelling` so multi-worker `bz_w2`/`bz_w8` RSS stays `<= 1.03× Stock`; and (b) evaluate high-worker scaling on parallel scanning (`decode_pooled`) or fused sparse RLE1 so worker CPU reductions are not capped by `BzReader`'s serial scanner thread at `W >= 6`.

## Reproduction

From repository root with `target/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):

```sh
cargo build --release --lib
P=research/composition-probes/side1-covering-guarded-pool
# Track I independent verification (adversarial + oracle census + programme sizes)
rustc --edition=2021 -Copt-level=3 -Ccodegen-units=1 -Ctarget-cpu=native \
  -L dependency=target/release/deps --extern mibz2=target/release/libmibz2.rlib \
  "$P/track1_island_origin.rs" -o target/side1-track2/bin/track1_verify
target/side1-track2/bin/track1_verify target/wikidata.bz2 1 0
# Track II frozen + Amendment 1 rescue build, verify, diag, and 7-round paired benchmarks
python3 "$P/build_track2.py"
python3 "$P/run_track2.py" all
python3 "$P/run_rescue.py" all
python3 "$P/analyze.py"
```
