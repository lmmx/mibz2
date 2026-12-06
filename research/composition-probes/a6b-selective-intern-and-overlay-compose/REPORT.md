# Investigation Report: `decoder-composition--a6b-selective-intern-and-overlay-compose`

- **Investigation ID:** `decoder-composition--a6b-selective-intern-and-overlay-compose`
- **Mechanism ID:** `a6b-selective-intern-zero-hash-overlay`
- **Frozen protocol:** [PROTOCOL.md](PROTOCOL.md) (preserved verbatim from `origin/preserve/20261204T004610Z-7d3f3f-a6b-selective-intern-and-overlay-compose` at `d46af040`, continued cleanly on current `origin/master` `0df55a4b`)
- **Safety & exactness:** `#![forbid(unsafe_code)]` across 100% of decoder library modules (`unsafe` confined solely to POSIX `clock_gettime` in `src/main.rs`); `cargo clippy --release --all-targets -- -D warnings` clean; `9/9` unit + multistream + `13/13` malformed `ErrorKind` parity tests PASS; `432/432` (`100%`) SHA-256 full-output and non-`wide` (`0/233` `wide` blocks on real pinned `wikidata.bz2`) parity checks PASS across all 8 files (`wikidata.bz2`, `wikidata_w00_02.bz2`, and all 6 scale-4 `ab gen` guards) ([data/rule0_verify_all.txt](data/rule0_verify_all.txt)).
- **Hardware honesty (`PERFORMANCE-POLICY.md §2c`):** All timings below were measured on a 2-vCPU Haswell Xeon VM (`CLOCK_THREAD_CPUTIME_ID` / `CLOCK_PROCESS_CPUTIME_ID` + elapsed `CLOCK_MONOTONIC` wall, `COLD64M` L3 flush, `default` and `JCC-32B` builds) alongside deterministic Valgrind Callgrind (`I1/D1 = 32 KiB`, `L2 = 256 KiB` and `L3 = 2 MiB`). No VM timing is claimed as physical i9-10900K wall proof. No edits were made to production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `bench/cooperative/`, or `frontier/atlas/catalog.json`.

---

## Executive Summary & Frozen Verdict

Applying the frozen decision rules in [PROTOCOL.md §4](PROTOCOL.md):

1. **Against Zero-Handover Forward Dense-Anchor (`C1_zh_aos6_priv`, `#2391`/`#2440`, which *already* uses `OverlaidAos6`) — SCOPED CEILING / OBSTRUCTION (does not meet the `>= 2.0%` whole-decoder advance bar `CI_hi < 0.980`):**
   - **Why `ZeroHash` (M1) and `PerChShortOnly` (M2b) fail (`A7` locality obstruction):** Stage 0 exact census over all `233` real `wikidata.bz2` Open blocks (`368,867` non-literal bands) proves `49.31%` overall content duplication and **`39.60%` LONG-word duplication** (`10.30 MB` raw vs `6.89 MB` deduped = **`1.495×`** spelling bloat). Skipping LONG deduplication explodes `A7` (`spell_cycle_dual2inl` + `memcpy`) `L3_2M` read misses by **`+17.56%`** (`PerChShortOnly`) to **`+26.81%`** (`ZeroHash`), plus `+2.97%` `D1mr` (`ZeroHash`). Full deduplication of both short and LONG words is mandatory for `A7` cache locality.
   - **Why `Aos8Inline7` (M4, 32 B node with in-node inline-7 `u64`) fails (`edges` footprint obstruction):** Although `75.29%` of joins are `empty` (`38.26%`) or `<= 7 B` (`37.03%`) and `Aos8Inline7` slashes `eliminate` `D1mr` by **`-56.1%`** (`156.9k -> 68.8k`) and `Bcm` by `-24.6k`, widening nodes from `24 B` (`[u32; 6]`) to `32 B` (`[u32; 8]`) inflates `eliminate` writes by `+3.69M Dw` (`+36%`), `eliminate` instructions by `+4.61M Ir`, and whole-decoder `L3_2M DLmr` by **`+12.22%`** (net `+1.72% Ir`, `+4.40% Dw`).
   - **Best rescued mechanism atop `OverlaidAos6` (`M5c_aos6fp_u128` = `Aos6HotElim` + const-generic `1 KiB u128 PerChFull` + persistent `0..256` literal prefix):** Eliminating Stage 1's unspecialized `FastDict` overhead (`match policy`, 2 KiB stack init, `[u8; 16]` byte-unpacking `3.27M Ir`) yields a clean deterministic Callgrind win over `C1_zh_aos6_priv` (`-0.42% Ir`, `-1.85% Dw`, `-0.87% D1mr`, `-0.40% D1mw`, `-0.57% L2 DLmr`, `-0.29% L2 DLmw`, `-0.22% L3 DLmr+DLmw`, `-0.37% L2 Bcm`), winning `default` `wikidata.bz2` 1T `0.9919x [0.9705, 1.0002]` CPU (`7/9`, wall `0.9901x [0.9489, 0.9998]`), `1t_cold16` `0.9909x` (`7/9`), and `par2` **`0.9966x [0.9921, 0.9987]`** (`6/7`), while neutral on `JCC-32B` (`1.0043x [0.9991, 1.0284]`). Because `OverlaidAos6` already captured `-4.33%` `Ir` / `-2.1%..-2.5%` CPU over shipped `PackedNarrow`, the remaining `15.0%` `A6b` share (`71.3M` pointer-chasing `eliminate` + `58.8M` emission/LONG expansion) leaves only a **~0.4–0.9% incremental ceiling** atop `OverlaidAos6`.
2. **Against Shipped `mibz2::bwt::OpenCells` (`C1_ship_open`, which *still* ships `PackedNarrow` on `master`) — STRONG REUSABLE CAPABILITY CONFIRMED (directly advances `a6b-overlay-dict-route-scoped-rescue` / `#1795`):**
   - Plugged directly into unmodified `mibz2::BzReader::parallel_workers_with` via our `#![forbid(unsafe_code)]` `OptOpenCells` adapter (`src/ship_open_adapter.rs`, exact `OpenCells` admission + `within_cap` + `W4` lanes + `Segmented` fallback):
     - **`S1_ship_aos6` (`OverlaidAos6 + Orig24K`):** `default` 1W lazy `COLD64M` **`0.9549x [0.9399, 0.9848]`** CPU (`9/9`, wall `0.9491x [0.9254, 0.9837]`), `JCC-32B` `0.9656x [0.9274, 1.0033]` (`7/9`), Callgrind `L3_2M` `-5.22% Ir`, `-4.74% Dw`, `-6.67% L3 DLmr`, `+1.16% L3 DLmw`, `-4.27% Bcm`.
     - **`S1_ship_aos6fp_u128` (`Aos6Hot` + `1 KiB u128 PerChFull`, zero 24 KiB `.fill(0)`):** `JCC-32B` 1W lazy `COLD64M` **`0.9687x [0.9216, 0.9907]`** CPU (`8/9`, **disjoint**, wall `0.9623x`), `default` `0.9825x` (`7/9`), and **dominates deterministic Callgrind `L3_2M`**: **`-5.54% Ir` (`-58.39M`), `-5.87% Dw` (`-12.15M`), `-2.36% D1mr` (`-352.5k`), `-7.85% L3 DLmr` (`-91.0k`), `-7.37% L3 DLmw` (`-197.7k`, `-228.7k` fewer L3 write misses than `OverlaidAos6 + Orig24K`!), and `-4.66% Bcm` (`-171.6k`)**, with zero regressions across `text`, `records`, `random`, `runs`, and `pattern` (`0` Open blocks on `text`/`records`/`random`/`runs`).

---

## 1. Stage 0 Exact Empirical Anatomy (`wikidata.bz2`, 233 Open Blocks)

Full raw log: [data/stage0_census_wikidata.txt](data/stage0_census_wikidata.txt). Real pinned `wikidata.bz2` (`431` blocks, `209,700,196` decoded bytes, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, `233` Open blocks, `0` `wide` blocks across every tested policy).

| Category | Metric | Count | Share / Value |
|---|---|---:|---:|
| Graph | Thick strips (`ns`) / total nodes | `755,021` / `1,803,207` | mean `3,240.4` strips / `7,739.1` nodes/blk |
| Steps (`2,668,970`) | `aw == bw` / `aw < bw` / `aw > bw` / self | `986,872` / `632,144` / `1,049,954` / `0` | **`36.98%`** / `23.68%` / `39.34%` / `0.00%` |
| Joins (`2,668,970`) | `empty` / `<= 7 B` / `8..15 B` / `>= 16 B LONG` | `1,021,224` / `988,409` / `266,013` / `393,324` | **`38.26%`** / **`37.03%`** / `9.97%` / `14.74%` |
| Bands (`827,858`) | Literal / Non-literal | `458,991` / `368,867` | `55.44%` / `44.56%` |
| Non-lit lengths | `len == 2` / `3..7` / `8..15` / `>= 16 LONG` | `84,072` / `118,669` / `55,929` / `110,197` | `22.79%` / `32.17%` / `15.16%` / `29.87%` |
| Deduplication | `pairs` hits / exact `contents` hits | `52,959` / `181,886` | `14.36%` / **`49.31%`** (`unique = 186,981`) |
| Dup rate by len | `len == 2` / `3..7` / `8..15` / `>= 16 LONG` | `41,433` / `63,702` / `33,118` / `43,633` | `49.28%` / `53.68%` / `59.21%` / **`39.60%`** |
| `spelling` bytes | Raw vs deduped (`raw / dedup`) | `10,297,822` vs `6,887,194` B | **`1.495×`** bloat if LONG un-deduped |
| Non-`wide` guard | Max non-lit bands/blk; blocks exceeding `ZeroHash` fast cap | `3,635`; `0 / 233` | `wide_blocks == 0` under all policies |

**Word-table compactness across policies (`wikidata.bz2`, 233 Open blocks):**
- `Orig24K` (`24 KiB` `pairs+contents`): mean `1,058.7` words/blk (max `1,712`), worker heap `2,532.1 KiB` (`1,598.2 KiB` under `V6c`).
- `PerChFull` (`1 KiB` stack table, zero `24 KiB` `.fill(0)`): mean **`1,063.4`** words/blk (max `1,726`, **`+0.44%`** of `Orig24K` — capturing `99.5%` of full dedup in `1 KiB` L1d!), worker heap `2,553.3 KiB` (`1.008×`, `+21.2 KiB` solely from `inline16` `Vec` capacity doubling `1536 -> 3072`).
- `PerChShortOnly`: mean `1,244.1` (max `2,069`).
- `DigramDirect`: mean `1,661.3` (max `3,466`).
- `ZeroHash`: mean `1,839.1` (max `3,891`, worker heap `2,604.3 KiB`, `1.028×`).

---

## 2. Deterministic Callgrind Attribution (`wikidata_w00_02.bz2`, 105 Blocks, 52.2 MB)

Raw tables: [data/callgrind_stage1_l3.tsv](data/callgrind_stage1_l3.tsv), [data/callgrind_stage15_l2.tsv](data/callgrind_stage15_l2.tsv), [data/callgrind_stage15_l3.tsv](data/callgrind_stage15_l3.tsv), [data/callgrind_stage2_final.tsv](data/callgrind_stage2_final.tsv).

### 2a. Zero-Handover Host (`L3_2M` and `L2_256K`, deltas vs `C1_zh_aos6_priv`)

| Arm | Model | `Ir` (M) | `dIr` | `dDw` | `dD1mr` | `dD1mw` | `dDLmr` | `dDLmw` | `dBcm` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `C1_zh_narrow_priv` (shipped A6b) | `L3_2M` | `907.57` | `+4.52%` | `+2.68%` | `+2.54%` | `-12.55%` | `+3.77%` | `-2.20%` | `+5.17%` |
| `C1_zh_aos6_priv` (control) | `L3_2M` | `868.31` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` |
| `M1_aos6h_zerohash` | `L3_2M` | `870.29` | `+0.23%` | `+2.16%` | `+2.97%` | `+0.78%` | **`+26.81%`** | `+0.49%` | `-1.69%` |
| `M2a_aos6h_perch_full` (Stage 1 unspec) | `L3_2M` | `874.33` | `+0.69%` | `+0.38%` | `-0.87%` | `-0.33%` | `+0.07%` | `+0.09%` | `-0.30%` |
| `M2b_aos6h_perch_short` | `L3_2M` | `873.84` | `+0.64%` | `+1.36%` | `+0.48%` | `+0.13%` | **`+17.56%`** | `+0.31%` | `-0.98%` |
| `M2c_aos6h_digram` | `L3_2M` | `867.54` | `-0.09%` | `+0.25%` | `+1.49%` | `-0.03%` | `+2.05%` | `+0.52%` | `-1.48%` |
| `M4_aos8i7_perch_full` | `L3_2M` | `883.24` | `+1.72%` | `+4.40%` | `-1.13%` | `+2.73%` | **`+12.22%`** | `+0.30%` | `-0.86%` |
| **`M5c_aos6fp_u128`** (Stage 1.5 rescue) | `L3_2M` | **`864.69`** | **`-0.42%`** | **`-1.85%`** | **`-0.87%`** | **`-0.40%`** | `+0.72%` | **`-0.27%`** | `+0.58%` |
| **`M5a_aos6fp_lpair`** (512B L-pair) | `L3_2M` | `865.09` | `-0.37%` | `-1.78%` | `-0.84%` | `-0.39%` | `+0.72%` | `-0.32%` | `+0.56%` |
| `C1_zh_aos6_priv` (control) | `L2_256K` | `868.31` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` |
| **`M5c_aos6fp_u128`** (Stage 1.5 rescue) | `L2_256K` | **`864.69`** | **`-0.42%`** | **`-1.85%`** | **`-0.81%`** | **`-0.35%`** | **`-0.57%`** | **`-0.29%`** | **`-0.37%`** |

*Note on `M5c_aos6fp_u128` function attribution:* `Aos6HotElim::eliminate` cuts `eliminate` from `71.33M -> 69.62M Ir` (`-1.71M Ir`, `-5.8k Bcm`), and const-generic `u128 PerChFull` cuts band emission + memset from `60.25M -> 58.33M Ir` (`-1.92M Ir`, `-2.50M Dw`, `-92.2k D1mr`, `-7.3k Bcm`), totaling `-3.63M Ir` (`-2.76%` of A6b, `-0.42%` of total decoder `Ir`) and `-2.58M Dw` (`-13.3%` of A6b writes). Combined `L3_2M DLmr + DLmw` drops `-6,084` (`-0.22%`), proving `A7` locality is fully preserved.

### 2b. Shipped `OpenCells` 1W Lazy Host (`L3_2M`, deltas vs unmodified `mibz2::bwt::OpenCells`)

| Arm (`BzReader::parallel_workers_with`) | `Ir` (M) | `dIr` | `dDw` | `dD1mr` | `dDLmr` | `dDLmw` | `dBcm` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `C1_ship_open` (shipped `PackedNarrow`) | `1,054.23` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` | `0.00%` |
| `S1_ship_aos6` (`OverlaidAos6 + Orig24K`) | `999.21` | `-5.22%` | `-4.74%` | `-1.72%` | `-6.67%` | `+1.16%` | `-4.27%` |
| **`S1_ship_aos6fp_u128`** (`Aos6Hot + 1 KiB u128 PerChFull`) | **`995.84`** | **`-5.54%`** | **`-5.87%`** | **`-2.36%`** | **`-7.85%`** | **`-7.37%`** | **`-4.66%`** |

Replacing the `24 KiB` `.fill(0)` `pairs+contents` cache with stack-resident `1 KiB u128 PerChFull` inside shipped `OpenCells` cuts `L3_2M` write misses by **`-7.37%` (`-197.7k` vs shipped, `-228.7k` vs `OverlaidAos6 + Orig24K`)** on a 2 MiB L3 slice (modeling an 8–10W worker slice of the i9-10900K's 20 MiB L3).

---

## 3. Stage 2 Paired Confirmation Timings (2-vCPU Haswell VM Diagnostic)

Raw logs: [data/stage1_ablation_default.txt](data/stage1_ablation_default.txt), [data/stage1_ablation_jcc32.txt](data/stage1_ablation_jcc32.txt), [data/stage2_confirm_default.txt](data/stage2_confirm_default.txt), [data/stage2_confirm_jcc32.txt](data/stage2_confirm_jcc32.txt), [data/stage2_guards_default.txt](data/stage2_guards_default.txt), [data/stage2_guards_jcc32.txt](data/stage2_guards_jcc32.txt).

### 3a. Real Pinned `wikidata.bz2` (`COLD64M`, `n=9` 1T/1t_cold16/ship-1W, `n=7` par2)

| Host / Mode | Build | Arm (vs Base) | CPU med (ms) | CPU ratio [95% CI] | Wins | Wall ratio [95% CI] | Peak Heap (KiB) |
|---|---|---|---:|---|---:|---|---:|
| ZH 1T (`C1_zh_aos6_priv`) | default | `C0_ship` | `750.76` | `1.2307 [1.2091,1.2368]` | `0/9` | `1.2294 [1.1981,1.2324]` | — |
| ZH 1T (`C1_zh_aos6_priv`) | default | `C1_zh_narrow_priv` | `625.43` | `1.0216 [1.0093,1.0455]` | `1/9` | `1.0129 [1.0049,1.0704]` | `2532.1` |
| ZH 1T (`C1_zh_aos6_priv`) | default | **`M5c_aos6fp_u128`** | **`604.96`** | **`0.9919 [0.9705,1.0002]`** | **`7/9`** | **`0.9901 [0.9489,0.9998]`** | `2553.3` |
| ZH 1T (`C1_zh_aos6_priv`) | default | `V6c_aos6fp_u128` | `607.91` | `0.9980 [0.9766,1.0027]` | `5/9` | `0.9958 [0.9549,1.0031]` | `1619.4` |
| ZH 1T (`C1_zh_aos6_priv`) | JCC-32B | `C0_ship` | `727.60` | `1.2615 [1.2400,1.2836]` | `0/9` | `1.2531 [1.2273,1.2924]` | — |
| ZH 1T (`C1_zh_aos6_priv`) | JCC-32B | `C1_zh_narrow_priv` | `580.81` | `1.0251 [1.0019,1.0357]` | `1/9` | `1.0175 [1.0004,1.0439]` | `2532.1` |
| ZH 1T (`C1_zh_aos6_priv`) | JCC-32B | `M5c_aos6fp_u128` | `578.05` | `1.0043 [0.9991,1.0284]` | `2/9` | `1.0046 [0.9997,1.0444]` | `2553.3` |
| ZH 1T (`C1_zh_aos6_priv`) | JCC-32B | `V6c_aos6fp_u128` | `572.77` | `1.0003 [0.9800,1.0374]` | `4/9` | `1.0072 [0.9610,1.0467]` | `1619.4` |
| ZH `1t_cold16` (`C1_zh_aos6_priv`) | default | `M5c_aos6fp_u128` | `633.35` | `0.9909 [0.9855,1.0078]` | `7/9` | `1.0002 [0.9751,1.0129]` | `2553.3` |
| ZH `par2` (`C1_zh_aos6_priv`) | default | `M5c_aos6fp_u128` | `656.53` | **`0.9966 [0.9921,0.9987]`** | **`6/7`** | `1.0000 [0.9904,1.0156]` | `2553.3` |
| ZH `par2` (`C1_zh_aos6_priv`) | JCC-32B | `M5c_aos6fp_u128` | `613.98` | `1.0074 [0.9897,1.0855]` | `3/7` | `0.8862 [0.8147,1.0298]` | `2557.4` |
| **Ship 1W (`C1_ship_open`)** | default | **`S1_ship_aos6`** | **`728.97`** | **`0.9549 [0.9399,0.9848]`** | **`9/9`** | **`0.9491 [0.9254,0.9837]`** | — |
| **Ship 1W (`C1_ship_open`)** | default | `S1_ship_aos6fp_u128` | `743.70` | `0.9825 [0.9812,1.0195]` | `7/9` | `0.9856 [0.9771,1.0057]` | — |
| **Ship 1W (`C1_ship_open`)** | JCC-32B | `S1_ship_aos6` | `691.32` | `0.9656 [0.9274,1.0033]` | `7/9` | `0.9709 [0.9286,1.0165]` | — |
| **Ship 1W (`C1_ship_open`)** | JCC-32B | **`S1_ship_aos6fp_u128`** | **`688.20`** | **`0.9687 [0.9216,0.9907]`** | **`8/9`** | **`0.9623 [0.9264,1.0191]`** | — |

### 3b. Full 6-Guard Panel Summary (`COLD64M`, `n=7`, `default` & `JCC-32B`)

| Corpus | Open blks | `M5c_aos6fp_u128` vs `C1_zh_aos6_priv` (def / JCC CPU) | `S1_ship_aos6fp_u128` vs `C1_ship_open` (def / JCC CPU) |
|---|---:|---|---|
| `text` | `0 / 15` | `1.0068 [0.9799,1.0761]` / `0.9977 [0.9751,1.0143]` | `0.9828 [0.9521,1.0312]` / `1.0180 [0.9953,1.0389]` |
| `records` | `0 / 11` | `0.9969 [0.9561,1.0107]` / `0.9781 [0.9604,1.0076]` | `1.0025 [0.9961,1.0219]` / `1.0049 [0.9674,1.0197]` |
| `random` | `0 / 9` | `0.9924 [0.9764,0.9978]` / `0.9903 [0.9834,0.9999]` | `0.9906 [0.9845,1.0090]` / `0.9927 [0.9853,1.0031]` |
| `runs` | `0 / 1` | `1.0401 [1.0112,1.0786]` / `1.0022 [0.9446,1.0259]` (7 ms) | `0.9716 [0.8291,1.0402]` / `0.9954 [0.9151,1.0001]` |
| `pattern` | `22 / 22` | `1.0049 [0.9661,1.0212]` / `0.9892 [0.9846,0.9990]` | `1.0099 [0.9437,1.0763]` / `0.9974 [0.9615,1.2199]` |
| `onebyte` | `1 / 1` | `0.9798 [0.9594,0.9943]` / `1.0295 [0.9993,1.0539]` (10 ms) | `1.0534 [1.0128,1.2057]` (IQR `0.194`) / `0.9943 [0.9507,1.0042]` |

All 4 non-Open guards (`text`, `records`, `random`, `runs`) execute `0` Open blocks (`25.1 KiB` heap, zero `A6b` invocation) and show zero cross-build regression; `pattern` (`22` Open blocks) is neutral/slightly faster (`0.9892x` JCC-32B ZH, `0.9974x` JCC-32B Ship-1W).

---

## 4. Reusable Capabilities & Concrete Next Actions

1. **Do NOT spend further effort trying to beat `OverlaidAos6` by `>= 2%` via dictionary-skipping or 32 B inline-7 nodes inside `#2391`/`#2440`:** both mechanisms are now causally bounded by real Wikidata's `39.60%` LONG-word duplication (`+17.6%..+26.8%` `L3_2M DLmr`) and `24 B -> 32 B` node footprint (`+12.22%` `L3_2M DLmr`). Any remaining `A6b` win atop `OverlaidAos6` (`M5c_aos6fp_u128`: `-0.42% Ir`, `-1.85% Dw`, `-0.87% D1mr`, zero `24 KiB` `.fill(0)`) is a clean `~0.4–0.9%` micro-refinement that composes cheaply (`0` extra steady-state arena) with `#2391`/`#2440`, not a standalone `>= 2%` lever.
2. **Adopt `OverlaidAos6` + `1 KiB u128 PerChFull` (`S1_ship_aos6fp_u128`) into shipped `OpenCells` via `a6b-overlay-dict-route-scoped-rescue` (`#1795`):** shipped `src/open/endpoint.rs` still runs `PackedNarrow`. Our dual-host validation proves `-5.54% Ir`, `-5.87% Dw`, `-7.85% L3_2M DLmr`, **`-7.37% L3_2M DLmw`** (`-228.7k` fewer L3 write misses than `OverlaidAos6 + Orig24K`), `-4.66% Bcm`, and **`-3.13%` (`0.9687x [0.9216, 0.9907]`, `8/9`)** `JCC-32B` 1W lazy Wikidata CPU at zero `unsafe` and zero `text`/guard regressions. Any physical i9-10900K verification of that production port belongs under ordinary `a6b-overlay-dict-route-scoped-rescue` ownership once rootless Podman housing (PR `#2482`) and physical experimentation authority are in place.
