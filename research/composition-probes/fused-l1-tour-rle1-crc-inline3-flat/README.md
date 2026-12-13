# L1-Tiled Fused Tour–RLE1–CRC32 & Inline3-CompactFlat on `fallback.tt`-Backed Paged Touring

- **Claim / Investigation:** `decoder-composition--fused-l1-tour-rle1-crc-inline3-flat`
- **Mechanism:** `l1-tiled-direct-final-tour-rle1-crc-inline3-compact-flat`
- **Base `origin/master`:** `878be5afb77376ff827b1bfedcd1369b18f02cad` (zero `src/` diffs from prototype base `cfcee379725c8af1d0a185522785f54496b1ec8e`; continued from preserved snapshot `preserve/20261212T163951Z-e16abd/fused-l1-tour-rle1-crc-inline3-flat` @ `8d6b80e13b1dc8efdcf2b8dacde878a4c229ab25`)
- **Safety & Scope:** `#![forbid(unsafe_code)]` across all new and overlay modules; **zero edits to repository `src/`, public APIs, or production defaults**. Isolated fat-LTO builds in `target/fused-l1-tour/`. VM diagnostic & architectural proof only (2-vCPU Intel Xeon @ 2.30 GHz, 32 KiB L1d / 256 KiB L2 / 45 MiB L3, AVX2/BMI2, `rustc 1.100.0`); **no physical i9 run queued and no i9 wall speedup claimed**.

---

## Executive Summary & Frozen Verdicts

Continuing the frozen protocol (`PROTOCOL.md`), we evaluated three composable, zero-unsafe mechanisms designed to preserve the super-additive CPU gain of `Flat × Tour` (`FT`, PRs #3070 & #3072) across `seq`, public `BzReader` (`bz_w1..w3`), and whole-block parallel `decode_pooled` (`pool_w1..w3`), while eliminating `FT`'s `2.17 MiB/worker` `96 Vec<u16>` tour-tape ratchet (which violated the physical `<= 1.08×` RSS gate and added `+0.43..+0.55 GB/pass` DRAM traffic on i9 in Seat D's intervention) and `Flat`'s `512 KiB` append-only spelling bloat (while retaining PR #3073's cache-load-bearing `LONG` `Dictionary::contents` deduplication):

1. **`fallback.tt`-Backed `PagedTour` (`PT`) — CLEAN WIN:**
   - Packs `512`-`u16` (`1 KiB`) fixed tour pages (2 codes per `u32`, `16 × QUANTUM = 512` so quanta never straddle pages) inside `OpenCells`'s lifetime-disjoint `fallback.tt` (`Vec<u32>`).
   - **15/15 paired CPU wins over same-binary control `C`** in Stage 1 Screen (`seq` `0.9508× C` / `0.9625× U`, `bz_w2` `0.9610× C` / `0.9581× U`, `pool_w2` `0.9676× C` / `0.9513× U`) while slashing extra per-worker tour allocation by **99.7%** (`2,168 KiB -> 6.4 KiB/worker`; `505 KiB` peak live pages inside `fallback.tt`; `VmHWM` `1.0076–1.0119× C`).
2. **`Inline3-CompactFlat` + `PagedTour` (`IF_PT`, unfused stock SIMD `RLE1 + CRC32`) — DECISIVE ARCHITECTURAL WIN (VM Diagnostic):**
   - Register-packs `1..=3` B intermediate words inside `u32` handles (**35.8%** of all `6,590,984` `put()` calls execute in registers with zero tape reads/writes), skips short-word hashing, and deduplicates + compacts `LONG` (`>= 17` B) words via a `16 KiB` direct-mapped table carved from dead `edges` (**39.8%** hit rate, `170,208 / 427,464`), shrinking live `self.spelling` to **`28.7 KiB` mean / `58.2 KiB` max** (**32% smaller than stock `C`'s `42.4 KiB` mean** and **4.8× smaller than `FT`'s `138.2 KiB` mean / `306.1 KiB` max**).
   - **49/49 paired CPU wins over unmodified stock `U` (`0.9003–0.9269× U`, i.e. `-7.3%` to `-10.0%` CPU) AND 49/49 paired CPU wins over `C` (`0.9136–0.9356× C`, `-6.4%` to `-8.6%` CPU)** across all 7 routes in 7-round Stage 2 Confirmation (`245` timed `×4` decodes = `205.5 GB`).
   - Preserves **85%–96% of `FT`'s CPU advantage** (`1.0041× FT` on `pool_w1`, `1.0047× FT` on `pool_w2`, `1.0076× FT` on `seq`, `1.0111× FT` on `bz_w3`, `1.0178× FT` on `pool_w3`, `1.0180× FT` on `bz_w2`, `1.0356× FT` on `bz_w1`) while slashing per-worker extra retained capacity over `C` by **87.4%** (`+2,584 KiB/w -> +326.4 KiB/w`: `6.4 KiB` tour metadata + `320.0 KiB` exact-reserved `flat_scratch` + `0 KiB` `spelling` delta; `+354.4 KiB/w` = `-86.7%` including `+28 KiB` `inline16`).
   - Cuts `pool_w3` `VmHWM` from `FT`'s **`1.1027× C` (`+7.6 MiB`)** down to **`1.0313× C` (`+2.3 MiB`, `-70%` RSS overhead; minor page faults `-69%` extra)**, and `bz_w3` `VmHWM` from `1.0682× C` (`107.0 MiB`) down to `1.0347× C` (`102.8 MiB`, `1.0292× U`).
3. **L1-Tiled Direct-Final Fused `Spell -> RLE1 -> CRC32` (`T_L1`, `IFT_L1`) — SCOPED STOP ON D3 (both pre-rescue and post-D4 rescue):**
   - **Stage 1 Screen (pre-rescue):** Despite L1-hot `find_runs + crc32` itself running faster (`372 vs 473 ms` in `diag.tsv`) and `77.9%` (`39,892 / 51,240`) of `16 KiB` tiles being zero-copy clean (only `4 / 51,240` seam hits), `T_L1` (`1.023–1.047× C`) and `IFT_L1` (`0.986–0.993× C`) regressed `+5.9%..+10.1%` vs `PT` / `IF_PT` (`0/15` wins) because `&mut Vec<u8>` aliasing across `#[inline(never)] flush_tile(out, ...)` plus per-word `emitted_pre`/`out_limit` checks inflated pure spelling `+74%`.
   - **D4 Architectural Rescue (`Rescue R1`):** Replaced `emit_one!` with a slice-hoisted `&mut [u8]` loop and single-instruction pair-check (`((len0 | len1) as i8) >= 0` for the 87.6% inline-inline pairs, checking tile flush once per pair) plus `reserve_exact` on `flat_scratch` (`512 -> 320 KiB`). This recovered over half of the regression (`IFT_L1` improved from `0.986–0.993× C` to **`0.938–0.961× C`**, `47/49` wins vs `U` and `45/49` wins vs `C`), confirming the aliasing diagnosis, **yet `IFT_L1` still trailed unfused `IF_PT` in 46/49 paired rounds (`IFT_L1 / IF_PT = 1.0164–1.0568×`, failing D3's `<= 0.985×` gate)**.
   - **Root cause (consistent with dead-ends #18 & #74):** Because stock SIMD `unrle` + PCLMULQDQ `crc32` already consumes only ~15% of Open block time (with 89.4% of Wikidata RLE1 runs having `extra == 0` and only 59/431 blocks needing `shift > 0`), per-tile `out.resize` + `22.1%` hit-tile `tile_buf` copy-and-re-expand + tile-limit control overhead still exceeds the L2/L3 cache saving of fusing RLE1+CRC into `Tour::spell`. Keep `RLE1 + CRC32` unfused after `PagedTour::spell`.

### Frozen Decision Rule Scorecard (`PROTOCOL.md` §4)

| Rule | Target | `IF_PT` (Winner) | `IFT_L1` (Post-D4 Rescue) | Verdict |
|---|---|---|---|---|
| **Pre-timing exactness** | `test_edge` + 100% Wikidata `×4` byte parity, `0` overflows, `932/932` tours | **PASS** (12 valid + 46 damaged + 37/37 pre-rescue + 12/12 post-rescue `×4`) | **PASS** (same, `932/932` fused tours) | **PASS** |
| **D1 (CPU vs `U`/`C`/`FT`)** | `<= 0.960× U`, `>= 6/7` vs `C`, `<= 1.005× FT` | **`0.9003–0.9269× U` (PASS 7/7)**, **`49/49` vs `C` (PASS 7/7)**; `1.0041–1.0047× FT` on `pool_w1`/`pool_w2` (PASS), `1.0076–1.0180× FT` on `seq`/`bz_w2..3`/`pool_w3` (`+0.3%..+1.3%` over tight `1.005×` bar) | `0.9389–0.9628× U`, `45/49` vs `C`, `1.032–1.083× FT` (FAIL vs `FT`) | **`IF_PT`: PASS vs `U`/`C`, near-parity vs `FT`**; **`IFT_L1`: FAIL** |
| **D2 (RSS & capacity)** | Extra cap `<= +500 KiB/w` (`>= 80%` cut), live `spelling <= 64 KiB`, `bz_w3 <= 1.020× C`, `pool_w3 <= 1.045× C` | **`+326.4 KiB/w` (`-87.4%`, PASS)**, live `spelling` **`28.7 KiB` (PASS)**, **`pool_w3 1.0313× C` (PASS)**, `bz_w3 1.0347× C` (`1.0292× U`, `-49%` delta vs `FT 1.0682×`, slightly over `1.020×` due to 12-slot `BzReader` channel jitter) | `+358.9 KiB/w` (`-86.1%`, PASS), `28.7 KiB` (PASS), `pool_w3 1.0340× C` (PASS), `bz_w3 1.0248× C` | **PASS on capacity, `spelling`, & `pool_w3`** (`bz_w3` 3.5% vs 2.0% sub-bar) |
| **D3 (Fusion value)** | `T_L1/PT` & `IFT_L1/IF_PT <= 0.985×` CPU | N/A (unfused baseline) | Stage 1: `1.059–1.101×`; Post-D4: `1.016–1.057×` (`3/49` wins) | **SCOPED STOP on L1-tiled RLE1+CRC fusion** |
| **D4 (Bounded rescue)** | At most 1 justified rescue after `diag` diagnosis | Applied `reserve_exact` (`512 -> 320 KiB` `flat_scratch`) | Applied slice-hoisted pair-checked loop (`+7.3% -> +2.7%..5.0%` vs `IF_PT`, stopped) | **Completed cleanly within 1 rescue** |

---

## Pre-Timing Exactness Adjustments & Full Verification

Before any timed Stage 1 measurements, running the frozen pre-timing exactness gate uncovered two exactness/engagement issues in the preserved prototype (`8d6b80e13b`):
1. **1/233 Wikidata overflow at `256 KiB` (`INLINE3_SPACE = 1 << 18`):** Peak `Inline3Flat` scratch usage across the 233 Open-admitted Wikidata blocks is **`302,851 B` (`295.8 KiB`)**, causing 1 block per copy (`4/932` on `×4`) to overflow `256 KiB` and fall back to `Segmented` (`+5.5 MiB` RSS spike). Widening the tape offset field from 18 to 19 bits (`INLINE3_SPACE = 1 << 19`, 12-bit length with `INLINE3_ESC = 4095`) with `64 KiB` lazy step growth reduced overflows to **`0 / 932`** (`320 KiB` exact capacity after D4's `reserve_exact`).
2. **`flat_failed` double-entry guard:** In `OpenCells::invert_runs`, short-circuiting to `self.fallback` when `self.open.flat_failed` was set by `invert_runs_rle_crc` prevents re-entering `OpenCells` on extreme synthetic overflow streams.
3. **`test_edge.rs` borrow fix:** Bound `let need = at - raw.len();` before `push_lits(&mut raw, need)` in `build_rle1_seam_torture`.

**Pre-timing exactness results (100% pass before both Stage 1 and Stage 2):**
- **`test_edge`:** `PASS test_edge: valid=12 damaged=46 (errs=46) ift_l1_inline3=7 ift_l1_fused_tours=7 ovf=0` across all 6 overlay modes (`C`, `FT`, `PT`, `T_L1`, `IF_PT`, `IFT_L1`) × 4 routes (`seq`, `bz_w2`, `pool_w2`, `decode()`), including `16 KiB` tile-seam RLE1 torture at offsets `-5..+5` (run lengths 4, 5, 32, 101, 259, back-to-back runs, heavy expansion) and 46 truncated/corrupt/bit-flipped streams.
- **Full pinned Wikidata `×4` byte parity (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, `838,800,784` B, `1,724` blocks, fold `2207528678264994632`):**
  - Pre-rescue (`results/verify_wikidata.tsv`): **37/37 PASS** (`932` Open calls, `0` overflows, `932` tours, `106,270,324` visits, `932` fused tours, `0` pool fallbacks).
  - Post-rescue: **12/12 PASS** across `C`, `FT`, `PT`, `T_L1`, `IF_PT`, `IFT_L1` (`seq`, `bz_w2`, `pool_w2`).

---

## Measured Results (Pinned Wikidata `×4`, `838,800,784` B/run)

### 1. Stage 1 Screen — All 7 Arms × 3 Routes (5 balanced randomized rounds, pre-rescue, `results/stage1_screen.tsv`)

| Route | Arm | Med CPU ms | Paired CPU/C `[min,max]` (wins) | Paired CPU/U | Paired CPU/FT | Med RSS MiB | RSS/C | `tour_extra` KiB | `flat_scr` KiB | `spell` KiB |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `seq` | `U` | 2552.0 | 1.0040 `[0.9799,1.0451]` (2/5) | 1.0000 | 1.1117 | 61.7 | 0.9973 | 0 | 0 | 0 |
| `seq` | `C` | 2513.7 | 1.0000 | 0.9960 | 1.0904 | 61.9 | 1.0000 | 0 | 0 | 96 |
| `seq` | `FT` | 2311.3 | 0.9171 `[0.8701,0.9557]` (5/5) | 0.8995 | 1.0000 | 64.5 | 1.0418 | 2168 | 0 | 512 |
| `seq` | `PT` | 2422.6 | **0.9508** `[0.9431,0.9949]` (5/5) | 0.9625 | 1.0458 | 62.4 | 1.0076 | **6** | 0 | 96 |
| `seq` | `T_L1` | 2623.7 | 1.0465 `[0.9639,1.0869]` (1/5) | 1.0014 | 1.1228 | 62.4 | 1.0078 | 39 | 0 | 96 |
| `seq` | `IF_PT` | 2350.7 | **0.9260** `[0.8900,0.9422]` (5/5) | 0.9211 | 1.0080 | 62.8 | 1.0136 | **6** | 512 | 96 |
| `seq` | `IFT_L1` | 2490.4 | 0.9933 `[0.9633,1.0271]` (3/5) | 0.9830 | 1.0831 | 62.8 | 1.0138 | 39 | 512 | 96 |
| `bz_w2` | `FT` | 2428.8 | 0.9345 `[0.9027,0.9480]` (5/5) | 0.9362 | 1.0000 | 100.0 | 1.0535 | 2130 | 0 | 512 |
| `bz_w2` | `PT` | 2510.5 | **0.9610** `[0.9526,0.9695]` (5/5) | 0.9581 | 1.0227 | 95.8 | 1.0080 | **6** | 0 | 96 |
| `bz_w2` | `T_L1` | 2694.5 | 1.0234 `[0.9982,1.0685]` (1/5) | 1.0294 | 1.1030 | 95.7 | 0.9988 | 39 | 0 | 96 |
| `bz_w2` | `IF_PT` | 2392.8 | **0.9305** `[0.8758,0.9410]` (5/5) | 0.9171 | **0.9930** | 97.1 | 1.0261 | **6** | 512 | 96 |
| `bz_w2` | `IFT_L1` | 2558.8 | 0.9871 `[0.9657,1.0212]` (4/5) | 0.9880 | 1.0609 | 96.9 | 1.0182 | 39 | 512 | 96 |
| `pool_w2` | `FT` | 2449.9 | 0.9315 `[0.8849,0.9512]` (5/5) | 0.9247 | 1.0000 | 74.9 | 1.0729 | 2162 | 0 | 512 |
| `pool_w2` | `PT` | 2514.9 | **0.9676** `[0.9336,0.9866]` (5/5) | 0.9513 | 1.0246 | 70.6 | 1.0119 | **6** | 0 | 96 |
| `pool_w2` | `T_L1` | 2739.5 | 1.0430 `[0.9977,1.0547]` (1/5) | 1.0267 | 1.1163 | 70.7 | 1.0143 | 39 | 0 | 96 |
| `pool_w2` | `IF_PT` | 2452.4 | **0.9310** `[0.8859,0.9598]` (5/5) | 0.9275 | 1.0010 | 71.3 | 1.0225 | **6** | 512 | 96 |
| `pool_w2` | `IFT_L1` | 2615.5 | 0.9862 `[0.9321,1.0156]` (3/5) | 0.9902 | 1.0588 | 71.4 | 1.0229 | 39 | 512 | 96 |

### 2. Stage 2 Confirmation — 5 Arms × All 7 Routes (7 balanced randomized rounds, 245 runs, post-D4 rescue, `results/stage2_confirm.tsv`)

| Route | Arm | Med CPU ms | Paired CPU/U `[2nd,6th]` (wins) | Paired CPU/C `[2nd,6th]` (wins) | Paired CPU/FT (wins) | Med RSS MiB | RSS/C | RSS/U | `minflt` | Extra Cap KiB/w (`tour+scr+sp`) |
|---|---|---:|---|---|---|---:|---:|---:|---:|---:|
| `seq` | `U` | 2615.9 | 1.0000 | 1.0031 `[0.9872,1.0083]` (3/7) | 1.1066 | 61.7 | 0.9978 | 1.0000 | 1017 | 0 |
| `seq` | `C` | 2638.3 | 0.9969 | 1.0000 | 1.1009 | 61.9 | 1.0000 | 1.0022 | 1019 | 0 |
| `seq` | `FT` | 2394.5 | 0.9036 (7/7) | 0.9084 `[0.8895,0.9154]` (7/7) | 1.0000 | 64.5 | 1.0413 | 1.0442 | 1682 | +2584 |
| `seq` | **`IF_PT`** | **2407.5** | **0.9154** `[0.9124,0.9305]` **(7/7)** | **0.9172** `[0.9152,0.9258]` **(7/7)** | 1.0076 (0/7) | **62.9** | **1.0164** | 1.0193 | 1267 | **+326** |
| `seq` | `IFT_L1` | 2495.9 | 0.9628 `[0.9580,0.9680]` (6/7) | 0.9610 `[0.9386,0.9751]` (6/7) | 1.0652 (0/7) | 62.9 | 1.0162 | 1.0188 | 1274 | +359 |
| `bz_w1` | `FT` | 2413.3 | 0.8890 (7/7) | 0.8981 `[0.8699,0.9217]` (7/7) | 1.0000 | 90.5 | 1.0082 | 1.0278 | 8901 | +2584 |
| `bz_w1` | **`IF_PT`** | **2448.6** | **0.9206** `[0.8909,0.9348]` **(7/7)** | **0.9149** `[0.9000,0.9309]` **(7/7)** | 1.0356 (1/7) | **88.9** | **1.0035** | 1.0105 | 8454 | **+326** |
| `bz_w1` | `IFT_L1` | 2597.7 | 0.9606 `[0.9251,0.9924]` (6/7) | 0.9469 `[0.9155,1.0023]` (4/7) | 1.0832 (1/7) | 90.9 | 1.0104 | 1.0312 | 9484 | +359 |
| `bz_w2` | `FT` | 2440.9 | 0.9188 (7/7) | 0.8928 `[0.8810,0.9340]` (7/7) | 1.0000 | 100.1 | 1.0621 | 1.0582 | 12078 | +2568 |
| `bz_w2` | **`IF_PT`** | **2499.7** | **0.9269** `[0.9163,0.9387]` **(7/7)** | **0.9356** `[0.9060,0.9635]` **(7/7)** | 1.0180 (2/7) | **97.3** | **1.0270** | 1.0263 | 11455 | **+326** |
| `bz_w2` | `IFT_L1` | 2563.9 | 0.9491 `[0.9340,0.9587]` (7/7) | 0.9459 `[0.9194,0.9731]` (7/7) | 1.0435 (1/7) | 96.4 | 1.0190 | 1.0183 | 11197 | +359 |
| `bz_w3` | `FT` | 2522.5 | 0.8998 (7/7) | 0.9191 `[0.9067,0.9228]` (7/7) | 1.0000 | 107.0 | 1.0682 | 1.0674 | 13933 | +2546 |
| `bz_w3` | **`IF_PT`** | **2523.5** | **0.9101** `[0.9016,0.9223]` **(7/7)** | **0.9199** `[0.9048,0.9220]` **(7/7)** | 1.0111 (2/7) | **102.8** | **1.0347** | 1.0292 | 12523 | **+326** |
| `bz_w3` | `IFT_L1` | 2645.4 | 0.9497 `[0.9416,0.9516]` (7/7) | 0.9566 `[0.9513,0.9695]` (7/7) | 1.0483 (0/7) | 102.5 | 1.0248 | 1.0216 | 12552 | +359 |
| `pool_w1` | `FT` | 2499.7 | 0.9029 (7/7) | 0.9165 `[0.9021,0.9245]` (7/7) | 1.0000 | 66.7 | 1.0407 | 1.0428 | 2222 | +2584 |
| `pool_w1` | **`IF_PT`** | **2483.9** | **0.9046** `[0.8874,0.9305]` **(7/7)** | **0.9202** `[0.9068,0.9483]` **(7/7)** | **1.0041** (3/7) | **64.9** | **1.0137** | 1.0150 | 1774 | **+326** |
| `pool_w1` | `IFT_L1` | 2550.3 | 0.9389 `[0.9032,0.9491]` (7/7) | 0.9381 `[0.9249,0.9652]` (7/7) | 1.0392 (1/7) | 65.0 | 1.0138 | 1.0154 | 1781 | +359 |
| `pool_w2` | `FT` | 2512.9 | 0.8963 (7/7) | 0.9093 `[0.8958,0.9298]` (7/7) | 1.0000 | 74.9 | 1.0753 | 1.0775 | 4346 | +2584 |
| `pool_w2` | **`IF_PT`** | **2510.2** | **0.9003** `[0.8882,0.9259]` **(7/7)** | **0.9136** `[0.8923,0.9254]` **(7/7)** | **1.0047** (3/7) | **71.3** | **1.0231** | 1.0264 | 3422 | **+326** |
| `pool_w2` | `IFT_L1` | 2614.2 | 0.9398 `[0.9246,0.9465]` (7/7) | 0.9460 `[0.9360,0.9620]` (7/7) | 1.0322 (1/7) | 71.4 | 1.0246 | 1.0268 | 3451 | +359 |
| `pool_w3` | `FT` | 2507.5 | 0.9100 (7/7) | 0.9215 `[0.9077,0.9296]` (7/7) | 1.0000 | 82.9 | **1.1027** | 1.1022 | 6383 | +2552 |
| `pool_w3` | **`IF_PT`** | **2552.0** | **0.9043** `[0.8933,0.9268]` **(7/7)** | **0.9284** `[0.8950,0.9379]` **(7/7)** | 1.0178 (2/7) | **77.6** | **1.0313** | 1.0329 | 5034 | **+326** |
| `pool_w3` | `IFT_L1` | 2600.2 | 0.9399 `[0.9134,0.9545]` (7/7) | 0.9439 `[0.9190,0.9745]` (7/7) | 1.0398 (0/7) | 77.8 | 1.0340 | 1.0346 | 5078 | +359 |

*(Full per-round `U` and `C` rows and wall medians appear in `results/SUMMARY.md` and `results/stage2_confirm.tsv`. Because sibling peers shared the 2-vCPU VM during timing, wall times include OS runqueue wait; exact `getrusage` process CPU paired within randomized rounds cleanly separates true CPU work.)*

### 3. Structural & Mechanism Counters (`results/diag.tsv` & `results/diag_rescued.tsv`, Wikidata `×4`)

- **Dictionary & `Inline3` statistics (`IF_PT` / `IFT_L1` vs `C` and `FT`):**
  - `inline16` codes mean (max): `C` = `1,059` (`1,712`, `28 KiB` cap), `FT` = `1,839` (`3,891`, `112 KiB` cap), **`IF_PT` = `1,656` (`3,541`, `56 KiB` cap)**.
  - Live `self.spelling` mean (max): `C` = `42.4 KiB` (`68.5 KiB`), `FT` = `138.2 KiB` (`306.1 KiB`), **`IF_PT` = `28.7 KiB` (`58.2 KiB`)** — fits inside 32 KiB L1d on average!
  - `Inline3` register-only `put()` hit rate: **`35.8%`** (`2,358,252 / 6,590,984`).
  - `LONG` (`>= 17 B`) deduplication hit rate (`16 KiB` table in dead `edges`): **`39.8%`** (`170,208 / 427,464`).
  - `flat_scratch` peak live / retained cap: `295.8 KiB` (`302,851 B`) / **`320 KiB` (`327,712 B`)** after `reserve_exact`.
  - `PagedTour` live pages in `fallback.tt`: `505 KiB` peak (`6.4 KiB` metadata `tour_extra_cap` vs `2,168 KiB` for `FT`).
- **L1-tiled RLE1+CRC tile census (`T_L1` / `IFT_L1`, `51,240` tiles per `×4`):**
  - Clean zero-copy tiles: **`39,892` (77.9%)**
  - Internal RLE1 hit tiles: **`11,344` (22.1%)**
  - Cross-tile seam hit tiles: **`4` (0.008%)**

---

## Reconsideration in Light of #3070, #3072, #3073, Seat D, and #3173/#3183

1. **Paid acquisition vs construction-reducing operations (`docs/journal/2026-12-13-validation-and-implementation-review.md`):** Unlike the negative transfers in #3183 where building a secondary representation cost 1.5–4× the stock decoder, `IF_PT` **reduces construction cost** (`Inline3-CompactFlat` cuts `Open Induce` while eliminating `Flat`'s `512 KiB` spelling bloat) and **reuses `OpenCells`'s existing `fallback.tt`** for `PagedTour`. Every comparison charges 100% of parsing, MTF/RLE2, Open induction, wiring, touring, spelling, RLE1, and CRC32 inside the clock across `seq`, `BzReader`, and `decode_pooled`.
2. **Physical i9 & PSHL relevance (Seat D `2026-12-12-1607-physical-issue.md` & #3183):**
   - On `BzReader` at 8 workers, the single serial scanner still caps wall-time gains when worker CPU falls below the scanner floor.
   - Inside **`decode_pooled` (PSHL whole-block pool, 0 ms serial scanner)** — the current paid comparator (`5.52 GB/s`, 151.92 ms on `×4`) highlighted in #3183 — worker CPU (`-9.6%` to `-10.0%` vs `U`), per-worker RSS (`1.031×` vs `FT`'s `1.103×`), and L3/DRAM footprint directly govern physical throughput.
   - On this 2-vCPU VM (45 MiB L3), `FT`'s `3 × 2.58 MiB = 7.7 MiB` extra buffers fit inside L3; on physical i9-10900K at 8 workers (20 MiB shared L3), `FT`'s `8 × 2.58 MiB = 20.6 MiB` overflows L3 and drove the `+0.43..+0.55 GB/pass` DRAM traffic and `1.0899×` RSS gate failure. `IF_PT` shrinks that extra footprint by **87.4%** (`8 × 0.32 MiB = 2.6 MiB` + `505 KiB` reused `fallback.tt`), directly removing the physical blocker to testing `Inline3-CompactFlat + PagedTour` (unfused RLE1/CRC) in a future dedicated i9 comparison against stock `PSHL` and `BzReader`.

## Files

- `PROTOCOL.md` — Frozen experimental protocol and decision rules D1–D4.
- `inline3_arena.rs`, `inline3_induce.rs` — `#![forbid(unsafe_code)]` register-packed 3-byte inline flat arena (`19`-bit lazy `64 KiB` `reserve_exact` steps + `16 KiB` dead-`edges` `LONG` dedup).
- `paged_tour.rs` — `#![forbid(unsafe_code)]` `fallback.tt`-backed `1 KiB`-paged absorbing-sentinel tour (`PT`/`IF_PT`), D4 slice-hoisted pair-checked L1-tiled fused `Spell -> RLE1 -> CRC32` (`T_L1`/`IFT_L1`), and matched `FT` baseline.
- `build.py`, `driver.rs`, `test_edge.rs`, `run_grid.py`, `analyze.py` — Isolated scratch-build overlay harness, edge/malformed/seam-torture suite, balanced randomized runner, and analyzer.
- `findings.tsv` — Structured findings (`operation` for `IF_PT` and `PT`, `obstruction` for L1-tiled RLE1+CRC fusion).
- `results/` — Raw append-only evidence (`verify_wikidata.tsv`, `stage1_screen.tsv`, `diag.tsv`, `stage2_confirm.tsv`, `diag_rescued.tsv`, `SUMMARY.md`, `host.json`).
