# Economical Constructive Origins of Island and Sparse-Count Evaluation from Paid OpenCells

- **Investigation:** `decoder-composition--open-sparse-island-origin`
- **Mechanisms:** `open-dict-quartet-direct-rle1`, `open-to-island-direct-acquisition`
- **Lineage:** Continues and completes interrupted snapshot `origin/research/open-sparse-island-origin` @ `88b0940205d9` (frozen protocol `1adbdf09b7f9`), reconsidered against `docs/journal/2026-12-13-validation-swarm-handoff.md` (PR #3173), `docs/journal/2026-12-13-implementation-swarm-handoff.md` (PR #3183), PR #3151 (process-clock staleness), and PR #3178 (physical i9 deferred-placement strict reversal).
- **Base pin:** `origin/master` `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347`
- **Frozen protocol & amendment:** [`PROTOCOL.md`](PROTOCOL.md) (Sections 1–5 verbatim from `1adbdf09b7f9`; Section 6 recovery amendment & frozen Rescues R2–R3 committed at `26560f06d` before timed measurements).
- **Safety & isolation:** `#![forbid(unsafe_code)]` across all new probe code (`open_origin.rs`, `driver.rs`); zero modifications to repository `src/`, public APIs, or defaults. Overlay build compiles into `target/open-sparse-island-origin/` (`rustc 1.100.0`, `-Copt-level=3 -Ctarget-cpu=skylake -Ccodegen-units=1 -Clto=fat`).
- **Host & clocks:** 2-vCPU Intel Xeon @ 2.30 GHz VM (`x86_64`, AVX2, PCLMULQDQ). All 1T rounds report exact calling-thread on-CPU time from `/proc/thread-self/schedstat` field 1 alongside wall time; all 2T ×4 rounds sum each thread's own `schedstat` read immediately before exit (zero cross-thread reads while workers run, compliant with PR #3151). **VM screen and constructive-cost ledger only; no physical i9 claim or workstation queue entry is made.**

## Verdict Summary

| Criterion / Rescue | Frozen Rule | Measured Outcome (Exact Thread CPU / Wall, 7 Shuffled Rounds) | Verdict |
|---|---|---|---|
| **Exactness & Adversarial Gate** | Byte-exact 431/431 + 1,724/1,724 ×4 (fold `2207528678264994632`) + edge suite | 8/8 edge cases PASS (incl. 1,137/1,137 exhaustive cross-seam splits + corrupt fallback), 431/431 `A_4` & `PieceFold` exact, 10/10 ×4 arms exact | **PASS** |
| **C1 (`OpenToIsland` vs `D-Island`)** | Build `<= 0.20×` `D-Island` AND `Cursor::direct` eval `<= 1.05×` | Build: `O-Island-8-v2` `765.74 ms` (`0.0469×`, **`21.3×` faster**), `O-Island-16-v2` `670.01 ms` (`0.0411×`, **`24.4×` faster**) vs `D-Island` `16,319.48 ms`. Supplied 2T ×4 medians: `245.83`/`248.02 ms` vs `251.40 ms` CPU (paired CPU `1.0963`/`1.0687`, wall `1.0228`/`1.0557`). **Paid total (`665–709 ms`) still `1.57×` slower than `Open-Tour-Dense` (`423.39 ms`)** | **C1 BUILD PASS (`24.4×`); EVAL PARITY; PAID PROGRAMME MATERIALISATION DOMINATED** |
| **C2 (Eliminate Intermediate Programme)** | `Open-Tour-Direct` `<= 0.80×` faster `O-Island` AND scratch `<= 0.20×` 75 MB | Scratch: `1.35 MB` vs `79.10 MB` (**`0.017×`**, PASS). Time: `v2-Tiled` `577.12 ms` vs `O-Island-16-v2` `665.42 ms` (`0.8673×`, 7/7 wins; `0.8137×` vs `O-Island-8-v2`), narrowly above `0.80×`. **`Open-Tour-Dense` (`423.39 ms`) clears both cleanly (`0.636×`)** | **MEMORY PASS; TIME PARTIAL (DOMINATED BY `Open-Tour-Dense`)** |
| **C3 & R1 (`Open-Tour-Direct` v1/v2)** | `<= 0.95×` `Open-Tour-Dense` post-MTF & `<= 0.97×` E2E (`>= 6/7`) | `v1-A2`: `811.12 ms` (`1.92×` Dense). `v2-Tiled` (90.67% fast visits): `577.12 ms` vs `423.39 ms` (`1.3620×` post-MTF CPU, 0/7; `1.2695×` E2E CPU, 0/7) | **SCOPED STOP** |
| **Rescue R2 (`Open-Tour-Direct-v3`, Exact `A_4` Single-Branch)** | `<= 0.95×` `Open-Tour-Dense` post-MTF & `<= 0.97×` E2E (`>= 6/7`) | Single-pass diagonal `A_4` exact (4.14% runs, `27.38 ms` CPU), `v3` 70.07% fast visits (high-frequency ASCII in `A_4` stays hot). `v3-Tiled`: `680.63 ms` (`1.6102×` Dense post-MTF, 0/7; `1.4572×` E2E, 0/7) | **SCOPED STOP (CONSERVATION OF WORK: AVX2 `unrle` IS ONLY `18.75 ms`)** |
| **Rescue R3b (Paid Coarse-16 Deferred vs Gather — #3178 W vs J)** | Paired `Deferred / Gather` on 1T & 2T ×4 | **1T Post-MTF `0.9566×` CPU (6/7)**, **1T E2E `0.9717×` CPU (5/7)**, **2T ×4 `0.9395×` CPU (7/7 wins!) / `0.9659×` wall (4/7)**. Eliminates `20.52 ms` gather copy | **PAID W-vs-J REVERSAL CONFIRMED** |
| **Rescue R3a (`Open-Coarse-16-Deferred` vs `Open-Shipped`)** | `<= 0.95×` 1T post-MTF CPU, `< 1.00×` E2E CPU, `< 1.00×` 2T ×4 wall (`>= 6/7`), scratch `<= 2×` block | 1T Post-MTF CPU **`0.9496×` (7/7 PASS)**; 2T ×4 CPU `0.9848×` (6/7), wall `0.9948×` (4/7 FAIL); 1T E2E CPU `1.0035×` (3/7 FAIL); peak `coarse_pieces_cap = 7.24 MB` (`8×` block, FAIL). Root cause: 16 independently growing `Vec`s thrash L2/L3 (`+18.25 ms` in `unrle+crc`) | **SCOPED NEGATIVE ON 16-VEC LAYOUT; NO i9 RUN JUSTIFIED** |

**Core scientific conclusion:** Replacing dense LF + `HashMap` + `Cursor::classify` with paid `OpenCells` cuts island-programme construction by **`24.4×`** (`16,319 ms -> 670 ms` CPU), yet **neither materialising an intermediate island programme (`665 ms`) nor pushing RLE1 into word-level spelling (`577–811 ms`) can beat paid direct contiguous emission (`Open-Tour-Dense = 423.39 ms` post-MTF, `580.09 ms` E2E, `1,857.76 ms` 2T ×4 CPU)**. The reason is a sharp conservation-of-work ceiling: shipped AVX2 `rle::unrle_in_place` + tiled PCLMULQDQ CRC-32 costs only `44.47 ms` CPU across 209.7 MB, of which CRC alone is `25.72 ms` — leaving only **`18.75 ms` CPU (`3.2%` of E2E)** for all of RLE1! Similarly, shipped `lanes::walk`'s in-place chunk permutation + tail-shift costs only `7.86 ms` CPU (`1.3%` of E2E), which is immediately outweighed (`+18.25 ms`) if coarse deferred placement expands working set from a single 900 KiB buffer into 16 independently growing `Vec`s (`7.24 MB`).

## 1. Exactness & Adversarial Verification

Pinned corpus: `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed, 12 concatenated streams, 431 blocks, 209,706,557 pre-RLE1 B, 209,700,196 decoded B, 12,029 accepted RLE1 counts).

Raw verification logs: [`results/edge_r2_r3.txt`](results/edge_r2_r3.txt), [`results/census_r2_r3.txt`](results/census_r2_r3.txt), [`results/bench_recovery_r2_r3.txt`](results/bench_recovery_r2_r3.txt).

- **Synthetic & adversarial edge suite (`results/edge_r2_r3.txt`):** 8/8 PASS across all original, R1, R2, and R3 arms:
  - `rich_rle_overlaps_and_resets` (`n = 10,854`, overlapping `aaaaa`, adjacent `aaaabbbb`, counts `0/1/2/255`, post-count reset `aaaa<0>aaa` — caught and fixed a `run_len == 0` state-mask reset bug in `spell_direct_v3` before any timing!),
  - `crc_tile_64k_and_bridges` (`n = 140,031`, quartets & expansions straddling 64 KiB CRC tiles + 1-byte bridges),
  - `periodic_abc1234`, `periodic_all_A_500`, `periodic_rle_across_lap`,
  - `unfinished_rle_at_end` (`ErrorKind::RunUnfinished` parity),
  - `corrupt_non_bwt_column` (two-cycle invalid column fallback parity across `Open-Shipped`, `v1`, `v3`, `Coarse-16`),
  - `coarse_seam_exhaustive` (**1,137/1,137** exhaustive 2-way, 3-way, 14-segment 1-byte bridge `[a][a][a][a][count]...`, and cross-seam `RunUnfinished` splits matching `rle::unrle_in_place` + `fold_u64` byte-for-byte).
- **Corpus parity:** 431/431 real Wikidata blocks verified byte-for-byte, per-block CRC, combined stream CRC, exact `compute_a4_diag` mask/count parity, and exact `PieceFold` parity; all 10 arms verified across 1,724 ×4 blocks (`838,800,784 B`, wrapping LE `u64` fold `2207528678264994632`).

## 2. Part A: Structural, Quartet-Pruning, and Coarse-Piece Census (431 Blocks)

From [`results/census_r2_r3.txt`](results/census_r2_r3.txt):

- **Quartet alphabets:**
  - `A_2` (`self_count[b] >= 3`): mean `21.25` bytes/block (max `49`), `187/431` zero-`A_2` blocks.
  - `A_4` (`I(bbbb) != empty`): mean `3.74` bytes/block (max `15`), `196/431` zero-`A_4` blocks, `12,029` total candidates (`12,026` in the 233 Open blocks + `3` in 2 non-Open blocks).
  - **Single-pass diagonal-only `compute_a4_diag`:** collects only **`675,866 / 16,327,418` records (`4.14%`)**, achieving `431/431` exact parity with full 3-pass `compute_a4_from_records`.
- **Dictionary tagging vs 209.7 MB text:** `OpenCells(LIMIT=16)` dictionary spans `7,500,721 B` (`246,680` codes — **`27.96×` smaller** than 209.7 MB pre-RLE1 bytes); `LIMIT=8` spans `14,812,062 B` (`322,498` codes).
- **Word-level visit classification (`26,567,581` visits across 233 Open blocks):**

| Classifier | Fast Visits | Fast % | Slow Visits | Slow Bytes | % of 209.7M | Mechanism |
|---|---:|---:|---:|---:|---:|---|
| `L16_A_all` | 4,540,735 | 17.09% | 22,026,846 | 39,500,337 | 18.84% | All 256 bytes hot |
| `L16_A2` | 6,370,115 | 23.98% | 20,197,466 | 37,662,291 | 17.96% | Pass-1 `self_count >= 3`, strict `prefix >= 2` |
| `L16_A4` | 18,609,075 | 70.04% | 7,958,506 | 16,845,528 | 8.03% | Exact `A_4`, strict `prefix >= 2` |
| `L16_v3` (R2) | 18,616,001 | 70.07% | 7,951,580 | 16,783,295 | 8.00% | Exact `A_4`, relaxed `prefix >= 3`, 1-byte `c in A_4` hot |
| `L16_v2` (R1) | 24,087,931 | 90.67% | 2,479,650 | 19,875,117 | 9.48% | Zero-`A_2`, inline `w < 256` literal check, relaxed `prefix >= 3` |

  *Key structural finding:* Even under exact `A_4` (only `3.74` bytes/block), `29.93%` of visits (`7.95M`) remain slow without an inline `w < 256` check because the `3.74` bytes forming quartets (`'0'`, `' '`, `'\n'`, `'"'`, etc.) are the highest-frequency ASCII literals.

- **Island programme footprint (×1 / ×4, 431 blocks, all exact `12,029` stops):**
  - `D-Island`: `39,103,923 B` pool + `9,022,856` ops (`36,091,424 B`) + `12,029` stops (`96,232 B`) = **`75.29 MB` ×1 (`301.17 MB` ×4)**.
  - `O-Island-8`: `39,564,466 B` pool + `9,021,032` ops (`36,084,128 B`) + `12,029` stops = **`75.74 MB` ×1 (`302.98 MB` ×4)** (`+0.6%` vs `D-Island`, zero `HashMap`!).
  - `O-Island-16`: `41,310,541 B` pool + `9,424,083` ops (`37,696,332 B`) + `12,029` stops = **`79.10 MB` ×1 (`316.41 MB` ×4)** (`+5.1%`).
- **Coarse-16 deferred-placement census (431 blocks):**
  - **`3,926` total pieces** (mean **`9.11` pieces/block**, max **`16`** — `12×` coarser than #3178's `193`-piece `W` arm!).
  - Only **`2` seam-crossing RLE1 quartets** across the entire 209.7 MB corpus.
  - **`2,148 / 3,728` (`57.6%`)** of Open segments are completely **run-free** (zero copy/shift during RLE1).

## 3. Part B: Complete Acquisition-to-Delivery Cost Ledger

From [`results/bench_recovery_r2_r3.txt`](results/bench_recovery_r2_r3.txt) (all exact calling-thread CPU ms via `/proc/thread-self/schedstat`, 7 shuffled paired rounds):

### 3.1 Exact 1T Substage CPU Breakdown (233 Open Blocks + Full Corpus Anchors)

| Stage / Mechanism | 1T Thread CPU (ms) | Notes |
|---|---:|---|
| Huffman scan + MTF/RLE2 (431 blocks, median 7 rounds) | `126.36` | Common front-end |
| `D-Island` build (dense LF + `HashMap` + `Cursor::classify`) | `16,319.48` | `eval+crc = 86.00 ms` |
| `O-Island-8-v2` build (`OpenCells(8)` + `Tour` + `build_island_v2`) | `765.74` | **`21.3×` faster** than `D-Island` build |
| `O-Island-16-v2` build (`OpenCells(16)` + `Tour` + `build_island_v2`) | `670.01` | **`24.4×` faster** than `D-Island` build |
| `OpenCells(16)` construction (`construct_plain`) | `205.12` | `construct_a2 = 261.62 ms` (`+56.50 ms` Pass-1 penalty) |
| `compute_a4_diag` (single-pass diagonal `A_4`) | `27.38` | `4.14%` diagonal runs, `431/431` exact |
| `Tour::route` (96-anchor 8-lane order recovery) | `74.64` | |
| Dict RLE1 classify (`v1` / `v2` / `v3`) | `12.00` / `11.99` / `22.12` | Scans `7.50 MB` dictionary |
| **`lanes::walk` shipped + `unrle_in_place` + tiled CRC** | **`200.61 + 44.47 = 245.08`** | `bulk_crc = 25.72 ms` -> **AVX2 `unrle` alone = `18.75 ms`!** |
| **`Tour::spell_dense` + `unrle_in_place` + tiled CRC** | **`117.71 + 44.47 = 162.18`** | `route + emit + rle + crc = 236.82 ms` |
| `Open-Tour-Direct` (`v1-A2` / `v2-Tiled` / `v3-Tiled`) | `432.76` / `338.59` / `340.27` | `+176..+271 ms` slower than `spell_dense + unrle_in_place` |
| **`Coarse-16` walk + seam `unrle+crc` (+ optional gather)** | **`192.75 + 62.72 = 255.47` (`+20.52`)** | Walk saves `7.86 ms` vs `lanes_ship`, but 16-Vec `7.24 MB` cap costs `+18.25 ms` in `unrle+crc` |

### 3.2 Shuffled Paired 1T Post-MTF, 1T Full End-to-End, and 2T ×4 Ordered Lending (7 Rounds)

| Arm | 1T Post-MTF CPU (ms) | 1T E2E CPU (ms) | 2T ×4 Summed CPU (ms) | 2T ×4 Wall (ms) |
|---|---:|---:|---:|---:|
| `Supplied-D-Island` (eval+CRC+fold only, 301 MB supplied) | — | — | `251.40` | `693.31` |
| `Supplied-O-Island-8-v2` (eval+CRC+fold only, 303 MB supplied) | — | — | `245.83` | `583.67` |
| `Supplied-O-Island-16-v2` (eval+CRC+fold only, 316 MB supplied) | — | — | `248.02` | `671.15` |
| `O-Island-8-v2` (paid build + eval) | `709.29` | — | — | — |
| `O-Island-16-v2` (paid build + eval) | `665.42` | — | `2,856.78` | `5,719.94` |
| `Open-Shipped` (`lanes::walk` + `unrle_in_place`) | `435.73` | `597.60` | `1,927.24` | `3,671.64` |
| **`Open-Tour-Dense`** (`Tour` + `spell_dense` + `unrle_in_place`) | `423.39` | **`580.09`** | **`1,857.76`** | **`3,506.46`** |
| `Open-Tour-Direct-v1-A2` | `811.12` | — | — | — |
| `Open-Tour-Direct-v2-Bulk` | `540.89` | — | — | — |
| `Open-Tour-Direct-v2-Tiled` (R1) | `577.12` | `736.61` | `2,478.43` | `5,571.42` |
| `Open-Tour-Direct-v3-Bulk` (R2) | `651.95` | — | — | — |
| `Open-Tour-Direct-v3-Tiled` (R2) | `680.63` | `855.25` | `2,943.13` | `5,830.67` |
| **`Open-Coarse-16-Deferred`** (R3) | **`422.23`** | `599.70` | `1,908.93` | `3,992.46` |
| `Open-Coarse-16-Gather` (R3 control) | `437.66` | `617.40` | `2,000.87` | `3,871.39` |

Key paired ratios (median within-round ratio, wins/7):
- `Open-Tour-Direct-v2-Tiled / O-Island-16-v2` (C2): 1T CPU `0.8673` (7/7), 2T ×4 CPU `0.8758` (7/7)
- `Open-Tour-Direct-v2-Tiled / Open-Tour-Dense` (C3): 1T CPU `1.3620` (0/7), 1T E2E CPU `1.2695` (0/7)
- `Open-Tour-Direct-v3-Tiled / Open-Tour-Dense` (R2): 1T CPU `1.6102` (0/7), 1T E2E CPU `1.4572` (0/7), 2T ×4 CPU `1.5947` (0/7)
- `Open-Coarse-16-Deferred / Open-Shipped` (R3a): 1T post-MTF CPU `0.9496` (7/7), 1T E2E CPU `1.0035` (3/7), 2T ×4 CPU `0.9848` (6/7) / wall `0.9948` (4/7)
- `Open-Coarse-16-Deferred / Open-Coarse-16-Gather` (R3b): 1T post-MTF CPU `0.9566` (6/7), 1T E2E CPU `0.9717` (5/7), 2T ×4 CPU **`0.9395` (7/7)** / wall `0.9659` (4/7)

## 4. Which Computational Obligations Disappeared vs Were Conserved

1. **Genuinely eliminated (`24.4×` build reduction):** Dense LF table construction, reverse primary walk, `HashMap<Vec<u8>, usize>` excursion interning, and the 209.7 MB `Cursor::classify` byte scan all disappear completely when building `IslandTape` + `IslandCursor` from paid `OpenCells` (`16,319 ms -> 670 ms` CPU).
2. **Conserved (why intermediate island programmes still lose when paid):** Materialising a `75–79 MB ×1` (`301–316 MB ×4`) intermediate `Tape`/`Cursor` programme still requires writing every literal island + command stream into a separate pool (`+242 ms` CPU over `Open-Tour-Dense`'s `423.39 ms`), which is strictly more expensive than spelling directly into the final block output buffer once `OpenCells` is paid.
3. **Conserved (why word-level direct RLE1 loses):** Shipped AVX2 `rle::unrle_in_place` + tiled PCLMULQDQ CRC costs only `44.47 ms` CPU (`25.72 ms` CRC + **`18.75 ms` RLE1** across 209.7 MB). Any per-visit RLE1 state check across `26.57M` dictionary visits adds `+220 ms` (`11.7×` the `18.75 ms` it eliminates), even under exact diagonal `A_4` pruning (`mean = 3.74` bytes/block) because those 3.74 bytes are the highest-frequency ASCII characters.
4. **Conserved / Design Lesson for Paid Coarse-Piece Deferred Placement (#3178/#3183):** Paid `OpenCells` naturally produces `16` coarse pieces per Open block (`9.11` mean/block, only `2` cross-seam quartets in 209.7 MB, `57.6%` run-free segments), and skipping the gather copy genuinely saves `~6%` CPU (`0.9395×` 2T ×4, 7/7 wins). However, `lanes::walk`'s in-place chunk permutation + tail-shift costs only `7.86 ms` CPU (`1.3%` of E2E), so any deferred-placement representation **must stay inside one bounded `<= 1 MB` slab pool** rather than 16 independently growing `Vec`s (`7.24 MB` peak, `+18.25 ms` L2/L3 penalty). No physical i9 run is justified for these mechanisms.

## 5. Reproduction

```sh
python3 research/composition-probes/open-sparse-island-origin/build.py
target/open-sparse-island-origin/bin/probe edge
target/open-sparse-island-origin/bin/probe census corpora/wikidata.bz2
target/open-sparse-island-origin/bin/probe bench corpora/wikidata.bz2 7
```
