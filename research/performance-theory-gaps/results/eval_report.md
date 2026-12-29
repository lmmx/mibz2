# Retrospective Evaluation Report: Performance-Theory Gaps in mibz2

Generated deterministically by `python3 research/performance-theory-gaps/evaluate.py`.

## 1. Dataset Summary

- Non-repeat ideas (all workloads): **48** across **14** mechanism families
- Non-repeat ideas (homogeneous Wikidata x4 10T): **33** across **12** mechanism families
- Sensitivity set (with same-arm repeats): **51** ideas

## 2. Holdout A: All Non-Repeat Chronological (<= Dec 21 -> Dec 22-29) (n=28)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 6.95 | 5.34 | +2.91 | 0.554 | 0.60 | 0.241 | -0.311 | 1.51 | 0.311 | -0.196 | 0.244 | +0.122 | 0.829 | 1 | 2 |
| `zero_null` | 9.38 | 5.36 | -6.45 | 0.000 | 0.00 | 0.192 | -0.045 | 0.58 | 0.269 | -0.034 | 0.283 | -0.018 | 0.500 | 0 | 6 |
| `class_base_rate` | 8.31 | 5.34 | -4.27 | 0.516 | 0.60 | 0.184 | +0.000 | 0.55 | 0.260 | +0.000 | 0.278 | +0.000 | 0.679 | 5 | 5 |
| `stage_headroom_only` | 7.39 | 4.84 | +0.08 | 0.404 | 0.40 | 0.239 | -0.299 | 0.83 | 0.270 | -0.035 | 0.248 | +0.109 | 0.714 | 0 | 4 |
| `shrink_fixed_040_092` | 6.19 | 4.55 | -0.15 | 0.571 | 0.80 | 0.232 | -0.261 | 1.16 | 0.260 | +0.000 | 0.184 | +0.338 | 0.819 | 4 | 4 |
| `shrink_origin_ols` | 6.62 | 4.46 | -0.24 | 0.558 | 0.80 | 0.218 | -0.188 | 1.02 | 0.224 | +0.141 | 0.180 | +0.352 | 0.816 | 4 | 4 |
| `affine_discrepancy` | 6.30 | 4.24 | +0.40 | 0.571 | 0.80 | 0.232 | -0.264 | 1.11 | 0.254 | +0.025 | 0.184 | +0.337 | 0.819 | 4 | 4 |
| `koh_hierarchical_t` | 6.63 | 4.68 | +0.09 | 0.562 | 0.80 | 0.213 | -0.161 | 0.75 | 0.239 | +0.080 | 0.181 | +0.350 | 0.827 | 4 | 4 |
| `evidence_tier_discrepancy` | 6.67 | 4.00 | +0.66 | 0.494 | 0.80 | 0.249 | -0.356 | 0.97 | 0.294 | -0.128 | 0.229 | +0.175 | 0.781 | 4 | 5 |
| `miso_multi_source` | 6.68 | 4.77 | +0.06 | 0.554 | 0.80 | 0.216 | -0.174 | 0.76 | 0.241 | +0.075 | 0.185 | +0.336 | 0.816 | 4 | 5 |
| `ordinal_logistic` | 6.63 | 4.68 | +0.09 | 0.554 | 0.60 | 0.191 | -0.040 | 0.57 | 0.269 | -0.034 | 0.180 | +0.351 | 0.834 | 2 | 4 |
| `regime_mixture` | 6.23 | 4.47 | -0.63 | 0.562 | 0.80 | 0.212 | -0.156 | 0.62 | 0.222 | +0.147 | 0.178 | +0.360 | 0.829 | 4 | 4 |

### Paired Bootstrap 95% CIs (negative delta = better than baseline)

| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |
|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.158, +0.774] | [+0.00, +0.00] | [-3.68, +0.87] | [-0.005, +0.131] | [-0.031, +0.139] | [-0.199, +0.147] |
| `shrink_fixed_040_092` | [+0.184, +0.799] | [-1.98, +0.44] | [-4.15, -0.32] | [-0.006, +0.110] | [-0.093, +0.093] | [-0.213, +0.024] |
| `shrink_origin_ols` | [+0.174, +0.788] | [-1.55, +1.00] | [-3.75, +0.03] | [-0.010, +0.082] | [-0.131, +0.058] | [-0.207, +0.011] |
| `koh_hierarchical_t` | [+0.176, +0.798] | [-1.49, +0.96] | [-3.78, +0.07] | [-0.013, +0.080] | [-0.104, +0.063] | [-0.208, +0.011] |
| `miso_multi_source` | [+0.168, +0.792] | [-1.42, +0.98] | [-3.69, +0.11] | [-0.013, +0.087] | [-0.102, +0.062] | [-0.205, +0.017] |
| `ordinal_logistic` | [+0.146, +0.774] | [-1.49, +0.96] | [-3.78, +0.07] | [-0.025, +0.044] | [-0.020, +0.042] | [-0.169, -0.032] |
| `regime_mixture` | [+0.176, +0.798] | [-2.03, +0.59] | [-4.03, -0.37] | [-0.011, +0.067] | [-0.124, +0.050] | [-0.202, +0.000] |

## 3. Holdout B: All Non-Repeat Chronological Walk-Forward (n=38)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 5.47 | 3.07 | +2.45 | 0.524 | 0.60 | 0.197 | -0.027 | 0.67 | 0.240 | +0.014 | 0.210 | +0.138 | 0.842 | 1 | 5 |
| `zero_null` | 7.38 | 3.69 | -5.09 | 0.000 | 0.00 | 0.187 | +0.024 | 0.57 | 0.252 | -0.036 | 0.257 | -0.057 | 0.287 | 0 | 11 |
| `class_base_rate` | 6.74 | 4.69 | -1.72 | 0.180 | 0.40 | 0.191 | +0.000 | 0.58 | 0.243 | +0.000 | 0.243 | +0.000 | 0.568 | 0 | 8 |
| `stage_headroom_only` | 6.79 | 4.14 | -0.15 | 0.388 | 0.40 | 0.240 | -0.252 | 0.71 | 0.273 | -0.120 | 0.237 | +0.028 | 0.693 | 3 | 8 |
| `shrink_fixed_040_092` | 4.84 | 2.26 | +0.02 | 0.561 | 0.80 | 0.196 | -0.026 | 0.93 | 0.239 | +0.019 | 0.149 | +0.389 | 0.854 | 7 | 7 |
| `shrink_origin_ols` | 5.41 | 2.31 | -0.03 | 0.511 | 0.80 | 0.190 | +0.005 | 0.64 | 0.220 | +0.096 | 0.172 | +0.294 | 0.811 | 3 | 7 |
| `affine_discrepancy` | 5.40 | 2.68 | -0.26 | 0.529 | 0.80 | 0.202 | -0.055 | 0.65 | 0.218 | +0.105 | 0.157 | +0.356 | 0.828 | 3 | 7 |
| `koh_hierarchical_t` | 5.28 | 2.68 | -0.03 | 0.520 | 0.80 | 0.195 | -0.020 | 0.62 | 0.218 | +0.106 | 0.155 | +0.364 | 0.844 | 4 | 7 |
| `evidence_tier_discrepancy` | 5.22 | 2.62 | +0.22 | 0.460 | 0.80 | 0.214 | -0.117 | 0.70 | 0.258 | -0.061 | 0.181 | +0.258 | 0.790 | 4 | 8 |
| `miso_multi_source` | 5.25 | 2.91 | +0.16 | 0.505 | 0.80 | 0.190 | +0.006 | 0.61 | 0.213 | +0.125 | 0.153 | +0.372 | 0.858 | 5 | 8 |
| `ordinal_logistic` | 5.28 | 2.68 | -0.03 | 0.428 | 0.60 | 0.188 | +0.018 | 0.57 | 0.238 | +0.023 | 0.176 | +0.276 | 0.763 | 2 | 7 |
| `regime_mixture` | 5.25 | 2.83 | -0.73 | 0.530 | 0.80 | 0.204 | -0.064 | 0.59 | 0.210 | +0.135 | 0.165 | +0.322 | 0.822 | 3 | 7 |

### Paired Bootstrap 95% CIs (negative delta = better than baseline)

| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |
|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.192, +0.753] | [+0.00, +0.00] | [-2.90, +0.36] | [-0.048, +0.057] | [-0.064, +0.063] | [-0.129, +0.074] |
| `shrink_fixed_040_092` | [+0.244, +0.776] | [-1.53, +0.30] | [-3.27, -0.67] | [-0.049, +0.059] | [-0.079, +0.075] | [-0.172, -0.010] |
| `shrink_origin_ols` | [+0.203, +0.733] | [-1.01, +0.90] | [-2.54, -0.15] | [-0.049, +0.041] | [-0.084, +0.041] | [-0.134, +0.001] |
| `koh_hierarchical_t` | [+0.202, +0.745] | [-1.18, +0.77] | [-2.78, -0.19] | [-0.062, +0.059] | [-0.097, +0.046] | [-0.157, -0.011] |
| `miso_multi_source` | [+0.175, +0.736] | [-1.19, +0.72] | [-2.82, -0.20] | [-0.065, +0.054] | [-0.095, +0.038] | [-0.163, -0.011] |
| `ordinal_logistic` | [+0.088, +0.677] | [-1.18, +0.77] | [-2.78, -0.19] | [-0.026, +0.022] | [-0.033, +0.023] | [-0.116, -0.020] |
| `regime_mixture` | [+0.219, +0.744] | [-1.29, +0.89] | [-2.85, -0.26] | [-0.043, +0.060] | [-0.095, +0.030] | [-0.142, -0.011] |

## 4. Holdout C: All Non-Repeat Leave-One-Mechanism-Family-Out (LOMO) (n=48)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 4.66 | 1.91 | +2.11 | 0.563 | 0.60 | 0.185 | -0.108 | 0.57 | 0.210 | +0.085 | 0.202 | +0.186 | 0.847 | 0 | 6 |
| `zero_null` | 7.10 | 3.44 | -5.28 | 0.000 | 0.00 | 0.170 | -0.018 | 0.53 | 0.238 | -0.039 | 0.262 | -0.054 | 0.148 | 0 | 16 |
| `class_base_rate` | 7.44 | 5.70 | +0.06 | 0.076 | 0.00 | 0.167 | +0.000 | 0.52 | 0.230 | +0.000 | 0.249 | +0.000 | 0.451 | 0 | 9 |
| `stage_headroom_only` | 6.12 | 3.42 | +0.05 | 0.456 | 0.20 | 0.203 | -0.219 | 0.62 | 0.223 | +0.028 | 0.226 | +0.092 | 0.771 | 1 | 10 |
| `shrink_fixed_040_092` | 4.12 | 2.01 | -0.08 | 0.601 | 0.60 | 0.167 | +0.001 | 0.78 | 0.202 | +0.119 | 0.148 | +0.403 | 0.863 | 9 | 9 |
| `shrink_origin_ols` | 4.32 | 1.71 | +0.33 | 0.584 | 0.60 | 0.182 | -0.091 | 0.63 | 0.199 | +0.132 | 0.181 | +0.271 | 0.869 | 0 | 9 |
| `affine_discrepancy` | 4.48 | 2.21 | -0.10 | 0.538 | 0.60 | 0.192 | -0.151 | 0.65 | 0.200 | +0.127 | 0.176 | +0.291 | 0.833 | 0 | 9 |
| `koh_hierarchical_t` | 4.42 | 2.08 | +0.05 | 0.538 | 0.60 | 0.184 | -0.103 | 0.57 | 0.199 | +0.135 | 0.166 | +0.332 | 0.846 | 1 | 9 |
| `evidence_tier_discrepancy` | 4.60 | 2.42 | +0.23 | 0.509 | 0.40 | 0.194 | -0.160 | 0.63 | 0.238 | -0.036 | 0.186 | +0.253 | 0.820 | 2 | 11 |
| `miso_multi_source` | 4.64 | 2.50 | +0.06 | 0.499 | 0.60 | 0.191 | -0.145 | 0.61 | 0.213 | +0.070 | 0.177 | +0.288 | 0.818 | 6 | 10 |
| `ordinal_logistic` | 4.42 | 2.08 | +0.05 | 0.429 | 0.60 | 0.167 | -0.003 | 0.51 | 0.219 | +0.048 | 0.175 | +0.296 | 0.753 | 5 | 9 |
| `regime_mixture` | 4.43 | 2.17 | -0.96 | 0.544 | 0.60 | 0.201 | -0.202 | 0.59 | 0.206 | +0.102 | 0.164 | +0.339 | 0.840 | 1 | 9 |

### Paired Bootstrap 95% CIs (negative delta = better than baseline)

| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |
|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.280, +0.768] | [+0.00, +0.00] | [-4.59, -0.96] | [-0.024, +0.058] | [-0.073, +0.036] | [-0.119, +0.034] |
| `shrink_fixed_040_092` | [+0.343, +0.786] | [-1.29, +0.29] | [-4.82, -1.81] | [-0.043, +0.045] | [-0.094, +0.043] | [-0.169, -0.020] |
| `shrink_origin_ols` | [+0.315, +0.770] | [-1.20, +0.53] | [-4.66, -1.55] | [-0.026, +0.053] | [-0.075, +0.016] | [-0.127, -0.001] |
| `koh_hierarchical_t` | [+0.253, +0.745] | [-1.08, +0.61] | [-4.56, -1.43] | [-0.030, +0.062] | [-0.084, +0.026] | [-0.144, -0.013] |
| `miso_multi_source` | [+0.201, +0.709] | [-0.81, +0.84] | [-4.34, -1.27] | [-0.024, +0.069] | [-0.080, +0.047] | [-0.141, +0.007] |
| `ordinal_logistic` | [+0.113, +0.673] | [-1.08, +0.61] | [-4.56, -1.43] | [-0.012, +0.013] | [-0.040, +0.019] | [-0.124, -0.021] |
| `regime_mixture` | [+0.263, +0.750] | [-1.23, +0.84] | [-4.46, -1.50] | [-0.018, +0.082] | [-0.073, +0.028] | [-0.135, -0.028] |

## 5. Holdout D: Homogeneous Wikidata x4 10T LOMO (n=33)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 2.72 | 1.56 | +0.59 | 0.619 | 0.80 | 0.133 | +0.181 | 0.40 | 0.186 | +0.241 | 0.181 | +0.185 | 0.848 | 0 | 5 |
| `zero_null` | 5.34 | 1.90 | -4.69 | 0.000 | 0.00 | 0.157 | +0.030 | 0.50 | 0.251 | -0.024 | 0.262 | -0.179 | 0.100 | 0 | 13 |
| `class_base_rate` | 5.77 | 3.31 | +0.04 | 0.106 | 0.20 | 0.162 | +0.000 | 0.52 | 0.245 | +0.000 | 0.222 | +0.000 | 0.515 | 3 | 8 |
| `stage_headroom_only` | 5.82 | 3.48 | +0.33 | 0.518 | 0.40 | 0.180 | -0.109 | 0.53 | 0.230 | +0.061 | 0.233 | -0.047 | 0.760 | 1 | 8 |
| `shrink_fixed_040_092` | 2.57 | 1.57 | -0.87 | 0.628 | 0.80 | 0.125 | +0.231 | 0.37 | 0.184 | +0.251 | 0.156 | +0.298 | 0.860 | 8 | 8 |
| `shrink_origin_ols` | 2.67 | 1.52 | -0.18 | 0.595 | 0.80 | 0.139 | +0.141 | 0.42 | 0.185 | +0.244 | 0.168 | +0.244 | 0.783 | 4 | 8 |
| `affine_discrepancy` | 2.72 | 1.70 | -0.01 | 0.535 | 0.80 | 0.141 | +0.130 | 0.43 | 0.192 | +0.217 | 0.173 | +0.223 | 0.783 | 3 | 8 |
| `koh_hierarchical_t` | 2.74 | 1.62 | +0.03 | 0.537 | 0.80 | 0.130 | +0.200 | 0.40 | 0.190 | +0.227 | 0.168 | +0.243 | 0.781 | 5 | 8 |
| `evidence_tier_discrepancy` | 2.82 | 1.75 | -0.05 | 0.524 | 0.80 | 0.129 | +0.207 | 0.40 | 0.212 | +0.133 | 0.176 | +0.210 | 0.777 | 4 | 8 |
| `miso_multi_source` | 2.82 | 1.77 | -0.15 | 0.504 | 0.80 | 0.141 | +0.131 | 0.45 | 0.201 | +0.182 | 0.178 | +0.199 | 0.777 | 6 | 8 |
| `ordinal_logistic` | 2.74 | 1.62 | +0.03 | 0.355 | 1.00 | 0.153 | +0.056 | 0.48 | 0.229 | +0.067 | 0.187 | +0.157 | 0.737 | 1 | 8 |
| `regime_mixture` | 2.65 | 1.44 | -1.15 | 0.582 | 0.80 | 0.169 | -0.043 | 0.51 | 0.204 | +0.167 | 0.167 | +0.250 | 0.790 | 5 | 8 |

### Paired Bootstrap 95% CIs (negative delta = better than baseline)

| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |
|---|---|---|---|---|---|---|
| `raw_forecast` | [+0.286, +0.831] | [+0.00, +0.00] | [-5.05, -1.06] | [-0.085, +0.021] | [-0.113, -0.004] | [-0.132, +0.064] |
| `shrink_fixed_040_092` | [+0.301, +0.829] | [-0.83, +0.49] | [-5.00, -1.48] | [-0.092, +0.012] | [-0.131, +0.010] | [-0.136, +0.003] |
| `shrink_origin_ols` | [+0.260, +0.810] | [-0.56, +0.46] | [-5.01, -1.37] | [-0.080, +0.031] | [-0.113, -0.006] | [-0.121, +0.025] |
| `koh_hierarchical_t` | [+0.172, +0.784] | [-0.48, +0.52] | [-4.93, -1.30] | [-0.077, +0.006] | [-0.113, +0.002] | [-0.124, +0.029] |
| `miso_multi_source` | [+0.141, +0.761] | [-0.51, +0.68] | [-4.87, -1.23] | [-0.077, +0.019] | [-0.110, +0.020] | [-0.115, +0.037] |
| `ordinal_logistic` | [-0.051, +0.683] | [-0.48, +0.52] | [-4.93, -1.30] | [-0.019, +0.001] | [-0.047, +0.015] | [-0.080, +0.013] |
| `regime_mixture` | [+0.245, +0.805] | [-0.78, +0.59] | [-5.00, -1.32] | [-0.068, +0.077] | [-0.107, +0.023] | [-0.116, +0.011] |

## 6. Holdout E: Homogeneous Wikidata x4 10T Chronological (<= Dec 21 -> Dec 22-29) (n=17)

| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `raw_forecast` | 3.67 | 1.58 | +0.05 | 0.488 | 0.80 | 0.162 | -0.049 | 0.48 | 0.276 | +0.010 | 0.183 | +0.206 | 0.821 | 1 | 2 |
| `zero_null` | 6.08 | 3.66 | -5.13 | 0.000 | 0.20 | 0.147 | +0.047 | 0.47 | 0.286 | -0.029 | 0.243 | -0.052 | 0.500 | 0 | 4 |
| `class_base_rate` | 5.03 | 2.58 | -3.26 | 0.559 | 0.60 | 0.155 | +0.000 | 0.49 | 0.278 | +0.000 | 0.231 | +0.000 | 0.643 | 4 | 4 |
| `stage_headroom_only` | 5.24 | 4.67 | -0.89 | 0.396 | 0.60 | 0.188 | -0.212 | 0.55 | 0.252 | +0.096 | 0.234 | -0.017 | 0.707 | 0 | 3 |
| `shrink_fixed_040_092` | 3.64 | 2.33 | -1.67 | 0.488 | 0.80 | 0.161 | -0.038 | 0.47 | 0.235 | +0.156 | 0.198 | +0.142 | 0.821 | 4 | 4 |
| `shrink_origin_ols` | 3.81 | 2.72 | -1.71 | 0.488 | 0.80 | 0.166 | -0.070 | 0.49 | 0.221 | +0.207 | 0.217 | +0.061 | 0.821 | 4 | 4 |
| `affine_discrepancy` | 3.72 | 2.47 | -1.44 | 0.488 | 0.80 | 0.169 | -0.095 | 0.49 | 0.231 | +0.169 | 0.187 | +0.189 | 0.821 | 4 | 4 |
| `koh_hierarchical_t` | 3.80 | 2.38 | -1.39 | 0.488 | 0.80 | 0.147 | +0.047 | 0.45 | 0.225 | +0.192 | 0.208 | +0.098 | 0.814 | 4 | 4 |
| `evidence_tier_discrepancy` | 3.87 | 2.62 | -1.45 | 0.464 | 0.80 | 0.199 | -0.286 | 0.55 | 0.265 | +0.046 | 0.197 | +0.146 | 0.800 | 4 | 4 |
| `miso_multi_source` | 3.75 | 2.24 | -1.34 | 0.485 | 0.60 | 0.148 | +0.044 | 0.45 | 0.222 | +0.201 | 0.205 | +0.110 | 0.786 | 4 | 4 |
| `ordinal_logistic` | 3.80 | 2.38 | -1.39 | 0.449 | 0.80 | 0.142 | +0.084 | 0.45 | 0.281 | -0.010 | 0.188 | +0.184 | 0.850 | 2 | 4 |
| `regime_mixture` | 3.69 | 2.18 | -2.15 | 0.488 | 0.80 | 0.188 | -0.216 | 0.55 | 0.226 | +0.189 | 0.190 | +0.176 | 0.821 | 4 | 4 |

### Paired Bootstrap 95% CIs (negative delta = better than baseline)

| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |
|---|---|---|---|---|---|---|
| `raw_forecast` | [-0.050, +0.814] | [+0.00, +0.00] | [-3.35, +0.42] | [-0.035, +0.056] | [-0.093, +0.093] | [-0.183, +0.097] |
| `shrink_fixed_040_092` | [-0.050, +0.814] | [-0.90, +0.85] | [-3.10, +0.00] | [-0.032, +0.043] | [-0.167, +0.080] | [-0.130, +0.051] |
| `shrink_origin_ols` | [-0.050, +0.814] | [-0.90, +1.25] | [-2.82, +0.07] | [-0.033, +0.052] | [-0.192, +0.083] | [-0.099, +0.065] |
| `koh_hierarchical_t` | [-0.050, +0.814] | [-0.84, +1.13] | [-2.81, +0.01] | [-0.034, +0.021] | [-0.171, +0.063] | [-0.112, +0.053] |
| `miso_multi_source` | [-0.054, +0.800] | [-0.85, +1.03] | [-2.83, -0.03] | [-0.037, +0.026] | [-0.172, +0.059] | [-0.125, +0.058] |
| `ordinal_logistic` | [-0.095, +0.797] | [-0.84, +1.13] | [-2.81, +0.01] | [-0.037, +0.016] | [-0.020, +0.026] | [-0.092, -0.001] |
| `regime_mixture` | [-0.050, +0.814] | [-1.13, +1.11] | [-3.18, +0.10] | [-0.029, +0.090] | [-0.184, +0.081] | [-0.124, +0.025] |

## 7. Queue-Ordering Replay (Post-Dec-21, All Non-Repeat)

### Utility A: Adopted to Default Only (n=28, positive=6)

| Policy | Offline AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.5492 | 17.86 | 687.5 | 0.5492 | 0.5492 |
| `oracle_gain_per_min` | 0.9225 | 0.00 | 98.3 | 0.5495 | 0.5595 |
| `raw_forecast_gain` | 0.3922 | 30.98 | 752.9 | 0.5492 | 0.5463 |
| `raw_forecast_per_min` | 0.5248 | 30.98 | 511.6 | 0.5492 | 0.5512 |
| `shrink_040_092_per_min` | 0.4423 | 30.98 | 669.2 | 0.5492 | 0.5512 |
| `simple_evi_per_min` | 0.3397 | 30.98 | 701.1 | 0.5492 | 0.5512 |
| `guardrail_aware_evi_per_min` | 0.4043 | 30.98 | 711.8 | 0.5492 | 0.5449 |
| `miso_ckg_per_min` | 0.4499 | 33.32 | 589.9 | 0.5495 | 0.5552 |
| `ucb_explore_per_min` | 0.4804 | 20.59 | 631.3 | 0.5492 | 0.5492 |

### Utility A+: Adopted + Contract-Accepted Owner-Pending (n=28, positive=7)

| Policy | Offline AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.3099 | 51.61 | 835.2 | 0.3099 | 0.3099 |
| `oracle_gain_per_min` | 0.8647 | 0.00 | 188.9 | 0.3101 | 0.3157 |
| `raw_forecast_gain` | 0.5883 | 30.98 | 673.5 | 0.3099 | 0.3083 |
| `raw_forecast_per_min` | 0.5790 | 30.98 | 511.6 | 0.3099 | 0.3111 |
| `shrink_040_092_per_min` | 0.5712 | 30.98 | 663.1 | 0.3099 | 0.3111 |
| `simple_evi_per_min` | 0.5116 | 30.98 | 695.0 | 0.3099 | 0.3111 |
| `guardrail_aware_evi_per_min` | 0.5467 | 30.98 | 705.8 | 0.3099 | 0.3075 |
| `miso_ckg_per_min` | 0.6227 | 34.37 | 563.6 | 0.3101 | 0.3133 |
| `ucb_explore_per_min` | 0.5150 | 20.59 | 612.3 | 0.3099 | 0.3099 |

### Utility B: Any Positive Primary Speedup (Ignoring Guardrails) (n=28, positive=21)

| Policy | Offline AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |
|---|---:|---:|---:|---:|---:|
| `fifo_historical` | 0.5069 | 74.41 | 687.5 | 0.5069 | 0.5069 |
| `oracle_gain_per_min` | 0.7741 | 0.00 | 294.6 | 0.5099 | 0.5133 |
| `raw_forecast_gain` | 0.6545 | 22.87 | 358.2 | 0.5090 | 0.5083 |
| `raw_forecast_per_min` | 0.6886 | 21.90 | 387.7 | 0.5090 | 0.5111 |
| `shrink_040_092_per_min` | 0.6741 | 21.90 | 334.1 | 0.5090 | 0.5111 |
| `simple_evi_per_min` | 0.6555 | 23.07 | 334.1 | 0.5090 | 0.5105 |
| `guardrail_aware_evi_per_min` | 0.6521 | 21.90 | 334.1 | 0.5090 | 0.5093 |
| `miso_ckg_per_min` | 0.6202 | 62.78 | 539.2 | 0.5083 | 0.5093 |
| `ucb_explore_per_min` | 0.6629 | 43.92 | 474.0 | 0.5086 | 0.5110 |

## 8. Historical Queue Backlog & Dead-Ends Audit

- Dec 12–29 workstation calendar span: **405.4 h**; busy wall: **81.8 h (20.2%)**; idle: **79.8%** (77 idle gaps > 1h, 12 > 6h, max 32.4h).
- Release/recalibration/History overhead (non-rankable): **2780.7 min**.
- Exact Dec 26–29 newly queued recipes (9): concurrent pending depth distribution = `{1: 8, 2: 1}`.
- `frontier/dead-ends.tsv` (294 rows): **199 (67.7%)** killed before i9/workstation spend; **95 (32.3%)** mention i9/workstation.

## 9. Stopping-Policy Replay (11 trajectories, 53 attempts, 11 adopted wins, 881.47 active i9 min)

| Policy | Attempts Saved % | i9 Min Saved % | Adopted Kept | Adopted Lost | Passes >=20% & 0-Loss Bar | Lost Adopted Examples |
|---|---:|---:|---:|---:|---|---|
| `no_early_stop` | 0.0% | 0.0% | 11 | 0 | False |  |
| `raw_forecast_gate_3pct` | 66.0% | 31.7% | 5 | 6 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `shrink_040_gate_3pct` | 84.9% | 50.5% | 1 | 10 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `shrink_040_gate_1pct` | 56.6% | 27.5% | 6 | 5 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `shrink_055_gate_1pct` | 43.4% | 19.2% | 7 | 4 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `patience_w1` | 67.9% | 70.8% | 5 | 6 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); stream_source_pool:stream-shared (shared cores ACCEPT); atlas_hill_climb_3814:I1b AVX2 magic_scan... |
| `patience_w2` | 50.9% | 49.9% | 5 | 6 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); stream_source_pool:stream-shared (shared cores ACCEPT); atlas_hill_climb_3814:I1b AVX2 magic_scan... |
| `patience_w3` | 32.1% | 10.7% | 7 | 4 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `patience_w4` | 26.4% | 10.7% | 7 | 4 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); atlas_hill_climb_3814:I1b AVX2 magic_scan; atlas_hill_climb_3814:D1 BM8 elim (+D9)... |
| `mech_reset_patience_w1` | 9.4% | 7.3% | 10 | 1 | False | elimination_chain:V6b direct link stores |
| `mech_reset_patience_w2` | 0.0% | 0.0% | 11 | 0 | False |  |
| `vm_same_mech_patience_w1` | 3.8% | 0.0% | 11 | 0 | False |  |
| `sol_headroom10_patience_w2` | 64.2% | 58.4% | 4 | 7 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames); stream_source_pool:stream-shared (shared cores ACCEPT); atlas_hill_climb_3814:I1b AVX2 magic_scan... |
| `two_stage_vm1_i9_w3` | 9.4% | 8.5% | 10 | 1 | False | whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames) |
| `budget_cap_90m_failed_i9` | 1.9% | 10.3% | 10 | 1 | False | stream_source_pool:stream-shared (shared cores ACCEPT) |
| `budget_cap_120m_failed_i9` | 1.9% | 10.3% | 10 | 1 | False | stream_source_pool:stream-shared (shared cores ACCEPT) |

