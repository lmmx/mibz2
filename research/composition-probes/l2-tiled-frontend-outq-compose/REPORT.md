# Investigation Report: `decoder-composition--l2-tiled-frontend-outq-compose`

- **Investigation ID:** `decoder-composition--l2-tiled-frontend-outq-compose`
- **Programme:** `decoder-composition`
- **Mechanisms:** `l2-tiled-huff-mtf-outq-phase-decouple` (M1), `tile-batched-mtf-outq-scatter` (M2)
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (frozen pre-data at `89096afa`; recovered cleanly from custodian snapshot `preserve/20261204T004610Z-7d3f3f-l2-tiled-frontend-outq-compose` at `2ee7fae2`, merged onto `origin/master` `0df55a4b`)
- **Primary corpus:** Canonical pinned `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933` compressed bytes, `209,700,196` decoded bytes, 12 streams, 431 blocks: 233 Open + 198 Non-Open)
- **Callgrind slice:** Canonical `w00.bz2` (`SHA-256 010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24`, 37 real Wikidata blocks, 22 Open + 15 Non-Open, `19,800,013` decoded bytes)
- **Guard corpora:** `ab gen --scale 4` (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`)
- **Host:** 2-vCPU Intel Xeon Haswell VM (`avx2`, `bmi2`); Valgrind Callgrind 3.22.0 (`I1/D1=32K`, `L2=256K` and `L3=2M`)

---

## Executive Verdict (Frozen Rules 0–3)

| Gate | Frozen Criterion | Result | Verdict |
|---|---|---|---|
| **Rule 0 (Exactness & Safety)** | `#![forbid(unsafe_code)]` library, `fmt`/`clippy -D warnings`/`test`, 100% SHA-256 & `edges[..m]`/`counts` parity on all 233 Open blocks of `wikidata.bz2` + 6 guards + 13/13 malformed `ErrorKind` (1T + `par2`) | `VERIFY_PASS checks=374 files=7 arms=25`; 233/233 Open blocks bit-exact `edges[..m]`, `spelling`, `inline16`, `lens`, `counts`; 13/13 malformed `ErrorKind` parity | **PASS** |
| **Rule 1 (Callgrind L1d/L2/L3 Gate on `w00.bz2`)** | `D1mr` reduction `>= 10%` with `L3_2M (DLmr+DLmw)` growth `<= 5%` | Local Huffman `D1mr` drops **`-55%..-64%`** (`159.4k -> 71.7k/57.8k`) and front-end `Huff+MTF+OutQ_P1` `D1mr` drops **`-37.9%`**, but program-wide `D1mr` drops only **`-1.44%..-1.76%`** because Huffman is only `4.1%` of total `D1mr` (`Chase` + `Spell` + `Memset` + `Induced` = `83.0%`). `M1_t32/t64` keep `L3_2M` growth `<= 3.53%`; `M2` 3-phase blows `L3_2M` up `+14.4%..+21.4%`. | **REFUTED at program level** (local Huffman L1d thrash confirmed; ceiling `< 2%` total `D1mr`) |
| **Rule 2 (Paid End-to-End CPU & Guards)** | `CI_hi <= 0.980x` (`>= 7/9` wins) vs matched `C2_defoutq_col42` (or `C3_priv_hot` when paired with `priv_hot_outq`) on `wikidata.bz2` `1T COLD64M` in BOTH `default` and `JCC-32B`, `par2 <= 0.990x`, `0/12` guard regressions | Pure tiling `M1_t32_sub` vs `C2`: `0.9974x` (`default`) / `0.9952x` (`JCC-32B`) 1T cold, `1.0002x` / `0.9981x` `par2`, `0/12` guard regressions. Composed `M1_t32_sub_priv` vs matched `C3_priv_hot`: `1.0016x` (`default`) / `0.9898x` (`JCC-32B`) 1T cold, `1.0086x` / `0.9959x` `par2`, `0/12` guard regressions. `M2_v4l2_opt_priv` vs `C3_priv_hot`: `1.0011x` / `1.0018x` 1T cold, `1.0192x` / `0.9905x` `par2`, `0/12` guard regressions (`M2_v4l2_opt_3ph/nomem` regress `records/default` `1.045x/1.073x`). | **PARTIAL** (sub-1% incremental effect; **NOT** transfer-eligible for standalone physical i9 spend) |
| **Rule 3 (Physical Boundary)** | Zero root `src/`, `Cargo.*`, queue, or workstation spend; emit physical plan only for surviving transfer-eligible arms | Zero production/queue edits, zero workstation spend. Standalone L2-tile phase decoupling does **not** warrant a physical i9 screen. Two zero-unsafe reusable operations (`open_cap` sandwich + header `peek_n_selectors`) are preserved for future front-end/adapter compositions. | **HONOURED** |

---

## 1. Stage-1 Deterministic Callgrind Dissection (`w00.bz2`, `L2=256K` & `L3=2M`)

Raw logs: [`data/callgrind_stage1_w00.tsv`](data/callgrind_stage1_w00.tsv), [`data/callgrind_stage2_w00.tsv`](data/callgrind_stage2_w00.tsv). Note: `cmd_callgrind` includes a constant `66.8M Ir` / `309.4k DLmr` `fnv1a_64(&out)` verification checksum across all arms; decoder-only `Ir` on `C2_defoutq_col42` is `313.0M` (`D1mr = 3,541.8k`).

### 1.1 Whole-Program Cache & Branch Totals (`w00.bz2`, 37 blocks: 22 Open + 15 Non-Open)

| Arm | `Ir` (M) | `dIr` vs C2 | `D1mr` (k) | `dD1mr` vs C2 | `D1mw` (k) | `L2_256K` `DLmr+DLmw` (k) | `dL2_LL` | `L3_2M` `DLmr+DLmw` (k) | `dL3_LL` | `Bcm` (k) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C2_defoutq_col42` (4K coupled) | 379.79 | +0.00% | 3851.2 | +0.00% | 2265.4 | 1527.2 + 1447.9 | +0.00% | 338.1 + 625.5 | +0.00% | 1307.9 |
| `C3_priv_hot` (4K + priv OutQ) | 360.89 | -4.98% | 3847.3 | -0.10% | 1967.8 | 1512.4 + 1150.0 | -10.51% | 338.1 + 951.2 | +33.79% | 1307.9 |
| `M1_t16_sub` (16K 2-phase) | 380.07 | +0.07% | 3808.6 | -1.11% | 2230.1 | 1526.1 + 1454.0 | +0.17% | 338.1 + 638.5 | +1.34% | 1308.0 |
| `M1_t32_sub` (32K 2-phase) | 380.09 | +0.08% | 3795.6 | -1.44% | 2218.7 | 1527.5 + 1460.5 | +0.43% | 338.9 + 646.4 | +2.25% | 1307.8 |
| `M1_t64_sub` (64K 2-phase) | 380.19 | +0.11% | 3787.7 | -1.65% | 2211.8 | 1536.4 + 1477.7 | +1.31% | 338.3 + 659.4 | +3.53% | 1307.2 |
| `M1_t128_sub` (= `M1_whole_sub`) | 380.27 | +0.13% | 3782.0 | -1.80% | 2208.5 | 1540.4 + 1483.4 | +1.64% | 338.5 + 681.3 | +5.83% | 1306.9 |
| `M2_t32_3ph` (32K 3-phase) | 380.07 | +0.07% | 3837.7 | -0.35% | 2250.3 | 1536.4 + 1501.4 | +2.11% | 338.9 + 692.5 | +7.03% | 1304.8 |
| `M2_t64_3ph` (64K 3-phase) | 380.17 | +0.10% | 3829.7 | -0.56% | 2245.8 | 1574.1 + 1552.1 | +5.08% | 338.4 + 768.2 | +14.84% | 1304.2 |
| `M2_t128_3ph` (= `M2_whole_3ph`) | 380.24 | +0.12% | 3823.0 | -0.73% | 2243.3 | 1603.1 + 1551.1 | +6.02% | 338.7 + 830.9 | +21.37% | 1303.7 |
| `M2_v4l2_3ph` (Stage 1 V4L2) | 383.78 | +1.05% | 3891.4 | +1.04% | 2238.9 | 1637.8 + 1537.0 | +6.71% | 338.5 + 764.0 | +14.41% | 1316.6 |
| `M1_t32_sub_priv` (Stage-2 R1) | 361.19 | -4.90% | 3792.1 | -1.54% | 1924.0 | 1516.2 + 1162.6 | -9.96% | 338.4 + 970.3 | +35.81% | 1305.8 |
| `M1_t64_sub_priv` (Stage-2 R1) | 361.29 | -4.87% | 3783.6 | -1.76% | 1916.6 | 1524.4 + 1179.1 | -9.13% | 338.4 + 986.3 | +37.47% | 1305.1 |
| `M1_t32_sub_nomem` (Stage-2 R1) | 372.89 | -1.82% | 3795.9 | -1.44% | 2106.3 | 1523.4 + 1346.7 | -3.53% | 339.1 + 697.3 | +7.55% | 1305.8 |
| `M2_v4l2_opt_3ph` (Stage-2 R2) | 377.23 | **-0.67%** | 3815.0 | -0.94% | 2239.5 | 1593.9 + 1536.4 | +5.21% | 338.6 + 770.9 | +15.14% | **1298.4** |
| `M2_v4l2_opt_priv` (Stage-2 R2) | **358.33** | **-5.65%** | 3813.1 | -0.99% | 1942.6 | 1594.1 + 1240.7 | -4.72% | 338.4 + 1076.2 | +46.79% | **1298.3** |
| `M2_v4l2_opt_nomem` (Stage-2 R2) | 370.03 | -2.57% | 3815.0 | -0.94% | 2127.0 | 1593.7 + 1423.8 | +1.43% | 338.6 + 827.7 | +21.03% | 1298.4 |

### 1.2 Per-Stage Causal Attribution (`w00.bz2`, `L2_256K`)

| Stage | `C2_defoutq_col42` (`Ir` / `D1mr` / `D1mw` / `L2 DLmw`) | `M1_t64_sub` (`Ir` / `D1mr` / `D1mw` / `L2 DLmw`) | `M2_t64_3ph` (`Ir` / `D1mr` / `D1mw` / `L2 DLmw`) | `M2_v4l2_3ph` (Stage 1) (`Ir` / `D1mr` / `D1mw` / `L2 DLmw`) |
|---|---|---|---|---|
| **Huffman** (`read_item_fused` / `v4_l2`) | `28.98M` / **`159.4k`** / **`45.0k`** / `12.9k` | `28.00M` / **`66.2k` (-58.5%)** / **`17.9k` (-60.2%)** / `15.9k` | `28.00M` / `66.2k` / `17.8k` / `16.2k` | `27.81M` / **`57.8k` (-63.7%)** / **`14.5k` (-67.8%)** / `13.2k` |
| **MTF** (`V2MaximalSink` / `V4L2`) | `42.37M` / `23.6k` / `75.2k` / `5.2k` | `42.37M` / `47.5k` (+23.9k) / `33.3k` (-41.9k) / `5.7k` | `42.37M` / `35.1k` / `74.7k` / **`71.3k` (+66.1k!)** | **`39.92M` (-2.45M)** / `35.3k` / `74.7k` / **`74.2k` (+69.0k!)** |
| **OutQ Pass 1** (`StreamPass::push_batch`) | `42.72M` / `17.9k` / `111.3k` / `81.9k` | `42.73M` / **`11.0k` (-38.5%)** / `98.4k` (-11.6%) / `82.4k` | `42.73M` / `32.9k` (+15.0k) / `94.0k` / `84.1k` | `43.81M` / `76.3k` (+58.4k) / `92.5k` / `82.2k` |
| **Induced + Wire** | `57.88M` / `401.1k` / `563.2k` / `252.5k` | `57.88M` / `401.2k` / `563.1k` / `252.5k` | `57.88M` / `401.2k` / `563.1k` / `252.5k` | `57.88M` / `400.9k` / `563.2k` / `252.3k` |
| **Chase + Spell + RLE + CRC** | `91.13M` / **`2370.8k`** / `447.0k` / `317.4k` | `91.15M` / `2372.9k` / `447.6k` / `317.5k` | `91.14M` / `2372.7k` / `447.2k` / `317.5k` | `91.12M` / `2368.6k` / `446.3k` / `318.1k` |
| **Memset / Copy** | `46.66M` / `490.4k` / `975.2k` / `740.3k` | `47.00M` / `493.7k` / `1004.1k` / `767.7k` | `47.00M` / `493.4k` / `1002.3k` / `773.9k` | `46.69M` / `494.0k` / `1002.1k` / `761.3k` |

**Three mechanistic conclusions directly from Callgrind:**
1. **Mutual L1d eviction in Huffman is real, but bounded by Amdahl's law to `< 2%` total `D1mr`:** Decoupling `Huff` from `Slot4 OutQ16` removes `93.2k–101.6k` L1d read misses inside `Huff` (`-58.5%..-63.7%`) and cuts combined front-end (`Huff+MTF+OutQ_P1`) `D1mr` by `-37.9%`. However, `Huff` represents only `4.1%` of total `D1mr`, whereas `Chase` (`1,868.0k`, `48.5%`), `Spell+RLE+CRC` (`502.8k`, `13.1%`), `Memset/Copy` (`490.4k`, `12.7%`), and `Induced` (`335.2k`, `8.7%`) dominate `83.0%` of L1d read misses.
2. **2-phase (`M1`) strictly dominates 3-phase (`M2`) on cache footprint:** In `M1`, draining each `4 KiB` sub-tile through `MTF -> OutQ16` keeps `v2.maximal` L1d-resident (`~4–8 KiB`), capping `L3_2M` write-miss growth at `+2.25%` (`T=32 KiB`) / `+3.53%` (`T=64 KiB`). In `M2`, running all AVX2 MTF across a `64–128 KiB` tile before `OutQ16` buffers `150–400 KiB` of `u32` `maximal` runs, causing `+66k` `MTF L2 DLmw`, `+15k` `OutQ_P1 D1mr`, and `+14.8%..+21.4%` `L3_2M` LL misses.
3. **Stage-2 Callgrind-driven refinement (`M2_v4l2_opt`) eliminates the `6.55M Ir` `cap127` post-scan:** Stage-1 `M2_v4l2_3ph` saved `-3.62M Ir` in `Huff+MTF`, but lost `+6.55M Ir` / `+74.0k D1mr` / `+44.2k L2 DLmr` / `+16.7k Bcm` in a single `for &packed in &v4.maximal` `cap127` count loop. Using the exact mathematical sandwich `lo <= cap127 <= lo + (n - lo) / 127` (`open_cap(lo) == open_cap(hi)` skips the scan on ~99% of blocks with zero approximation) plus safe 15-bit header `peek_n_selectors` for upfront `col_direct_pct=42` `ForceColumn` routing recovered all `6.55M Ir` (`383.78M -> 377.23M`, `-0.67%` vs `C2_defoutq_col42`; `-5.65%` with `priv_hot_outq`) and cut `text.bz2` peak heap from `2,278.4 KiB` (`C3_priv_hot`) to `1,399.0 KiB` (`-879.4 KiB`, `0` chimeric replays).

---

## 2. Per-Worker Peak Scratch Heap & Route Audit

Raw log: [`data/verify_and_heap_stage2.txt`](data/verify_and_heap_stage2.txt).

| Arm | `wikidata` Routes (`open_str`/`open_max`/`col`/`sparse`/`chim`) | `wikidata` Peak Heap (`open_core` / `tile` / `max` / `v4` / **total KiB**) | `text` Routes (`col_init`/`col_bail`/`sparse`/`chim`) | `text` Peak Heap (**total KiB**) |
|---|---|---|---|---|
| `C2_defoutq_col42` | `215 / 18 / 0 / 198 / 0` | `1598.2 / 0.0 / 699.6 / 0.0` / **`2297.8`** | `4 / 10 / 0 / 1` | `1344.5` |
| `C3_priv_hot` | `215 / 18 / 0 / 198 / 0` | `2532.1 / 0.0 / 699.6 / 0.0` / **`3231.7`** | `4 / 10 / 0 / 1` | `2278.4` |
| `M1_t32_sub` / `M1_t32_sub_nomem` | `215 / 18 / 0 / 198 / 0` | `1598.2 / 33.0 / 699.6 / 0.0` / **`2330.8`** | `4 / 10 / 0 / 1` | `1377.5` |
| `M1_t32_sub_priv` | `215 / 18 / 0 / 198 / 0` | `2532.1 / 33.0 / 699.6 / 0.0` / **`3264.7`** | `4 / 10 / 0 / 1` | `2311.5` |
| `M1_t64_sub` | `215 / 18 / 0 / 198 / 0` | `1598.2 / 66.1 / 699.6 / 0.0` / **`2363.9`** | `4 / 10 / 0 / 1` | `1410.6` |
| `M1_t64_sub_priv` | `215 / 18 / 0 / 198 / 0` | `2532.1 / 66.1 / 699.6 / 0.0` / **`3297.8`** | `4 / 10 / 0 / 1` | `2344.5` |
| `M2_v4l2_3ph` (Stage 1) | `0 / 233 / 0 / 198 / 0` | `1598.2 / 0.0 / 0.0 / 1527.5` / **`3125.7`** | `0 / 0 / 15 / 0` | `1793.0` |
| `M2_v4l2_opt_3ph` / `_nomem` | `0 / 233 / 0 / 198 / 0` | `1598.2 / 0.0 / 0.0 / 1527.5` / **`3125.7`** | **`4 / 0 / 11 / 0`** | **`1399.0`** |
| `M2_v4l2_opt_priv` | `0 / 233 / 0 / 198 / 0` | `2532.1 / 0.0 / 0.0 / 1527.5` / **`4059.6`** | **`4 / 0 / 11 / 0`** | **`1399.0`** |

---

## 3. Stage-2 Dual-Build Confirmation on Pinned `wikidata.bz2` (`n = 9` Paired Rounds)

Raw logs: [`data/wikidata_default_1t-cold64m.tsv`](data/wikidata_default_1t-cold64m.tsv), [`data/wikidata_default_1t-warm.tsv`](data/wikidata_default_1t-warm.tsv), [`data/wikidata_default_par2-cold64m.tsv`](data/wikidata_default_par2-cold64m.tsv), [`data/wikidata_jcc32b_1t-cold64m.tsv`](data/wikidata_jcc32b_1t-cold64m.tsv), [`data/wikidata_jcc32b_1t-warm.tsv`](data/wikidata_jcc32b_1t-warm.tsv), [`data/wikidata_jcc32b_par2-cold64m.tsv`](data/wikidata_jcc32b_par2-cold64m.tsv). All ratios use steal-free `CLOCK_THREAD_CPUTIME_ID` (1T) / `CLOCK_PROCESS_CPUTIME_ID` (`par2`); `wall_med_ms` is recorded separately in raw TSVs (note VM sibling scheduling bursts affected wall time on `1t-warm` while thread CPU remained tight).

### 3.1 `1T COLD64M` and `par2 COLD64M` vs `C2_defoutq_col42`

| Arm | `default` 1T COLD64M (`med ms`, ratio `[95% CI]`, wins) | `JCC-32B` 1T COLD64M (`med ms`, ratio `[95% CI]`, wins) | `default` `par2` COLD64M (`med ms`, ratio `[95% CI]`, wins) | `JCC-32B` `par2` COLD64M (`med ms`, ratio `[95% CI]`, wins) |
|---|---|---|---|---|
| `C2_defoutq_col42` | `605.3 ms`, `1.0000` | `601.9 ms`, `1.0000` | `729.9 ms`, `1.0000` | `637.2 ms`, `1.0000` |
| `C3_priv_hot` | `605.0 ms`, `1.0029 [0.979, 1.033]`, 4/9 | `588.9 ms`, `0.9888 [0.972, 1.011]`, 6/9 | `706.1 ms`, `0.9867 [0.943, 1.035]`, 5/9 | `625.5 ms`, `0.9862 [0.971, 0.991]`, 8/9 |
| `C0_ship` | `762.1 ms`, `1.2609 [1.232, 1.662]`, 0/9 | `809.9 ms`, `1.3455 [1.273, 1.404]`, 0/9 | `927.0 ms`, `1.2562 [1.231, 1.385]`, 0/9 | `850.3 ms`, `1.2971 [1.232, 1.453]`, 0/9 |
| `M1_t32_sub` | `603.7 ms`, `0.9974 [0.985, 1.133]`, 5/9 | `599.7 ms`, `0.9952 [0.960, 1.017]`, 5/9 | `742.8 ms`, `1.0002 [0.944, 1.120]`, 4/9 | `634.8 ms`, `0.9981 [0.959, 1.010]`, 6/9 |
| `M1_t64_sub` | `607.9 ms`, `1.0096 [0.993, 1.069]`, 2/9 | `596.4 ms`, `0.9986 [0.938, 1.039]`, 5/9 | `747.4 ms`, `0.9935 [0.930, 1.170]`, 5/9 | `634.6 ms`, `0.9875 [0.964, 1.024]`, 5/9 |
| `M1_t32_sub_priv` | `601.8 ms`, `0.9967 [0.974, 1.029]`, 5/9 | `577.8 ms`, `0.9540 [0.909, 1.012]`, 7/9 | `712.2 ms`, `0.9749 [0.921, 0.980]`, 8/9 | `624.5 ms`, `0.9816 [0.947, 0.996]`, 8/9 |
| `M1_t64_sub_priv` | `600.8 ms`, `0.9968 [0.965, 1.023]`, 5/9 | `581.0 ms`, `0.9656 [0.912, 1.021]`, 7/9 | `740.6 ms`, `1.0191 [0.980, 1.058]`, 3/9 | `625.2 ms`, `0.9835 [0.946, 1.014]`, 6/9 |
| `M1_t32_sub_nomem` | `605.3 ms`, `1.0089 [0.985, 1.075]`, 4/9 | `589.1 ms`, `0.9903 [0.912, 1.004]`, 5/9 | `711.5 ms`, `0.9864 [0.915, 1.058]`, 5/9 | `627.1 ms`, `0.9755 [0.946, 0.999]`, 8/9 |
| `M2_t64_3ph` | `642.4 ms`, `1.0474 [0.988, 1.123]`, 2/9 | `600.1 ms`, `1.0053 [0.912, 1.090]`, 3/9 | `716.0 ms`, `0.9632 [0.927, 1.085]`, 5/9 | `634.7 ms`, `0.9870 [0.961, 1.043]`, 5/9 |
| `M2_t64_3ph_priv` | `615.6 ms`, `0.9960 [0.982, 1.102]`, 5/9 | `607.7 ms`, `1.0186 [0.939, 1.071]`, 3/9 | `722.2 ms`, `0.9931 [0.918, 1.042]`, 5/9 | `626.3 ms`, `0.9805 [0.955, 1.003]`, 7/9 |
| `M2_v4l2_opt_3ph` | `609.1 ms`, `1.0064 [0.990, 1.094]`, 3/9 | `605.1 ms`, `1.0215 [0.972, 1.083]`, 4/9 | `717.8 ms`, `0.9835 [0.952, 1.052]`, 7/9 | `631.5 ms`, `0.9914 [0.955, 0.993]`, 8/9 |
| `M2_v4l2_opt_priv` | `602.5 ms`, `0.9898 [0.981, 1.008]`, 6/9 | `590.5 ms`, `0.9908 [0.929, 1.059]`, 7/9 | `730.1 ms`, `0.9841 [0.943, 1.042]`, 5/9 | `620.5 ms`, `0.9768 [0.955, 1.006]`, 7/9 |
| `M2_v4l2_opt_nomem` | `602.3 ms`, `0.9990 [0.990, 1.008]`, 5/9 | `584.1 ms`, `0.9818 [0.918, 0.996]`, 8/9 | `709.9 ms`, `0.9727 [0.942, 1.014]`, 7/9 | `623.6 ms`, `0.9810 [0.951, 0.992]`, 8/9 |

### 3.2 Paired Ratios of `*_priv` Arms Against Matched `C3_priv_hot` (Isolating Tiling Effect)

| Arm vs `C3_priv_hot` | `default` 1T COLD64M | `JCC-32B` 1T COLD64M | `default` 1T WARM | `JCC-32B` 1T WARM | `default` `par2` COLD64M | `JCC-32B` `par2` COLD64M |
|---|---|---|---|---|---|---|
| `M1_t32_sub_priv` | `1.0016 [0.990, 1.004]` (4/9) | `0.9898 [0.913, 1.001]` (5/9) | `0.9869 [0.976, 1.022]` (7/9) | `0.9872 [0.912, 1.032]` (6/9) | `1.0086 [0.884, 1.057]` (4/9) | `0.9959 [0.960, 1.008]` (6/9) |
| `M1_t64_sub_priv` | `0.9930 [0.965, 1.026]` (7/9) | `0.9956 [0.926, 1.017]` (6/9) | `0.9896 [0.966, 1.009]` (7/9) | `0.9979 [0.933, 1.066]` (5/9) | `1.0465 [0.927, 1.156]` (3/9) | `0.9976 [0.957, 1.028]` (5/9) |
| `M2_t64_3ph_priv` | `1.0172 [0.981, 1.066]` (4/9) | `1.0165 [0.929, 1.083]` (2/9) | `0.9952 [0.963, 1.008]` (6/9) | `0.9862 [0.931, 1.005]` (6/9) | `1.0274 [0.886, 1.047]` (3/9) | `0.9971 [0.965, 1.016]` (5/9) |
| `M2_v4l2_opt_priv` | `1.0011 [0.964, 1.019]` (4/9) | `1.0018 [0.969, 1.057]` (4/9) | `0.9971 [0.964, 1.004]` (5/9) | `0.9767 [0.933, 1.003]` (7/9) | `1.0192 [0.923, 1.079]` (3/9) | `0.9905 [0.970, 1.028]` (7/9) |

Once `zero-outq`'s zero-memset `OutQ16` (`C3_priv_hot`) is controlled for, L2-tile phase-decoupling adds only **`-0.2%..-1.0%`** (overlapping `1.00x` in every cold cell).

---

## 4. Six-Guard Dual-Build Matrix (`ab gen --scale 4`, `1T COLD64M`, `n = 5`)

Raw logs: [`data/guards/`](data/guards/). Ratios vs `C2_defoutq_col42`; Rule 2 regression threshold is `CI_lo > 1.030x`.

| Arm | `text` (`def` / `jcc`) | `records` (`def` / `jcc`) | `random` (`def` / `jcc`) | `runs` (`def` / `jcc`) | `pattern` (`def` / `jcc`) | `onebyte` (`def` / `jcc`) | Regressions (`CI_lo > 1.030`) |
|---|---|---|---|---|---|---|---|
| `M1_t32_sub` | `1.039` / `0.974` | `1.004` / `1.026` | `1.007` / `1.016` | `0.980` / `1.012` | `0.996` / `0.982` | `0.999` / `0.994` | **0 / 12 CLEAN** |
| `M1_t32_sub_priv` | `1.018` / `0.993` | `1.010` / `0.997` | `1.010` / `1.005` | `0.981` / `1.011` | `0.952` / `0.928` | `1.001` / `0.998` | **0 / 12 CLEAN** |
| `M1_t32_sub_nomem` | `1.027` / `0.992` | `0.998` / `1.017` | `0.982` / `1.010` | `0.980` / `1.009` | `0.985` / `0.937` | `1.003` / `0.988` | **0 / 12 CLEAN** |
| `M2_v4l2_opt_3ph` | `0.984` / `0.972` | **`1.045*`** / `1.008` | `1.052` / `1.028` | `0.963` / `0.977` | `1.015` / `0.986` | `1.008` / `0.991` | **1 / 12 (`records/def`)** |
| `M2_v4l2_opt_priv` | `0.984` / **`0.960`** | `1.041` / `1.083` | `1.057` / `1.050` | `0.972` / `1.012` | `0.981` / `0.937` | `0.999` / `0.991` | **0 / 12** (CI spans 1.03) |
| `M2_v4l2_opt_nomem` | **`0.969`** / **`0.952`** | **`1.073*`** / `1.047` | `1.043` / `1.035` | `0.973` / `1.004` | `0.951` / `0.924` | `1.029` / `0.990` | **1 / 12 (`records/def`)** |

*Note on `M2_v4l2_opt` guard trade-off:* `V4L2Opt` improves `text` (`0.952x–0.984x`, zero chimeric replays, `-879 KiB` heap), but regresses high-entropy `ColumnDirect` corpora (`records` `+4.1%..+7.3%`, `random` `+2.8%..+5.7%`) because `V4L2Scratch` copies every `4 KiB` chunk into a `64 KiB` staging buffer before emitting `v4.ll`—confirming that `V4L2` should only be used on Open/Runs blocks, never on `ForceColumn` blocks.

---

## 5. Takeaways for the 10 GB/s Path

1. **Do not spend physical i9 budget on standalone L2-tile phase decoupling of `Huff` vs `OutQ16`.** Even though mutual L1d eviction in Huffman is real (`-58.5%` `Huff D1mr`), `Huff` is only `4.1%` of total `D1mr`, capping end-to-end gain at `< 1%` while adding `+33..66 KiB/w` (`M1`) or `+1,528 KiB/w` (`V4L2`) scratch and `+2.3%..+15.1%` `L3_2M` LL traffic.
2. **Focus front-end work on instruction count (`Ir`) and branch mispredicts (`Bcm`), not L1d phase separation**, and focus memory-locality work on the `83%` of `D1mr` sitting in `Chase` (`48.5%`), `Spell+RLE+CRC` (`13.1%`), `Memset/Copy` (`12.7%`), and `Induced` (`8.7%`).
3. **Two reusable zero-unsafe micro-operations are proved and ready for reuse:**
   - Exact `lo <= cap127 <= lo + (n - lo) / 127` admission sandwich (`src/pipeline.rs`): removes `O(|maximal|)` post-scans (`-6.55M Ir` / `-76.4k D1mr` on `w00.bz2`) with mathematical exactness.
   - Safe 15-bit header `peek_n_selectors` (`src/pipeline.rs`): enables zero-replay pre-Huffman `ColumnDirect` routing without modifying `fused-scan-mtf`.
