# Retrospective Evaluation of Performance-Theory Gaps in mibz2

**Date:** 2026-12-29  
**Branch:** `research/performance-theory-gaps-eval`  
**Scope invariant:** Purely retrospective evaluation and instrumentation research. Zero modifications to `frontier/MODEL.md`, `bench/workstation-queue.txt`, `frontier/claims/`, `frontier/dead-ends.tsv`, or `src/`.

---

## 1. Executive Summary

[`docs/journal/2026-12-29-performance-theory-gaps/02-implications-mibz2.md`](../2026-12-29-performance-theory-gaps/02-implications-mibz2.md) translated four performance-theory literatures—ordinal optimisation, Bayesian model discrepancy, multi-information-source optimisation (MISO), and speed-of-light (SOL) stopping—into three concrete proposals for `mibz2`: (1) class-specific forecast shrinkage (`0.40` for new mechanisms, `0.92` for recombined i9 parts, via [`forecast_shrink.py`](../2026-12-29-performance-theory-gaps/forecast_shrink.py)) feeding calibrated gate probabilities; (2) queueing workstation experiments by Expected Value of Information (EVI) per minute; and (3) introducing automated no-progress / SOL stopping policies.

We read the primary cited papers, audited every row of `forecast_shrink.py` against its primary pre-readback registration files, recovered an audited ledger of 75 forecast-readback rows (49 distinct non-repeat ideas across 14 mechanism families; 38 homogeneous Wikidata x4 10T ideas across 12 families), 18 excluded/overhead records, and 11 chronologically audited multi-attempt trajectories (52 attempts, 908.91 active i9 minutes), built a dependency-free retrospective evaluation suite across 12 models and 16 stopping rules, and subjected the entire pipeline to an independent read-only adversarial audit ([`INDEPENDENT_REVIEW.md`](../../../research/performance-theory-gaps/INDEPENDENT_REVIEW.md)) whose five critical and eight major findings were resolved before producing the tables below.

Four empirical findings stand out:

1. **The `0.40 / 0.92` shrinkage rule is an artifact of a unit error and small-sample leverage, not a physical law.** `forecast_shrink.py` divided a 10-worker CPU delta (`-5.72 ms`) by wall time (`101.27 ms`) on `#3814 settle-v6` (`H2`), inflating its forecast by **9.6x** (`-5.65%` instead of `prediction.json`'s `-0.59%`). Fixing `H2` alone raises the `NEW` slope from `0.3981` to `0.5439`; adding the omitted same-table `#3814` arms (`I1b`, `D1+D9`, `D5`) moves it to `0.5697`; dropping the single highest-leverage recipe (`#3800 split-flatq`, ~68% OLS leverage) pushes it to `1.0976`. Auditing `RECOMBINED` (fixing `#3772` anchor/measurement mismatches and dropping the identical-arm `S* confirm` repeat) moves `0.9243` down to `0.8474`.
2. **After removing missed-prediction selection bias, raw `mibz2` forecasts beat every shrinkage model on magnitude error across all five holdouts.** On strict chronological Dec 22–29 holdouts, `raw_forecast` achieves `4.66 pp` MAE overall (`2.65 pp` on homogeneous Wikidata x4 10T) with Spearman $\rho = 0.765$ (`0.739` on x4 10T). Every shrinkage and discrepancy model worsens MAE (`5.50–6.47 pp` overall; `3.31–3.85 pp` on x4 10T) by injecting `-1.4` to `-3.3 pp` pessimistic bias. Calibrated heavy-tailed models (`koh_hierarchical_t`, `miso_multi_source`, `shrink_origin_ols`, `regime_mixture`) **do** add real value on probabilistic **3% gate calibration** (`BSS@3% = +0.53` on Holdouts A & B, `+0.32` on LOMO, with both IID and mechanism-family clustered 95% CIs excluding zero on A & B), but **none** beats `class_base_rate` on **sign prediction (`0%`)**, because structural sign flips (`D5`, `LB64`, `A2`, `direct-prefault-r2`) are orthogonal to forecast magnitude.
3. **Workstation queue reordering by primary-speedup EVI fails on adopted-default utility and collapses to FIFO online.** On the 22 indivisible post-Dec-21 queued recipes (enforcing causal repair-chain prerequisites `requires_recipe`), every forecast-driven offline policy scores **worse than FIFO** under adopted-default utility (`AUCG 0.24–0.41` vs FIFO `0.4502`) because the dominant failure mode of large-forecast candidates is **breadth-guardrail regression** (`text`, `records`, `onebyte`, `pattern`, `1T`), not missing primary speedup. Under primary-speedup-only utility (ignoring guardrails), Additive-Portfolio EVI (`0.6890`) beats FIFO (`0.6145`) and outperforms Best-Arm Knowledge Gradient (`0.6224`), confirming that Poloczek et al.'s best-arm KG mismatches an additive optimization portfolio. Yet under realistic 24h/48h online arrival windows, **every policy including the omniscient oracle ties FIFO** (`0.4502` on adopted utility, `0.2751` on accepted-or-adopted utility), while `51.8%` (`2,780.7 min`) of Dec 12–29 workstation time was non-rankable release/recalibration overhead.
4. **Zero of 16 tested stopping policies save `>=20%` of active i9 minutes without losing adopted or contract-accepted wins.** Hard shrinkage (`0.40` at 3%) destroys **all 8 of 8** adopted-default wins once causal discovery-to-adoption prerequisites are respected (`frame-pool -> frame-demand`, `I1b -> atlas-stack -> factorial-v5 -> S*`, `A1 -> retained-ranks -> front-ranks -> settled-front-ranks`). Fixed no-progress patience (`w = 1..4`) kills `frame-demand` (`-7.3%`, ordered for 0.5.40 after 7 failed fresh-output probes) and `stream-shared` (`-21.7%`, contract `VALID PASS`). Mechanism-reset patience (`w = 1`) and VM-only regression caps lose zero wins, but save only `0.0%–3.0%` of active i9 minutes—because `frontier/dead-ends.tsv` (294 rows) shows **67.7%** of dead ends are already eliminated locally before touching the i9.

---

## 2. Literature Synthesis and Structural Fit to mibz2

### 2.1 Ordinal Optimisation (Ho, Cassandras, Chen & Dai 2000; Lau & Ho 1997; Lin & Ho 2002)

Ho et al. (2000) establish two tenets: (i) *order converges exponentially faster than value* under noisy simulation, and (ii) *goal softening*—seeking at least $k$ designs from the top $g\%$ ("good enough") rather than the unique global optimum—dramatically shrinks the required selected subset size $s$ via the Universal Alignment Probability (UAP) and Ordered Performance Curve (OPC).

**Where it fits `mibz2`:** Our holdouts confirm strong ordinal signal (`Spearman = 0.74–0.77`, `AUC@3% = 0.88–0.92`) even when cardinal magnitude errors remain `2.3–4.7 pp`. Moreover, `raw_forecast` matches calibrated models on rank correlation (`0.765` vs `0.749–0.771` on Holdout A), directly illustrating Ho's invariance of rank order under monotone rescaling.

**Where its assumptions break in `mibz2`:**
- **Zero/order-preserving bias fails under discrete sign flips.** Ho's convergence bounds assume unbiased or order-preserving proxy noise. In `mibz2`, microarchitectural cliff effects—L1d spills (`LB64`: `+1.0%` forecast -> `-4.1%` measured), branch/code-layout cliffs (`D5`: `+0.35%` -> `-1.75%`), page-fault/TLB stalls (`direct-prefault-r2`: `+3.0%` -> `-3.73%`), and cross-stage unmodeled overheads—induce non-monotone sign reversals.
- **Goal softening conflicts with hard multi-objective guardrails.** `mibz2` cannot accept a "top-5% Wikidata" arm that violates exactness or regresses `text`, `records`, `onebyte`, or `1T` beyond `PERFORMANCE-POLICY.md` §2.

### 2.2 Bayesian Model Discrepancy (Kennedy & O'Hagan 2001; Brynjarsdottir & O'Hagan 2014; Li & Xiong 2026)

Kennedy & O'Hagan (2001) and Brynjarsdottir & O'Hagan (2014) model physical reality $\zeta(x)$ as computer-model output plus structural discrepancy:

$$\zeta(x) = \eta(x, \theta) + \delta(x), \qquad y_i = \zeta(x_i) + \varepsilon_i$$

Three specific theorems/warnings from Brynjarsdottir & O'Hagan (2014) directly govern `mibz2`:
1. **Ignoring $\delta(x)$ produces biased, overconfident calibration.** Fitting `y = beta * x` through the origin with homoscedastic Normal noise (`forecast_shrink.py`) omits both additive structural bias $\delta_0$ and extrapolation variance, yielding severe tail overconfidence (`NLL@3%` penalties and high false-negative rates).
2. **Correlated discrepancy breaks IID pooling (§4.1).** Paired `default` and `jcc32` builds of the same code arm share the same structural discrepancy $\delta(x_{\text{arm}})$ and are *not* independent replications. Our evaluation therefore collapses D/J pairs to idea-level geometric means and reports mechanism-family clustered bootstrap CIs.
3. **Extrapolation failure even with constrained priors (Fig. 5, `x_0 = 6`).** Even physically constrained Gaussian process discrepancy models fail when extrapolating to a genuinely novel physical regime (such as shifting from CPU-bound `mtf`/`elim` loops to kernel page-fault provisioning in `frame-pool`, where actual `-7.5%` exceeded the `-1.12%` count estimate by **6.7x**).

Li & Xiong (2026, `arXiv:2611.29567`) decompose discrepancy via Bayesian Modified Discrepancy Decomposition (BMDD), $\delta(x, \theta; \theta^p) = \alpha(x) + \beta(x)^\top(\theta - \theta^p) + \|\theta - \theta^p\|^2 \omega(x, \theta)$ with integral identifiability constraints, and explicitly caution that overly flexible discrepancy models add estimation variance when physical observations are scarce ($n < 50$). Our empirical results verify this directly: complex multi-feature or multi-tier models (`evidence_tier_discrepancy`, `ordinal_logistic`, `regime_mixture`) fail to beat simpler 2-parameter hierarchical models (`koh_hierarchical_t`) on $n = 20\text{–}49$.

### 2.3 Multi-Information-Source Optimization (Poloczek, Wang & Frazier 2017, `arXiv:1603.00389`)

Poloczek, Wang & Frazier (2017) model cheap information sources $\ell \ge 1$ as $f(\ell, x) = f(0, x) + \delta_\ell(x)$ with correlated GP discrepancies and select the next `(source, design)` pair maximizing cost-sensitive Knowledge Gradient:

$$\mathrm{CKG}(\ell, x) = \frac{\mathbb{E}_n\big[\max_{x'} \mu^{n+1}(0, x')\big] - \max_{x'} \mu^n(0, x')}{c_\ell(x)}$$

**Two critical structural mismatches with `mibz2`:**
1. **Best-Arm Identification vs Additive Portfolio with Mandatory Measurement.** CKG assumes a single winning design will be deployed (even without measuring it on source 0 if its posterior mean dominates), pitting candidate $i$ against $\max_{j \neq i} \mu_j$. In `mibz2`, optimizations on distinct stages compose additively and **none can ship without an i9 verification run**. Consequently, the mathematically correct single-job acquisition value competes against the adoption gate $g_i$, not against other queued jobs:

$$\mathrm{EVI}_{\text{portfolio}}(i) = \frac{\mathbb{E}\big[\max(Y_i^{\text{ms}} - g_i^{\text{ms}},\, 0)\big]}{c_i}$$

We derive exact analytical closed forms for both Normal and heavy-tailed Student-$t_3$ predictive distributions in [`models.py`](../../../research/performance-theory-gaps/models.py) (`expected_positive_excess`) and empirically confirm that `portfolio_evi_per_min` outperforms `best_arm_kg_mismatch` (`0.6890` vs `0.6224` on Utility B).
2. **Correlated-source fusion requires exact bivariate GLS, not naive precision addition.** When fusing a full-decode VM timing (`IS_2`) with a paper/cost-map forecast (`IS_1`) having residual correlation $\rho = 0.5$, naive variance inflation `var2 / 0.5` yields overconfident fused variance `0.667 sigma^2` instead of exact GLS `0.75 sigma^2`. Worse, isolated single-stage kernel ratios (`magic_scan 0.386x`, `D1 0.910x`) and redundant Callgrind `U` counts (`strip_h81`) cannot be fused on full-decode scale without severe unit distortion.

### 2.4 Speed-of-Light Stopping Guidance (Hari et al. 2026, `arXiv:2603.29010`)

Hari et al. (2026) evaluate MANTIS across 59 homogeneous GPU KernelBench problems, stopping search when $t_{\text{best}} \le (1 + \epsilon)\,t_{\text{SOL}}$ or after $w$ consecutive no-progress attempts, reporting 19–43% offline token savings.

**Why MANTIS does not transfer directly to `mibz2`:**
- On single GPU kernels, roofline $t_{\text{SOL}}$ is an exact hardware lower bound; in `mibz2`, stage ideal-parts headroom (`MODEL.md`) is conditional on the current algorithm/data representation (changing representation from fresh-page zeroing to on-demand 2 KiB frames in `frame-pool` unlocked `-7.5%` wall / `-13.3%` on distinct blocks despite earlier probes hitting a `12.5 ms` first-touch "floor").
- KernelBench iterations refine one fixed kernel in place; `mibz2` investigations pivot across genuinely distinct mechanisms (`prefault -> page tape -> 2 KiB frame pool`; `fill(0) memset -> direct link stores`). A global patience window $w$ mistakes a cross-mechanism pivot for a stalled local hill climb.

---

## 3. Primary-Source Forensic Audit of `forecast_shrink.py`

Re-running the exact data in [`docs/journal/2026-12-29-performance-theory-gaps/forecast_shrink.py`](../2026-12-29-performance-theory-gaps/forecast_shrink.py) reproduces `recombined = 0.9243` (`n = 11`, sd `0.0108`) and `new = 0.3981` (`n = 8`, sd `0.0156`). Auditing every single row against its primary registration file ([`forecast_shrink_audit.tsv`](../../../research/performance-theory-gaps/data/forecast_shrink_audit.tsv), verified by [`verify_data.py`](../../../research/performance-theory-gaps/verify_data.py)) uncovers five distinct defects:

1. **9.6x CPU-as-wall unit error on `#3814 settle-v6` (`H2`):** `forecast_shrink.py` L33–34 computed `1 - 5.72 / 101.27 = 0.9435` (`-5.65%`), treating `delta_cpu_x4_ms = -5.72 ms` (summed across 10 workers!) as single-wall milliseconds. Both `research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json` L51–54 and `docs/journal/2026-12-20-atlas-hill-climb.md` L203 record the actual overlap-adjusted wall forecast as **`0.9941` (`-0.59%`, D) and `0.9940` (`-0.60%`, J)** against measured **`0.9833` (`-1.67%`, D) and `0.9888` (`-1.12%`, J)**—meaning `H2` beat its forecast by **2.84x (D) and 1.87x (J)** rather than delivering `0.29x`!
2. **Omission of three same-table `#3814` arms:** `I1b` (`0.9849/0.9845 -> 0.9858/0.9847`, ~1.0x realization), `D1+D9` (`0.9859/0.9867 -> 0.9905/0.9820`), and the sign-flip arm `D5` (`0.9965/0.9973 -> 1.0175/1.0209`) sit in the exact same `prediction.json` and readback table as `H2` and were omitted.
3. **Single-recipe leverage dominance:** `#3800 split-flatq` (`0.959 -> 0.9836` / `0.961 -> 0.9862`) carries **~68% of the OLS-through-origin denominator** in the audited `NEW` set.
4. **`RECOMBINED` anchor, measurement, and repeat defects:** `#3772` divided unanchored `plan.py` `100.98 / 101.91` by anchored `109.08 / 109.46` instead of `prediction.json`'s `0.9177 / 0.9240`, and entered jcc32 measured `0.9267` instead of paired i9 gmean `0.9369 [0.9059, 0.9688]`. `S* confirmation` (`bench-factorial-sstar-confirm-i9`) repeated the identical `arm15_RBSM` binary from `factorial-v5` (test-retest repeatability, not a recombination forecast). `#3781 elim-v6b` paired the `1t_fused` `0.9845` label with the real `10t_par_fused` `pf_v6b` measurements (`0.9783 / 0.9905`, where `10t_par_fused` `prediction.json` was `0.9844 / 0.9843`).
5. **Double-shrinking on `LATER` (`strip-constructor`):** `H81` (`0.979`) and `b2v9` (`0.977`) *already* applied a `0.60` shrink to raw Callgrind weighted-count ratios (`U = 0.9647 / 0.9622`); applying `0.40` again double-shrinks to `0.24`.

| Audit Step (`verify_data.py`) | Group | $n$ (build rows) | Fitted Origin Slope | Residual SD (log) |
|---|---|---:|---:|---:|
| Original `forecast_shrink.py` | `recombined` | 11 | **0.9243** | 0.0108 |
| Original `forecast_shrink.py` | `new` | 8 | **0.3981** | 0.0156 |
| Fix ONLY `H2` 9.6x CPU-as-wall unit error | `new` | 8 | **0.5439** | 0.0153 |
| Fix `H2` + add omitted same-table `#3814` arms (`I1b`, `D1+D9`, `D5`) | `new` | 14 | **0.5697** | 0.0144 |
| Fix `H2` and drop single high-leverage `#3800 split-flatq` | `new` | 6 | **1.0976** | 0.0100 |
| Audited `recombined` (fix `#3772` & `#3781` forecast labels) | `recombined` | 11 | **0.8610** | 0.0089 |
| Audited `recombined` minus identical-arm `S*` repeat | `recombined` | 9 | **0.8474** | 0.0091 |

**Takeaway:** A single unit typo accounts for more than a quarter of the gap between `0.40` and `1.00`, and removing one recipe swings the remaining `new` slope past `1.09`. Hardcoding `0.40 / 0.92` as a universal calibration rule is untenable.

---

## 4. Recovered Dataset, Exclusions, and Independent Audit Purification

We recovered all valid pre-registered Dec 16–29 forecast-to-i9 pairs with exact receipts on `origin/evidence` into [`forecast_readback_ledger.tsv`](../../../research/performance-theory-gaps/data/forecast_readback_ledger.tsv):

- **75 total rows** (`51` ideas), yielding **71 non-repeat rows / 49 distinct ideas across 14 mechanism families** (`composition`, `elim_seal_wiring`, `elimination`, `fallback_table`, `magic_scan`, `mtf_pass1_flatq`, `output_memory`, `parallel_scheduling`, `retained_ranks`, `scanner`, `spelling`, `streaming_pool`, `strip_constructor`, `wide_symbol_front`).
- **Homogeneous Wikidata x4 10T subset:** **59 non-repeat rows / 38 distinct ideas across 12 mechanism families**.
- **Excluded / invalid / overhead ledger ([`excluded_or_invalid_runs.tsv`](../../../research/performance-theory-gaps/data/excluded_or_invalid_runs.tsv)):** 18 entries covering overruns (`bench-retained-rank-breadth-i9`, `bench-factorial-stack-i9`), script/machine setup failures (`bench-atlas-stack-i9` run 1, `bench-frame-demand-i9` `perf_event_paranoid`), pure diagnostics (`bench-long-visit-pmu-i9`, `bench-contended-first-touch-i9`, `bench-inmem-lent-gap-i9`), no-point-forecast passes (`bench-contiguous-large-output-i9`, `bench-low-thread-worker-only-i9`), and **2,780.70 minutes (51.8% of all Dec 12–29 workstation minutes)** of mandatory release preflights, §5c recalibrations, and post-release History runs.
- **Chronological stopping trajectories ([`stopping_trajectories.json`](../../../research/performance-theory-gaps/data/stopping_trajectories.json)):** 11 deduplicated multi-attempt investigations, 52 sequential attempts, 8 strict adopted-default wins (9 accepted-or-adopted including `stream-shared`), 908.91 active i9 minutes.

### Impact of Independent Adversarial Audit (`INDEPENDENT_REVIEW.md`)

An independent read-only audit of Iteration 2 (`84ddd7882`) caught five critical flaws that were resolved before finalizing these numbers:
- **C1 (Missed-prediction selection bias):** Seven post-Dec-23 rows had been transcribed from the readback deltas' *"Missed predictions"* bullets rather than the primary pre-registered cells in the frozen PR `#3923`, PR `#3965`, and `#4027` registration READMEs. Replacing them with the true primary pre-registered cells (e.g., all six `#3923` Wikidata x4 10u cells, whose errors were `0.6–4.1 pp`) dropped Holdout A `raw_forecast` MAE from `6.95 pp` to `4.66 pp` and raised Spearman from `0.554` to `0.765`.
- **C2 (Post-hoc `bench-v6-in-context-i9` forecasts):** Replaced post-hoc `retrospective-validation.json` / i9-stage-counter forecasts with strictly pre-i9 VM wall forecasts from `research/explorations/v6-in-context/README.md` (`default` only).
- **C3 + M2 (Recipe cost, `parent_ms`, and adoption consistency):** Mechanically extracted exact indivisible recipe `expect_seconds / 60` and `actual_i9_min` from `origin/evidence`, corrected `wide_symbol_front` (`58.34 / 54.80 ms`, `41.77m`) and `settled_front_ranks` (`226.0 ms` 1T, `90.0m`), and reconciled `frame_pool_frames` (`adopted=0`) vs `frame_demand_frames` (`#4153`, `adopted=1`).
- **C4 + M4 (Zero leakage & exact math):** Removed predict-time `rec.ci_se` leakage (`PLANNED_OBS_SE = 0.008`), eliminated utility-label peeking in queue replay, replaced Best-Arm KG with exact analytical Additive-Portfolio EVI, and replaced naive variance inflation in MISO with exact bivariate correlated-source GLS restricted strictly to `full_decode_vm` ratios.
- **C5 (Stopping chronology & bundling):** Restored true Round 2/3 order in `atlas_hill_climb_3814`, kept bundled multi-arm i9 recipes atomic, reconciled `adopted` vs `accepted_owner` on `stream-shared`, and separated attempt-count savings from active i9-minute savings.

All 13 unit and invariant tests in [`test_suite.py`](../../../research/performance-theory-gaps/test_suite.py) (including zero-leakage and all-model probability monotonicity) pass deterministically.

---

## 5. Retrospective Holdout Evaluation (12 Models)

We evaluate 12 pure-Python models ([`models.py`](../../../research/performance-theory-gaps/models.py)): 4 simple baselines (`raw_forecast`, `zero_null`, `class_base_rate`—the explicit `02-implications-mibz2.md` §1 stop-rule baseline—and `stage_headroom_only`), 2 shrinkage rules (`shrink_fixed_040_092` and refitted `shrink_origin_ols`), and 6 calibrated discrepancy/ordinal/multi-source alternatives (`affine_discrepancy`, `koh_hierarchical_t`, `evidence_tier_discrepancy`, `miso_multi_source`, `ordinal_logistic` with PAV monotonicity, and `regime_mixture`).

> **Leakage disclosure:** `shrink_fixed_040_092` hardcodes constants fitted on Dec 19–21 runs. It is strictly out-of-sample ONLY on Holdouts A & E (`> Dec 21`); on Walk-Forward (B) and LOMO (C & D) it leaks held-out Dec 19–21 labels.

### 5.1 Chronological Holdouts (Holdouts A, B, and E)

**Holdout A — All Non-Repeat, Strict Chronological (`<= Dec 21` train, `Dec 22–29` test, $n = 29$):**

| Model | MAE (pp) | Bias (pp) | Spearman [Clustered CI] | Brier 0% (BSS) | Brier 1% (BSS) | Brier 3% (BSS) | dMAE vs raw (Clust. CI) | dBrier@3% vs base (Clust. CI) | FN@3% (p<0.25 / pt) |
|---|---:|---:|---|---:|---:|---:|---|---|---:|
| `raw_forecast` | **4.66** | +1.49 | 0.765 `[+0.36, +0.88]` | 0.129 (-0.101) | 0.197 (-0.008) | 0.134 (+0.511) | `[+0.00, +0.00]` | `[-0.297, -0.037]` | 0 / 1 |
| `class_base_rate` | 9.79 | -8.11 | 0.499 | 0.117 (+0.000) | 0.195 (+0.000) | 0.274 (+0.000) | — | — | 3 / 3 |
| `stage_headroom_only` | 8.79 | -4.98 | 0.494 | 0.154 (-0.314) | 0.193 (+0.010) | 0.195 (+0.288) | — | — | 0 / 3 |
| `shrink_fixed_040_092` | 5.79 | -3.11 | 0.767 `[+0.31, +0.89]` | 0.122 (-0.045) | 0.157 (+0.197) | 0.121 (+0.560) | `[-0.55, +3.16]` | `[-0.263, -0.070]` | 2 / 2 |
| `shrink_origin_ols` | 6.20 | -3.02 | 0.759 `[+0.30, +0.88]` | 0.121 (-0.033) | **0.150 (+0.231)** | 0.129 (+0.530) | `[-0.16, +4.11]` | `[-0.257, -0.055]` | 2 / 2 |
| `koh_hierarchical_t` | 6.44 | -2.99 | 0.749 `[+0.28, +0.87]` | 0.114 (+0.030) | 0.155 (+0.208) | 0.129 (+0.530) | `[+0.01, +4.61]` | `[-0.254, -0.057]` | 2 / 2 |
| `miso_multi_source` | 6.47 | -3.00 | 0.752 `[+0.30, +0.88]` | 0.114 (+0.027) | 0.154 (+0.211) | 0.128 (+0.532) | `[+0.09, +4.63]` | `[-0.253, -0.058]` | 2 / 2 |
| `ordinal_logistic` | 6.44 | -2.99 | **0.771** `[+0.30, +0.89]` | **0.107 (+0.083)** | 0.180 (+0.078) | 0.169 (+0.385) | `[+0.01, +4.61]` | `[-0.204, -0.037]` | 2 / 2 |
| `regime_mixture` | 5.90 | -3.34 | 0.767 `[+0.31, +0.89]` | 0.130 (-0.112) | 0.156 (+0.200) | 0.130 (+0.527) | `[-0.48, +3.36]` | `[-0.245, -0.068]` | 2 / 2 |

**Holdout E — Homogeneous Wikidata x4 10T, Strict Chronological (`<= Dec 21` -> `Dec 22–29`, $n = 22$):**
- `raw_forecast`: **MAE `2.65 pp`** (MedAE `1.58 pp`, Bias `+0.23 pp`), Spearman `0.739`, Brier@3% `0.141` (`BSS = +0.379`).
- `shrink_fixed_040_092`: MAE **`3.65 pp`** (`+1.00 pp` worse, Bias `-2.13 pp`), Brier@3% `0.153` (`BSS = +0.330`).
- `koh_hierarchical_t` / `miso_multi_source`: MAE `3.47 pp` (Bias `-1.69 pp`), Brier@1% **`0.174–0.175`** (`BSS = +0.166`, beating `raw_forecast` `0.213`), Brier@3% `0.156–0.157`.

**Holdout B — Expanding-Window Walk-Forward (All Non-Repeat, $n = 39$):**
- `miso_multi_source` (`3.77 pp`) and `raw_forecast` (`3.81 pp`) tie for lowest MAE, while `shrink_fixed_040_092` degrades MAE to **`4.58 pp`** (Bias `-2.19 pp`) even while leaking Dec 19–21 labels!
- At the 3% gate, calibrated models significantly beat `class_base_rate`: `miso_multi_source` (`Brier 0.098`, `BSS +0.539`, clustered CI `[-0.174, -0.066]`) and `koh_hierarchical_t` (`Brier 0.100`, `BSS +0.530`, clustered CI `[-0.174, -0.065]`) beat `raw_forecast` (`Brier 0.140`).

### 5.2 Mechanism-Family Extrapolation Holdouts (LOMO, Holdouts C & D)

**Holdout C — Leave-One-Mechanism-Family-Out (All Non-Repeat, 14 families, $n = 49$):**

| Model | MAE (pp) | Bias (pp) | Spearman [Clustered CI] | Brier 0% (BSS) | Brier 1% (BSS) | Brier 3% (BSS) | dBrier@3% vs base (Clust. CI) | FN@3% (p<0.25 / pt) |
|---|---:|---:|---|---:|---:|---:|---|---:|
| `raw_forecast` | **3.39** | +1.32 | 0.762 `[+0.49, +0.91]` | 0.120 (-0.013) | 0.153 (+0.204) | 0.154 (+0.216) | `[-0.096, +0.001]` | 0 / 4 |
| `class_base_rate` | 9.16 | -0.06 | 0.134 | 0.119 (+0.000) | 0.192 (+0.000) | 0.197 (+0.000) | — | 0 / 0 |
| `shrink_fixed_040_092` *(leaky)* | 3.95 | -1.90 | 0.769 `[+0.50, +0.90]` | 0.109 (+0.084) | 0.151 (+0.214) | 0.109 (+0.448) | `[-0.147, -0.031]` | **7 / 7** |
| `shrink_origin_ols` | 3.42 | +0.02 | 0.757 `[+0.49, +0.90]` | 0.121 (-0.021) | **0.151 (+0.215)** | 0.142 (+0.280) | `[-0.102, -0.018]` | 0 / 6 |
| `koh_hierarchical_t` | 3.48 | -0.08 | 0.747 `[+0.46, +0.89]` | 0.116 (+0.025) | 0.151 (+0.213) | 0.135 (+0.316) | `[-0.112, -0.023]` | 1 / 7 |
| `miso_multi_source` | 3.52 | -0.47 | 0.711 `[+0.43, +0.86]` | 0.128 (-0.075) | 0.166 (+0.139) | 0.141 (+0.281) | `[-0.110, -0.001]` | 1 / 8 |
| `regime_mixture` | 3.63 | -1.42 | 0.767 `[+0.50, +0.90]` | 0.148 (-0.242) | 0.160 (+0.166) | **0.126 (+0.359)** | `[-0.112, -0.036]` | 1 / 7 |

**Holdout D — Homogeneous Wikidata x4 10T LOMO (12 families, $n = 38$):**
- `raw_forecast` again achieves the **lowest MAE (`2.25 pp`, MedAE `1.54 pp`, Bias `+0.63 pp`, Spearman `0.740`)**, outperforming `shrink_fixed_040_092` (`2.72 pp`, Bias `-1.25 pp`), `koh_hierarchical_t` (`2.42 pp`), and `miso_multi_source` (`2.47 pp`).
- Notice the false-negative spread at `P(>=3%) < 0.25`: `shrink_fixed_040_092` screens out **6–7 adopted wins** (LOMO D/C) due to its narrow `0.0156` Gaussian SD and harsh `0.40` shrink, whereas heavy-tailed `koh_hierarchical_t` (`df = 3`) screens out only **1** on LOMO C (and `ordinal_logistic` `0–2`).

### 5.3 Synthesis of Forecasting Results

1. **No model beats `raw_forecast` on point-estimate MAE** across chronological or mechanism-family holdouts (every paired bootstrap 95% CI on `dMAE vs raw` includes zero or favors `raw_forecast`). Why? Because on Dec 22–29, `mibz2`'s pre-registered forecasts were already well-anchored (`Bias +0.23 pp` on homogeneous x4 10T, `+1.49 pp` overall), whereas shrinking `new` runs by `0.40–0.57` under-predicts genuine architectural wins (`frame-pool`: `-1.12%` -> `-7.5%`; `forward-fallback`: `-14%` -> `-27.7%`; `stream-source-pool`: `-24%` -> `-24.6%`).
2. **Probabilistic 3% gate calibration DOES pass `02-implications-mibz2.md` §1's Brier stop-rule** (`BSS@3% = +0.32` to `+0.54` vs `class_base_rate`), **but sign prediction (`0%`) does NOT** (all `dBrier@0%` CIs straddle zero).
3. **Heavy tails (`Student-t df=3`) matter far more than aggressive shrinkage.** Replacing `shrink_fixed_040_092`'s thin Gaussian `sd = 0.0156` with `koh_hierarchical_t`'s Student-$t$ predictive variance cuts LOMO C false negatives from `7` to `1` while retaining comparable Brier skill (`+0.316`) and better log-loss (`NLL@0% 0.36`, `NLL@3%` clean without extreme tail penalties).

---

## 6. Atomic Recipe-Level Causal-DAG Queue Replay & Utilization Audit

We replay all **22 indivisible post-Dec-21 queued research recipes** (`actual_i9_min` and `expect_i9_min` mechanically extracted from `origin/evidence` `started.json`/receipts), strictly enforcing causal repair-chain prerequisites (`requires_recipe` DAG: e.g., `stream-pool-gate` cannot run before `stream-source-pool`, `frame-demand` cannot run before `frame-pool`, `front-ranks-adopt` cannot run before `front-ranks`) and evaluating three distinct utilities:
- **Utility A (Adopted to Default):** `adopted_to_default == 1` (`6` positive recipes).
- **Utility A+ (Adopted + Contract-Accepted Owner-Pending):** adds `stream-shared` (`7` positive recipes).
- **Utility B (Any Positive Primary Speedup, Ignoring Guardrails):** `20` positive recipes.

| Policy | Util A Off DAG | Util A On 24h / 48h | Util A+ Off DAG | Util A+ On 24h / 48h | Util B Off DAG | Util B On 24h / 48h |
|---|---:|---:|---:|---:|---:|---:|
| `fifo_historical` | **0.4502** | 0.4502 / 0.4502 | 0.2751 | 0.2751 / 0.2751 | 0.6145 | 0.6145 / 0.6145 |
| `oracle_gain_per_min` | 0.6843 | 0.4502 / 0.4502 | 0.4950 | 0.2751 / 0.2751 | 0.7260 | 0.6156 / 0.6374 |
| `raw_forecast_per_min` | 0.2509 | 0.4502 / 0.4502 | 0.3504 | 0.2751 / 0.2751 | 0.6860 | 0.6156 / 0.6370 |
| `shrink_040_092_per_min` | 0.2509 | 0.4502 / 0.4502 | 0.3679 | 0.2751 / 0.2751 | 0.6865 | 0.6156 / 0.6370 |
| `portfolio_evi_per_min` | 0.2855 | 0.4502 / 0.4502 | 0.3887 | 0.2751 / 0.2751 | 0.6890 | 0.6156 / 0.6374 |
| `guardrail_aware_portfolio_evi` | 0.2389 | 0.4502 / 0.4502 | 0.3607 | 0.2751 / 0.2751 | 0.6887 | 0.6149 / 0.6364 |
| `best_arm_kg_mismatch` | 0.3978 | 0.4502 / 0.4502 | 0.3613 | 0.2751 / 0.2751 | 0.6224 | 0.6156 / 0.6372 |
| `ucb_explore_per_min` | 0.4094 | 0.4502 / 0.4502 | **0.4405** | 0.2751 / 0.2751 | **0.7036** | 0.6152 / 0.6366 |

*(Metrics are normalized Area Under Cumulative Gain vs active i9 minutes, `AUCG`; higher = faster gain accumulation.)*

### Three Key Queue-Ordering Insights

1. **Primary-speedup EVI fails on adopted-default utility because guardrails, not primary gains, block adoption.** Under Utility B (ignoring guardrails), `portfolio_evi_per_min` (`0.6890`) and `ucb_explore_per_min` (`0.7036`) substantially beat FIFO (`0.6145`) and beat `best_arm_kg_mismatch` (`0.6224`). Yet under Utility A (shipped to default), **every forecast-driven offline policy scores below FIFO (`0.24–0.41` vs `0.4502`)** because large-forecast recipes (`stream-source-pool` chain, `forward-fallback`, `fallback-crossover`, `decode-parallel-low-thread`, `output-reuse`) fail breadth guardrails (`text`, `records`, `onebyte`, `1T`) or sit outside default adoption, pushing fast, clean wins (`front-ranks`, `frame-pool -> frame-demand`, `strip-h81`) to the back. Even a causal route-level guardrail probability (`guardrail_aware_portfolio_evi`) cannot rescue offline Utility A (`0.2389`) because novel guardrail failures occur on `decode_parallel_api` as well as `stream_reader`.
2. **Causal online arrival windows eliminate almost all reordering leverage.** Once recipes cannot time-travel ahead of their causal prerequisites and realistic 24h/48h readiness windows, **even the omniscient oracle exactly ties FIFO on Utility A (`0.4502`) and Utility A+ (`0.2751`)**, and gains only `+0.001` to `+0.023` AUCG on Utility B.
3. **Workstation utilization & overhead audit (`origin/evidence`, 212 receipts, Dec 12–29):**
   - Overall Dec 12–29: **`81.8h / 405.4h` (`20.2%` busy)**; 77 idle gaps > 1h, 12 > 6h, max 32.4h.
   - Peak Dec 19–25 (91 receipts): **`43.3h / 159.2h` (`27.2%` busy)**, **28** back-to-back runs (`<5m` gap)—more than double the Dec 26–29 tail (`8.5h / 63.4h`, **`13.4%` busy**, **6** back-to-back runs).
   - Non-rankable overhead: **`2,780.7 min` (`51.8%` of all active Dec 12–29 minutes)** went to release preflights, §5c recalibrations, and post-release History runs.
   - *Shallow-clone caveat:* This checkout is shallow-rooted at `2026-12-25T22:05Z`, so Dec 19–25 enqueue timestamps cannot be reconstructed from `git log bench/workstation-queue.txt`, and Dec 27 wait spikes (`268–319 min`) reflect standing 0.5.39 release/History runs and cross-repo `upigz` contention rather than deep simultaneous pools of independent `mibz2` research recipes.

---

## 7. Stopping-Policy Replay & Counterexamples

We replayed 16 stopping policies across 11 chronologically audited trajectories (`52` attempts, `8` adopted-default / `9` accepted-or-adopted wins, `908.91` active i9 minutes), enforcing causal `requires_idx` prerequisites and separating **attempt-count savings** from **active i9-minute savings**:

| Policy | Attempts Saved | i9 Min Saved | Adopted Lost | Accepted/Adopted Lost | Pass >=20% i9-Min (0 Loss) | Key Lost Wins (Counterexamples) |
|---|---:|---:|---:|---:|---|---|
| `no_early_stop` | 0.0% | 0.0% | 0 | 0 | False | — |
| `raw_forecast_gate_3pct` | 63.5% | 30.6% | 3 | 3 | False | `frame-demand` (`-7.3%`), `S* 0.5.35`, `H81 0.5.39` |
| `shrink_040_gate_3pct` | 84.6% | 52.0% | **8 / 8** | **8 / 9** | False | Kills ALL 8 adopted-default wins (`frame-demand`, `S*`, `V6b`, `retained/front/settled-ranks`, `H81`) |
| `shrink_040_gate_1pct` | 55.8% | 30.6% | 3 | 3 | False | `frame-demand`, `S* 0.5.35`, `H81 0.5.39` |
| `shrink_055_gate_1pct` | 44.2% | 21.3% | 2 | 2 | False | `frame-demand`, `S* 0.5.35` |
| `patience_w1` | 69.2% | 69.7% | 3 | 4 | False | `frame-demand`, `stream-shared`, `S*`, `V6b` |
| `patience_w2` | 46.2% | 52.3% | 3 | 4 | False | `frame-demand`, `stream-shared`, `S*`, `V6b` |
| `patience_w3` | 23.1% | 9.5% | 1 | 1 | False | `frame-demand` |
| `patience_w4` | 19.2% | 9.5% | 1 | 1 | False | `frame-demand` |
| `sol_headroom10_patience_w2` | 55.8% | 60.5% | 4 | 5 | False | `frame-demand`, `stream-shared`, `S*`, `V6b`, `H81` |
| `mech_reset_patience_w1` | 7.7% | 3.0% | **0** | **0** | False | None |
| `mech_reset_patience_w2` | 0.0% | 0.0% | **0** | **0** | False | None |
| `vm_regression_stop_5pct` | 15.4% | 0.0% | **0** | **0** | False | None (cuts 0-min VM probes only) |
| `vm_fail_cap2_drop_neg_i9` | 19.2% | 1.6% | **0** | **0** | False | None (cuts VM probes + `P33` at `-0.01%`) |
| `budget_cap_90m_failed_i9` | 1.9% | 10.0% | 0 | 1 | False | `stream-shared` (`-21.7%` accepted, awaits Louis) |
| `budget_cap_120m_failed_i9` | 1.9% | 10.0% | 0 | 1 | False | `stream-shared` |

### Key Counterexamples Explaining Why Automated Stopping Fails Here

1. **The `frame-pool -> frame-demand` (`#4139 / #4153`) counterexample (kills BOTH shrinkage AND patience `w = 1..4`):** Seven consecutive fresh-output attempts failed (`direct-prefault-r2`, `direct-prefault-128k`, `contended-first-touch`, local VM `A1/B1/C1`, and `ten-worker-mem-traffic A2`, burning `84.6` i9 minutes) before switching mechanism to 2 KiB on-demand frames (`frame-pool`, paper forecast `-1.12%` -> shrunk `-0.45%`, actual i9 **`-7.5%`**), followed by `#4153` `frame-demand` (`-7.3%`, `-13.3%` on distinct blocks, ordered for `0.5.40`). Hard shrinkage kills it at the forecast gate; patience `w = 1..4` kills it before attempt 8 ever runs.
2. **The `atlas_hill_climb_3814 -> S* 0.5.35` counterexample (kills `shrink_040_gate_1pct` and `raw_forecast_gate_3pct`):** Individual sub-3% components (`I1b` `1.51%`, `D1` `0.84%`, `H2` `0.59%`) fail single-arm gates, yet composed into `S*` (`0.5.35`) to deliver `-4.58%` wall!
3. **The `stream_source_pool -> stream-shared` (`#3923`) counterexample (kills patience `w = 1..2` and failed-i9 budget caps `90m/120m`):** Required 5 iterative i9 runs (`260.6` min) to repair guardrail interactions (`text`, `pattern`, `mixed`) before reaching `ACCEPT` + contract `VALID PASS` (`-21.7%` Wikidata x4, awaiting Louis).
4. **Why safe rules save almost zero i9 minutes (`0.0%–3.0%`):** Auditing all **294 rows** of `frontier/dead-ends.tsv` reveals **199 (67.7%)** were already killed locally (paper, Callgrind, VM, or kernel microbench) with zero i9 time spent. Agents in `mibz2` already stop or switch mechanisms quickly after local failures; there is very little "mindless same-mechanism repetition on i9" left for an automated stop rule to harvest.

---

## 8. Limitations and Prospective Validation Protocol

### Limitations & Threats to Validity
1. **Survivor selection bias:** Our forecast ledger observes only candidates that survived local/VM screening (the 32.3% tail past `dead-ends.tsv`'s pre-i9 filter). Unscreened paper-only ideas would exhibit lower realization slopes than the survivors here; conversely, applying a survivor-calibrated rule as a hard pre-VM filter risks severe extrapolation bias.
2. **Window scope (`M8`):** The ledger covers Dec 16–29 runs with explicit pre-registered point/range i9 forecasts (`n = 49` non-repeat ideas). Earlier Dec 12–15 runs without comparable pre-registered wall ratios (`osf-adopt`, `u8-handover`, `general-dispatch`) and unmeasured pre-VM engineering-hour / token costs are outside the recovered data.
3. **Static headroom feature:** `stage_room_pct` was coded per mechanism family rather than dynamically recomputed from each commit's historical `frontier/MODEL.md` ideal-parts table; however, `stage_headroom_only` performed poorly (`MAE 6.5–8.8 pp`), so this does not affect the main conclusions.
4. **Small effective sample size:** Even with 49 ideas, ideas cluster into 14 mechanism families; clustered bootstrap CIs properly reflect this finite-sample uncertainty.

### Recommended Prospective Shadow Protocol (Zero Risk to Criteria or Queue)
If `mibz2` wants to build a clean evidence base over the next 30+ i9 runs without touching acceptance criteria or queue ordering:
1. **Mechanical forecast logging:** Require each registration README/JSON to emit one machine-readable primary-cell record (`parent_ms`, `forecast_ratio`, `op_class`, `vm_full_decode_ratio`, `expect_seconds`, `guardrail_risk_flag`) *before* queueing, eliminating post-hoc scraping of "Missed predictions" prose.
2. **Shadow-only calibrated probability & guardrail tracking:** Log `koh_hierarchical_t` `P(>=1%)` and `P(>=3%)` alongside an explicit pre-run **guardrail-risk assessment** (`low / medium / high` on `text`, `records`, `onebyte`, `1T`) in shadow mode, evaluating Brier score for **joint adoption** (`primary pass AND guardrails pass`) after 30+ independent recipes.
3. **Keep hard shrinkage, EVI queue reordering, and automated i9 stopping OFF** until prospective shadow data demonstrates statistically significant improvement on joint adoption utility under realistic online arrival contention.
