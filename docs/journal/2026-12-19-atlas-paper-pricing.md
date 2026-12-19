# Pricing the Permutation Atlas on Paper

*19 December 2026. Research study only — zero `src/` edits and zero `frontier/atlas/catalog.json` edits. Follows owner direction from `docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md` and the Rank-3 amendment targeting `-25%` to `-40%` retained rows `m` at `C_add / S_m <= 0.35–0.50×`, ranked by predicted `10t_par_fused` wall time. Built directly on the merged cost planner (`#3759`: `research/cost-map/plan.py`, `research/cost-map/calibrate_i9.py`, `research/cost-map/results/i9-prices.json`, `docs/journal/2026-12-19-cost-planner.md`), `research/cost-map/` (`#3756`), `research/lean-bwt/LeanBwt/Cost.lean`, `frontier/atlas/`, and physical i9-10900K evidence on `origin/evidence`. Base commit `7d1b5da3a` (`origin/master`), performance-input fingerprint `6f3ff39d2f3e68c10dcf957a921405e42d3821eab685c2537af0b5b056c05c21`. Extended planner and unified price table live in `research/cost-map/`; search harnesses, micro-kernels, and 233-block datasets live in `research/atlas-pricing/`.*

---

## Summary

1. **Unified i9-10900K price table & planner extensions (`research/cost-map/{calibrate_i9.py,plan.py,results/i9-prices.json}`):** Rather than maintaining a parallel price list, we extended `#3759`'s calibrated `research/cost-map/results/i9-prices.json` directly with `"atlas_primitives"` (45 primitive operations spanning sequential reads/writes/copies, random hops across L1/L2/L3/DRAM and Open's 8-lane chase, word copies at 16/32/64 B and long exits, L2/L3 elimination steps, inline and cold `put`s, interval intersections, wavefront rank ops, radix passes, row conjugation, direct bigram contraction, monotonic `F`-bucket 1-hop wiring, branch mispredictions, and front/back-end primitives, each with physical i9 source and confidence) and extended `research/cost-map/plan.py` with `extra_ops_x1` primitive pricing, exact set-associative chase miss overrides, Rank-3 gate evaluation (`m` cut 25–40%, `C_add / S_m <= 0.35–0.50×`), and `plan.py atlas-rank --mode 10t_par_fused` (`python3 research/cost-map/test_plan.py`: 7/7 pass).
2. **Calibration (`research/atlas-pricing/calibrate.py`):** Expressing the current production Open decoder as an atlas product (`counts × prices` over the 233 Open Wikidata blocks, `209.70 MB`) reproduces `#3759`'s measured physical i9 21-run stage medians to **`1.011×`** on 1T direct decode (**273.27 ms** paper vs **270.23 ms** measured; atlas scope `pass1 + induction + wiring + chase + spelling`: **156.31 ms** vs **153.25 ms**, **`1.020×`**), **`1.004×`** on 10T streaming core-time (**252.58 ms** vs **251.59 ms**), and **`R² = 0.974–0.976`** (`r = 0.987–0.988`, 10T `1.010×` with `medAPE = 2.68%`) per block against `distillate-i9` `m3`. On the 116 held-out blocks used by historical atlas receipts, current production Open (`C0 = 42.48 ms`, `E0 = 37.17 ms`, **`C0 + E0 = 79.65 ms`** on i9 1T) is **`1.41×` faster** than November's research `ctrl_open_fwd_4lane` (`112.06 ms` measured on i9), shrinking every target's constructor budget by `32.4 ms`.
3. **Retrospective (`research/atlas-pricing/retrospective.py`):** Repricing 14 historical atlas products and 11 constructor receipts matches direct physical i9 measurements (`v4d` **236.1 vs 236.2 ms**, `wf0` **245.0 vs 245.0 ms**, `wf1` **220.0 vs 221.5 ms**) and VM-scaled receipts (`0.91–1.02×`). Every historical online constructor loses heavily on `10t_par_fused` (`170.7–270.8 ms` wall = `4.91–3.10 GB/s` vs baseline `110.04 ms` = `7.62 GB/s`). Eight naive-vs-measured disagreements are diagnosed to their exact missing count or price.
4. **Rank-3 `m`-cutting search and full `10t_par_fused` ranking (`64` evaluated candidates across `9` families, all verified 233/233 exact on `corpora/wikidata.bz2`):**
   - **Target:** Cut retained rows `m` by **25–40%** (`26.57M → 15.9M..19.9M`) with added construction CPU **`<= 0.35–0.50×`** the `m`-side saving (`S_m ≈ 85–145 ms` on ×4, requiring **`<= 1.0–1.9 ns` per eliminated row** on 10T).
   - **All 36 `WordIET` row-selection policies** (per-byte asymmetric `LIMIT[L]` and `LIMIT[F]`, `(L,F)` bigram-pair elimination up to `-40.6% m`, self-loops `L == F`, width windows, thick-adjacent runs, per-block adaptive `LIMIT`): **Zero clear `10t_par_fused` baseline (`110.04 ms`).** Every policy is strictly dominated by global `LIMIT` (`C_add / S_m = 1.46×` at `L=12` up to `16.08×`), establishing the **`WordIET` Pareto Law**: each added strip pays `~55–65 ns` of 10T CPU nearly independent of width `w`, so cost per eliminated row scales as `~60 ns / w`.
   - **All 17 non-`WordIET` direct literal-bigram & `F`-bucket contractions** (Max-Cut bipartite `A → B` static/per-block independent 2-byte literals `-19.9% m`; hot-byte chain contractions `K=4..16` up to `-21.8% m`; zero-chain 4 B/row monotonic-stream `F`-bucket 1-hop skip `K=1..24` peaking at `-12.5% m` with 100% standard Open speller; plus full-chain `F`-bucket skip hitting `-37.2% m`, `L2 = 14.3%`, `0.50×` chase at `K=7`): **All measured in standalone Rust micro-kernels (233/233 exact) and all fail Rank 3 (`C_add / S_m = 4.83× to 665×`, `122.3–169.3 ms` wall).** Post-wiring contraction pays `4.46 ns/row` on random `next`/`new_id` lookups, while even zero-`new_id` monotonic-stream `F`-bucket skipping breaks `wire_forward_flat_q`'s 8-wide AVX2 `vpor` loop (`0.185 ns/row`) into `+1.1..+4.1 ns/row` scalar branching.
   - **Alternating 2-step literal-pair oracle (`D_alt_2step_lit_oracle`):** Ranks **#1 overall** (`-38.1% m`, `L2 = 13.2%`, `S_m = +129.4 ms` CPU on ×4, **`96.24 ms` wall = `8.72 GB/s`**), quantifying the exact prize of a zero-strip, zero-random-lookup `-35..38%` `m` cut (`+1.10 GB/s` on `10t_par_fused` before microarch kernels).
   - **Non-`m`-cutting atlas candidates:** Row relabelling (`R1`–`R6`: `0 ms` chase saving vs `648 ms` ×4 conjugation; `R8` oracle ceiling `100.89 ms` = `8.31 GB/s`, `5.6–7.4×` below conjugation cost), word-length cap (`W_max = 16 B`: `+36.9% m`, `117.12 ms`), and inline slot widening (`INLINE = 32/64`: micro-kernel killed at `110.53 / 111.39 ms` AVX2 and `1.050× / 1.212×` slower SSE2, physically confirming `#3759` §4.2).
5. **Prototyping and i9 queue decision:** **Zero realizable candidates beat shipped `Open (LIMIT = 16)` (`110.04 ms`, `7.62 GB/s`) or clear the Rank-3 gate (`C_add / S_m <= 0.35–0.50×`). Zero prototypes are built in `src/` and zero i9 runs are queued.**

---

## 1. Unified i9-10900K Primitive Operation Price List (Extension to `#3759`)

All stage-level and implementation-level prices (with 95% CIs across 21 timing runs at `5.294 GHz` 1T / `4.881 GHz` 10T) come directly from `#3759`'s [`research/cost-map/results/i9-prices.json`](../../research/cost-map/results/i9-prices.json). We extended [`research/cost-map/calibrate_i9.py`](../../research/cost-map/calibrate_i9.py) to emit `"atlas_primitives"` inside `i9-prices.json` (inspectable via `python3 research/cost-map/plan.py prices --primitives`):

| Primitive | Unit | 1T (ns) | 10T (ns) | Primary physical i9 source | Confidence |
|---|---|---:|---:|---|---|
| `seq_read_l1l2_byte` | byte (L1/L2 scan) | `0.005` | `0.006` | Skylake 2×32 B/cyc load ports; cross-checked vs `settle-crc` & `#3759` CRC (`0.0481 ns/B`) | MEDIUM |
| `seq_read_dram_byte` | byte (DRAM stream) | `0.0475` | `0.3035` core (`0.0303` wall) | `i9-bandwidth-budget` (`e86a167b`): 21.07 GB/s 1T, 32.95 GB/s 10T | HIGH |
| `seq_write_dram_byte` | byte (DRAM store) | `0.0596` | `0.6196` core (`0.0620` wall) | `i9-bandwidth-budget` (`e86a167b`): 16.79 GB/s 1T, 16.14 GB/s 10T | HIGH |
| `seq_memcpy_dram_byte` | byte (DRAM memcpy) | `0.0282` | `0.3069` core (`0.0307` wall) | `i9-bandwidth-budget` (`e86a167b`): 35.42 GB/s 1T, 32.58 GB/s 10T | HIGH |
| `rand_hop_l1_32k` | 1-lane dep load (`<= 32 KiB`) | `0.944` | `1.024` | Skylake 5-cyc L1d load-to-use at `5.294 / 4.881 GHz` | MEDIUM |
| `rand_hop_l2_128k` | 1-lane dep load (`128 KiB` L2) | `2.270` | `3.910` | `distillate-i9` `m2` (`i9-l3-curve.tsv`, `k=1` and `k=10`) | HIGH |
| `rand_hop_l3_1m` / `2m` / `4m` | 1-lane dep load (`1 / 2 / 4 MiB` L3) | `10.32` / `11.02` / `11.34` | `21.27` / `24.55` / `33.50` | `distillate-i9` `m2` (`i9-l3-curve.tsv`, `k=1` and `k=10`) | HIGH |
| `rand_hop_dram_64m` | 1-lane dep load (`64 MiB` DRAM) | `78.71` | `87.83` | `distillate-i9` `m2`; corroborated by `i9-bw-budget` `chase1` (`81.0 ns`) | HIGH |
| `rand_hop_dram_4lane` | 4-lane DRAM line chase | `21.55` | `46.55` core | `i9-bandwidth-budget` `chase4`: 2.97 GB/s 1T, 13.75 GB/s 10T | HIGH |
| `rand_hop_mlp_open_l1/l2/l3` | Open 8-lane hop (L1 / L2 / L3) | `0.60` / `1.15` / `4.05` | `0.67` / `1.33` / `4.45` | `#3759` `chase_or_walk` 21-run median + `footprint-233.tsv` (`62.2/22.7/15.1%`) | HIGH |
| `word_copy_le16` | short word copy (`<= 16 B`) | `0.48` | `0.52` | `#3759` `spelling` & `#3733` `T0`/`T5` (`1.85` cyc RThroughput) | HIGH |
| `word_copy_long_exit` | `LONG` word (`> 16 B`, mean `99.8 B`) | `15.67` | `14.11` | `#3759` / `distillate-i9` `m3` 3-term OLS (`R² = 0.9883` 1T, `0.9838` 10T) | HIGH |
| `word_copy_le32_avx2` / `le64` | 32B / 64B inline slot (AVX2; SSE2) | `0.66` (`0.85`) / `0.90` (`1.35`) | `0.72` / `1.02` | Measured in `inline_width_kernel.rs` (233 blocks, 15 rounds) | MEDIUM |
| `elim_step_l2_prod` / `v6` | L2 `WordIET.step` (excl. `put`) | `5.70` / `4.15` | `6.19` / `4.50` | `#3733` `A` (`9.62 ns`) & `V6` (`7.03 ns`) + `cost-map` steps/puts split | HIGH |
| `elim_step_l3_v4d` | L3 `WordIET.step` (`1.56 MiB` arena) | `9.39` | `18.00` | `wavefront-column-runs` (`data/i9/`): `v4d` `prop` 70% / `12.00M` steps | HIGH |
| `put_inline_le16` / `cold_gt16` / `byte` | `FlatSlice::put` (`<=16 B` / `>16 B` / `/B`) | `5.13` / `12.5` / `0.085` | `5.55` / `13.8` / `0.095` | `#3733` `A` & `B→V1` outlining delta + `cost-map` VM regression × `0.446` | HIGH / MED |
| `elim_construct_strip` / `seal_band` | strip init / sealed band (+ `long`) | `10.34` / `8.60` (`+17.0`) | `11.54` / `9.30` (`+18.5`) | `#3759` Table 1.1 (`18.44%` construct) + `cost-map` VM `elim_seal` × `0.43` | HIGH / MED |
| `wire_row` / `wire_band` | wiring per row / per band | `0.185` / `7.50` | `0.214` / `8.65` | `#3759` `wiring` (`10.35` / `12.02 ms`) + `cost-map` `m+bands` OLS (`R² = 0.984`) | HIGH |
| `interval_isect` | thin-run vs dst-band intersection | `6.40` | `7.40` | `BandBipartite` `v2` (`7.184M` isect, Haswell VM) × `0.417` | MEDIUM |
| `rank_wavefront_op` | wavefront rank + `F`-band shift (nat / base) | `3.70` (`5.05`) | `5.20` | `wavefront-column-runs` (`data/i9/`): `wf1` `166.5` nat / `214.2` base / `44.6M` | HIGH |
| `hash_intern_word` | word DAG expand + hash intern | `65.00` | `75.00` | `wavefront-column-runs` (`data/i9/`): `v4d` `mat` (`~48.3 ms / 741.5k` bands) | MEDIUM |
| `radix_pass_4b` / `8b` | 1 counting-sort pass (4B / 8B, L2/L3) | `2.10` / `2.85` | `2.90` / `4.10` | `sort-gather-vs-chase` + `BandBipartite` `bsort` scaled to i9 | MEDIUM |
| `conjugate_row_4b_l3` | `new_edges[σ[i]] = code \| σ[next[i]]` | `4.20` | `6.10` | Measured in `atlas-search-harness` (`247–348 ms` VM × `0.45`) | MEDIUM |
| `direct_bigram_contract_row` | post-wiring literal-bigram contract+compact | `4.01` | `4.46` | Measured in `rank3_row_search.rs` (`277.6 ms` VM, matched 8L-chase scale) | MEDIUM |
| `fbucket_1hop_wire_row_k10` | scalar super-interval `F`-bucket skip wire (`K=10`) | `3.49` | `4.05` | Measured in `fbucket_1hop_kernel.rs` (`+316.4 ms` VM over `35.3 ms` AVX2 wire) | MEDIUM |
| `branch_miss` | 1 mispredicted branch flush | `3.36` | `3.65` | `bench-branch-misprediction-i9` (`P6 → PB6`: `-726.7k` misses saved `-2.44 ms`) | HIGH |
| `huff_sym` / `mtf_run` | front-end symbol / MTF run | `1.270` / `1.683` | `1.449` / `1.880` | `#3759` `i9-prices.json` 21-run medians | HIGH |
| `pass1_thin` / `thick` / `zero` | pass-1 thin / thick / out-zero | `0.80` / `11.2` / `0.045/B` | `0.86` / `12.1` / `0.045/B` | `hot-loop-chain-pass1` + `#3759` `pass1` | HIGH / MED |
| `settle_l1_byte` / `rle1` / `crc` | L1 fused settle / unfused RLE1 / CRC | `0.088` / `0.227` / `0.048` | `0.095` / `0.250` / `0.061` | `#3759` `i9-prices.json` 21-run medians | HIGH |

---

## 2. Calibration: Current Decoder as an Atlas Product

Running `python3 research/atlas-pricing/calibrate.py` directly against `research/cost-map/results/i9-prices.json` (`#3759`, divided by 4 from Wikidata ×4 to 1× = 233 Open blocks, `209.70 MB`):

### 2.1 Aggregate stage calibration (233 Open Wikidata blocks = 1× Wikidata)

| Stage | Atlas role | 1T Direct Paper (ms) | 1T Direct Meas (`#3759`, ms) | Ratio | 10T Stream Paper (core-ms) | 10T Stream Meas (`#3759`, core-ms) | Ratio |
|---|---|---:|---:|---:|---:|---:|---:|
| `huffman_scan` | none | 31.72 | 31.73 | 1.000 | 36.18 | 36.19 | 1.000 |
| `mtf_rle2` | minor (256-elem) | 27.47 | 27.48 | 1.000 | 30.68 | 30.69 | 1.000 |
| `pass1` | constructor edge | 29.40 | 29.67 | 0.991 | 30.94 | 30.57 | 1.012 |
| `induction` | **constructor** | 43.20 | 42.32 | 1.021 | 47.18 | 47.26 | 0.998 |
| &nbsp;&nbsp;(`construct` / `elim` / `seal`) | | (`7.80` / `26.46` / `8.94`) | (`elim` kernel A `25.67`) | | | | |
| `wiring` | **constructor** | 11.12 | 10.35 | 1.074 | 12.85 | 12.02 | 1.069 |
| `chase_or_walk` | **consumer** | 33.07 | 33.24 | 0.995 | 36.91 | 36.94 | 0.999 |
| `spelling` / `spell_settle` | **consumer** (+ settle) | 39.51 | 37.67 | 1.049 | 57.83 | 57.91 | 0.999 |
| `rle1` / `crc` (unfused 1T) | none | 47.69 / 10.09 | 47.68 / 10.09 | 1.000 | *(fused)* | *(fused)* | — |
| **Atlas scope (`C0 + E0`)** | **pass1..spelling** | **156.31** | **153.25** | **1.020** | **165.79** *(excl. settle)* | **164.78** *(est.)* | **1.006** |
| **Total pipeline** | **all stages** | **273.27** | **270.23** | **1.011** | **252.58** | **251.59** | **1.004** |

- **Per-block `distillate-i9` `m3` (`settled_walk`, 233 Open blocks):**
  - `10T`: paper **95.11 ms** vs measured min **94.19 ms** (**1.010×**, `r = 0.9867`, `R² = 0.9736`, `RMSE = 17.5 µs`, `medAPE = 2.68%`).
  - `1T`: paper **91.39 ms** vs measured min **83.44 ms** (**1.095×**, `r = 0.9879`, `R² = 0.9760`; ~8 ms gap from warm single-block repeats without evacuation).
- **Held-out 116-block baseline shift (`wikidata[117..233]`, `104.40 MB`):** Current prod Open (`C0 = 42.48 ms`, `E0 = 37.17 ms`, **`C0 + E0 = 79.65 ms`** on i9 1T) is **`1.41×` faster** than November's `ctrl_open_fwd_4lane` (`112.06 ms` measured on i9), shrinking every target's constructor budget `Cmax = C0 + E0 - E - g` by **32.4 ms**.

---

## 3. Retrospective Repricing of Existing Atlas Products and Constructors

Using `research/atlas-pricing/retrospective.py` (backed by `plan.py` and `i9-prices.json`, with quiet-Haswell-VM → i9-10900K scale `0.430×` calibrated on identical 116-block runs of `ctrl_open_fwd_4lane` and `v4d_endpoint_direct7`):

### 3.1 Prebuilt products and online constructors (116 held-out blocks, i9 1T, `g = 2.70 ms`)

| Receipt / Target | Visits (`m`) | Paper `E` (i9 1T) | Direct i9 `E` (or VM×0.43) | Paper `Cmax` | Best Online Paper `C` (Direct i9) | `C+E` / prod Open |
|---|---:|---:|---:|---:|---:|---:|
| `prod_open_narrow_8l` (control) | 13,525,480 | 37.17 ms | — | 39.78 ms | `C0 = 42.48 ms` | `1.00×` |
| `f1a` (`inl16`, 1L) / `BandBipartite v2` / `v9` | 4,534,061 | 19.15 ms | (17.24 ms) | 57.39 ms | `219.31` / `104.33 ms` (`v9` nat) | **`3.20×` / `1.76×`** |
| `f1b` (`unb`, 1L) / `f4a` (`unb`, 4L) | 2,779,132 | 15.82 / 13.44 ms | (12.02 / 11.13 ms) | 60.72 / 63.10 ms | none (offline RePair) | — |
| `f3c` (`edge12`, 76.2% 1-use ceiling) | 1,225,446 | 11.78 ms† | (6.98 ms) | 64.76 ms | none (transcript ceiling) | — |
| `top-3gram-edge-1l` / `edge-4l` / `band-d2` | 2,832,044 | 16.92 / 15.13† / 27.13 | (14.25 / 21.08 / 25.00) | 59.6 / 61.4 / 49.4 | — | — |
| `top-3gram-flat-c16` / `direct64` / `csr32` | 2,832,044 | 13.71 / 14.55† / 12.70 | (10.65 / 9.09 / 10.04) | 62.8 / 62.0 / 63.8 | — | — |
| **`top-3gram-flat-c32-1l`** (`v0`/`v2`/`v4d`/`v5h`/`v5e`) | 2,832,044 | **12.10 ms** | **11.14 ms** (i9) | **64.44 ms** | `493.6` / `318.3†` / **`236.1 (236.2 i9)`** / `174.6` / `162.0` | **`2.19–6.37×`** |
| **`derived_select_rle_u8`** (`wf0` / `wf1` nat) | 2,832,044 | **13.30 ms** | **13.04 ms** (i9) | **63.24 ms** | **`245.0 (245.0 i9)`** / **`220.0 (221.5 i9)`** | **`3.26×` / `2.94×`** |
| `top-2gram-inline32-4l` | 4,749,592 | 16.66 ms | (15.58 ms) | 59.88 ms | none | — |
| `Open LIMIT 1→0` (233b Δ) / `Zorich Z` (233b) | `-10.85M` / `0` | `-19.86 ms` / `0` | VM `X=8.26` / `1.25× B` | — | `+125.4 ms` (`X=6.31×`) / `29.9 ms†` (`1.28× B`) | **fails / regresses** |

### 3.2 Disagreements diagnosed (`†`: exact missing count or price)

1. **`top-3gram-edge-4l` vs `1l` (`+48%` slower measured vs faster naive):** `98 KiB` edges already fit in 256 KiB L2 (`2.27 ns`); 4 concurrent 37 B word copies thrash 32 KiB L1d and spill dict pointers.
2. **`top-3gram-direct64-c32` warm vs cold (`1.60×` naive warm, `+29%` cold loss):** `195 KiB` edges hit L2 warm, but warm pricing omits **`+7.94 MB` (`+124k` lines) cold DRAM fills** (`~35 ns/line = +4.34 ms` i9, matching `+10.35 ms` Haswell cold loss).
3. **`f3c` (`1.69×` naive):** Co-locating `next` + 12 B inline word removes the dict hop, and `1.23M` visits show heavy L1/L2 skew rather than uniform 424 KiB random hops.
4. **`top3gram v2_back_trie_mlp4` (`117 ms` naive vs `326 ms` i9-scaled):** Counting only `12.03M` singleton backward-LF hops omits **`2,915,453` multi-row internal DFS nodes** (`~69 ns/node = 201 ms`, 62% of `C`).
5. **`top3gram v5b/c/d` (`K=2,4,8`) and `v5f` (`u128` handles):** `K` cursors kill register-hoisted `(x,y,aw,bw,wx,wy)` and multiply L1d misses (`+19%..+27.5%`); `u128` handles double struct width and cache-line traffic (`+8.5%`).
6. **`BandBipartite v9` baseline vs native:** Missing BMI2 (`shlx`/`bzhi`) introduces three `%cl`-contending variable shifts + JCC-32B branch alignment (`+10.9 ms` Haswell).
7. **`wf1_wavefront` baseline vs native on i9 (`270.0` vs `221.5 ms`):** Same `44.6M` rank+LF ops, with a **`+1.35 ns/rank` software popcount surcharge** without hardware `POPCNT` (`+48.6 ms` on i9).
8. **`Zorich batching Z` (`15.8 ms` batch-only vs `29.9 ms` full = `1.28× B`):** Cutting batches `-38.4%` leaves all `1.65M` tape `puts` unchanged, keeps `9.61M` serial `prev` reads (`2.07× V6`), and adds `+1.04M` branch mispredictions (`+3.5 ms` i9).

---

## 4. Rank-3 Search: Cutting Retained Rows `m` by 25–40% (Ranked by `10t_par_fused` Wall Time)

Every atlas product is a choice of which rows `S ⊆ [0..n)` to keep. Under `#3759`'s **`10t_par_fused`** roofline (Wikidata ×4 = `838.80 MB`, baseline `1,058.1 ms` active CPU → **`110.04 ms` wall = `7.62 GB/s`**), `wiring + chase_or_walk + spell_settle` consumes `427.5 ms` CPU (`40.4%`). A Rank-3 candidate cutting `m` by **25–40%** saves **`S_m ≈ 85–145 ms`** CPU on ×4, leaving a construction budget of **`C_add <= 0.35–0.50× S_m` (`<= 30–72 ms` CPU on ×4 = `<= 1.0–1.9 ns` per eliminated row on 10T)**. Lowering `LIMIT` globally below 16 and naive fanout-1 are already ruled out; we include `ref_L12`/`ref_L8`/`ref_L4` only as Pareto reference points.

All 64 candidates were evaluated on all **233 Open Wikidata blocks** (SHA-256 `82f65ace0731...`, `m = 26,567,581`, `n = 209,697,662`), verified **233/233 exact** (with FNV-1a byte-exact hash on every non-`WordIET` speller), simulated on exact i9-10900K set-associative caches (32 KiB 8-way L1d, 256 KiB 4-way L2, 64 B lines), and ranked strictly by **`python3 research/cost-map/plan.py atlas-rank research/atlas-pricing/results/atlas-candidates-10t-par-fused.json --mode 10t_par_fused`**:

### 4.1 Master `10t_par_fused` ranking across all candidate families (Wikidata ×4 = `838.80 MB`)

| Rank | Candidate (`S ⊆ [0..n)` choice / family) | `Δm%` | `S_m` (×4 ms) | `C_add` (×4 ms) | `C_add / S_m` | `10t_par_fused` Wall | `ΔWall` | GB/s | Rank-3 Gate |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | `Direct:D_alt_2step_lit_oracle` *(2-byte literal ceiling)* | `-38.1%` | `+129.4` | `-3.3` | *(oracle)* | **96.24 ms** | `-13.80` | **8.72** | *ORACLE ceiling* |
| 2 | `TARGET-Rank3` *(`-35% m`, `C_add = 25 ms` target)* | `-35.0%` | `+111.0` | `+22.0` | `0.20×` | **100.78 ms** | `-9.26` | **8.32** | *TARGET ref* |
| 3 | `Relabel:R8_oracle_tour` *(exact cycle order)* | `0.0%` | `+88.0` | `0.0` | *(oracle)* | **100.89 ms** | `-9.15` | **8.31** | *ORACLE ceiling* |
| 4 | `REF-microarch: V6b + P6` *(fixed `m` kernels)* | `0.0%` | `+24.3` | `-16.5` | `-0.68×` | **105.80 ms** | `-4.24` | **7.93** | *fixed-`m` ref* |
| 5 | `Hist:top3gram-Cmax-oracle` *(`C = 64.4 ms` break-even)* | `-78.6%` | `+220.9` | `+220.5` | `1.00×` | **110.00 ms** | `-0.04` | **7.63** | *break-even ref* |
| **6** | **`BASE: Open (LIMIT=16, shipped)`** | **`0.0%`** | **`0.0`** | **`0.0`** | **—** | **`110.04 ms`** | **`0.00`** | **`7.62`** | **BASELINE** |
| 7 | `InlineWidth:INLINE=32 (AVX2)` *(micro-kernel)* | `0.0%` | `+19.6` | `+24.3` | `1.24×` | 110.53 ms | `+0.48` | 7.59 | FAIL (KILL) |
| 8 | `InlineWidth:INLINE=64 (AVX2)` *(micro-kernel)* | `0.0%` | `+44.0` | `+57.0` | `1.30×` | 111.39 ms | `+1.35` | 7.53 | FAIL (KILL) |
| 9 | `WordIET:ref_L12` *(Pareto ref)* | `-9.6%` | `+35.1` | `+51.3` | `1.46×` | 111.73 ms | `+1.69` | 7.51 | FAIL |
| 10 | `WordIET:thick_adj_w8_16` *(thick-adjacent `w=8..16`)* | `-5.8%` | `+18.5` | `+36.5` | `1.97×` | 111.91 ms | `+1.87` | 7.50 | FAIL |
| 11 | `WordIET:adaptive_blk_L8_L20` *(heavy-blk `L=8`)* | `-9.1%` | `+31.8` | `+75.5` | `2.37×` | 114.58 ms | `+4.54` | 7.32 | FAIL |
| 12 | `WordIET:L_top4_L4_cold16` *(per-byte `L` `LIMIT`)* | `-5.4%` | `+16.8` | `+65.4` | `3.88×` | 115.09 ms | `+5.05` | 7.29 | FAIL |
| 17 | `WordIET:ref_L8` *(Pareto ref)* | `-23.3%` | `+84.1` | `+151.8` | `1.81×` | 117.09 ms | `+7.05` | 7.16 | FAIL |
| 18 | `WordCap:W_max=16B` *(0 `LONG` exits)* | `+36.9%` | `-58.5` | `+9.6` | — | 117.12 ms | `+7.08` | 7.16 | FAIL |
| 23 | `WordIET:L_top16_L4_cold16` *(top-16 `L`-bytes `L=4`)* | `-14.8%` | `+47.1` | `+158.2` | `3.36×` | 121.59 ms | `+11.55` | 6.90 | FAIL |
| 24 | `WordIET:F_top16_L4_cold16` *(top-16 `F`-bytes `L=4`)* | `-15.5%` | `+53.9` | `+169.0` | `3.13×` | 122.01 ms | `+11.97` | 6.87 | FAIL |
| 26 | `FBucket1Hop:K=1` *(3-segment monotonic wire)* | `-0.1%` | `+0.2` | `+118.0` | `665×` | 122.29 ms | `+12.25` | 6.86 | FAIL |
| 31 | `WordIET:ref_L4` *(Pareto ref, `-35.8% m`)* | `-35.8%` | `+127.8` | `+311.2` | `2.44×` | 129.12 ms | `+19.08` | 6.50 | FAIL |
| 32 | `WordIET:LF_pair_top256_L4` *(top-256 `(L,F)` pairs)* | `-19.9%` | `+70.7` | `+255.3` | `3.61×` | 129.24 ms | `+19.20` | 6.49 | FAIL |
| 34 | `WordIET:self_loop_L0` *(all `L == F` runs)* | `-4.3%` | `+14.5` | `+233.4` | `16.08×` | 132.81 ms | `+22.77` | 6.32 | FAIL |
| 38 | `Direct:D_hot16_chain_all` *(post-wire hot-16 chain)* | `-21.8%` | `+76.9` | `+371.4` | `4.83×` | 140.68 ms | `+30.63` | 5.96 | FAIL |
| 43 | `FBucket1Hop:K=10` *(peak 4B/row `F`-bucket skip)* | `-12.5%` | `+45.2` | `+429.8` | `9.51×` | 150.04 ms | `+40.00` | 5.59 | FAIL |
| 44 | `Direct:D_maxcut_perblk_indep` *(Max-Cut `A→B`)* | `-19.9%` | `+70.9` | `+471.9` | `6.66×` | 151.75 ms | `+41.71` | 5.53 | FAIL |
| 47 | `Direct:D_maxcut_static_indep` *(static Max-Cut)* | `-19.6%` | `+70.1` | `+504.8` | `7.21×` | 155.26 ms | `+45.22` | 5.40 | FAIL |
| 50 | `WordIET:LF_pair_top256_L2` *(top-256 `(L,F)`, `w>=2`)* | `-27.6%` | `+99.6` | `+598.1` | `6.00×` | 161.88 ms | `+51.84` | 5.18 | FAIL |
| 53 | `Hist:BandBipartite-v9 (nat)` | `-16.6%` | `-4.2` | `+579.4` | — | 170.74 ms | `+60.70` | 4.91 | FAIL |
| 55 | `Relabel:R3_band_greedy` *(+ `R1`/`R4` `177.5 ms`)* | `0.0%` | `-0.1` | `+648.2` | — | 177.47 ms | `+67.42` | 4.73 | FAIL |
| 59 | `WordIET:W_elim_2_4_only` *(narrow strips `w=2..4`)* | `-23.4%` | `+79.7` | `+868.7` | `10.90×` | 192.10 ms | `+82.06` | 4.37 | FAIL |
| 60 | `Hist:top3gram-v5e_dir12` *(best online `top-3gram`)* | `-78.6%` | `+220.9` | `+1098.7` | `4.97×` | 201.33 ms | `+91.29` | 4.17 | FAIL |
| 61 | `Hist:top3gram-v5h_surgical` | `-78.6%` | `+220.9` | `+1211.5` | `5.48×` | 213.07 ms | `+103.03` | 3.94 | FAIL |
| 62 | `WordIET:LF_pair_top256_L0` *(top-256 `(L,F)`, `w>=1`)* | `-40.6%` | `+146.3` | `+1366.0` | `9.34×` | 236.90 ms | `+126.86` | 3.54 | FAIL |
| 63 | `Hist:wf1-wavefront (i9 nat)` | `-78.6%` | `+203.3` | `+1633.3` | `8.03×` | 258.76 ms | `+148.72` | 3.24 | FAIL |
| 64 | `Hist:top3gram-v4d (i9 meas)` | `-78.6%` | `+220.9` | `+1766.1` | `8.00×` | 270.75 ms | `+160.71` | 3.10 | FAIL |

*(Full 64-row JSON ranking: [`research/atlas-pricing/results/atlas-ranking-10t-par-fused.json`](../../research/atlas-pricing/results/atlas-ranking-10t-par-fused.json).)*

### 4.2 Four structural laws established across the candidate space

1. **The `WordIET` Pareto Law (`rank3-wordiet-233.tsv`, 36 policies, 233/233 exact):**
   Across every run-selection predicate inside `WordIET` (per-byte `L`-LIMIT, per-byte `F`-LIMIT, `(L,F)` bigram pairs, self-loops `L == F`, width windows, thick-adjacent runs, per-block adaptive `LIMIT`), **global width thresholding `w > LIMIT` strictly dominates every other predicate in `Δsteps / Δm` and `Δstrips / Δm`**:
   - `ref_L12`: `0.231 steps/elim` (`C/S_m = 1.46×`); `ref_L8`: `0.276 steps/elim` (`1.81×`); `ref_L4` (`-35.8% m`): `0.372 steps/elim` (`2.44×`).
   - By contrast, selective predicates that pull in narrow runs pay far more: `L_top16_L4` (`0.420 steps/elim`, `3.36×`), `F_top16_L4` (`0.453`, `3.13×`), `LF_pair_top256_L2` (`-27.6% m`, `0.888 steps/elim`, `6.00×`), `LF_pair_top256_L0` (`-40.6% m`, `1.316 steps/elim`, `9.34×`), `W_elim_2_4_only` (`1.369 steps/elim`, `10.90×`).
   - **Why:** Each strip inserted into `WordIET` costs `~1` strip (`11.5 ns`) + `~3.2–3.5` steps (`36 ns`) + `~0.85` bands (`10 ns` seal + `7 ns` wire) ≈ **`~60–65 ns` of 10T CPU** almost independent of width `w`, while eliminating `w` rows. Cost per eliminated row therefore scales strictly as `~60 ns / w`, so `w = 16` (`~3.75 ns/elim`) is already the break-even frontier against `10t_par_fused`'s `~4.0 ns/row` `m`-side saving.

2. **The Post-Wiring Contraction & Vector-Break Barrier (`rank3-direct-233.tsv` & `fbucket-1hop-233.tsv`, 233/233 exact):**
   Outside `WordIET`, we tested both post-wiring literal-bigram contractions (Max-Cut bipartite `A → B` independent 2-byte literals and hot-`K` chain contractions) AND a zero-`new_id`, zero-chain, 4 B/row monotonic-stream `F`-bucket 1-hop skip fused directly into `wiring` (`fbucket_1hop_kernel.rs`, producing a 100% standard Open `u32` `edges` + `inline16` speller with 0 wide blocks):
   - **Post-wiring contraction (`D_maxcut_perblk_indep` `-19.9% m`, `D_hot16_chain_all` `-21.8% m`):** Must dereference `next[i]` and `new_id[dst]` over `445 KiB` L2/L3 arrays — measured at **`218.8–296.9 ms` VM (`~4.46 ns/row` 10T = `+371..+505 ms` CPU on ×4, `C_add / S_m = 4.83–7.21×`)**, far above the `<= 1.3–1.9 ns/elim` Rank-3 ceiling.
   - **Fused monotonic-stream `F`-bucket 1-hop skip (`FBucket1Hop:K=1..24`):** Replaces `new_id[0..m]` with a 1 KiB super-interval `offset` table and avoids chains via `escape_B`, peaking at `K = 10` (`-12.5% m`, `L2 = 26.1%`, `8L` chase `96.5 → 82.1 ms`). Yet even at **`K = 1`** (3 segments total!), breaking `wire_forward_flat_q`'s auto-vectorized 8-wide AVX2 `vpor` loop (`35.3 ms` VM = `0.185 ns/row` i9) into scalar per-row segment/skip checks explodes wiring from **`35.3 → 121.9 ms` (`+86.6 ms` VM at `K=1`)** and **`351.7 ms` (`+316.4 ms` VM at `K=10`, `C_add / S_m = 9.51×`)**! (Full-chain `F`-bucket skip hit `-37.2% m` and `0.50×` chase at `K=7`, but paid `+637 ms` VM wire+chain cost plus a per-row skip/chain table.)

3. **The Single-Use Conjugation Obstruction (Row Relabelling, `relabel-233.tsv`, 233/233 exact):**
   Static structural orders (`R1_byte_freq`, `R2_byte_greedy_tsp`, `R3_band_greedy`, `R4/R5_radix_next`, `R6_hot_cold_lit`) change 8-lane L1/L2 miss rates (`87.0% / 32.0%`) by `<= 0.4 pp` (`0.0 ms` saving), because a 4-way LRU cache already retains the hottest 4,096 lines regardless of virtual address order and `F`-bucket neighbours share suffix context rather than tour time. Meanwhile, applying a general row conjugation `new_edges[sigma[i]] = code | sigma[next[i]]` costs `246.9 ms` VM (`4.20 ns/row` 1T / `6.10 ns/row` 10T = `+648 ms` CPU on ×4), exceeding the full `R8_oracle_tour` ceiling (`+88.0 ms` CPU on ×4, `0.83 ns/row` 10T) by **`7.4×`** (`5.6×` on 1T) on single-use BWT tours (`LeanBwt.Cost.tourLength_eq_totalWidth_of_singleCycle`).

4. **The Inline-Width Port-4 / L1d Cliff (`INLINE = 32 / 64`, `inline-width-233-{default,native}.tsv`, 233/233 exact):**
   Widening `inline16` to `32 B` / `64 B` cuts `LONG` visits `-27.3%` / `-61.3%`, which naive reuse of `word_copy_le16` predicts as a win. Measuring the new primitives across 15 rotated rounds in `inline_width_kernel.rs` kills both (**`1.050×` / `1.212×` slower in SSE2**; **`0.994×` / `0.992×` in AVX2** erased by `+2.9..3.3 ms` `seal` → `+0.48 / +1.35 ms` wall loss on `10t_par_fused`) from 50%/100% 64B cache-line store splits on all `25.3M` short words plus `2.15×` / `9.4×` dict L1d misses — physically grounding `#3759` §4.2's analytical L1d+width model.

---

## 5. Prototyping Decision and Exact Requirements for a Future Rank-3 Winner

- **Prototypes built / queued on i9:** **None.** Zero realizable candidates beat shipped `Open (LIMIT = 16)` (`110.04 ms`, `7.62 GB/s`) or pass the Rank-3 gate (`-25%..-40% m` with `C_add / S_m <= 0.35–0.50×`).
- **What a future Rank-3 winner MUST look like (narrowed precisely by this study):**
  1. **Target envelope:** Cut `m` by `25–40%` (`S_m = 85–145 ms` CPU on ×4, lifting `10t_par_fused` from `7.62 → 8.3–8.7 GB/s`) while spending **`<= 1.0–1.9 ns` of 10T CPU per eliminated row** (`C_add <= 30–70 ms` on ×4).
  2. **Closed avenues (do not retry without a fundamentally new primitive):**
     - Any `WordIET` run-selection predicate at current `~60 ns/strip` cost (strictly dominated by `w > 16`).
     - Any post-wiring row-level contraction or conjugation over `445 KiB` `edges[0..m]` (`>= 4.0–6.1 ns/row` random gather/scatter).
     - Any scalar per-row branching inside `wire_forward_flat_q` (breaks 8-wide AVX2 `vpor` at `0.185 ns/row`).
     - Sparse-anchor `top-3gram` / `derived-rle` constructors unless end-to-end `C <= 64 ms` on 116 blocks (`<= 5.4 ns/BWT run`, `2.5–3.7×` below current best `v5e`/`v5h`).
  3. **Only remaining open mechanism for Rank 3:** A **SIMD/run-space contraction operating *before* `edges` exists and *without* `WordIET`'s per-strip `~60 ns` arena cost** (or a `>= 4×` algorithmic reduction in `WordIET`'s per-strip cost below its fixed-algorithm `~32 ns` floor). Until such a mechanism is discovered and clears `plan.py atlas-rank --mode 10t_par_fused`, `#3759`'s Ranks 1–2 & 4–7 (parallel scan + fused `spell_settle` `10t_par_fused`, 1T fused `spell_settle`, `V6b`, `P6/T5`, zero-fill-free `pass1`) remain the highest-return engineering work.

---

## 6. Reproducibility and Atlas Receipts

- **Unified price table & extended planner (`#3759` extension):**
  - `python3 research/cost-map/calibrate_i9.py` → `research/cost-map/results/i9-prices.json` (with `"atlas_primitives"`)
  - `python3 research/cost-map/plan.py prices --primitives`
  - `python3 research/cost-map/test_plan.py` (7/7 tests pass)
- **Calibration & retrospective (using `plan.py` + `i9-prices.json`):**
  - `python3 research/atlas-pricing/calibrate.py`
  - `python3 research/atlas-pricing/retrospective.py` → `research/atlas-pricing/retrospective-summary.json`
- **233-block candidate harnesses & micro-kernels (`#![forbid(unsafe_code)]`, `research/atlas-pricing/search-harness/`):**
  - `atlas-search-harness`: `results/{relabel,limit-sweep,wordcap,hotbyte-fold}-233.tsv`
  - `inline_width_kernel`: `results/inline-width-233-{default,native}.tsv`
  - `rank3_row_search`: `results/{rank3-wordiet,rank3-direct}-233.tsv`
  - `fbucket_1hop_kernel`: `results/fbucket-1hop-233.tsv`
- **Master `10t_par_fused` ranking:**
  - `python3 research/atlas-pricing/rank_all_10t_par_fused.py` → `results/{atlas-candidates,atlas-ranking}-10t-par-fused.json` (runs `plan.py atlas-rank --mode 10t_par_fused`)
- **Atlas receipts:** Valuation disposition in `frontier/atlas/valuations/2026-12-19-atlas-paper-pricing.md` (`catalog.json` unchanged per existing valuation rules); product/obstruction pre-screen in `frontier/atlas/products/2026-12-19-atlas-paper-priced-candidates.md`.
