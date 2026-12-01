# Piecewise-linear exact-corrected (PLA) navigation for permutation affine bands and BWT run boundaries

**Targets / levers:**
- Exact maximal contiguous affine-band representation of finite bijections $p : [0, n) \to [0, n)$ (`p(x) = d_j + (x - s_j)` on $I_j = [s_j, s_{j+1})$, `8 B/band`), with optimal $O(B)$ O'Rourke (1981) double-hull $\varepsilon$-PLA recursive predecessor index (`pla_eps8`, `pla_eps16`, `pla_eps32`; `16 B/seg` Q0.32 fixed-point, zero floats, `#![forbid(unsafe_code)]`);
- Matched $O(B)$-space random-access controls (`bsearch_std`, 1-indexed BFS `eytzinger`, byte-matched `uniform_dir_matched`, and `uniform_dir_s6` `dir[x >> 6]`) plus `explicit_u32` (`4n` B);
- Full-block BWT `FL` orbit-walk comparison across `Open` (`wikidata`) and dense non-`Open` (`docs_md`, `src_rs`, `repo_json`) corpora: `pla_eps16_fl` (`9*B + pla` B, zero balancing splits), `uniform_dir_s6_fl` (`9*B + dir` B), Nishimoto-Tabei `d = 2` balanced `move_d2_fl` (`16*(B_bal + 1)` B, `ff_max <= 4`), and `ctrl_dense_bwt_walk` (`mibz2::bwt::walk`, `4n` B).

**Dispositions (strict C2 evaluation against frozen rules in [`registration.md`](../../../research/permutation-product-probes/pla-band-navigation/registration.md)):**
- **Theorems 1, 2, and 3 (Proved & Exhaustively Verified): PASS (`0` failures, `0` quantization splits).**
  1. **Theorem 1 (Band-count symmetry):** $B(p) = B(p^{-1})$ and exact band-image bijection hold on `5,913 / 5,913` exhaustive permutations ($n = 1..=7$).
  2. **Theorem 2 (Optimal $\varepsilon$-PLA worst-case bound & exact tightness):** $1 \le M^*(\varepsilon) \le \lceil B / (2\varepsilon + 2) \rceil$ holds on all `35,478` exhaustive DP optimality checks ($n = 1..=7$, $\varepsilon \in \{1, 2, 4\}$) and `1,000` seeded random DP checks (`200` arrays × `5` $\varepsilon$), and is **attained identically** by the alternating-width sawtooth bijection (`widths = (L, 1, ..., 1)` of period $2\varepsilon + 2$, $L = (2\varepsilon+1)^2 + 1$, bands reversed) across all `712 / 712` constructive cases ($\varepsilon \in \{1, 2, 4, 8, 16, 32, 64\}$, $B \in \{1..=100, 1000, 10000\}$) with `184,700 / 184,700` exact boundary queries and `0` quantization splits.
  3. **Theorem 3 (Fixed-point monotone predecessor window):** `PlaSeg` (`16 B/seg`, Q0.32 fixed-point slope $\in [0, 1)$) guarantees $j \in [\max(0, \hat{y}(x) - \varepsilon - 1), \min(b_k, \hat{y}(x) + \varepsilon)]$ with `0` quantization splits across all `90` Q1 census rows (`150` real BWT blocks + `8` synthetic families × `5` $\varepsilon$), `604,785` exhaustive queries, and 100% bit-exact Q2/Q3 runs.
- **Q1 (Structural compression census of optimal $\varepsilon$-PLA on real BWT run arrays): PASS ON ALL `4 / 4` REAL CORPORA (`fl_runs` AND `lf_runs`, PLUS `top_3gram` RETURN BANDS).**
  At $\varepsilon = 16$, optimal recursive PLA clears both frozen Q1 gates ($B / M^*(16) \ge 100\times$ and median per-block total PLA bytes $\le 32\text{ KiB}$ L1d-resident) on every real corpus with `0` quantization splits:
  - `wikidata` (`r/n = 0.0719`, `116` blocks): `fl_runs` **`152.99x`** (`0.2222x` worst-case, median **`6.02 KiB/blk`**, max `11.25 KiB`, `1.32%` of `8B`); `lf_runs` **`158.07x`** (`5.82 KiB/blk`); `top3_raw` **`166.87x`** (`0.57 KiB/blk`); `top3_bal_d2` **`178.21x`** (`0.61 KiB/blk`);
  - `docs_md` (`r/n = 0.3716`, `13` dense blocks): `fl_runs` **`270.24x`** (`0.1258x` worst-case, median **`19.95 KiB/blk`**, `0.74%` of `8B`); `lf_runs` **`323.31x`** (`16.16 KiB/blk`);
  - `src_rs` (`r/n = 0.2890`, `10` dense blocks): `fl_runs` **`229.01x`** (`0.1485x` worst-case, median **`17.77 KiB/blk`**, `0.88%` of `8B`); `lf_runs` **`263.02x`** (`15.44 KiB/blk`);
  - `repo_json` (`r/n = 0.2806`, `11` dense blocks): `fl_runs` **`219.59x`** (`0.1548x` worst-case, median **`17.59 KiB/blk`**, `0.92%` of `8B`); `lf_runs` **`243.46x`** (`15.77 KiB/blk`).
- **Q2 (Generic $B$-band random-access bijection consumer): STRICT C2 FAIL FOR RECURSIVE PLA — SCOPED CONSUMER OBSTRUCTION FOR RECURSIVE PLA AND POSITIVE `2.0x–3.1x` PREBUILT WITNESS FOR $O(1)$ SHIFT DIRECTORIES (`uniform_dir`).**
  Despite Q1's `153x–323x` structural compression and branchless `cmova` disassembly (`std::slice::partition_point` shared identically across `bsearch_std`, `uniform_dir_*`, and `pla_eps*`), 2–3-level recursive PLA (`pla_eps8/16/32`) **fails Q2 on `0 / 4` real corpora and `0 / 3` synthetic families** across both builds and cache modes:
  - On real `wikidata` (`23.2M` queries): `pla_eps16` takes `66.48 / 66.58 ns/q` base (`65.87 / 65.93 ns/q` native) — **`1.40–1.42x` slower than `bsearch_std`** (`46.96–47.25 ns/q`) and **`2.82–2.95x` slower than byte-matched `uniform_dir_matched`** (`22.60–23.40 ns/q`, using `505 KB` < `pla_eps16`'s `794 KB`!).
  - On dense non-Open `docs_md`, `src_rs`, `repo_json`: `pla_eps16` ties or trails `bsearch_std` (`1.01–1.07x`) and loses **`2.00–2.21x` to byte-matched `uniform_dir_matched`** (`41.1–51.7 ns/q` vs `86.2–104.1 ns/q`, with `uniform_dir_matched` strictly smaller in bytes and `6–7x` faster to build!).
  - Even on single-level synthetic `piecewise_regime_b60` (`9` segments = `144 B`), `pla_eps16` beats `bsearch_std` by `-13.6%` (`39.2–39.8` vs `45.6–46.2 ns/q`), yet byte-matched `uniform_dir_matched` (`132 B`) **still beats `pla_eps16`** (`36.5–37.1 ns/q`).
  - **Positive discovery for generic permutation incubation:** Adding a `0.53%–0.84%` shift directory (`uniform_dir_matched`) cuts random-access $B$-band lookup latency **`2.0x–2.1x`** below `bsearch_std` and `eytzinger` on all 4 real BWT corpora; `uniform_dir_s6` (`dir[x >> 6]`, `2.1%–10.9%` overhead) reaches **`15.08–15.39 ns/q`** on `wikidata` (`3.1x` faster than `bsearch_std`, within `1.77x` of `explicit_u32` at `6.3x` less memory!) and **`34.2–42.4 ns/q`** on dense corpora (`2.4x–2.5x` faster than `bsearch_std`).
- **Q3 (Full-block BWT `FL` orbit walk): STRICT C2 FAIL FOR `pla_eps16_fl` — SCOPED ORBIT-WALK OBSTRUCTION AND EXACT `move_d2_fl` vs `4n` CROSSOVER BOUNDARY.**
  - `pla_eps16_fl` stays strictly below `4n` bytes on all 4 corpora (`0.164x` `4n` on `wikidata`, `0.637x–0.842x` on dense corpora) with `0` balancing splits, but loses decisively on orbit wall time (`86.8–126.5 ns/B` = `3.9x–6.2x` slower than `ctrl_dense_bwt_walk`, `3.8x–8.4x` slower than `move_d2_fl`, and `1.85x–3.45x` slower than `uniform_dir_s6_fl`).
  - **Exact `move_d2_fl` vs `ctrl_dense_bwt_walk` crossover on real BWTs:** On `wikidata` (`r/n = 0.0719`), `move_d2_fl` (`123.56 MB` = `0.296x` `4n`, `+2.85%` balancing splits, `ff_max = 4`) beats `mibz2::bwt::walk` by **`2.14x–2.16x`** (`10.31–10.50` vs `22.08–22.49 ns/B`). On all three dense corpora (`r/n = 0.281–0.372`), `move_d2_fl` exceeds `4n` (`1.173x–1.565x` `4n`) and loses on speed (`1.29x–1.46x` slower), pinning the exact `16 * B_bal < 4n` (`r/n < ~0.238`) space-and-speed boundary for dense BWT move structures.

These are **mathematical proofs and prebuilt structural/consumer measurements on a 2-vCPU Haswell VM only**, not online constructor records, current decoder prices, or i9-10900K evidence. No `src/` or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Operations:**
  1. Generic exact finite bijection `p: [0, n) -> [0, n)` represented by its maximal contiguous affine bands `I_j = [s_j, s_{j+1})`, `p(x) = d_j + (x - s_j)` (arbitrary cycles; bidirectional `p(x)` and `p^{-1}(y)` verified exact);
  2. Exact BWT `FL` orbit emission from `orig_ptr` for length `n`, verified 100% byte-identical to `mibz2::bwt::walk`.
- **Primary sources:** `origin/master` `1331a75f7be66033c9abbcbf79f178c88dccf7f0` (`2026-12-01-kgram-flat-frontier.md`, `docs/journal/2026-11-30-permutation-arxiv-leads/README.md`, `bench/text_knee.py` commit `2fed5f184bf66ddaa50c72779a126dafe7811eef`).
- **Frozen pre-data registration:** commit `0658dac975e63392762da310c836fdfbb7fa9890` ([`registration.md`](../../../research/permutation-product-probes/pla-band-navigation/registration.md), SHA-256 `606c35dc4a0617a6c26ac29eefbd5b83de4e97e1e79ee9132397f0e44bd69446`).
- **Implementation and raw evidence:** commit `6f4e9f4934b621bb207a42d282755252fe7c6a41` ([`pla-band-navigation`](../../../research/permutation-product-probes/pla-band-navigation/), `#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean):
  - `src/main.rs`: SHA-256 `6788832dbbfa768c2bbf2a3efd46b2cad9e48517bf2c551725cb2395d0ac2918`;
  - `Cargo.toml`: SHA-256 `af671c1259ad4f8d0ee83fb915f4b852eb4221814963ddc8ae465493dca085d3`;
  - `data/baseline_q1_census.tsv`: SHA-256 `7223aadb4dabe8f135038f84f5beb6e4b9615d09da9b4ca2e4e87cac8e9b9262` (`90` exact structural rows);
  - `data/baseline_q2_summary.tsv` (Run 2, `6/7` VALID, `src_rs` VOID): SHA-256 `a22c2c7084574e4331888c9850ce1ea57958840afbb7390b378c20da9fb8921e` (`baseline_q2_repeats.tsv` `6deb470d...`, `baseline_q2_run2.log` `b51c5784...`);
  - `data/baseline_run1_partial_void_q2_summary.tsv` (retained Run 1, `6/7` VALID incl. `src_rs` VALID, `wikidata` VOID): SHA-256 `7cc5a7b93fec2e16ec09f678e727cb598a2616b9477e8a539bc64e098e0a7d4e` (`repeats` `544404b9...`, `baseline_q1_q2.log` `10b24d30...`);
  - `data/baseline_q3_summary.tsv` (`4/4` VALID): SHA-256 `86e1c76c67f82a20b0862d2681fb5c8a772a7f8ccc47c5bd0595688a6f37801a` (`repeats` `fcd11c3f...`, `baseline_q3.log` `861243bf...`);
  - `data/native_q2_summary.tsv` (`7/7` VALID): SHA-256 `1ba2120aafa331922d5a66e7d6ea379a979baaf0a5ab0ab23253e3d0f093c7e4` (`repeats` `13626475...`, `native_q2.log` `23170591...`);
  - `data/native_q3_summary.tsv` (`3/4` VALID, `src_rs` cold VOID): SHA-256 `a9987a8642fb90c55a57ff3b97d7056d1a63a93785f998d4aca88aa8af0011d1` (`repeats` `1ea5c46c...`, `native_q3.log` `4d940d07...`).
- **Corpora (all SHA-256 verified before running):**
  - `wikidata.bz2` (rebuilt from `origin/bench-data`): `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`116` held-out primary Open blocks, `104,398,845` B, `r = 7,508,693`, `r/n = 0.0719`, `116/116` Open);
  - `docs_md-base.bz2` (`2fed5f18`): `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks, `11,469,536` B, `r = 4,261,900`, `r/n = 0.3716`, `0/13` Open);
  - `src_rs-base.bz2` (`2fed5f18`): `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks, `8,174,142` B, `r = 2,362,226`, `r/n = 0.2890`, `0/10` Open);
  - `repo_json-base.bz2` (`2fed5f18`): `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks, `9,459,265` B, `r = 2,654,426`, `r/n = 0.2806`, `0/11` Open).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned to CPU 0 (`taskset -c 0`), 7 interleaved order-reversed repeats, Warm + Cold (64 MiB flush), baseline x86-64 and `-C target-cpu=native`.

## Part 1 — Q1 structural compression census (`eps = 16` decision rows + extremal contrast)

All `90` rows (`eps in {4, 8, 16, 32, 64}`) have `quant_splits = 0`. Highlighted $\varepsilon = 16$ rows (frozen Q1 gates: `B / M_leaf >= 100.0` and `med_pla_kib <= 32.0`):

| corpus | array kind | `blocks` | `total_B` | `M_leaf(16)` | `M_all(16)` | **`B / M_leaf`** | `frac_worst` | `pla_total` (KB) | **`med_pla` (KiB/blk)** | `max_pla` (KiB/blk) | `% of 8B` | Q1 gate |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `wikidata` | `fl_runs` | 116 | 7,508,693 | 49,079 | 49,598 | **152.99x** | 0.2222 | 793.6 | **6.02** | 11.25 | 1.32% | **PASS** |
| `wikidata` | `lf_runs` | 116 | 7,508,693 | 47,503 | 48,053 | **158.07x** | 0.2150 | 768.8 | **5.82** | 11.19 | 1.28% | **PASS** |
| `wikidata` | `top3_raw` | 116 | 705,350 | 4,227 | 4,342 | **166.87x** | 0.2032 | 69.5 | **0.57** | 0.86 | 1.23% | **PASS** |
| `wikidata` | `top3_bal_d2` | 116 | 803,891 | 4,511 | 4,626 | **178.21x** | 0.1904 | 74.0 | **0.61** | 0.88 | 1.15% | **PASS** |
| `docs_md` | `fl_runs` | 13 | 4,261,900 | 15,771 | 15,845 | **270.24x** | 0.1258 | 253.5 | **19.95** | 20.94 | 0.74% | **PASS** |
| `docs_md` | `lf_runs` | 13 | 4,261,900 | 13,182 | 13,239 | **323.31x** | 0.1052 | 211.8 | **16.16** | 17.73 | 0.62% | **PASS** |
| `src_rs` | `fl_runs` | 10 | 2,362,226 | 10,315 | 10,353 | **229.01x** | 0.1485 | 165.6 | **17.77** | 17.98 | 0.88% | **PASS** |
| `src_rs` | `lf_runs` | 10 | 2,362,226 | 8,981 | 9,024 | **263.02x** | 0.1293 | 144.4 | **15.44** | 15.94 | 0.76% | **PASS** |
| `repo_json` | `fl_runs` | 11 | 2,654,426 | 12,088 | 12,147 | **219.59x** | 0.1548 | 194.4 | **17.59** | 19.55 | 0.92% | **PASS** |
| `repo_json` | `lf_runs` | 11 | 2,654,426 | 10,903 | 10,960 | **243.46x** | 0.1396 | 175.4 | **15.77** | 17.25 | 0.83% | **PASS** |
| `synth:uniform_b60` | `affine_bands` | 1 | 60,000 | 18 | 19 | 3,333.33x | 0.0102 | 0.30 | 0.30 | 0.30 | 0.06% | ref |
| `synth:zipf_clustered_b60` | `affine_bands` | 1 | 59,998 | 205 | 206 | 292.67x | 0.1161 | 3.30 | 3.22 | 3.22 | 0.69% | ref |
| `synth:piecewise_regime_b60` | `affine_bands` | 1 | 59,998 | 9 | 9 | 6,666.44x | 0.0051 | 0.14 | 0.14 | 0.14 | 0.03% | ref |
| `synth:sawtooth_e16_b60` | `affine_bands` | 1 | 60,000 | 1,765 | 1,766 | 33.99x | **1.0000** | 28.26 | 27.59 | 27.59 | 5.89% | Thm 2 exact |
| `synth:sawtooth_e16_b250` | `affine_bands` | 1 | 250,000 | 7,353 | 7,354 | 34.00x | **1.0000** | 117.66 | 114.91 | 114.91 | 5.88% | Thm 2 exact |

*(At `eps = 32`, `sawtooth_e16_b60` and `sawtooth_e16_b250` collapse abruptly from `1,765` / `7,353` segments to `1` segment — exact phase transition once $\varepsilon$ exceeds the sawtooth amplitude.)*

## Part 2 — Q2 random-access bijection consumer (`p(x)` valid medians, ns/query)

All reported rows below are from `VALID` cells (`max/min <= 1.25` on control `bsearch_std` in both warm and cold; baseline `src_rs` is from retained Run 1 `VALID`, all other baseline rows from Run 2 `VALID`, all 7 native datasets `VALID` in one run):

| dataset (`queries`) | arm | `total_B` (MB) | `idx_B` (KB, `% 8B`) | build ms (base/nat) | base warm (`ns/q`) | base cold (`ns/q`) | nat warm (`ns/q`) | nat cold (`ns/q`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` (`23.2M`) | `explicit_u32` | 417.60 | 0 (0.00%) | 438 / 363 | 8.54 | 8.69 | 8.69 | 8.69 |
| `wikidata` | `bsearch_std` | 60.07 | 0 (0.00%) | 84 / 51 | 46.96 | 47.25 | 46.99 | 47.05 |
| `wikidata` | `eytzinger` | 60.07 | 0.9 (0.00%) | 188 / 113 | 56.42 | 56.47 | 56.28 | 56.65 |
| `wikidata` | **`uniform_dir_matched`** | **60.57** | **505.0 (0.84%)** | **85 / 59** | **22.77** | **22.60** | **23.40** | **22.80** |
| `wikidata` | **`uniform_dir_s6`** | **66.60** | **6,525.6 (10.86%)** | **109 / 68** | **15.08** | **15.27** | **15.39** | **15.19** |
| `wikidata` | `pla_eps16` | 60.86 | 793.6 (1.32%) | 628 / 359 | 66.48 | 66.58 | 65.87 | 65.93 |
| `docs_md` (`2.6M`) | `explicit_u32` | 45.88 | 0 (0.00%) | 43 / 45 | 8.46 | 8.50 | 8.48 | 8.48 |
| `docs_md` | `bsearch_std` | 34.10 | 0 (0.00%) | 33 / 32 | 101.86 | 100.98 | 103.06 | 101.83 |
| `docs_md` | `eytzinger` | 34.10 | 0.1 (0.00%) | 62 / 64 | 104.44 | 104.82 | 107.64 | 107.02 |
| `docs_md` | **`uniform_dir_matched`** | **34.27** | **179.3 (0.53%)** | **32 / 33** | **51.20** | **51.66** | **51.03** | **51.60** |
| `docs_md` | **`uniform_dir_s6`** | **34.81** | **716.9 (2.10%)** | **35 / 39** | **41.96** | **42.38** | **41.92** | **41.26** |
| `docs_md` | `pla_eps16` | 34.35 | 253.5 (0.74%) | 216 / 206 | 102.35 | 102.72 | 104.06 | 103.93 |
| `src_rs` (`2.0M`) | `bsearch_std` | 18.90 | 0 (0.00%) | 18 / 17 | 84.79 | 85.99 | 86.98 | 86.13 |
| `src_rs` | `eytzinger` | 18.90 | 0.1 (0.00%) | 35 / 34 | 81.45 | 82.33 | 81.01 | 81.38 |
| `src_rs` | **`uniform_dir_matched`** | **19.03** | **127.8 (0.68%)** | **18 / 18** | **41.46** | **42.25** | **41.13** | **41.30** |
| `src_rs` | **`uniform_dir_s6`** | **19.41** | **511.0 (2.70%)** | **19 / 19** | **35.03** | **34.96** | **34.22** | **34.22** |
| `src_rs` | `pla_eps16` | 19.06 | 165.6 (0.88%) | 125 / 120 | 86.18 | 86.62 | 86.42 | 87.70 |
| `repo_json` (`2.2M`) | `bsearch_std` | 21.24 | 0 (0.00%) | 20 / 22 | 87.71 | 85.94 | 85.49 | 86.90 |
| `repo_json` | `eytzinger` | 21.24 | 0.1 (0.00%) | 39 / 37 | 87.63 | 89.15 | 89.02 | 89.50 |
| `repo_json` | **`uniform_dir_matched`** | **21.38** | **147.9 (0.70%)** | **20 / 19** | **42.42** | **42.66** | **41.84** | **41.92** |
| `repo_json` | **`uniform_dir_s6`** | **21.83** | **591.3 (2.78%)** | **22 / 22** | **35.43** | **35.14** | **34.76** | **35.34** |
| `repo_json` | `pla_eps16` | 21.43 | 194.4 (0.92%) | 135 / 128 | 90.48 | 90.89 | 90.37 | 92.67 |
| `piecewise_regime_b60` | `bsearch_std` | 0.48 | 0 (0.00%) | 0.2 / 0.2 | 45.67 | 46.09 | 45.61 | 46.16 |
| `piecewise_regime_b60` | **`uniform_dir_matched`** | **0.48** | **0.13 (0.03%)** | **0.1 / 0.1** | **36.54** | **37.06** | **36.70** | **36.52** |
| `piecewise_regime_b60` | `pla_eps16` (1-level, 9 segs) | 0.48 | 0.14 (0.03%) | 2.9 / 2.6 | 39.45 | 39.59 | 39.20 | 39.77 |

*(Full `pla_eps8`, `pla_eps32`, `uniform_b60`, and `zipf_clustered_b60` rows are archived in `data/*_q2_summary.tsv` and `data/*_q2_repeats.tsv`; `pla_eps8` and `pla_eps32` show the same obstruction across all datasets.)*

## Part 3 — Q3 full-block BWT `FL` orbit walk (`150 / 150` blocks exact vs `mibz2::bwt::walk`)

| corpus (`r/n`) | arm | `bands` | `total_B` (MB, **`/ 4n`**) | `ff_max` | build ms (base/nat) | base warm / cold (`ns/B`) | nat warm / cold (`ns/B`) | status |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `wikidata` (`0.0719`) | `ctrl_dense_bwt_walk` | 104.40M | 417.60 (`1.000x`) | 0 | 396 / 374 | 22.08 / 22.38 | 22.49 / 22.32 | VALID/VALID |
| `wikidata` | **`move_d2_fl`** | 7.72M | **123.56 (`0.296x`)** | 4 | 8,346 / 8,462 | **10.31 / 10.39** | **10.39 / 10.50** | VALID/VALID |
| `wikidata` | `pla_eps16_fl` | 7.51M | **68.37 (`0.164x`)** | 0 | 377 / 359 | 86.77 / 86.92 | 87.02 / 86.84 | VALID/VALID |
| `wikidata` | `uniform_dir_s6_fl` | 7.51M | 74.10 (`0.178x`) | 0 | 76 / 78 | 25.17 / 25.18 | 25.21 / 25.21 | VALID/VALID |
| `docs_md` (`0.3716`) | `ctrl_dense_bwt_walk` | 11.47M | 45.88 (`1.000x`) | 0 | 40 / 34 | **22.42 / 22.96** | **23.32 / 22.83** | VALID/VALID |
| `docs_md` | `move_d2_fl` | 4.49M | 71.78 (**`1.565x`**) | 4 | 5,866 / 5,854 | 32.78 / 32.53 | 33.05 / 33.05 | VALID/VALID |
| `docs_md` | `pla_eps16_fl` | 4.26M | 38.61 (`0.842x`) | 0 | 196 / 185 | 126.48 / 125.77 | 126.02 / 126.40 | VALID/VALID |
| `docs_md` | `uniform_dir_s6_fl` | 4.26M | 39.07 (`0.852x`) | 0 | 16 / 17 | 68.18 / 68.06 | 67.81 / 68.37 | VALID/VALID |
| `src_rs` (`0.2890`) | `ctrl_dense_bwt_walk` | 8.17M | 32.70 (`1.000x`) | 0 | 25 / 22 | **21.80 / 22.09** | 22.23 / 22.53\* | VALID/VOID\* |
| `src_rs` | `move_d2_fl` | 2.53M | 40.46 (**`1.237x`**) | 4 | 6,948 / 6,929 | 28.32 / 28.36 | 29.02 / 29.04\* | VALID/VOID\* |
| `src_rs` | `pla_eps16_fl` | 2.36M | 21.43 (`0.655x`) | 0 | 113 / 107 | 112.06 / 111.10 | 113.34 / 113.33\* | VALID/VOID\* |
| `src_rs` | `uniform_dir_s6_fl` | 2.36M | 21.77 (`0.666x`) | 0 | 9 / 9 | 56.41 / 56.15 | 57.99 / 56.89\* | VALID/VOID\* |
| `repo_json` (`0.2806`) | `ctrl_dense_bwt_walk` | 9.46M | 37.84 (`1.000x`) | 0 | 30 / 24 | **17.73 / 17.83** | **18.01 / 18.18** | VALID/VALID |
| `repo_json` | `move_d2_fl` | 2.77M | 44.36 (**`1.173x`**) | 4 | 4,122 / 4,115 | 22.94 / 22.93 | 23.26 / 23.40 | VALID/VALID |
| `repo_json` | `pla_eps16_fl` | 2.65M | 24.08 (`0.637x`) | 0 | 123 / 118 | 109.41 / 108.63 | 110.83 / 110.54 | VALID/VALID |
| `repo_json` | `uniform_dir_s6_fl` | 2.65M | 24.48 (`0.647x`) | 0 | 10 / 10 | 50.44 / 50.53 | 51.05 / 50.52 | VALID/VALID |

*(\*`native` Q3 `src_rs` had a single cold-repeat spike `spread = 2.0528 -> VOID` while baseline `src_rs` is `VALID` at `1.0441 / 1.0632` and medians agree within `2%`.)*

## Mechanisms established and honest caveats

1. **Why Q1 PASSES while Q2/Q3 FAIL for recursive PLA:** Real BWT run arrays are piecewise-smooth enough that optimal $\varepsilon = 16$ PLA compresses `2.4M–7.5M` band boundaries by `153x–323x` into `6–20 KiB/block` (`0.6%–1.3%` of `8B`). Yet because a block still has `400–1,200` leaf segments (`> 16`), recursive PLA requires 2–3 dependent lookup-multiply-shift-clamp-search stages before touching `s[lo..=hi]`. At $n \approx 10^6$, a single direct shift table `dir[x >> shift]` uses **fewer bytes** than recursive PLA (`uniform_dir_matched`), builds `6–10x` faster, avoids all recursion and 64-bit multiply-shift chains, and beats recursive PLA by **`2.0x–2.95x`** and `bsearch_std`/`eytzinger` by **`2.0x–3.1x`**.
2. **Exact space–speed boundary for dense BWT orbit walks:** Neither predecessor-indexed bands (`pla_eps16_fl`, `uniform_dir_s6_fl`) nor `16 B/band` balanced move structures (`move_d2_fl`) beat `mibz2::bwt::walk` (`4n` B) on dense non-Open corpora (`r/n >= 0.28`). `move_d2_fl` wins `2.14x` on `wikidata` (`r/n = 0.072`, `0.296x` `4n`) but crosses above `4n` once `16 * B_bal > 4n` (`r/n > ~0.238`).
3. **Honest caveats:** Prebuilt structural and consumer results on a 2-vCPU Haswell VM only; not an online constructor record, not a current decoder price, and not i9 evidence. Does not rule out single-level flat radix-seeded PLA (eliminating recursive levels by indexing leaf PLA segments via a top shift table) or non-PLA dense structures (e.g. near-Monge contiguous partition objectives or k-step BWT blocks).

## Smallest distinct next questions

1. **For `permutation-compression-incubation`:** Incorporate variable-width $B$-band bijections indexed by an $O(1)$ shift directory (`uniform_dir`, `0.5%–3%` overhead, delivering `2.0x–3.1x` over binary search and Eytzinger with `O(B)` space and Theorem 1 bidirectional symmetry `B(p) = B(p^{-1})`), rather than investing in recursive multi-level PLA for $n \le 10^7$ permutations.
2. **For `permutation-atlas-valuation`:** Audit and import this receipt (Theorems 1–3, Q1 structural PASS, Q2 recursive-PLA obstruction + `uniform_dir` random-access witness, Q3 `move_d2_fl` vs `4n` crossover) into `frontier/atlas/catalog.json` `families`.
3. **For `permutation-product-discovery`:** Either (a) test a **hybrid 1-level radix-seeded PLA** (single direct `dir[x >> s]` into leaf `PlaSeg` + narrow `eps=4/8` window, eliminating recursion) vs `uniform_dir` at matched bytes, or (b) pivot to the remaining untested arXiv lead — **near-Monge contiguous partition violation counts** (`arXiv:2611.34733`) or **generalised de Bruijn / invertible necklace BWT specimens** (`arXiv:2502.12844v4`).
