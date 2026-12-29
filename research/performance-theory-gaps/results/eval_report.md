# Retrospective Evaluation Report: Performance-Theory Gaps in mibz2 (Post-Audit Revision)

Generated deterministically by `python3 research/performance-theory-gaps/evaluate.py`.

## 1. Dataset Summary

- Non-repeat ideas (all workloads): **49** across **14** mechanism families
- Non-repeat ideas (homogeneous Wikidata x4 10T): **38** across **12** mechanism families
- Sensitivity set (with same-arm repeats): **51** ideas

> **Methodological Notes:** (1) `shrink_fixed_040_092` uses constants fitted on Dec 19–21 data and is therefore strictly out-of-sample ONLY on Holdouts A & E (`> Dec 21`); on Walk-Forward and LOMO (Holdouts B, C, D) it leaks held-out Dec 19–21 labels. (2) Pooled ROC-AUC on LOMO/Walk-Forward exhibits leave-group-out anti-correlation for `zero_null` (`AUC < 0.50`); interpret Brier/BSS and Spearman alongside within-split metrics.

## 2. Holdout A: All Non-Repeat Chronological (<= Dec 21 -> Dec 22-29) (n=29)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 4.66 | 2.65 | +1.49 | 0.765 | 0.40 | 0.129 | -0.101 | 0.42 | 0.197 | -0.008 | 0.134 | +0.511 | 0.907 | 0 | 1 |
| `zero_null` | 12.41 | 6.07 | -11.50 | 0.000 | 0.00 | 0.121 | -0.031 | 0.41 | 0.215 | -0.102 | 0.327 | -0.192 | 0.500 | 0 | 5 |
| `class_base_rate` | 9.79 | 5.14 | -8.11 | 0.499 | 0.40 | 0.117 | +0.000 | 0.39 | 0.195 | +0.000 | 0.274 | +0.000 | 0.750 | 3 | 3 |
| `stage_headroom_only` | 8.79 | 4.89 | -4.98 | 0.494 | 0.20 | 0.154 | -0.314 | 0.58 | 0.193 | +0.010 | 0.195 | +0.288 | 0.745 | 0 | 3 |
| `shrink_fixed_040_092` | 5.79 | 4.02 | -3.11 | 0.767 | 0.20 | 0.122 | -0.045 | 0.36 | 0.157 | +0.197 | 0.121 | +0.560 | 0.917 | 2 | 2 |
| `shrink_origin_ols` | 6.20 | 4.19 | -3.02 | 0.759 | 0.20 | 0.121 | -0.033 | 0.35 | 0.150 | +0.231 | 0.129 | +0.530 | 0.917 | 2 | 2 |
| `affine_discrepancy` | 5.50 | 3.14 | -2.17 | 0.767 | 0.20 | 0.125 | -0.065 | 0.37 | 0.165 | +0.158 | 0.124 | +0.548 | 0.917 | 2 | 2 |
| `koh_hierarchical_t` | 6.44 | 3.79 | -2.99 | 0.749 | 0.20 | 0.114 | +0.030 | 0.35 | 0.155 | +0.208 | 0.129 | +0.530 | 0.917 | 2 | 2 |
| `evidence_tier_discrepancy` | 5.76 | 3.86 | -2.27 | 0.749 | 0.20 | 0.140 | -0.197 | 0.41 | 0.183 | +0.063 | 0.138 | +0.499 | 0.901 | 3 | 3 |
| `miso_multi_source` | 6.47 | 3.72 | -3.00 | 0.752 | 0.20 | 0.114 | +0.027 | 0.35 | 0.154 | +0.211 | 0.128 | +0.532 | 0.919 | 2 | 2 |
| `ordinal_logistic` | 6.44 | 3.79 | -2.99 | 0.771 | 0.20 | 0.107 | +0.083 | 0.34 | 0.180 | +0.078 | 0.169 | +0.385 | 0.917 | 2 | 2 |
| `regime_mixture` | 5.90 | 4.17 | -3.34 | 0.767 | 0.20 | 0.130 | -0.112 | 0.40 | 0.156 | +0.200 | 0.130 | +0.527 | 0.917 | 2 | 2 |

### Paired Bootstrap 95% CIs (IID & Family-Clustered; negative delta = better than baseline)

| Model | Spearman CI (IID) | Spearman CI (Clustered) | dMAE vs raw (IID) | dMAE vs raw (Clust.) | dBrier@0% vs base | dBrier@1% vs base | dBrier@3% vs base (IID) | dBrier@3% vs base (Clust.) |
|---|---|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.565, +0.876] | [+0.362, +0.876] | [+0.00, +0.00] | [+0.00, +0.00] | [-0.024, +0.057] | [-0.056, +0.068] | [-0.269, -0.003] | [-0.297, -0.037] |
| `shrink_fixed_040_092` | [+0.578, +0.873] | [+0.313, +0.894] | [-0.53, +3.03] | [-0.55, +3.16] | [-0.025, +0.039] | [-0.105, +0.033] | [-0.254, -0.059] | [-0.263, -0.070] |
| `shrink_origin_ols` | [+0.576, +0.854] | [+0.299, +0.884] | [-0.41, +3.92] | [-0.16, +4.11] | [-0.026, +0.036] | [-0.120, +0.032] | [-0.245, -0.051] | [-0.257, -0.055] |
| `koh_hierarchical_t` | [+0.570, +0.845] | [+0.281, +0.866] | [-0.23, +4.35] | [+0.01, +4.61] | [-0.026, +0.027] | [-0.096, +0.018] | [-0.242, -0.056] | [-0.254, -0.057] |
| `miso_multi_source` | [+0.570, +0.849] | [+0.298, +0.880] | [-0.19, +4.35] | [+0.09, +4.63] | [-0.027, +0.028] | [-0.096, +0.017] | [-0.243, -0.054] | [-0.253, -0.058] |
| `ordinal_logistic` | [+0.571, +0.874] | [+0.304, +0.894] | [-0.23, +4.35] | [+0.01, +4.61] | [-0.028, +0.012] | [-0.035, +0.007] | [-0.188, -0.030] | [-0.204, -0.037] |
| `regime_mixture` | [+0.578, +0.873] | [+0.313, +0.894] | [-0.49, +3.21] | [-0.48, +3.36] | [-0.021, +0.048] | [-0.109, +0.033] | [-0.239, -0.056] | [-0.245, -0.068] |

## 3. Holdout B: All Non-Repeat Chronological Walk-Forward (n=39)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 3.81 | 1.92 | +1.41 | 0.748 | 0.40 | 0.122 | +0.042 | 0.37 | 0.169 | +0.158 | 0.140 | +0.340 | 0.904 | 1 | 4 |
| `zero_null` | 9.69 | 4.02 | -8.88 | 0.000 | 0.00 | 0.134 | -0.048 | 0.44 | 0.221 | -0.104 | 0.266 | -0.250 | 0.438 | 0 | 10 |
| `class_base_rate` | 8.50 | 5.79 | -2.31 | 0.323 | 0.00 | 0.128 | +0.000 | 0.41 | 0.200 | +0.000 | 0.213 | +0.000 | 0.690 | 3 | 3 |
| `stage_headroom_only` | 7.64 | 4.86 | -1.51 | 0.504 | 0.20 | 0.174 | -0.363 | 0.56 | 0.228 | -0.135 | 0.213 | -0.003 | 0.732 | 3 | 5 |
| `shrink_fixed_040_092` | 4.58 | 2.31 | -2.19 | 0.758 | 0.20 | 0.116 | +0.087 | 0.34 | 0.163 | +0.185 | 0.102 | +0.518 | 0.920 | 5 | 5 |
| `shrink_origin_ols` | 3.94 | 2.21 | -0.26 | 0.742 | 0.20 | 0.124 | +0.025 | 0.37 | 0.163 | +0.187 | 0.107 | +0.498 | 0.928 | 3 | 4 |
| `affine_discrepancy` | 3.97 | 2.26 | -0.26 | 0.737 | 0.20 | 0.128 | -0.002 | 0.37 | 0.161 | +0.199 | 0.103 | +0.516 | 0.928 | 3 | 5 |
| `koh_hierarchical_t` | 3.93 | 2.29 | -0.23 | 0.707 | 0.20 | 0.130 | -0.020 | 0.39 | 0.156 | +0.222 | 0.100 | +0.530 | 0.925 | 3 | 5 |
| `evidence_tier_discrepancy` | 4.02 | 2.49 | -0.17 | 0.693 | 0.20 | 0.142 | -0.115 | 0.42 | 0.193 | +0.037 | 0.118 | +0.445 | 0.883 | 3 | 7 |
| `miso_multi_source` | 3.77 | 2.16 | -0.38 | 0.720 | 0.40 | 0.129 | -0.014 | 0.38 | 0.154 | +0.230 | 0.098 | +0.539 | 0.921 | 3 | 6 |
| `ordinal_logistic` | 3.93 | 2.29 | -0.23 | 0.682 | 0.20 | 0.126 | +0.013 | 0.39 | 0.185 | +0.075 | 0.145 | +0.319 | 0.854 | 0 | 5 |
| `regime_mixture` | 4.03 | 2.11 | -1.50 | 0.746 | 0.40 | 0.139 | -0.086 | 0.42 | 0.159 | +0.207 | 0.111 | +0.477 | 0.922 | 3 | 5 |

### Paired Bootstrap 95% CIs (IID & Family-Clustered; negative delta = better than baseline)

| Model | Spearman CI (IID) | Spearman CI (Clustered) | dMAE vs raw (IID) | dMAE vs raw (Clust.) | dBrier@0% vs base | dBrier@1% vs base | dBrier@3% vs base (IID) | dBrier@3% vs base (Clust.) |
|---|---|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.523, +0.872] | [+0.453, +0.897] | [+0.00, +0.00] | [+0.00, +0.00] | [-0.044, +0.032] | [-0.081, +0.025] | [-0.167, +0.025] | [-0.152, -0.004] |
| `shrink_fixed_040_092` | [+0.545, +0.868] | [+0.457, +0.879] | [-0.51, +2.25] | [-0.48, +2.23] | [-0.048, +0.024] | [-0.099, +0.029] | [-0.185, -0.040] | [-0.180, -0.047] |
| `shrink_origin_ols` | [+0.515, +0.856] | [+0.440, +0.858] | [-0.95, +1.25] | [-1.21, +1.21] | [-0.043, +0.034] | [-0.094, +0.023] | [-0.171, -0.043] | [-0.168, -0.060] |
| `koh_hierarchical_t` | [+0.455, +0.849] | [+0.342, +0.864] | [-0.88, +1.18] | [-1.14, +1.13] | [-0.027, +0.033] | [-0.095, +0.009] | [-0.180, -0.050] | [-0.174, -0.065] |
| `miso_multi_source` | [+0.467, +0.855] | [+0.384, +0.865] | [-1.16, +1.09] | [-1.60, +1.08] | [-0.029, +0.033] | [-0.096, +0.007] | [-0.183, -0.049] | [-0.174, -0.066] |
| `ordinal_logistic` | [+0.421, +0.825] | [+0.310, +0.807] | [-0.88, +1.18] | [-1.14, +1.13] | [-0.017, +0.015] | [-0.047, +0.018] | [-0.131, -0.009] | [-0.131, -0.008] |
| `regime_mixture` | [+0.521, +0.866] | [+0.440, +0.878] | [-0.85, +1.45] | [-1.23, +1.52] | [-0.041, +0.057] | [-0.100, +0.020] | [-0.169, -0.039] | [-0.160, -0.054] |

## 4. Holdout C: All Non-Repeat Leave-One-Mechanism-Family-Out (LOMO) (n=49)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 3.39 | 1.58 | +1.32 | 0.762 | 0.60 | 0.120 | -0.013 | 0.37 | 0.153 | +0.204 | 0.154 | +0.216 | 0.907 | 0 | 4 |
| `zero_null` | 8.95 | 3.72 | -8.31 | 0.000 | 0.00 | 0.128 | -0.072 | 0.43 | 0.218 | -0.132 | 0.277 | -0.408 | 0.102 | 0 | 15 |
| `class_base_rate` | 9.16 | 6.22 | -0.06 | 0.134 | 0.00 | 0.119 | +0.000 | 0.39 | 0.192 | +0.000 | 0.197 | +0.000 | 0.571 | 0 | 0 |
| `stage_headroom_only` | 7.93 | 5.86 | +0.34 | 0.563 | 0.20 | 0.143 | -0.202 | 0.48 | 0.188 | +0.021 | 0.235 | -0.194 | 0.771 | 0 | 6 |
| `shrink_fixed_040_092` | 3.95 | 2.03 | -1.90 | 0.769 | 0.40 | 0.109 | +0.084 | 0.33 | 0.151 | +0.214 | 0.109 | +0.448 | 0.921 | 7 | 7 |
| `shrink_origin_ols` | 3.42 | 1.57 | +0.02 | 0.757 | 0.40 | 0.121 | -0.021 | 0.37 | 0.151 | +0.215 | 0.142 | +0.280 | 0.907 | 0 | 6 |
| `affine_discrepancy` | 3.51 | 1.93 | -0.04 | 0.743 | 0.40 | 0.123 | -0.035 | 0.37 | 0.151 | +0.215 | 0.141 | +0.284 | 0.896 | 0 | 7 |
| `koh_hierarchical_t` | 3.48 | 1.94 | -0.08 | 0.747 | 0.40 | 0.116 | +0.025 | 0.36 | 0.151 | +0.213 | 0.135 | +0.316 | 0.896 | 1 | 7 |
| `evidence_tier_discrepancy` | 3.57 | 1.72 | -0.11 | 0.723 | 0.40 | 0.120 | -0.012 | 0.37 | 0.169 | +0.121 | 0.137 | +0.302 | 0.894 | 1 | 8 |
| `miso_multi_source` | 3.52 | 2.03 | -0.47 | 0.711 | 0.40 | 0.128 | -0.075 | 0.42 | 0.166 | +0.139 | 0.141 | +0.281 | 0.887 | 1 | 8 |
| `ordinal_logistic` | 3.48 | 1.94 | -0.08 | 0.703 | 0.40 | 0.117 | +0.019 | 0.37 | 0.173 | +0.100 | 0.141 | +0.283 | 0.848 | 2 | 7 |
| `regime_mixture` | 3.63 | 1.84 | -1.42 | 0.767 | 0.40 | 0.148 | -0.242 | 0.45 | 0.160 | +0.166 | 0.126 | +0.359 | 0.917 | 1 | 7 |

### Paired Bootstrap 95% CIs (IID & Family-Clustered; negative delta = better than baseline)

| Model | Spearman CI (IID) | Spearman CI (Clustered) | dMAE vs raw (IID) | dMAE vs raw (Clust.) | dBrier@0% vs base | dBrier@1% vs base | dBrier@3% vs base (IID) | dBrier@3% vs base (Clust.) |
|---|---|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.571, +0.882] | [+0.494, +0.911] | [+0.00, +0.00] | [+0.00, +0.00] | [-0.034, +0.035] | [-0.080, -0.001] | [-0.114, +0.026] | [-0.096, +0.001] |
| `shrink_fixed_040_092` | [+0.587, +0.876] | [+0.504, +0.900] | [-0.49, +1.86] | [-0.59, +1.86] | [-0.043, +0.020] | [-0.091, +0.012] | [-0.154, -0.029] | [-0.147, -0.031] |
| `shrink_origin_ols` | [+0.566, +0.876] | [+0.488, +0.903] | [-0.70, +0.69] | [-0.74, +0.86] | [-0.034, +0.037] | [-0.083, -0.004] | [-0.123, +0.009] | [-0.102, -0.018] |
| `koh_hierarchical_t` | [+0.545, +0.867] | [+0.463, +0.889] | [-0.65, +0.77] | [-0.66, +0.91] | [-0.039, +0.030] | [-0.084, +0.002] | [-0.130, +0.003] | [-0.112, -0.023] |
| `miso_multi_source` | [+0.494, +0.849] | [+0.430, +0.855] | [-0.74, +0.92] | [-0.77, +1.08] | [-0.033, +0.047] | [-0.077, +0.023] | [-0.130, +0.011] | [-0.110, -0.001] |
| `ordinal_logistic` | [+0.472, +0.844] | [+0.417, +0.837] | [-0.65, +0.77] | [-0.66, +0.91] | [-0.009, +0.005] | [-0.047, +0.007] | [-0.108, -0.007] | [-0.107, -0.004] |
| `regime_mixture` | [+0.579, +0.880] | [+0.499, +0.901] | [-0.64, +1.18] | [-0.86, +1.48] | [-0.022, +0.078] | [-0.081, +0.013] | [-0.128, -0.019] | [-0.112, -0.036] |

## 5. Holdout D: Homogeneous Wikidata x4 10T LOMO (n=38)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 2.25 | 1.54 | +0.63 | 0.740 | 0.80 | 0.112 | +0.138 | 0.34 | 0.167 | +0.182 | 0.156 | +0.232 | 0.882 | 1 | 4 |
| `zero_null` | 7.29 | 3.44 | -6.72 | 0.000 | 0.00 | 0.141 | -0.085 | 0.47 | 0.237 | -0.159 | 0.283 | -0.398 | 0.082 | 0 | 12 |
| `class_base_rate` | 7.24 | 4.20 | -0.47 | 0.160 | 0.00 | 0.130 | +0.000 | 0.41 | 0.204 | +0.000 | 0.203 | +0.000 | 0.601 | 1 | 5 |
| `stage_headroom_only` | 6.94 | 4.97 | -0.43 | 0.648 | 0.40 | 0.160 | -0.227 | 0.49 | 0.208 | -0.016 | 0.218 | -0.074 | 0.792 | 3 | 5 |
| `shrink_fixed_040_092` | 2.72 | 1.95 | -1.25 | 0.746 | 0.80 | 0.108 | +0.165 | 0.32 | 0.161 | +0.215 | 0.136 | +0.331 | 0.899 | 6 | 6 |
| `shrink_origin_ols` | 2.46 | 1.20 | +0.26 | 0.730 | 0.80 | 0.113 | +0.131 | 0.34 | 0.165 | +0.194 | 0.152 | +0.251 | 0.874 | 1 | 5 |
| `affine_discrepancy` | 2.48 | 1.42 | -0.15 | 0.701 | 0.80 | 0.122 | +0.061 | 0.36 | 0.165 | +0.195 | 0.150 | +0.260 | 0.846 | 3 | 6 |
| `koh_hierarchical_t` | 2.42 | 1.35 | -0.09 | 0.692 | 0.80 | 0.121 | +0.069 | 0.35 | 0.169 | +0.171 | 0.150 | +0.258 | 0.846 | 4 | 6 |
| `evidence_tier_discrepancy` | 2.45 | 1.28 | -0.11 | 0.693 | 0.80 | 0.118 | +0.090 | 0.35 | 0.189 | +0.075 | 0.153 | +0.243 | 0.863 | 3 | 6 |
| `miso_multi_source` | 2.47 | 1.73 | -0.16 | 0.672 | 0.80 | 0.131 | -0.010 | 0.40 | 0.184 | +0.099 | 0.158 | +0.220 | 0.847 | 4 | 6 |
| `ordinal_logistic` | 2.42 | 1.35 | -0.09 | 0.639 | 0.80 | 0.128 | +0.018 | 0.40 | 0.191 | +0.065 | 0.163 | +0.196 | 0.824 | 0 | 6 |
| `regime_mixture` | 2.67 | 1.77 | -0.93 | 0.729 | 0.80 | 0.134 | -0.032 | 0.41 | 0.165 | +0.195 | 0.134 | +0.338 | 0.890 | 3 | 6 |

### Paired Bootstrap 95% CIs (IID & Family-Clustered; negative delta = better than baseline)

| Model | Spearman CI (IID) | Spearman CI (Clustered) | dMAE vs raw (IID) | dMAE vs raw (Clust.) | dBrier@0% vs base | dBrier@1% vs base | dBrier@3% vs base (IID) | dBrier@3% vs base (Clust.) |
|---|---|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.479, +0.888] | [+0.384, +0.924] | [+0.00, +0.00] | [+0.00, +0.00] | [-0.054, +0.014] | [-0.091, +0.021] | [-0.138, +0.052] | [-0.126, +0.024] |
| `shrink_fixed_040_092` | [+0.501, +0.881] | [+0.389, +0.898] | [-0.46, +1.69] | [-0.55, +1.69] | [-0.059, +0.012] | [-0.100, +0.012] | [-0.139, +0.001] | [-0.119, -0.017] |
| `shrink_origin_ols` | [+0.465, +0.875] | [+0.379, +0.894] | [-0.22, +0.95] | [-0.17, +0.80] | [-0.054, +0.016] | [-0.091, +0.015] | [-0.135, +0.039] | [-0.121, +0.011] |
| `koh_hierarchical_t` | [+0.404, +0.857] | [+0.300, +0.887] | [-0.36, +0.95] | [-0.25, +0.74] | [-0.054, +0.034] | [-0.101, +0.033] | [-0.140, +0.040] | [-0.117, +0.007] |
| `miso_multi_source` | [+0.367, +0.848] | [+0.278, +0.850] | [-0.39, +1.05] | [-0.30, +0.87] | [-0.045, +0.042] | [-0.088, +0.049] | [-0.128, +0.042] | [-0.103, +0.010] |
| `ordinal_logistic` | [+0.325, +0.836] | [+0.237, +0.852] | [-0.36, +0.95] | [-0.25, +0.74] | [-0.013, +0.009] | [-0.045, +0.018] | [-0.092, +0.009] | [-0.077, -0.006] |
| `regime_mixture` | [+0.463, +0.876] | [+0.362, +0.896] | [-0.30, +1.43] | [-0.40, +1.49] | [-0.048, +0.052] | [-0.091, +0.009] | [-0.135, -0.006] | [-0.113, -0.024] |

## 6. Holdout E: Homogeneous Wikidata x4 10T Chronological (<= Dec 21 -> Dec 22-29) (n=22)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 2.65 | 1.58 | +0.23 | 0.739 | 0.80 | 0.125 | +0.083 | 0.37 | 0.213 | -0.020 | 0.141 | +0.379 | 0.896 | 0 | 1 |
| `zero_null` | 9.28 | 4.26 | -8.54 | 0.000 | 0.00 | 0.125 | +0.085 | 0.42 | 0.239 | -0.144 | 0.272 | -0.195 | 0.500 | 0 | 3 |
| `class_base_rate` | 6.86 | 4.08 | -5.55 | 0.643 | 0.80 | 0.137 | +0.000 | 0.44 | 0.209 | +0.000 | 0.228 | +0.000 | 0.750 | 2 | 2 |
| `stage_headroom_only` | 6.50 | 5.16 | -3.14 | 0.693 | 0.80 | 0.146 | -0.072 | 0.44 | 0.197 | +0.056 | 0.189 | +0.172 | 0.808 | 0 | 2 |
| `shrink_fixed_040_092` | 3.65 | 3.33 | -2.13 | 0.722 | 0.80 | 0.124 | +0.092 | 0.36 | 0.181 | +0.131 | 0.153 | +0.330 | 0.896 | 2 | 2 |
| `shrink_origin_ols` | 3.58 | 2.17 | -1.94 | 0.713 | 0.80 | 0.127 | +0.069 | 0.37 | 0.172 | +0.178 | 0.170 | +0.255 | 0.896 | 2 | 2 |
| `affine_discrepancy` | 3.33 | 2.33 | -1.59 | 0.722 | 0.80 | 0.132 | +0.032 | 0.38 | 0.181 | +0.135 | 0.148 | +0.350 | 0.896 | 2 | 2 |
| `koh_hierarchical_t` | 3.47 | 1.99 | -1.69 | 0.722 | 0.80 | 0.121 | +0.115 | 0.36 | 0.175 | +0.162 | 0.157 | +0.311 | 0.896 | 2 | 2 |
| `evidence_tier_discrepancy` | 3.31 | 2.45 | -1.42 | 0.709 | 0.80 | 0.150 | -0.096 | 0.42 | 0.202 | +0.033 | 0.147 | +0.357 | 0.887 | 2 | 2 |
| `miso_multi_source` | 3.47 | 1.99 | -1.68 | 0.726 | 0.80 | 0.121 | +0.116 | 0.36 | 0.174 | +0.166 | 0.156 | +0.316 | 0.900 | 2 | 2 |
| `ordinal_logistic` | 3.47 | 1.99 | -1.69 | 0.718 | 0.80 | 0.112 | +0.184 | 0.36 | 0.204 | +0.022 | 0.169 | +0.257 | 0.896 | 0 | 2 |
| `regime_mixture` | 3.85 | 3.44 | -2.51 | 0.722 | 0.80 | 0.152 | -0.111 | 0.46 | 0.178 | +0.147 | 0.154 | +0.324 | 0.896 | 2 | 2 |

### Paired Bootstrap 95% CIs (IID & Family-Clustered; negative delta = better than baseline)

| Model | Spearman CI (IID) | Spearman CI (Clustered) | dMAE vs raw (IID) | dMAE vs raw (Clust.) | dBrier@0% vs base | dBrier@1% vs base | dBrier@3% vs base (IID) | dBrier@3% vs base (Clust.) |
|---|---|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.369, +0.905] | [+0.111, +0.909] | [+0.00, +0.00] | [+0.00, +0.00] | [-0.053, +0.041] | [-0.059, +0.076] | [-0.212, +0.042] | [-0.258, +0.017] |
| `shrink_fixed_040_092` | [+0.360, +0.872] | [+0.074, +0.867] | [-0.34, +2.92] | [-0.30, +2.83] | [-0.045, +0.023] | [-0.109, +0.055] | [-0.169, +0.005] | [-0.158, -0.011] |
| `shrink_origin_ols` | [+0.359, +0.864] | [+0.074, +0.867] | [-0.64, +3.34] | [-0.22, +2.55] | [-0.036, +0.018] | [-0.129, +0.053] | [-0.150, +0.018] | [-0.148, +0.049] |
| `koh_hierarchical_t` | [+0.360, +0.872] | [+0.074, +0.867] | [-0.65, +3.10] | [-0.28, +2.30] | [-0.045, +0.015] | [-0.116, +0.048] | [-0.161, +0.004] | [-0.151, +0.019] |
| `miso_multi_source` | [+0.370, +0.873] | [+0.092, +0.867] | [-0.65, +3.10] | [-0.29, +2.30] | [-0.046, +0.015] | [-0.117, +0.046] | [-0.161, +0.003] | [-0.152, +0.016] |
| `ordinal_logistic` | [+0.348, +0.871] | [+0.062, +0.867] | [-0.65, +3.10] | [-0.28, +2.30] | [-0.053, +0.008] | [-0.030, +0.023] | [-0.126, -0.002] | [-0.124, -0.004] |
| `regime_mixture` | [+0.360, +0.872] | [+0.074, +0.867] | [-0.33, +3.32] | [-0.16, +3.12] | [-0.019, +0.050] | [-0.120, +0.059] | [-0.152, -0.007] | [-0.145, -0.028] |

## 7. Atomic Recipe-Level Causal-DAG Queue-Ordering Replay (Post-Dec-21)

### Utility A: Adopted to Default Only (n=22 indivisible recipes, positive=6)

| Policy | Offline DAG AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.4502 | 14.36 | 869.9 | 0.4502 | 0.4502 |
| `oracle_gain_per_min` | 0.6843 | 0.00 | 728.2 | 0.4502 | 0.4502 |
| `raw_forecast_gain` | 0.2497 | 36.37 | 818.8 | 0.4502 | 0.4502 |
| `raw_forecast_per_min` | 0.2509 | 36.37 | 767.0 | 0.4502 | 0.4502 |
| `shrink_040_092_per_min` | 0.2509 | 36.37 | 767.0 | 0.4502 | 0.4502 |
| `portfolio_evi_per_min` | 0.2855 | 36.37 | 724.3 | 0.4502 | 0.4502 |
| `guardrail_aware_portfolio_evi` | 0.2389 | 36.37 | 767.0 | 0.4502 | 0.4502 |
| `best_arm_kg_mismatch` | 0.3978 | 18.09 | 742.3 | 0.4502 | 0.4502 |
| `ucb_explore_per_min` | 0.4094 | 19.13 | 767.0 | 0.4502 | 0.4502 |

### Utility A+: Adopted + Contract-Accepted Owner-Pending (n=22 indivisible recipes, positive=7)

| Policy | Offline DAG AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.2751 | 14.36 | 858.5 | 0.2751 | 0.2751 |
| `oracle_gain_per_min` | 0.4950 | 0.00 | 658.5 | 0.2751 | 0.2751 |
| `raw_forecast_gain` | 0.3672 | 5.99 | 700.7 | 0.2751 | 0.2751 |
| `raw_forecast_per_min` | 0.3504 | 36.37 | 711.2 | 0.2751 | 0.2751 |
| `shrink_040_092_per_min` | 0.3679 | 5.99 | 711.2 | 0.2751 | 0.2751 |
| `portfolio_evi_per_min` | 0.3887 | 5.99 | 700.7 | 0.2751 | 0.2751 |
| `guardrail_aware_portfolio_evi` | 0.3607 | 5.99 | 670.1 | 0.2751 | 0.2751 |
| `best_arm_kg_mismatch` | 0.3613 | 18.09 | 742.3 | 0.2751 | 0.2751 |
| `ucb_explore_per_min` | 0.4405 | 19.13 | 702.4 | 0.2751 | 0.2751 |

### Utility B: Any Positive Primary Speedup (Ignoring Guardrails) (n=22 indivisible recipes, positive=20)

| Policy | Offline DAG AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.6145 | 40.04 | 613.5 | 0.6145 | 0.6145 |
| `oracle_gain_per_min` | 0.7260 | 0.00 | 468.9 | 0.6156 | 0.6374 |
| `raw_forecast_gain` | 0.6864 | 6.20 | 487.1 | 0.6156 | 0.6372 |
| `raw_forecast_per_min` | 0.6860 | 36.37 | 514.0 | 0.6156 | 0.6370 |
| `shrink_040_092_per_min` | 0.6865 | 6.20 | 503.6 | 0.6156 | 0.6370 |
| `portfolio_evi_per_min` | 0.6890 | 20.67 | 524.2 | 0.6156 | 0.6374 |
| `guardrail_aware_portfolio_evi` | 0.6887 | 2.53 | 482.4 | 0.6149 | 0.6364 |
| `best_arm_kg_mismatch` | 0.6224 | 37.45 | 603.1 | 0.6156 | 0.6372 |
| `ucb_explore_per_min` | 0.7036 | 24.47 | 472.4 | 0.6152 | 0.6366 |

## 8. Historical Queue Utilization & Dead-Ends Audit

- Overall Dec 12–29 (212 receipts): **81.8h / 405.4h (20.2% busy)**; **77** idle gaps >1h, **12** >6h, max **32.4h**.
- Peak Dec 19–25 (91 receipts): **43.3h / 159.2h (27.2% busy)**, **28** back-to-back runs (<5m gap).
- Tail Dec 26–29 (17 receipts): **8.5h / 63.4h (13.4% busy)**, **6** back-to-back runs (<5m gap).
- Release/recalibration/History overhead (non-rankable): **2780.7 min (51.8%)**.
- Caveat: Dec 19-25 peak utilization (27.2% busy, 28 back-to-back runs <5m gap) was >2x Dec 26-29 tail (13.4% busy, 6 back-to-back runs <5m gap). Shallow clone rooted at Dec 25 22:05Z cannot observe Dec 19-25 enqueue timestamps, and standing release/History commits plus cross-repo upigz runs also contend for the workstation (Dec 27 waits reached 268-319 min during 0.5.39 release activity).
- `frontier/dead-ends.tsv` (294 rows): **199 (67.7%)** killed before i9/workstation spend; **95 (32.3%)** mention i9/workstation.

## 9. Stopping-Policy Replay (11 trajectories, 52 attempts, 8 adopted-default / 9 accepted-or-adopted wins, 908.91 active i9 min)

| Policy | Attempts Saved % | i9 Min Saved % | Adopted Lost | Accepted/Adopted Lost | Pass >=20% Att (0 Loss) | Pass >=20% i9-Min (0 Loss) | Lost Examples |
|---|---:|---:|---:|---:|---|---|---|
| `no_early_stop` | 0.0% | 0.0% | 0 | 0 | False | False |  |
| `raw_forecast_gate_3pct` | 63.5% | 30.6% | 3 | 3 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35); strip_constructor_lb64:bench-strip-constructor-lb64-i9 bundle (H81/b2v9/LB64; H81 adopted 0.5.39) |
| `shrink_040_gate_3pct` | 84.6% | 52.0% | 8 | 8 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35); elimination_chain:V6b direct link stores (replaces fill(0) memset)... |
| `shrink_040_gate_1pct` | 55.8% | 30.6% | 3 | 3 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35); strip_constructor_lb64:bench-strip-constructor-lb64-i9 bundle (H81/b2v9/LB64; H81 adopted 0.5.39) |
| `shrink_055_gate_1pct` | 44.2% | 21.3% | 2 | 2 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35) |
| `patience_w1` | 69.2% | 69.7% | 3 | 4 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); stream_source_pool:stream-shared (shared cores ACCEPT, awaits Louis); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35)... |
| `patience_w2` | 46.2% | 52.3% | 3 | 4 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); stream_source_pool:stream-shared (shared cores ACCEPT, awaits Louis); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35)... |
| `patience_w3` | 23.1% | 9.5% | 1 | 1 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153) |
| `patience_w4` | 19.2% | 9.5% | 1 | 1 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153) |
| `mech_reset_patience_w1` | 7.7% | 3.0% | 0 | 0 | False | False |  |
| `mech_reset_patience_w2` | 0.0% | 0.0% | 0 | 0 | False | False |  |
| `sol_headroom10_patience_w2` | 55.8% | 60.5% | 4 | 5 | False | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153); stream_source_pool:stream-shared (shared cores ACCEPT, awaits Louis); atlas_hill_climb_3814:bench-factorial-sstar-confirm-i9 (S* adopt 0.5.35)... |
| `vm_regression_stop_5pct` | 15.4% | 0.0% | 0 | 0 | False | False |  |
| `vm_fail_cap2_drop_neg_i9` | 19.2% | 1.6% | 0 | 0 | False | False |  |
| `budget_cap_90m_failed_i9` | 1.9% | 10.0% | 0 | 1 | False | False | stream_source_pool:stream-shared (shared cores ACCEPT, awaits Louis) |
| `budget_cap_120m_failed_i9` | 1.9% | 10.0% | 0 | 1 | False | False | stream_source_pool:stream-shared (shared cores ACCEPT, awaits Louis) |

