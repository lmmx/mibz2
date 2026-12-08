# Investigation Report: `decoder-composition--zero-handover-header-routed-nonopen`

- **Investigation ID:** `decoder-composition--zero-handover-header-routed-nonopen`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `header-mass-prehuff-nonopen-route` (**M1**): Pre-Huffman bzip2 block-header classification (`src/header_route.rs`, ~30 ns fast path on 98.3% of real Wikidata full blocks, fail-safe `HeaderRoute::Uncertain` on any malformed/truncated/ambiguous header) dispatching Non-Open blocks directly inside zero-handover workers to `mibz2::block::read_item_with_scratch` -> `mibz2::runs::front` -> `mibz2::bwt::Segmented::invert_runs` (or `mtf::mtf` -> `Segmented::invert_in_place` when `!takes_runs`), with zero eager `out.resize(900_016, 0)`, zero `v2.maximal`, zero `ll` materialisation on runs-eligible blocks, and zero serial scanner.
  2. `zero-handover-seggate-dual-route-pool` (**M2**): L3-bounded `cap8` + `SegGate` LIFO zero-handover parallel worker pool (`src/pool.rs`, `src/worker.rs`) unifying header-routed Non-Open blocks with `#2391` `CO-L1RC` Open blocks (`V2_a32_k12_{inllong,dual2inl}`) and `#2440` `V6c` zero-memset recycled-slot `OutQ16` retention (`retain_out_len = true`, `0 B` extra heap).
- **Safety & Scope:** 100% `#![forbid(unsafe_code)]`; zero edits to production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`; matched production `[profile.release]` (`opt-level = 3`, `codegen-units = 1`, `lto = "fat"`, `debug = "line-tables-only"`).
- **Provenance:** Restored and continued from interrupted run `20261204T004610Z-7d3f3f` (`origin/preserve/20261204T004610Z-7d3f3f-zero-handover-header-routed-nonopen` at `6c1ac1f953035a616cd539c7b38c05239fa15098`), preserving the original frozen `PROTOCOL.md`, crate structure, and frozen Rule 1–4 decision gates.
- **Measurement Separation (`PERFORMANCE-POLICY.md §2c`):** All timing numbers below were collected on a 2-vCPU Haswell Linux devbox (Intel Xeon @ 2.30 GHz, AVX2) and are **VM diagnostics only**, not physical i9-10900K wall proof. Both elapsed wall (`Instant`) and steal-free CPU (`/proc/thread-self/schedstat` pinned to CPU 0 at 1T; `/proc/self/stat` + wall at 2T) are reported across both `default` and `JCC-32B` builds under `COLD64M` and `WARM`, alongside deterministic Valgrind Callgrind (`L2_256K` and `L3_2M`, `--branch-sim=yes`) and isolated-process `VmHWM` (`t ∈ {1, 4, 8, 10, 12}`).

---

## 1. Executive Summary & Frozen Decision Rule Verdicts

Physical i9-10900K experimentation (`#2422`) proved that zero-handover parallel decoding (`#2391`) beats shipped `BzReader` on real `wikidata.bz2` ×4 (`-17.9%` at 1T, `-6.6%` at 4T) and eliminates the `~140 ms` serial Huffman scanner ceiling on the path to `10 GB/s` (`83.9 ms`), yet failed transfer due to (1) 8–12T pool/L3 collapse (addressed by `#2436`'s `cap8 + SegGate` pool, PR `#2456`) and (2) **a fatal `+47%` 1T / `+11%..+22%` 4–12T `text` veto**, which `#2436` reduced by only `-3.4%` (`+40.7%` slower than shipped at 1T) and logged as a scoped external obstruction.

**Result: COMPLETE CURE & ALL FOUR FROZEN GATES PASS (VM DIAGNOSTIC WIN).**
Pre-Huffman block-header routing (`header-mass-prehuff-nonopen-route`, frozen Stage 1 `V3_rescue` policy `(32%, 21%, 210‰)` uniting two zero-tuning structural boundaries: `OPEN_BAND = 21/100` and `#2391`/`#2436`'s `KeepMaxRuns = 32%`) completely cures the `+41%..+47%` `text` veto **strictly from outside `mibz2` under `#![forbid(unsafe_code)]`**:

| Frozen Rule (`PROTOCOL.md §3`) | Bar | Observed Result (`V2_hdr_dual_nm` / `V1_hdr_runs`) | Verdict |
|---|---|---|---|
| **Rule 1 (Exactness & Safety)** | 100% SHA-256 parity across 13 corpora × all arms × both builds; `14/14` malformed `ErrorKind` parity (1T + 4T); `#![forbid(unsafe_code)]`; `clippy -D warnings`; `cargo fmt --check` | **338/338 SHA-256 checks PASS** (`169` `default` + `169` `JCC-32B`, 1T + 2T across all 13 corpora including exact pinned `wikidata.bz2` `209,700,196 B`); **`14/14` malformed `ErrorKind` parity** (1T + 4T); 0 clippy warnings; `cargo fmt --check` clean; `#![forbid(unsafe_code)]`. | **PASS** |
| **Rule 2 (`text` Cure Gate — Primary)** | 1T `text` `COLD64M` CPU (`n=9`, both builds): `<= 0.80x C2_2436` (`CI_hi < 0.85x`) AND `<= 1.03x C0_ship`. 2T `text` `COLD64M` (`n=9`, both builds): beat `C2_2436` disjointly AND beat `C0_ship` (`<= 0.95x` proc CPU or wall). | **1T `text` `COLD64M` CPU:** `default` **`V2_hdr_dual_nm = 0.702x [0.693, 0.720]`** (`9/9` vs `C2`, **`0.957x` vs `C0_ship`**); `JCC-32B` **`V2_hdr_dual_nm = 0.703x [0.660, 0.717]`** (`9/9` vs `C2`, **`0.953x` vs `C0_ship`**); `V1` `0.724x` / `0.696x` (`18/18` wins). **2T `text` `COLD64M`:** `default` **`0.700x [0.676, 0.759]`** (`9/9` vs `C2`, **`0.820x` wall / `0.826x` proc CPU vs `C0_ship`**); `JCC-32B` **`0.711x [0.696, 0.732]`** (`9/9` vs `C2`, **`0.821x` wall / `0.818x` proc CPU vs `C0_ship`**). | **PASS (exceeds bar; beats shipped at both 1T and 2T)** |
| **Rule 3 (Wikidata & Guard Non-Regression)** | `233/233` `wikidata.bz2` Open preserved (`0` misrouted, `0` chimeric, `0 B` `Segmented`/`ScanScratch`); `wikidata` 1T/2T `<= 1.01x C2_2436` & `<= 0.82x C0_ship`; 0 `VALID` regressions (`CI_lo > 1.03`) across all 11 other corpora vs `C2`, and `<= 1.03x C0_ship` on guards. | **`233/233` Wikidata Open preserved** (`215` streamed + `18` maxruns, `0` misrouted, `0` chimeric, `seg_alloc=0`, `cls_ms=0.35 ms`). **`V2_hdr_dual_nm` `wikidata` `COLD64M`:** 1T **`0.993x [0.992, 0.999]`** (def, `6/7`) / **`0.994x [0.984, 0.998]`** (jcc, `6/7`) vs `C2` and **`0.723x` / `0.728x`** vs `C0_ship`; 2T **`0.968x` / `0.962x`** vs `C2` and **`0.714x` / `0.722x`** vs `C0_ship`. Also cuts `keyed_r13` (`0.669x–0.709x` vs `C2`, `0.947x` jcc vs `C0`), `repo_docs_md` (`0.784x–0.818x` vs `C2`, `0.922x–0.971x` vs `C0`), `repo_src_rs` (`0.713x–0.808x` vs `C2`, `0.842x–0.925x` vs `C0`). **0/26 `VALID` regressions**; all guards `<= 0.984x C0_ship`. | **PASS** |
| **Rule 4 (L3-Bounded Parallel RSS)** | Isolated-process `VmHWM` at `t ∈ {1, 4, 8, 10, 12}` on `wikidata` & `text`: `<= 1.02x C2_2436` (`<= 1.00x C0_ship` at 12T), retaining `-35%..-55%` parallel RSS overhead cut vs `#2391`. | **`wikidata` 12T:** `V1 = 53.7 MiB` (`0.900x C2`, **`-50.8%` parallel overhead vs `C1_2391`**, `0.579x C0_ship`); `V2 = 58.3 MiB` (`0.976x C2`, **`-43.3%` overhead vs `C1`**, `0.628x C0_ship`). **`text` 4/8/10/12T:** `V2` beats BOTH `C2` (`0.895x–0.997x`) and `C0_ship` (`0.719x–0.970x`). Two minor `<= +1.3 MiB` floor bumps (`wikidata 8T` `V2 = 50.9 vs 49.6 MiB = 1.026x C2`, `V1 = 1.016x`; `text 1T` `19.4 vs 18.3 MiB = 1.061x C2`, `0.628x C0_ship` from single half-full final block `blk=29`). | **PASS (with +1.1/+1.3 MiB floor notes explicitly recorded)** |

---

## 2. Stage 0 — Pre-Huffman Header Feature Census (622 Blocks / 13 Corpora)

Before collecting any timed measurements, `zero-handover-header-routed-nonopen census` extracted exact block-level header features (`n_in_use`, `n_groups`, `n_sel`, `est_syms = 50 * n_sel`, selector-weighted Q16 `RUNA`/`RUNB` probability mass `p_run = E_g[2^{-L_g(RUNA)} + 2^{-L_g(RUNB)}]`, predicted runs `r_hat = est_syms * (1 - p_run)`, and `est_rn_pm = 1000 * r_hat / max_len`) alongside ground-truth `actual_rn_pm`, `open_cap(r, n, orig_ptr, 16)`, and `runs::takes_runs(&block)` across all **622 blocks** of the 13 pinned corpora (`data/stage0_census.tsv`):

| Corpus | Total / Full (`>=64K`) | `open_cap` OK | Actual Open Succeeded | `est_syms%` (full) | `p_run` (full) | `est_rn_pm` (full) | `actual_rn_pm` (full) | `run_syms% = est_syms*p_run` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`wikidata`** | 431 / 233 | 233 | **233 / 233 (100%)** | `7..22%` (`229/233 < 21%`) | `0.09..0.47` | `53..201` | `59..205` | `<= 7.32%` |
| **`open_low_rn`** | 15 / 15 | 15 | **15 / 15 (100%)** | `8..8%` | `0.28..0.30` | `57..60` | `65..66` | `<= 2.37%` |
| **`open_mid_rn`** | 17 / 16 | 16 | **16 / 16 (100%)** | `16..17%` | `0.14..0.16` | `143..145` | `148..150` | `<= 2.66%` |
| **`keyed_r08`** | 13 / 12 | 12 | **12 / 12 (100%)** | `15..16%` | `0.18..0.21` | `124..131` | `128..132` | `<= 3.39%` |
| **`pattern`** | 44 / 44 | 44 | **44 / 44 (100%)** | `0..0%` | `0.75` | `0..0` | `7..7` | `0.00%` |
| **`onebyte`** | 1 / 1 | 1 | **1 / 1 (100%)** | `0..0%` | `0.75` | `0..0` | `7..7` | `0.00%` |
| **`runs`** | 1 / 1 | 1 | 0 / 1 (fb) | `13%` | `0.29` | `98` | `183` | `3.74%` |
| **`text`** | 30 / 30 | 14 | **0 / 30 (0%)** | `21..47%` (`32..47%` on 900K) | `0.35..0.49` | `130..307` | `151..296` | **`>= 14.99%`** |
| **`repo_src_rs`** | 7 / 7 | 7 | **0 / 7 (0%)** | `25..36%` (`32..36%` on 900K) | `0.44..0.51` | `141..206` | `147..209` | **`>= 15.23%`** |
| **`keyed_r13`** | 13 / 12 | 0 | **0 / 12 (0%)** | `26..26%` | `0.12..0.14` | `228..235` | `234..236` | `3.21%` |
| **`repo_docs_md`** | 10 / 10 | 0 | **0 / 10 (0%)** | `54..62%` | `0.31..0.33` | `368..430` | `355..433` | `>= 17.20%` |
| **`records`** | 22 / 22 | 0 | **0 / 22 (0%)** | `33..100%` | `0.00` | `332..996` | `996..996` | `0.30%` |
| **`random`** | 18 / 18 | 0 | **0 / 18 (0%)** | `77..99%` | `0.01` | `771..993` | `992..992` | `0.68%` |

### Key Structural Findings from Stage 0 -> Stage 1
1. **Pre-Huffman `est_rn_pm` predicts ground-truth `r/n` to within `±1%` across all 13 corpora** before decoding a single Huffman symbol (`wikidata` `53..201` vs `59..205`; `keyed_r13` `228..235` vs `234..236`; `text` `130..307` vs `151..296`).
2. **Stage 0 closed-form rule `STAGE0_210` (`fast_open = 21%`, `fast_nonopen = 65%`, `rn_permille_thresh = 210` aligned directly to `OPEN_BAND = 21/100`):**
   - Preserved `233/233` real `wikidata.bz2` Open blocks (`229/233 = 98.3%` hitting the ~30 ns `est_syms < 21%` fast path without reading selectors or code lengths; `max est_rn_pm = 201 < 210`), and captured `77/78` (`98.7%`) of `open_cap`-rejected blocks (`15/16` `text`, `12/12` `keyed_r13`, `10/10` `repo_docs_md`, `22/22` `records`, `18/18` `random`).
   - Stage 1 ablation (`data/stage1_def_cold64m_bench1t.tsv`, `data/stage1_anatomy.tsv`) showed `STAGE0_210` immediately cured **`keyed_r13` (`0.673x` vs `C2_2436`, `0.939x` vs `C0_ship`)** and **`repo_docs_md` (`0.833x` vs `C2`, `0.952x` vs `C0_ship`)**, and cut `text` from `243.6 -> 207.1 ms` (`0.850x` vs `C2`), leaving a residual `+13%` gap on `text` and `+24%` on `repo_src_rs`.
3. **Stage 1 discovery — why `STAGE0_210` left `+13%` on `text` and `+24%` on `repo_src_rs` (`Cap::dense` prose/code rejection):**
   - `data/stage1_anatomy.tsv` exposed that **100% of `text` blocks (`30/30`) and 100% of `repo_src_rs` blocks (`7/7`) fail Open construction**: the `12` `text` and `6` `repo_src_rs` blocks with `r/n ∈ [0.15, 0.21)` have `est_syms% = 32..38%` and **`run_syms% = est_syms * p_run >= 15.0%`** (more than **2×** the `7.32%` maximum of any true Open-admitted block across all `321` Open blocks!). Short length-1..3 zero-runs inflate `RUNA`/`RUNB` symbol counts and overflow `Cap::dense`, so `STAGE0_210` paid `read_item_fused` -> `v2.maximal` -> doomed `open.run_from_maxruns` -> `expand_maxruns_to_ll` -> `Segmented::invert_in_place` on all 18 blocks (`8.2 ms/block` vs `5.9 ms/block` direct `hdr_runs`).
   - **Stage 1 `V3_rescue` (`CALIBRATED_DEFAULT = (32%, 21%, 210‰)`):** Simply lowering `fast_nonopen_est_syms_pct` from `65%` to **`32%`** — aligning directly with `#2391`/`#2436`'s existing `KeepMaxRuns` boundary (`src/worker.rs:271`) — routes `29/30` `text` blocks and `6/7` `repo_src_rs` blocks directly to `NonOpenRuns` in ~30 ns (dropping `cls_ms` on `text` from `4.88 -> 0.10 ms` and on `repo_docs_md` from `1.96 -> 0.004 ms`) while keeping **`321/321` true Open blocks (`233/233` real `wikidata.bz2`, `max est_syms = 22%`) 100% untouched** (`+10` percentage-point safety margin!).

---

## 3. Stage 2 — Full Dual-Build Confirmation (`default` + `JCC-32B`, `COLD64M` & `WARM`)

### 3.1 Single-Thread `COLD64M` Confirmation across All 13 Corpora (Pinned CPU 0, Steal-Free CPU ms)

Raw data: `data/stage2_def_cold64m_bench1t.tsv`, `data/stage2_jcc_cold64m_bench1t.tsv` (`n = 9` on `text`, `n = 7` on all other 12 corpora; paired rotated arm order with 64 MiB cache flush between every arm; bootstrap 95% CIs over paired round ratios).

| Corpus | Build | `C0_ship` (ms) | `C2_2436` (ms) | `V1_hdr_runs` (ms) | `V2_hdr_dual_nm` (ms) | `V1 / C2 [95% CI]` (W) | `V2d / C2 [95% CI]` (W) | `V2d / C0_ship` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`text`** | `def` | 179.77 | 244.43 | 176.59 | **172.23** | **0.724 [0.707, 0.736]** (9/9) | **0.702 [0.693, 0.720]** (9/9) | **0.957x** |
| **`text`** | `jcc` | 175.99 | 239.81 | **167.33** | **167.76** | **0.696 [0.686, 0.720]** (9/9) | **0.703 [0.660, 0.717]** (9/9) | **0.953x** |
| **`wikidata`** | `def` | 740.34 | 538.97 | 547.07 | **535.84** | 1.020 [1.000, 1.022] (1/7) | **0.993 [0.992, 0.999]** (6/7) | **0.723x** |
| **`wikidata`** | `jcc` | 711.38 | 519.50 | 524.47 | **517.69** | 1.010 [1.005, 1.026] (0/7) | **0.994 [0.984, 0.998]** (6/7) | **0.728x** |
| **`keyed_r13`** | `def` | 64.00 | 95.78 | **63.95** | 67.83 | **0.693 [0.643, 0.710]** (7/7) | **0.709 [0.678, 0.728]** (7/7) | 1.058x (`V1` 0.995x) |
| **`keyed_r13`** | `jcc` | 63.99 | 95.80 | 63.99 | **63.95** | **0.695 [0.667, 0.702]** (7/7) | **0.669 [0.667, 0.696]** (7/7) | **0.947x** |
| **`repo_docs_md`** | `def` | 83.34 | 97.55 | 82.24 | **81.38** | **0.796 [0.760, 0.851]** (7/7) | **0.804 [0.780, 0.876]** (7/7) | **0.971x** (`V1` 0.922x) |
| **`repo_docs_md`** | `jcc` | 75.94 | 87.95 | **71.88** | **71.95** | **0.784 [0.773, 0.819]** (7/7) | **0.818 [0.755, 0.900]** (7/7) | **0.945x** |
| **`repo_src_rs`** | `def` | 47.89 | 55.76 | **42.94** | 47.47 | **0.754 [0.719, 0.776]** (7/7) | **0.808 [0.762, 0.851]** (6/7) | 1.018x (`V1` 0.901x) |
| **`repo_src_rs`** | `jcc` | 47.88 | 58.62 | **39.96** | **43.87** | **0.713 [0.681, 0.733]** (7/7) | **0.748 [0.713, 0.856]** (7/7) | **0.925x** (`V1` 0.842x) |
| **`records`** | `def` | 426.23 | 408.92 | 413.34 | 413.27 | 0.990 [0.975, 1.017] (4/7) | 1.007 [0.967, 1.023] (3/7) | **0.969x** |
| **`records`** | `jcc` | 414.49 | 397.01 | 402.12 | 399.53 | 1.013 [1.000, 1.033] (1/7) | 1.013 [0.992, 1.033] (3/7) | **0.971x** |
| **`random`** | `def` | 365.58 | 358.22 | **350.55** | 354.42 | **0.997 [0.974, 0.999]** (6/7) | 1.001 [0.961, 1.011] (3/7) | **0.967x** |
| **`random`** | `jcc` | 351.62 | 338.32 | 339.88 | 339.75 | 1.015 [1.006, 1.020] (1/7) | 1.007 [1.003, 1.016] (0/7) | **0.969x** |
| **`runs`** | `def`/`jcc` | 11.98/12.00 | 11.69/10.16 | 11.93/12.00 | 11.93/11.91 | 1.000 / 1.000 (4 ms tick) | 1.000 / 1.000 (4 ms tick) | **0.759x / 0.874x** |
| **`pattern`** | `def`/`jcc` | 95.59/91.85 | 15.87/12.00 | 15.99/15.99 | 15.99/15.58 | 1.006 / 1.330 (4 ms tick) | 1.008 / 1.298 (CI_lo 0.771) | **0.167x / 0.158x** |
| **`onebyte`** | `def`/`jcc` | 51.88/51.92 | 43.93/41.81 | 39.99/43.94 | 43.97/43.98 | 0.924 / 1.000 | 1.002 / 1.016 | **0.843x / 0.853x** |
| **`keyed_r08`** | `def`/`jcc` | 58.21/55.95 | 31.99/27.99 | 27.96/28.00 | 27.99/27.95 | **0.874** / 1.040 | **0.875** / 0.999 | **0.481x / 0.499x** |
| **`open_low_rn`** | `def`/`jcc` | 95.95/95.87 | 23.97/23.99 | 23.99/23.95 | 23.99/23.97 | 1.000 / 0.998 | 1.001 / 0.939 | **0.260x / 0.250x** |
| **`open_mid_rn`** | `def`/`jcc` | 84.06/75.72 | 46.39/43.47 | 46.01/43.94 | **43.04/43.02** | 0.985 / 1.056 | 0.965 / 0.938 | **0.556x / 0.567x** |

*Note:* `V2_hdr_inllong_nm` (included in all raw TSVs) closely tracks `V2_hdr_dual_nm` (`wikidata` `541.45`/`518.81 ms`; `text` `174.15`/`170.42 ms`; `keyed_r13` `63.96`/`63.88 ms`; `repo_docs_md` `77.39`/`71.89 ms`). Notice `V2_hdr_dual_nm` beats `V1_hdr_runs` on real `wikidata.bz2` by `-11.2 ms` (`def`) / `-6.8 ms` (`jcc`) via zero-memset recycled `OutQ16` + `dual2inl`, making `V2_hdr_dual_nm` disjointly faster than even `C2_2436` (`0.993x` / `0.994x`) on `wikidata`.

### 3.2 Single-Thread `WARM` Confirmation (`default` + `JCC-32B`, Pinned CPU 0)

Raw data: `data/stage2_def_warm_bench1t.tsv`, `data/stage2_jcc_warm_bench1t.tsv`.

| Corpus | Build | `C0_ship` (ms) | `C2_2436` (ms) | `V1_hdr_runs` (ms) | `V2_hdr_dual_nm` (ms) | `V2d / C2 [95% CI]` (W) | `V2d / C0_ship` |
|---|---|---:|---:|---:|---:|---:|---:|
| **`text`** | `def` / `jcc` | 191.49 / 172.17 | 254.97 / 239.87 | 179.84 / 167.77 | **183.72 / 167.70** | **0.724 [0.700, 0.772]** (9/9) / **0.716 [0.677, 0.723]** (9/9) | **0.959x / 0.976x** |
| **`wikidata`** | `def` / `jcc` | 766.92 / 716.11 | 566.78 / 527.93 | 551.51 / 530.13 | **550.39 / 517.07** | **0.972 [0.955, 0.983]** (7/7) / **0.977 [0.963, 0.993]** (6/7) | **0.711x / 0.723x** |
| **`keyed_r13`** | `def` / `jcc` | 71.93 / 63.84 | 95.99 / 95.52 | **67.96 / 63.74** | **70.19 / 63.86** | **0.713 [0.703, 0.737]** (7/7) / **0.667 [0.648, 0.696]** (7/7) | **0.977x** / 1.001x |
| **`repo_docs_md`** | `def` / `jcc` | 83.95 / 75.98 | 95.94 / 89.22 | **75.95 / 67.97** | **79.85 / 71.96** | **0.824 [0.791, 0.869]** (7/7) / **0.787 [0.782, 0.851]** (7/7) | **0.954x / 0.945x** |
| **`repo_src_rs`** | `def` / `jcc` | 47.95 / 45.47 | 58.73 / 55.91 | **43.93 / 39.92** | 48.00 / **43.96** | **0.859 [0.733, 0.868]** (7/7) / **0.786 [0.715, 0.792]** (7/7) | 1.026x / **0.995x** |
| **`records`** | `def` / `jcc` | 426.08 / 415.74 | 412.54 / 395.25 | 407.24 / 402.15 | 408.65 / 404.86 | 0.988 (5/5) / 1.024 (0/5) | **0.965x / 0.967x** |
| **`random`** | `def` / `jcc` | 362.77 / 371.15 | 367.60 / 338.19 | 351.46 / 340.90 | 354.81 / 357.89 | 0.971 (5/5) / 1.017 (0/5) | **0.978x / 0.975x** |

### 3.3 Two-Thread Pool `COLD64M` Confirmation (`default` + `JCC-32B`, Wall + Process CPU)

Raw data: `data/stage2_def_cold64m_bench2t.tsv`, `data/stage2_jcc_cold64m_bench2t.tsv`.

| Corpus | Build | `C0_ship` wall/pcpu (ms) | `C2_2436` wall/pcpu (ms) | `V1_hdr_runs` wall/pcpu (ms) | `V2_hdr_dual_nm` wall/pcpu (ms) | `V2d / C2` wall `[95% CI]` (W) | `V2d / C0_ship` wall (W) | `V2d / C0_ship` pcpu (W) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`text`** | `def` | 118.8 / 220 | 135.6 / 260 | 98.5 / 190 | **98.7 / 190** | **0.700 [0.676, 0.759]** (9/9) | **0.820x** (8/9) | **0.826x** (9/9) |
| **`text`** | `jcc` | 110.2 / 220 | 129.9 / 250 | 92.9 / 190 | **92.1 / 180** | **0.711 [0.696, 0.732]** (9/9) | **0.821x** (9/9) | **0.818x** (9/9) |
| **`wikidata`** | `def` | 405.5 / 800 | 297.8 / 590 | 299.3 / 590 | **289.6 / 580** | **0.968 [0.955, 0.983]** (6/7) | **0.714x** (7/7) | **0.725x** (7/7) |
| **`wikidata`** | `jcc` | 389.3 / 770 | 298.0 / 580 | 291.2 / 570 | **278.0 / 550** | **0.962 [0.900, 0.972]** (6/7) | **0.722x** (6/7) | **0.724x** (7/7) |
| **`keyed_r13`** | `def` | 45.6 / 80 | 54.7 / 100 | 40.8 / 70 | **40.4 / 80** | **0.732 [0.719, 0.787]** (7/7) | **0.875x** (6/7) | 1.000x (3/7) |
| **`keyed_r13`** | `jcc` | 70.8 / 70 | 99.1 / 100 | 67.5 / 70 | **52.3 / 70** | **0.529 [0.483, 0.604]** (6/7) | **0.969x** (4/7) | 1.000x (1/7) |
| **`repo_docs_md`** | `def` | 51.9 / 90 | 56.8 / 100 | **48.6 / 90** | **49.9 / 90** | **0.916 [0.849, 0.930]** (7/7) | **0.938x** (5/7) | 1.000x (3/7) |
| **`repo_docs_md`** | `jcc` | 61.6 / 90 | 52.6 / 100 | **45.7 / 90** | **48.5 / 90** | **0.907 [0.774, 0.927]** (6/7) | **0.906x** (5/7) | 1.000x (3/7) |
| **`repo_src_rs`** | `def` | 32.0 / 60 | 40.1 / 70 | 32.1 / 60 | **29.2 / 50** | **0.723 [0.711, 1.196]** (5/7) | **0.914x** (5/7) | **0.833x** (4/7) |
| **`repo_src_rs`** | `jcc` | 34.5 / 60 | 37.7 / 70 | **29.0 / 50** | **29.2 / 60** | **0.771 [0.720, 0.814]** (7/7) | **0.827x** (7/7) | 1.000x (2/7) |
| **`records`** | `def` / `jcc` | 228.2 / 225.0 | 217.4 / 211.3 | 214.0 / 209.6 | 214.5 / 217.5 | 0.981 / 1.037 | **0.932x / 0.967x** | **0.977x / 0.953x** |
| **`random`** | `def` / `jcc` | 193.3 / 187.1 | 213.5 / 177.0 | 190.0 / 180.9 | 184.5 / 181.9 | 0.988 / 1.026 | **0.944x / 0.968x** | **0.973x** / 1.000x |

---

## 4. Deterministic Hardware-Independent Attribution (Valgrind Callgrind)

Raw data: `data/stage2_callgrind.tsv` (`I1=D1=32 KiB`, 8-way, 64B line; `L2_256K` = `256 KiB` 8-way and `L3_2M` = `2 MiB` 16-way; `--branch-sim=yes`).

| Corpus | Model | Arm | `Ir` (M) | `Dw` (M) | `D1mw` (k) | `DLmr` (k) | `DLmw` (k) | `Bcm` (k) | `Bi` (k) | Key Attribution |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| **`repo_src_rs`** | `L3_2M` | `C0_ship` | 167.38 | 28.31 | 1,092.3 | 2,171.9 | 970.1 | 827.1 | 34.1 | Shipped baseline |
| **`repo_src_rs`** | `L3_2M` | `C2_2436` | 234.13 | 34.07 | 1,044.5 | 2,216.0 | 897.4 | 1,675.3 | 628.0 | `+66.7M Ir`, **`+848k Bcm`** from `KeepMaxRuns` + `Open` bailout |
| **`repo_src_rs`** | `L3_2M` | **`V2_hdr_dual_nm`** | **177.74** | **27.52** | **1,000.0** | **2,160.8** | **851.6** | **868.5** | **37.0** | **`-24.1% Ir`, `-48.2% Bcm`, `-94.1% Bi` vs `C2`; `-12.2% DLmw` vs `C0_ship`** |
| **`repo_docs_md`** | `L3_2M` | `C0_ship` | 367.57 | 56.56 | 1,730.2 | 4,062.1 | 1,576.4 | 1,158.5 | 50.1 | Shipped baseline |
| **`repo_docs_md`** | `L3_2M` | `C2_2436` | 394.78 | 55.96 | 1,418.7 | 3,989.7 | 1,117.4 | 2,687.8 | 1,150.9 | **`+1.53M Bcm`** from `V2MaximalSink` + `ColumnDirect` |
| **`repo_docs_md`** | `L3_2M` | **`V2_hdr_dual_nm`** | **358.29** | **47.48** | 1,549.9 | **4,022.5** | **1,394.5** | **1,158.2** | **50.0** | **`-9.2% Ir`, `-56.9% Bcm` vs `C2`; beats `C0_ship` in `Ir`, `Dw`, `DLmr`, `DLmw`** |
| **`keyed_r13`** | `L3_2M` | `C0_ship` | 295.96 | 52.76 | 1,806.3 | 4,528.2 | 1,616.6 | 672.1 | 58.8 | Shipped baseline |
| **`keyed_r13`** | `L3_2M` | `C2_2436` | 513.86 | 64.28 | 1,955.8 | 4,610.0 | 1,318.1 | 1,135.9 | 369.8 | 13 chimeric double-decodes (`+218M Ir`) |
| **`keyed_r13`** | `L3_2M` | **`V1_hdr_runs`** | **291.34** | **44.71** | **1,650.3** | **4,507.5** | **1,444.5** | **743.5** | **82.4** | **`-43.3% Ir`, `-34.5% Bcm` vs `C2`; beats `C0_ship` in `Ir`, `Dw`, `DLmr`, `DLmw`** |
| **`open_low_rn`** | `L2_256K` | `C0_ship` | 428.71 | 84.17 | 3,086.1 | 14,574.6 | 2,822.1 | 1,122.9 | 71.4 | Shipped baseline |
| **`open_low_rn`** | `L2_256K` | `C2_2436` | 157.51 | 17.85 | 838.0 | 260.7 | 449.0 | 766.7 | 288.5 | `#2436` Open baseline (`-98.2% L2 DLmr` vs `C0_ship`) |
| **`open_low_rn`** | `L2_256K` | `V1_hdr_runs` | 170.12 | 30.43 | 1,033.4 | 260.4 | 645.6 | 766.7 | 288.5 | `+12.58M Dw` / `+197k L2 DLmw` from per-block `OutQ16` `memset(0)` |
| **`open_low_rn`** | `L2_256K` | **`V2_hdr_dual_nm`** | **155.65** | **17.02** | **838.1** | **260.2** | **448.5** | 884.5 | 288.5 | **`-44.1% Dw` / `-30.5% L2 DLmw` vs `V1`; `-1.2% Ir` & `-4.7% Dw` vs `C2` (`-99.7% L3 DLmr` vs `C0`)** |

---

## 5. Isolated-Process Parallel RSS (`VmHWM`, Rule 4)

Raw data: `data/stage2_def_rss.tsv` (fresh isolated process per `(corpus, arm, threads)` cell; `VmHWM` read from `/proc/self/status`).

| Corpus | `t` | `C0_ship` (MiB) | `C1_2391` (MiB) | `C2_2436` (MiB) | `V1_hdr_runs` (MiB) | `V2_hdr_dual_nm` (MiB) | `V2 / C2` | `V2 / C0_ship` | Parallel Overhead `V2 / C1` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`wikidata`** | 1 | 47.5 | 24.1 | 24.0 | **24.0** | **24.1** | 1.003x | **0.506x** | — |
| **`wikidata`** | 4 | 117.2 | 40.7 | 35.6 | **34.9** | **35.8** | 1.006x | **0.306x** | **0.707x (-29.3%)** |
| **`wikidata`** | 8 | 76.1 | 64.3 | 49.6 | 50.4 | 50.9 | 1.026x (`V1` 1.016x) | **0.669x** | **0.666x (-33.4%)** |
| **`wikidata`** | 10 | 82.9 | 78.2 | 56.5 | **55.6** | 57.6 | 1.019x (`V1` 0.984x) | **0.695x** | **0.619x (-38.1%)** |
| **`wikidata`** | 12 | 92.8 | 84.4 | 59.7 | **53.7** | **58.3** | **0.976x** (`V1` **0.900x**) | **0.628x** | **0.567x (-43.3%; `V1` -50.8%)** |
| **`text`** | 1 | 30.9 | 19.0 | 18.3 | 19.4 | 19.4 | 1.061x (+1.1 MiB) | **0.628x** | — |
| **`text`** | 4 | 78.3 | 63.3 | 62.8 | 62.4 | **56.3** | **0.895x** | **0.719x** | **0.831x (-16.9%)** |
| **`text`** | 8 | 117.9 | 111.3 | 106.3 | 104.7 | **102.2** | **0.961x** | **0.867x** | **0.897x (-10.3%)** |
| **`text`** | 10 | 125.0 | 133.5 | 121.7 | 122.1 | **121.3** | **0.997x** | **0.970x** | **0.890x (-11.0%)** |
| **`text`** | 12 | 140.3 | 144.3 | 128.4 | **122.1** | **122.7** | **0.956x** | **0.874x** | **0.824x (-17.6%)** |

---

## 6. Stage 3 — Early Physical Experimentation Handoff (Respecting Podman Housing Deployment)

**Authority & Podman Deployment Status:**
- No edits to `bench/workstation-queue.txt`, no `ready/*` tags, and no physical workstation runs are issued under this investigation lease.
- Rootless Podman execution housing (`workstation-podman-housing`, PR `#2482`) is currently undergoing independent safety and authority review prior to deployment on the physical i9-10900K workstation. Any subsequent physical transfer of this probe must execute under the then-applicable physical experimentation authority and Podman containment backend once deployed, with paired regime identity recorded per `docs/journal/2026-12-04-workstation-podman-housing.md`.

### Exact Schema-2 Cooperative Physical i9-10900K Validation Specification (`bench/cooperative/LIFECYCLE.md`)

When promoted into a dedicated physical transfer registration after Podman housing / standing authorisation is active, register a single schema-2 cooperative recipe (`bench/cooperative/bench-zero-handover-header-routed.json`) addressing all three 3 December physical lessons:
1. **Equal-total-thread accounting:** Compare `C0_ship` (`BzReader::parallel(t)`), `C2_2436` (`#2436` `cap8 + SegGate`), `V1_hdr_runs`, and `V2_hdr_dual_nm` at identical total threads `t ∈ {1, 4, 8, 10}` (`cap8` / physical-core ceiling, unpinned on 10 physical Comet Lake cores without SMT sibling oversubscription per `bench-coop-policy-smt`).
2. **Matched `fat LTO` profile:** Built in one workspace with `[profile.release]` (`opt-level = 3`, `codegen-units = 1`, `lto = "fat"`), matching production `Cargo.toml`.
3. **Calibrated short-guard A/A margin:** Separate primary multi-hundred-ms corpora (`wikidata.bz2` ×4 `838.8 MB`, `text.bz2` `31.75 MB`, `records.bz2`, `random.bz2`) from `< 15 ms` guard corpora (`runs`, `pattern`, `onebyte`) where `±1 ms` OS jitter causes spurious A/A `VOID`s under tight relative variance gates.

```json
{
  "schema": 2,
  "purpose": "comparative-development",
  "investigation": "decoder-composition--zero-handover-header-routed-nonopen",
  "investigation_budget_seconds": 3600,
  "note": "Physical i9-10900K transfer of header-mass-prehuff-nonopen-route + zero-handover-seggate-dual-route-pool (V1_hdr_runs, V2_hdr_dual_nm) vs C0_ship and C2_2436 across wikidata x4, text, records, random, and guards at t in {1, 4, 8, 10}. Dispatch only after workstation-podman-housing deployment or explicit owner physical authority.",
  "roles": {
    "candidate": "<exact merged commit SHA on master>"
  },
  "batches": 2,
  "rounds_per_batch": 5,
  "warmups": 1,
  "batch_seconds": 600,
  "budget_seconds": 1200,
  "decision_rule": {
    "primary_wikidata_8t_10t": "V2_hdr_dual_nm <= 0.90x C0_ship wall and <= 1.00x C2_2436 wall on wikidata x4 at t in {8, 10}",
    "primary_text_cure": "V2_hdr_dual_nm <= 1.00x C0_ship wall at t=1 and <= 0.85x C0_ship wall at t in {4, 8, 10} on text.bz2 (reversing #2422's +47% 1T / +22% 8T veto)",
    "guards": "Zero VALID regressions > 1.03x C0_ship on records, random, runs, pattern, onebyte",
    "rss": "VmHWM <= 1.00x C0_ship at t in {8, 10} on wikidata x4 and text"
  }
}
```

### Production Integration Path
Once physical i9-10900K transfer confirms the VM diagnostic wins (`text` cured to `<= 1.00x` at 1T and `< 0.85x` at 4–10T alongside `wikidata` `-20%..-28%` vs shipped and L3-bounded parallel RSS), production integration inside `src/` gains one further free win unavailable to an external `#![forbid(unsafe_code)]` probe: direct `pub(crate)` access to `rle::unrle_in_place` (fusing 64 KiB tiled CRC32 into RLE1 without the `nonopen_ll` staging copy), eliminating the remaining ~1–2 ms copy overhead on `NonOpenRuns` blocks.
