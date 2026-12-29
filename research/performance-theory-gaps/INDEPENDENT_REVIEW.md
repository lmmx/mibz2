# Independent Adversarial Review and Resolution Record

This document records the independent read-only adversarial audit of commit `84ddd7882` on `research/performance-theory-gaps-eval` and the exact data, mathematical, and evaluation fixes applied to resolve its findings.

---

## Part 1. Independent Adversarial Audit (Commit `84ddd7882`, Verbatim)

### Overall Verdict: **Major revisions**

The core primary-source forensic audit of `forecast_shrink.py` (the H2 9.6x CPU-as-wall unit error, the omitted `#3814` arms including D5's sign flip, the `#3772` anchor/measurement mismatch, the `S*` repeat, and the `H81`/`b2v9`/`LB64` double-shrink) is **largely sound and important**. The codebase is clean, dependency-free, and deterministic.

However, independent verification against primary deltas, registration READMEs, `bench/workstation-queue.txt`, and `origin/evidence` tarballs uncovered **critical data-selection, hindsight-leakage, cost/adoption-attribution, and mathematical formulation defects** that materially distort Holdout A, the Queue-Ordering Replay, the Dec 26–29 queue depth audit, and the Stopping-Policy Replay. The quantitative tables in `results/eval_report.md` should not be cited as settled evidence until these issues are corrected.

### Critical Findings

#### C1. Systematic "Missed-Predictions Paragraph" Selection Bias in Post-Dec-23 Ledger Rows
- **Files:** `research/performance-theory-gaps/data/forecast_readback_ledger.tsv` lines 49–52, 58–60, 63–64, 71–72, 79.
- **Evidence:** Dec 24–28 readback deltas report numerical pre-run forecasts mostly in their **"Missed predictions"** bullet while summarizing passing cells qualitatively ("the rest fell inside their ranges"). The ledger transcribed the *missed-prediction outlier cell* instead of the primary pre-registered cell across at least 7 experiments:
  - `decode_parallel_lowt_u4_d` (L50): Selected failing `unpinned 4` (`0.92` -> `1.141`) from `2026-12-24-decode-parallel-low-thread-i9-readback.md` L19,28 instead of admitted `unpinned 2` (`0.527`) or passing `pinned 2/3/4` (`0.595/0.572/0.852`).
  - `stream_pool_predict_mixed_d` (L52): Selected explicitly `(not judged)` `mixed` (`0.92` -> `1.155`, the sole missed prediction in `2026-12-25-stream-pool-predict-readback.md` L18,26) instead of the primary `ADMIT` Wikidata x4 8/10/20T cells (`0.803/0.797/0.742`, all inside range). Meanwhile `stopping_trajectories.json` L31 uses the Wikidata cell (`forecast 23%`, `gain 20.3%`, `progress: true`) for the exact same run.
  - `stream_placement_10p_d` (L59): Selected contract Wikidata 10p (`0.885` -> `1.002`, missed bullet L36 of `2026-12-25-stream-placement-readback.md`), ignoring shared-core Wikidata x4 (`0.781–0.817`) which landed inside forecast.
  - `stream_pool_init_6p_d` (L49), `stream_dispatch_10p_d` (L58), `stream_shared_16t_d` (L79), `settled_front_ranks_4t_d` (L60): All drawn from the "Missed predictions" sentences (`2026-12-24-overnight-i9-readbacks.md` L25, `2026-12-25-stream-dispatch-readback.md` L31, `2026-12-28-stream-shared-readback.md` L33, `2026-12-26-settled-front-ranks-adopt-readback.md` L27). For `stream_shared_16t_d`, L33 only stated "at least 0.76", yet the ledger entered `range_mid = 0.7800 [0.76, 0.80]`.
- **Impact:** Conditioning post-Dec-23 rows on having been flagged as missed predictions artificially inflates Holdout A MAE (`6.2–7.0 pp` vs `2.6–2.8 pp` on homogeneous x4 LOMO) and degrades 0%/1% Brier/BSS. Every multi-cell run must pull its primary pre-registered cell from the frozen registration README/JSON, not the readback's "Missed predictions" paragraph.

#### C2. Post-Hoc Forecast Leakage in `bench-v6-in-context-i9` Rows
- **Files:** `forecast_readback_ledger.tsv` L4–11; `docs/journal/2026-12-19-v6-in-context.md` L99–102; `research/explorations/v6-in-context/README.md` L57–61, 182–196; `research/cost-map/results/retrospective-validation.json` L46–114.
- **Evidence:**
  - `v6_1t_j` (L5) has `forecast_ratio = 0.9940` and `measured_ratio = 0.9940` (zero error). In `v6-in-context/README.md` (the frozen pre-i9 registration), there was **no** `jcc32` VM stage bracket or `0.9940` forecast for V6. The `-0.60%` (`0.9940`) figure comes from `docs/journal/2026-12-19-v6-in-context.md` L102 — the **i9 stage-counter bracket collected inside `bench-v6-in-context-i9` itself**.
  - Similarly, `0.9965` (`v6_1t_d`), `0.9845` (`v6b_1t_d/j`), `0.9851` (`t5_1t_d/j`), and `0.9698` (`v6b_t5_1t_d/j`) were taken from `research/cost-map/results/retrospective-validation.json` (constructed retrospectively on Dec 20 after the i9 run), not from the pre-i9 VM figures in `v6-in-context/README.md` (`v6b` `0.970`, `t5` `0.979`, `v6b_t5` `0.968` default only).
- **Impact:** Contaminates the training set (`<= Dec 21`) and LOMO folds with 4 post-hoc-fitted `recombined` ideas (8 rows) that have near-zero forecast error, artificially inflating `recombined` accuracy.

#### C3. Every One of the 6 Positive Items in Queue-Replay Utility A Has a Data, Cost, or Adoption Defect
- **Files:** `forecast_readback_ledger.tsv` L47–48, 55–57, 60, 65–66, 74; `evaluate.py` L85–88, 441–460.
- **Evidence:**
  1. `wide_symbol_front`: Runtime halved by `max(actual_i9_min) = 20.89` across two rows sharing `idea_id = wide_symbol_front` (true recipe `41.77` effort / `44.68` wall, `expect = 60.0`); `parent_ms` inflated (`85.0` vs true `58.34` `wide-exe` / `54.80` `wide-lib` from `origin/evidence` tarball); `vm_or_kernel_ratio` (`0.6980`/`0.7960`) not in README (which reports 10T trial `0.83`/`0.78`).
  2. `frame_pool_frames`: Marked `adopted_to_default = 1` despite `2026-12-27-frame-pool-readback.md` L8 ("Verdict `LAZY_PAGES`. Nothing is adopted"); failed `records` and `onebyte` guards; `frame_demand_frames` (`#4153`, ordered for 0.5.40) was marked `is_repeat_same_arm = 1`. Also split `12.15m` recipe in half to `6.08m`.
  3. `front_ranks_3940`: Marked `adopted_to_default = 1` despite `SMALL GAIN` screen ("not a production claim"); only `front_ranks_adopt` was adopted.
  4. `settled_front_ranks`: `parent_ms = 90.0` (true 4T `70.95 ms`, true 1T `226.00 ms` from `origin/evidence` tarball), `expect = 75.0` (true `started.json` `90.0`).
  5. `scanner_input_window`: `expect = 60.0` retroactively included the post-STOP guardrail recheck (true `started.json` `30.0`).
  6. `strip_h81`: Divided indivisible `32.28m` recipe by 3 to `10.76m`.
- **Impact:** Queue-ordering replay must be evaluated at the **atomic recipe level**, using exact `started.json` `expect_seconds`, true `parent_ms`, and consistent adoption flags.

#### C4. Fundamental Mathematical & Leakage Flaws in `miso_ckg_per_min`
- **Files:** `evaluate.py` L568–598, 676; `models.py` L109–118, 392, 436, 490.
- **Evidence:**
  1. **Wrong decision problem:** `knowledge_gradient_single(mu_i, mu_best_other, sig_tilde)` solves Best-Arm Identification (deploying one winner without mandatory measurement), whereas mibz2 optimizations compose additively and cannot be adopted without an i9 run. Correct single-arm EVI competes against the adoption gate: `E[max(Y_i - g_i, 0)]`.
  2. **Utility-label leakage & broken online state:** Line 597 peeked at `_realized_gain_ms(pick, utility)` to update `incumbent_ms`, changing `first_5` between Utility A and Utility A+; online replay reset `incumbent_ms = 0.0` every step.
  3. **Post-run CI leakage (`rec.ci_se`):** `ci_se` computed from post-i9 `measured_ci_lo/hi` was injected at predict time into KOH, EvidenceTier, MISO, and CKG.

#### C5. Non-Chronological Adversarial Ordering, Bundled-Run Splitting, and Untested Passing Policy in Stopping Replay
- **Files:** `research/performance-theory-gaps/data/stopping_trajectories.json`; `evaluate.py` L837–1044; `test_suite.py` L91–103.
- **Evidence:**
  1. `atlas_hill_climb_3814` stacked all 4 failed VM probes first (`idx 1–4`), whereas `2026-12-20-atlas-hill-climb.md` L174–206 ran `I1b` (STRONG KEEP) first, `D1` before `D2/D3/D13`, `D5` before `G2`, and `A2/A6` in Round 3. Also split bundled `bench-atlas-stack-i9` into 4 sequential runs and omitted `factorial-v5` -> `sstar-confirm`.
  2. Bundled i9 runs (`strip_constructor_lb64`, `direct_lifecycle_4113`) were coded as sequential attempts; `V6b` was coded `switched_mechanism: false` despite switching from `fill(0)` `memset` to direct link stores.
  3. `stream-shared` was coded `adopted: true` here vs `adopted_to_default = 0` in the ledger; `stream-source-pool` idx 1 paired the 6p forecast (`15%`) with the 10u gain (`24.6%`).
  4. On unmodified trajectories, a VM-only regression cap saved `20.8%` of attempt count with `0` adopted wins lost (while saving `0.0%` of i9 minutes), exposing that the attempt-count bar treats 0-min VM probes identically to 90-min i9 runs.

### Major Findings

- **M1 (`forecast_shrink_audit.tsv` `#3781 elim-v6b`):** `0.9783 / 0.9905` is the real 10T `pf_v6b` measurement from `2026-12-19-v6b-and-split-flatq-stack-coordination.md` L10 paired with a `1t_fused` `0.9845` label (vs `10t_par_fused` `prediction.json` `0.9844 D / 0.9843 J`), not a build-swap error.
- **M2 (`expect_i9_min` hindsight leakage):** Post-Dec-23 `expect_i9_min` values drifted toward `actual_i9_min` rather than matching `started.json` `expect_seconds / 60`.
- **M3 (`FixedShrink040092Model` leakage & `op_class` inconsistency):** Hardcoded `(0.40, 0.92)` leaks Dec 19–21 labels on Walk-Forward and LOMO; `stream_pool_predict` was coded `new` in the ledger vs `recombined` in trajectories; `factorial_v5_p` (`P33`) was `new`, not `recombined`.
- **M4 (`MISOMultiSourceModel` GLS bug & mixed VM scales):** `eff_var2 = var2 / 0.5` yields overconfident variance `0.667 sigma^2` instead of exact bivariate GLS `0.75 sigma^2` at `rho = 0.5` and omits `param_var2`; `vm_or_kernel_ratio` mixed full-decode VM ratios, isolated single-stage kernels, and redundant Callgrind `U` copies; `atlas_h2_3814` was coded `paper_only` while carrying a Step 3.1 kernel ratio.
- **M5 (Shallow-clone bias & contention omission):** Shallow clone rooted at `2026-12-25T22:05Z` only observes the quietest 3-day tail (`13.4%` busy) rather than peak Dec 19–25 (`27.2%` busy), dropped standing release/History commits, and omitted cross-repo `upigz` contention.
- **M6 (Online queue time-travel):** `ready_at = started - window_hours` allowed iterative PR repairs (`stream-pool-gate`, `fallback-crossover`) to execute before their discovery runs (`stream-source-pool`, `forward-fallback`).
- **M7 (Unclustered bootstrap & pooled-AUC artifact):** IID bootstrap ignores family/PR clustering; LOMO/WF pooled AUC makes `zero_null` score `0.10–0.29` via leave-group-out anti-correlation.
- **M8 (Historical omissions):** Pre-Dec-19 deltas (`osf-adopt`, `u8-handover`, `general-dispatch`, etc.) and some Dec 19–25 trajectories (`decode-into`, `scanner-input-window`) are omitted.

### Minor Findings

1. Stale "Huber-like clipped" comment and omitted `n - 2` df adjustment in `KOHHierarchicalStudentTModel._fit_bayesian`.
2. Quantile crossing in `OrdinalLogisticModel` (`P(>=0%) < P(>=1%)` on `wide_symbol_front`).
3. Fixed `n = 200` Simpson quadrature tail error (`2.1e-5` at `df=5, t=100`, not exercised at `df=3`).
4. Stale docstring in `evaluate.py` (12 trajectories / 54 attempts vs 11 / 53).
5. Static hand-coded `stage_room_pct` per mechanism family.

---

## Part 2. Resolution Ledger & Empirical Impact

Every Critical finding (`C1–C5`), Major finding (`M1–M7`), and Minor code defect (`1, 2, 4`) was resolved before finalizing the journals. Scope boundaries (`M8`, `Minor 3 & 5`) are documented explicitly in the technical journal.

| Finding | Resolution Applied | Quantitative / Structural Impact |
|---|---|---|
| **C1** | Replaced all 7 post-Dec-23 missed-prediction outlier rows with their **primary pre-registered cells** verbatim from the frozen PR `#3923` (`README.md`, `predict/README.md`, `dispatch/README.md`, `placement/README.md`, `shared/README.md`), PR `#3965` (`u2`), and `settled-front-ranks/adopt/README.md` (`1T`) registrations. | Eliminated artificial MAE inflation on Holdout A: `raw_forecast` MAE dropped **`6.95 -> 4.66 pp`** (`3.67 -> 2.65 pp` on homogeneous x4-10T Chrono Dec 21) and Spearman rose **`0.554 -> 0.765`**. Critically, **`raw_forecast` now achieves the lowest MAE across ALL FIVE holdouts**, beating every shrinkage model! |
| **C2** | Dropped the 4 fabricated `jcc32` rows on `bench-v6-in-context-i9` and replaced the 4 post-hoc `retrospective-validation.json` forecasts with exact pre-i9 VM wall forecasts from `v6-in-context/README.md` L57–61, L193–195 (`v6 0.9969`, `v6b 0.970`, `t5 0.979`, `v6b_t5 0.968`, `op_class=new`). | Removed post-hoc near-zero errors from Dec 19 training/LOMO folds; `recombined` calibration is now strictly pre-readback. |
| **C3 + M2** | Mechanically extracted exact `expect_seconds / 60` and indivisible recipe `actual_i9_min` from `origin/evidence` `started.json` / `ended.json` / `batch-*.json` for all 36 recipes; fixed `wide_symbol_front` (`58.34 / 54.80 ms`, `41.77m` indivisible), `settled_front_ranks` (`226.0 ms` 1T, `90.0m`), `scanner_input_window` (`30.0m`), `frame_pool_frames` (`adopted_to_default=0`), `frame_demand_frames` (`is_repeat=0, adopted_to_default=1`), and `front_ranks_3940` (`adopted_to_default=0`). Rebuilt queue replay at the **atomic recipe level** (`n=22` indivisible post-Dec-21 recipes). | Eliminated 3.2x gain/min distortion on `wide_symbol_front` and half-cost splitting on `frame_pool` / `strip_h81`. |
| **C4** | (1) Implemented exact analytical Additive-Portfolio EVI (`expected_positive_excess` for Normal and Student-$t_3$) in `models.py` competing against the 1% gate; retained non-leaky `best_arm_kg_mismatch` as a theoretical control. (2) Eliminated utility-label peeking; enforced by unit test `test_queue_replay_non_leaky_across_utilities`. (3) Replaced predict-time `rec.ci_se` with fixed `PLANNED_OBS_SE = 0.008`; enforced by `test_zero_predict_time_ci_se_leakage`. | Verified zero leakage across all 12 models and all 8 non-oracle queue policies. Under Utility B, `portfolio_evi_per_min` (`0.6890`) beats `best_arm_kg_mismatch` (`0.6224`), confirming the additive-portfolio vs best-arm distinction empirically. |
| **C5** | Reordered `atlas_hill_climb_3814` to true Round 2 -> Round 3 chronology (`I1b` first, `D1` before `D2/D3/D13`, `D5` before `G2`, `A2/A6` in R3) followed by atomic `bench-atlas-stack-i9` -> `factorial-v5` -> `sstar-confirm`; kept `strip_constructor_lb64` and `direct_lifecycle_4113` as atomic bundled i9 recipes; coded `V6b` as `switched_mechanism=true`; reconciled `stream-shared` (`adopted=false, accepted_owner=true`); added `vm_regression_stop_5pct` and `vm_fail_cap2_drop_neg_i9` and separated attempt-count savings from i9-minute savings. | `shrink_040_gate_3pct` now kills `8/8` adopted-default wins; `mech_reset_patience_w1` loses `0` wins (saving `7.7%` attempts / `3.0%` i9 min); VM-only rules lose `0` wins and save `15.4–19.2%` attempts but only `0.0–1.6%` i9 min. **0/16 policies** pass `>=20% i9 min saved & 0 wins lost`. |
| **M1** | Corrected `forecast_shrink_audit.tsv` L4–5 (`#3781 elim-v6b`) to record exact 10T `pf_v6b` measurements (`0.9783 D / 0.9905 J`) against `prediction.json` (`0.9844 / 0.9843`). | Audited no-repeat `recombined` slope updated cleanly from `0.8430` to `0.8474` (`sd 0.0091`). |
| **M3** | Fixed `stream_pool_predict` -> `recombined` and `factorial_v5_p` (`P33`) -> `new`; added explicit leakage disclosure on `shrink_fixed_040_092` for Holdouts B, C, D in `eval_report.md` and technical journal. | Eliminated `op_class` inconsistency and highlighted in-sample leakage of hardcoded `(0.40, 0.92)` on Dec 19–21 folds. |
| **M4** | Added `vm_ratio_scope` column (`full_decode_vm`, `stage_kernel`, `callgrind_count`, `none`) so `MISOMultiSourceModel` fuses ONLY same-scale `full_decode_vm` ratios via exact bivariate correlated-source GLS (`rho = 0.5`, exact variance `w1^2 v1 + w2^2 v2 + 2 rho w1 w2 s1 s2`, including `param_var2`); fixed `atlas_h2_3814` -> `vm_or_kernel`. | Eliminated 10–14x stage-kernel scale mixing, Callgrind `U` self-fusion, and overconfident GLS variance. |
| **M5** | Replaced biased Dec 26–29-only pending-depth claim with period-by-period utilization from `origin/evidence` (`Dec 19–25 peak: 27.2% busy, 28 back-to-back <5m runs` vs `Dec 26–29 tail: 13.4% busy, 6 back-to-back`), explicit shallow-clone caveat, and release/History + `upigz` contention note. | Honest, unbiased characterization of workstation utilization and contention. |
| **M6** | Added `requires_recipe` DAG column and enforced prerequisite ordering in `_simulate_dag_schedule` for BOTH offline and online queue replays. | Eliminated time-travel of iterative PR repairs ahead of their discovery runs. |
| **M7** | Added mechanism-family clustered bootstrap 95% CIs (`n_boot = 2000`) alongside IID paired CIs in `evaluate.py` and `eval_report.md`, plus explicit pooled-AUC leave-group-out caveat. | Clustered CIs honestly widen Spearman bounds (e.g., Holdout A `raw_forecast`: IID `[+0.565, +0.876]` -> Clustered `[+0.362, +0.876]`) while confirming significance of 3% gate BSS. |
| **Minor 1, 2, 4** | Fixed `KOHHierarchicalStudentTModel` df (`max(n - 2, 1)`) and comment; added monotone PAV projection in `OrdinalLogisticModel` (verified across all 12 models by `test_all_models_gate_probabilities_monotonic_and_bounded`); updated `evaluate.py` docstring. | Zero quantile crossing across all 12 models; 13/13 unit tests pass with zero warnings. |
| **Scoped Caveats (M8, Minor 3 & 5)** | Explicitly documented in the Technical Journal Limitations section: ledger covers Dec 16–29 pre-registered point/range forecasts (excluding earlier pre-Dec-16 runs without comparable pre-registered wall ratios) and uses static stage headroom baselines (`stage_room_pct`). | Transparent scope boundaries for prospective evaluation. |
