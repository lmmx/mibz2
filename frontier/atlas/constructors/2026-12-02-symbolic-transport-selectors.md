# Constructor Receipt: Child-Specific Transport Refinement, Symbolic Selector Induction & Discriminated Cost Models

- **Investigation:** `permutation-constructor-golf--symbolic-transport-selectors`
- **Mechanisms:** `child-refinement-prescore-weiner`, `bongard-island-selector-induction`
- **Draws on (exact pins):**
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (#2264)
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (#2257)
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade`
  - Case & Danger (2026), *Understanding is Compression, Problem-Solving is Search, Intuition is Pattern-Matching* (`alexnot` & `alexnot-ode` transferable computational techniques)
- **Frozen pins:**
  - Base `origin/master`: `4506ffb56623d8329729e1c764a0b01cf3031473`
  - Pre-data registration: `3c1399b611ad8a5b32a41c05b03373f0cdf08549` (`registration.md` SHA-256 `dfe57d7d9cb055ecdf39285e1ba0c81a485aa2deb9b07988dc8310ecb4c9af73`)
  - Pre-Stage-2 frozen implementation & Stage 2 challenger specs: `cbc952b5b5bc6284b179a150dc3fca6ab2a85b10`
  - Frozen `#![forbid(unsafe_code)]` binaries (`rustc 1.99.1`, Intel Xeon Haswell 2-vCPU KVM VM, pinned CPU 0):
    - Baseline x86-64: `22343dd2b36decf0b8a7245333e5dd6198dc177fe4931cf5358af4df239a6690`
    - Native (`-C target-cpu=native`): `8d5b5c1389a753db193468107f64e6e3967cad36448c59d6f54e243832146b0e`
  - Corpora SHA-256: `wikidata.bz2` `82f65ace...` (`233` Open blocks; train `[0..20]`, held-out `[117..233]`), `docs_md-base.bz2` `ae6b9f59...` (`13` blocks; train `[0..6]`, held-out `[6..13]`), `src_rs-base.bz2` `dd3329e2...` (`10` blocks; train `[0..5]`, held-out `[5..10]`), `repo_json-base.bz2` `d87064ec...` (`11` blocks; train `[0..5]`, held-out `[5..11]`).
  - Raw archive & manifest: `research/permutation-constructor-probes/symbolic-transport-selectors/data/MANIFEST.sha256` (`20` files, `0` mismatches).

## 1. Exact Mathematical Corollary & Synthetic Witnesses

Proved in [PROOFS.md](../../../research/permutation-constructor-probes/symbolic-transport-selectors/PROOFS.md) and verified exhaustively in `verify_refinement.py` (`data/stage0_verify.txt`):

1. **Theorem 1 (Child-Specific Refinement Identity):** For every finite $L \in \Sigma^n$ ($n \ge 1$, allowing arbitrary cycle decomposition, fixed points, periodic orbits, and wrap-around depth $k \ge 0$), every active word $u$ ($|u| = k$) and every byte $c \in \Sigma$ occurring in $L[I(u)]$, the exact maximal affine segment count of child $c \cdot u$ is
   $$m(c \cdot u) = r_c(I(u)) + h_c(u)$$
   where $r_c(I(u))$ counts maximal $L$-runs of byte $c$ overlapping $I(u)$ and $h_c(u)$ counts interior breakpoints of parent $S(u)$ strictly inside $c$-runs overlapping $I(u)$.
2. **Corollaries 1–5:**
   - **Zero-interior-split certificate (Cor. 1):** $h_c(u) = 0 \iff m(c \cdot u) = r_c(I(u))$.
   - **Sum conservation (Cor. 2):** $\sum_{c \in \Sigma(u)} m(c \cdot u) = r(I(u)) + m(u) - 1 - c_{\text{coinc}}(u)$ (recovers `#2264` Theorem 3).
   - **Non-materialising pre-score (Cor. 3):** A single $O(m(u) + r(I(u)))$ two-pointer sweep over parent segments and $L$-runs using `4 KiB` L1d-resident `[u32; 256]` arrays computes exact $(|I(cu)|, r_c, h_c, m(cu))$ for all children jointly with zero `CompactSeg` writes, allowing symbolic expansion gates $\Phi_{\text{expand}}$ to prune before materialisation.
   - **Labelled interval composition link (Cor. 4):** Each interior hit counted by $h_c(u)$ is an exact breakpoint pulled back under the single-band map $\phi_c$ inside $I(u)$.
   - **Non-monotone subtree $\kappa_{\text{trans}}$ (Cor. 5):** A low-density parent $u$ can spawn a high-density child $c \cdot u$ with $h_c(u) = 0$ (witness `E2`: parent $\kappa(u) = 1.667$, child $\kappa(cu) = 32.0$).
3. **Exhaustive & Synthetic Verification (strictly separated from real-corpus results):**
   - `510` binary $L$ ($n=1..8$): `15,278` parents, `30,484` child checks, `0` failures.
   - `363` ternary wrap-around $L$ ($n=1..5, k \le n+2$): `7,857` parents, `20,487` child checks, `0` failures.
   - `300` seeded multicycle/periodic/run-heavy $L$ ($n \in [8, 128]$): `45,313` parents, `323,796` child checks, `0` failures.
   - `2/2` negative assumption tests confirmed (dropping $h_c(u)$ fails on `21,796` child checks; unclipped $r_c$ fails on `27,828`).
   - Valid single-cycle BWT synthetic witnesses (`data/synthetic_families.json`):
     - `E1a` ($n=136$, `occ=64, r_c=8, h_c=0, m=8`) vs `E1b` ($n=136$, `occ=64, r_c=1, h_c=7, m=8`): matched on $(n, |I(cu)|, m(cu))$, proving `r_c`-only predicates misestimate `E1b`'s segment count by `8x` (`KappaGte:16:1` prunes `E1b` while `RcKappaGte:16:1` keeps it; `HcEqZero`, `HcLteMcRatio:1:2`, `HcLteRcRatio:1:1` cleanly separate `E1a` KEEP vs `E1b` PRUNE).
     - `E2` ($n=112$): parent $\kappa(u)=1.667 \to$ child $\kappa(cu)=32.0$ ($h_c=0$).
     - `E3` ($n=64$, single-defect rotation): $m(0^k) = 1, r_0 = 1, h_0 = 0$ for all $k$, isolating that linear $r_k = k+1$ comes from $k$ singleton defect words rather than splitting $0^k$.

## 2. Transferable Techniques from Case & Danger (2026) — Stage 1 Training Induction Only

All search, selector induction, and cost-model fitting used strictly the training split (`36` real blocks: `wikidata[0..20]`, `docs_md[0..6]`, `src_rs[0..5]`, `repo_json[0..5]`):

1. **Exact $m = r_c + h_c$ census on `2,686,781` training child nodes (`data/stage1_summary.txt`):**
   - `open_train` (`20` `wikidata` blocks): $m_{\text{total}} = 5,264,731 = r_c(3,118,828;\ 59.2\%) + h_c(2,145,903;\ 40.8\%)$; **`76.6%`** (`4,030,474`) of materialized segments are outgroup waste.
   - `dense_train` (`16` dense blocks): $m_{\text{total}} = 36,837,578 = r_c(18,466,857;\ 50.1\%) + h_c(18,370,721;\ 49.9\%)$; **`64.8%`** (`23,874,986`) are outgroup waste, and nearly **half** of all dense fragmentation comes from parent interior transport boundaries $h_c(u)$.
2. **Bongard-style 1–2 clause selector induction + scale-invariant coincidence ratios (`alexnot` `selector_helpers` / `causality`):**
   - Replacing fixed occurrence cutoffs with the scale-invariant ratio `OccPerNRatio:1:4096` (`occ >= n/4096`) yielded:
     - `open_train` #1: `KappaGte:4:1 & OccPerNRatio:1:4096` (`99.76%` offline gain recall, `95.55%` wasted segments pruned before materialisation, `uses_hc=True`).
     - `dense_train` & `joint_train` #1: `OccPerNRatio:1:4096 & Always` (`95.89%` dense / `99.19%` joint gain recall, `92.08%` / `91.20%` wasted segments pruned).
     - `r_c`-only causal ablation (`RcKappaGte:4:1`) pruned only `45.15%` (`open_train`) / `56.70%` (`joint_train`) vs `93.87%` for `KappaGte:4:1`, isolating $h_c(u)$'s causal effect.
3. **5-island execution-guided evolutionary DSL search (`79` exact evaluated programs, `data/stage1_search_trace.tsv`):**
   - Representation switching (`search_parse` transformation-simplicity principle): `joint` converged immediately on `LfHot2` (`0.26–0.28x` unpruned Weiner `CE`), confirming `#2264` Theorem 8 on dense blocks.
   - Niche preservation via islands (`joint`, `open`, `dense`, `pareto_weiner`, `simple`): without `pareto_weiner`, `LfHot2` would eliminate all Weiner programs in Generation 1; instead `pareto_weiner` evolved `FlPrescoreWeiner` from `371.7 ms` (`5.26M` segs) down to `203.6 ms` (`g4_8_bongard_gate`, `587K` segs, `-88.8%`) and `228.6 ms` (`g5_12_bongard_gate`, `957K` segs, `-81.8%`, `96.5%` visit-reduction retention).
4. **Competing symbolic cost-model induction & Bayesian posterior (`alexnot-ode` `add_term`/`drop_term`/`tie_params`, `216` train obs, `data/stage1_cost_models.json`):**
   - `C_ms` top posterior (`P = 57.3%`, 3 params, out-of-model mass `7.8%`):
     $$C_{\text{ms}} = 5.696 \cdot r_M + 20.327 \cdot \text{prescore}_M + 1.386 \cdot \text{base\_writes}_M \quad (\text{train MAPE } 4.86\% \text{ vs } 65.56\% \text{ } n\text{-only})$$
     *Mechanistic insight:* `prescore_M` (`20.3 ns/op`) dominates `C_ms` by `~3.5–4x` over Pass-B `segs_mat_M` (`5.0–6.2 ns/seg` in competing Models #3–#4).
   - `E_ms` top posterior (`P = 49.1%`, **1 tied parameter**, out-of-model mass `6.7%`):
     $$E_{\text{ms}} = 11.193 \cdot (\text{vis\_x\_logD} + \text{vis\_x\_rn}) \quad (\text{train MAPE } 7.63\% \text{ vs } 46.98\% \text{ } n\text{-only})$$
     competing against Model #2 (`P = 22.7%`, 1 tied param): $11.676 \cdot (\text{visits}_M + \text{vis\_x\_rn})$ (`7.95%`).

## 3. Strict C2 Held-Out Confirmation Verdicts (Rules 0, A, B, C, D)

Six challengers derived strictly from Stage 1 were frozen in `data/stage2_frozen_specs.tsv` at commit `cbc952b5` BEFORE executing any held-out binary:
- `s1_occ_ratio_k6`: `FlPrescoreWeiner`, `OccPerNRatio:1:4096 & Always`, `k=6, tau=4, D=1792`
- `s2_bongard_kappa4_k6`: `FlPrescoreWeiner`, `KappaGte:4:1 & OccPerNRatio:1:4096`, `k=6, tau=4, D=1792`
- `s3_island_gain4_k4`: `FlPrescoreWeiner`, `GainMinusSegGte:4:0 & OccPerNRatio:1:4096`, `k=4, tau=64, D=1792`
- `s4_ablation_no_hc`: `FlPrescoreWeiner`, `RcKappaGte:4:1 & OccPerNRatio:1:4096`, `k=6, tau=4, D=1792` (causal partner to `s2`)
- `s5_adaptive_rep`: `AdaptiveDispatch:160` (`s3` for $r/n \le 0.16$, `LfHot2` for $r/n > 0.16$)
- `s6_island_gain6_k3`: `FlPrescoreWeiner`, `GainMinusSegGte:6:0 & OccPerNRatio:1:4096`, `k=3, tau=64, D=1792`

### Disposition Summary (`data/stage2_audit.txt`)

- **Rule 0 (Exactness): PASS (`0` failures).** `100%` byte-exact against `mibz2::bwt::walk` across all finite tests (`510` binary, `363` ternary, `300` multicycle), Rust unit tests (`cargo test --release` up to $n=4096$), `4` synthetic families, `150/150` real blocks, and `24/24` synthetic guard blocks on both frozen binaries.
- **Rule A (`>= 50%` seg cut AND `>= 2.0x` `C` speedup vs `ctrl_v4_weiner_k6` AND `>= 95%` visit-reduction retention on Open + all 3 dense held-out corpora): PARTIAL / STRICT FAIL on simultaneous conjunction — EXPLAINED BY SCOPED OBSTRUCTION.**
  - *Segment cut (`>= 50%`):* **PASS (`6/6` challengers across `4/4` held-out corpora):** `s1_occ_ratio_k6` cuts `64.5%` (`wikidata_heldout`), `62.4%` (`docs_md_heldout`), `60.5%` (`src_rs_heldout`), `63.3%` (`repo_json_heldout`); `s2`/`s3`/`s6` cut `77.2–89.8%` on Open and `95.7–99.8%` on dense.
  - *Visit-reduction retention (`>= 95%`):* **`s1_occ_ratio_k6` PASSES `4/4` held-out corpora** (`100.0%` Open, `100.9%` `docs_md`, `100.6%` `src_rs`, `102.2%` `repo_json`). `s2` (`99.6%`) and `s3` (`96.1%`) pass on Open and fail on dense (`31.0–55.0%`) due to the `h_c(u)` dense fragmentation obstruction.
  - *Constructor speedup (`<= 0.50x` `C` vs `ctrl_v4_weiner_k6`, zero overlap):* On Open `wikidata_heldout`, `s1` hits `0.759–0.771x` (`FAST`), `s2` hits `0.702–0.714x` (`FAST`), `s3` hits `0.581–0.598x` (`FAST`, `82.6%` seg cut, `96.1%` vis retention), and only `s6_island_gain6_k3` crosses `<= 0.50x` (`0.445–0.486x`, `FAST`, `89.8%` seg cut) — at `84.1%` visit retention (`< 95%`). On all 3 dense held-out corpora, `s2`/`s3`/`s6` hit `0.192–0.311x` (`3.2–5.2x` faster, `FAST`) while `s1` hits `0.574–0.627x` (`FAST`).
  - *Mechanism of failure (predicted by Stage 1C):* Pass-A `prescore_ops` (`20.3 ns/op`) plus irreducible depth-1 extraction/ramp writes (`5.7*r_M + 1.39*base_writes_M`) caps Open `C` speedup at `~1.7x` while preserving `>= 95%` of $k=6$ visit reduction.
- **Rule B (Paid `C + E` vs `ctrl_v4_weiner_k6` and `<= 0.90x ctrl_fl_online_4lane` on `wikidata_heldout`): PASS on `ctrl_v4_weiner_k6` (all valid cells) and `<= 0.90x ctrl_fl_online_4lane` (`s6` 3/3 valid Open cells FAST; `s3` 3/3 <= 0.90x, 2/3 FAST), with honest VOID and `v6b`/shipped reporting.**
  - Note on `VOID` cells: Under the frozen `fl4 spread <= 1.25` rule on this shared 2-vCPU VM, `wikidata_heldout` is `VALID` in `3/4` cells (`base WARM`, `nat WARM`, `nat COLD`; `base COLD` `VOID(1.502)`), while several small 5–7 block dense held-out cells (`48–94 ms` `fl4`) trigger `VOID(1.27–2.80)` due to `4 ms` `schedstat` tick quantization + VM noise. Monotonic wall-clock medians agree with `schedstat` within `1–2%`.
  - Every `FlPrescoreWeiner` challenger (`s1`–`s6`) beats `ctrl_v4_weiner_k6` across all `VALID` cells (`s3`/`s6` `FAST` zero-overlap in `28/28` total cells: `0.617–0.697x` Open, `0.337–0.420x` dense).
  - On `wikidata_heldout`, `s6_island_gain6_k3` achieves `0.818x` `FAST` (base WARM), `0.812x` `FAST` (nat WARM), `0.790x` `FAST` (nat COLD) vs `ctrl_fl_online_4lane`; `s3_island_gain4_k4` achieves `0.864x` `FAST`, `0.866x` `OVLP`, `0.838x` `FAST`.
  - Honest ratios vs `ctrl_v6b_lf2_8lane` and `ctrl_mibz2_shipped`: on `wikidata_heldout`, `s3`/`s5`/`s6` stay `1.28–1.47x` slower than `v6b` (`919–979 ms`) and `3.2–3.6x` slower than shipped `OpenCells` (`375–415 ms`). On dense `docs_md` and `src_rs`, `s5_adaptive_rep` matches `v6b` (`0.920–1.090x`, `0.143–0.165x v4`) by switching representation to `LfHot2`, while remaining `~2.5–3.0x` slower than shipped `Segmented`.
- **Rule C (Cost-Model Discrimination & Held-Out Generalization on `798` unseen held-out real block observations): FULL PASS.**
  - `C_ms`: top frozen model (`5.696*r_M + 20.327*prescore_M + 1.386*base_writes_M`) achieves **`5.51%` held-out MAPE** (`docs_md: 3.9%`, `repo_json: 4.1%`, `src_rs: 10.0%`, `wikidata: 5.4%`), beating `<= 15%` by `2.7x` and crushing the `n`-only baseline (`74.18%` held-out MAPE) by `13.5x`. Competing top-4 models M2 vs M3 diverge by **`21.4%`** (`>= 20%`) on unseen `(src_rs[4], c_kappa3_k6)` (`actual 2.879 ms`: M2 `2.012 ms` vs M3 `1.623 ms`).
  - `E_ms`: top frozen 1-parameter tied model (`11.193*(vis_x_logD + vis_x_rn)`) achieves **`8.95%` held-out MAPE** (competing Model #2 `11.676*(visits_M + vis_x_rn)`: `8.85%`), beating `<= 15%` cleanly and beating the `n`-only baseline (`64.23%`) by `7.2x`.
- **Rule D (Causal Ablation & Guards): FULL PASS.**
  - `24/24` guard blocks byte-exact on both builds. On `guard_random`, all `6/6` challengers bail cleanly (`segs = 0`, `vis/n = 1.0000`, `4.0–12.0 ms` vs `52–56 ms` `ctrl_v4_weiner_k6`). On `guard_periodic`, `s2`/`s3`/`s4`/`s6` cut `2,109,337 -> 0` segments (`11–12 ms` vs `80–84 ms` `v4`, `0.14–0.15x`).
  - Held-out causal ablation (`s2_bongard_kappa4_k6` with $h_c$ vs `s4_ablation_no_hc` without $h_c$):
    - On `wikidata_heldout`: adding $h_c$ increases segment pruning `74.1% -> 77.2%` (`-12.0%` remaining segments, peak scratch `4.13 -> 3.90 MB`) at `0.3%` visit-reduction cost (`99.9% -> 99.6%`).
    - On dense held-out corpora: dropping $h_c$ shifts visit retention from `33.4% -> 69.2%` (`docs_md_heldout`), `31.0% -> 77.5%` (`src_rs_heldout`), and `53.9% -> 82.2%` (`repo_json_heldout`), causally isolating $h_c(u)$ as the exact reason density-based gates collapse on dense BWTs.

## 4. Key Held-Out Confirmation Table (Thread CPU ms, Median of 7 Interleaved Rounds, Charged Costs)

| Corpus (Cache, Build, Status) | Arm | `C` (ms) | `E` (ms) | `C+E` (ms) | `C+E / v4` | `C+E / fl4` | `C+E / v6b` | `segs_cut` | `vis_ret` | Peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_heldout` (WARM, base, `VALID`) | `ctrl_v4_weiner_k6` | 1558.5 | 407.5 | 1962.0 | 1.000x | 1.296x | 2.070x | 0.0% | 100.0% | — |
| `wikidata_heldout` (WARM, base, `VALID`) | `s1_occ_ratio_k6` | 1202.0 | 379.5 | 1544.8 | 0.787x | 1.020x | 1.630x | 64.5% | 100.0% | 4.91 |
| `wikidata_heldout` (WARM, base, `VALID`) | `s2_bongard_kappa4_k6` | 1094.0 | 383.2 | 1485.8 | 0.757x `FAST` | 0.981x | 1.568x | 77.2% | 99.6% | 3.90 |
| `wikidata_heldout` (WARM, base, `VALID`) | `s3_island_gain4_k4` | 905.8 | 391.5 | 1308.2 | 0.667x `FAST` | 0.864x `FAST` | 1.381x | 82.6% | 96.1% | 3.68 |
| `wikidata_heldout` (WARM, base, `VALID`) | `s4_ablation_no_hc` | 1107.7 | 383.4 | 1489.0 | 0.759x `FAST` | 0.983x | 1.571x | 74.1% | 99.9% | 4.13 |
| `wikidata_heldout` (WARM, base, `VALID`) | `s5_adaptive_rep` | 799.9 | 423.0 | 1222.9 | 0.623x `FAST` | 0.808x | 1.291x | 87.2% | 92.4% | 3.43 |
| `wikidata_heldout` (WARM, base, `VALID`) | `s6_island_gain6_k3` | 724.1 | 514.7 | 1238.7 | 0.631x `FAST` | 0.818x `FAST` | 1.307x | 89.8% | 84.1% | 3.38 |
| `wikidata_heldout` (COLD, nat, `VALID`) | `ctrl_v4_weiner_k6` | 1578.6 | 399.2 | 1980.4 | 1.000x | 1.216x | 2.090x | 0.0% | 100.0% | — |
| `wikidata_heldout` (COLD, nat, `VALID`) | `s3_island_gain4_k4` | 943.4 | 426.7 | 1364.8 | 0.689x `FAST` | 0.838x `FAST` | 1.440x | 82.6% | 96.1% | 3.68 |
| `wikidata_heldout` (COLD, nat, `VALID`) | `s5_adaptive_rep` | 802.2 | 460.0 | 1261.8 | 0.637x `FAST` | 0.775x `FAST` | 1.331x | 87.2% | 92.4% | 3.43 |
| `wikidata_heldout` (COLD, nat, `VALID`) | `s6_island_gain6_k3` | 767.4 | 537.6 | 1287.4 | 0.650x `FAST` | 0.790x `FAST` | 1.358x | 89.8% | 84.1% | 3.38 |
| `docs_md_heldout` (WARM, base, `VALID`) | `ctrl_v4_weiner_k6` | 444.7 | 35.9 | 479.9 | 1.000x | 6.000x | 6.675x | 0.0% | 100.0% | — |
| `docs_md_heldout` (WARM, base, `VALID`) | `s1_occ_ratio_k6` | 266.7 | 40.0 | 307.3 | 0.640x `FAST` | 3.842x | 4.274x | 62.4% | 100.9% | 16.25 |
| `docs_md_heldout` (WARM, base, `VALID`) | `s2_bongard_kappa4_k6` | 112.0 | 64.0 | 179.3 | 0.374x `FAST` | 2.241x | 2.493x | 98.4% | 33.4% | 8.79 |
| `docs_md_heldout` (WARM, base, `VALID`) | `s4_ablation_no_hc` | 147.9 | 56.0 | 203.9 | 0.425x `FAST` | 2.550x | 2.836x | 91.8% | 69.2% | 9.90 |
| `docs_md_heldout` (WARM, base, `VALID`) | `s5_adaptive_rep` | 31.9 | 39.9 | 72.0 | 0.150x `FAST` | 0.900x `FAST` | 1.001x | 100.0% | 77.5% | 3.43 |
| `repo_json_heldout` (WARM, nat, `VALID`) | `ctrl_v4_weiner_k6` | 299.8 | 31.8 | 331.8 | 1.000x | 4.608x | 5.925x | 0.0% | 100.0% | — |
| `repo_json_heldout` (WARM, nat, `VALID`) | `s1_occ_ratio_k6` | 172.0 | 32.0 | 200.0 | 0.603x `FAST` | 2.778x | 3.574x | 63.3% | 102.2% | 13.07 |
| `repo_json_heldout` (WARM, nat, `VALID`) | `s2_bongard_kappa4_k6` | 92.0 | 44.0 | 136.0 | 0.410x `FAST` | 1.889x | 2.430x | 96.0% | 53.9% | 7.09 |
| `repo_json_heldout` (WARM, nat, `VALID`) | `s4_ablation_no_hc` | 120.0 | 31.9 | 151.9 | 0.458x `FAST` | 2.110x | 2.715x | 88.1% | 82.2% | 8.44 |

*(Reference controls on `wikidata_heldout` base WARM / nat COLD: `ctrl_fl_online_4lane` `1514.0 / 1629.0 ms`, `ctrl_lf_online_8lane` `1030.4 / 1078.8 ms`, `ctrl_v6b_lf2_8lane` `947.6 / 947.8 ms`, `ctrl_mibz2_shipped` `383.9 / 379.5 ms`. Full `28`-cell tables, wall times, and guard summaries are archived in `data/stage2_audit.txt` and `data/confirm_{baseline,native}_{summary,repeats}.tsv`.)*

## 5. Limits & Reusable Assets Left Behind

- **Scope:** 2-vCPU Haswell KVM VM online receipt only (not i9-10900K workstation evidence and not a production decoder change). Several small 5–7 block dense held-out cells (`48–94 ms` `fl4`) are honestly marked `VOID` under the frozen `1.25` spread gate.
- **Reusable capabilities preserved in `research/permutation-constructor-probes/symbolic-transport-selectors/`:**
  1. Exact `m(cu) = r_c(I(u)) + h_c(u)` theorem, non-materialising `O(m(u)+r(I(u)))` pre-score engine (`build_prescore_weiner`), and exhaustive finite verifier (`verify_refinement.py`).
  2. Valid single-cycle BWT counterexample generators `E1a`/`E1b`/`E2`/`E3` (`data/synthetic_families.json`).
  3. Pure-stdlib Bongard selector induction, 5-island execution-guided DSL search, and Bayesian symbolic cost-model induction toolkit (`symbolic_search.py`, `evaluate_stage2.py`).
  4. Two exact quantitative obstructions: the `20.3 ns/op` Pass-A `prescore_ops` ceiling on multi-depth Open Weiner construction, and the `49.9%` $h_c(u)$ dense-fragmentation collapse of transport-density gates.
