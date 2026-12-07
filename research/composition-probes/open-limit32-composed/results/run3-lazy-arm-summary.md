
### onebyte, 1 thread (40 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.045 | 0.049 | 0.046 | 0.051 | 56 MB | 1 | 1 | 0.16 | yes |
| cand | 12 | 0.043 | 0.048 | 0.043 | 0.050 | 56 MB | 0.982 [0.890, 1.083] | 1.005 [0.930, 1.087] | 0.15 | yes |

### onebyte, 4 threads (40 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.045 | 0.051 | 0.048 | 0.051 | 52 MB | 1 | 1 | 0.25 | yes |
| cand | 12 | 0.043 | 0.051 | 0.046 | 0.051 | 52 MB | 1.024 [0.903, 1.161] | 0.999 [0.909, 1.097] | 0.14 | yes |

### pattern, 1 thread (39 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.077 | 0.101 | 0.078 | 0.100 | 14 MB | 1 | 1 | 0.12 | yes |
| cand | 12 | 0.082 | 0.094 | 0.084 | 0.095 | 14 MB | 1.006 [0.899, 1.125] | 0.974 [0.880, 1.079] | 0.07 | yes |

### pattern, 4 threads (39 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.034 | 0.040 | 0.112 | 0.128 | 42 MB | 1 | 1 | 0.24 | yes |
| cand | 12 | 0.033 | 0.042 | 0.117 | 0.140 | 41 MB | 1.050 [0.922, 1.195] | 1.076 [0.992, 1.167] | 0.28 | yes |

### random, 1 thread (16 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.267 | 0.293 | 0.254 | 0.285 | 38 MB | 1 | 1 | 0.09 | yes |
| cand | 12 | 0.273 | 0.296 | 0.270 | 0.284 | 38 MB | 1.034 [0.971, 1.101] | 1.027 [0.954, 1.106] | 0.08 | yes |

### random, 4 threads (16 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.087 | 0.100 | 0.280 | 0.325 | 63 MB | 1 | 1 | 0.16 | yes |
| cand | 12 | 0.098 | 0.104 | 0.304 | 0.327 | 62 MB | 1.051 [0.962, 1.150] | 1.029 [0.970, 1.091] | 0.22 | yes |

### records, 1 thread (19 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.295 | 0.326 | 0.291 | 0.316 | 42 MB | 1 | 1 | 0.08 | yes |
| cand | 12 | 0.291 | 0.331 | 0.288 | 0.325 | 42 MB | 0.998 [0.907, 1.098] | 1.012 [0.922, 1.112] | 0.07 | yes |

### records, 4 threads (19 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.099 | 0.110 | 0.331 | 0.348 | 65 MB | 1 | 1 | 0.21 | yes |
| cand | 12 | 0.107 | 0.120 | 0.327 | 0.376 | 64 MB | 1.094 [0.998, 1.198] | 1.053 [0.973, 1.138] | 0.17 | yes |

### runs, 1 thread (20 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.027 | 0.029 | 0.029 | 0.032 | 36 MB | 1 | 1 | 0.11 | yes |
| cand | 12 | 0.025 | 0.029 | 0.027 | 0.031 | 34 MB | 0.914 [0.807, 1.036] | 0.934 [0.863, 1.012] | 0.16 | yes |

### runs, 4 threads (20 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.027 | 0.031 | 0.030 | 0.034 | 32 MB | 1 | 1 | 0.29 | yes |
| cand | 12 | 0.027 | 0.029 | 0.030 | 0.032 | 30 MB | 0.934 [0.850, 1.027] | 0.958 [0.905, 1.014] | 0.20 | yes |

### text, 1 thread (32 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.149 | 0.180 | 0.151 | 0.176 | 26 MB | 1 | 1 | 0.06 | yes |
| cand | 12 | 0.159 | 0.187 | 0.161 | 0.179 | 26 MB | 1.029 [0.923, 1.147] | 1.022 [0.919, 1.136] | 0.11 | yes |

### text, 4 threads (32 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.066 | 0.074 | 0.222 | 0.236 | 70 MB | 1 | 1 | 0.30 | yes |
| cand | 12 | 0.060 | 0.071 | 0.215 | 0.239 | 70 MB | 0.919 [0.789, 1.070] | 1.002 [0.942, 1.066] | 0.11 | yes |

### wikidata, 1 thread (210 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.443 | 0.501 | 0.439 | 0.494 | 26 MB | 1 | 1 | 0.09 | yes |
| cand | 12 | 0.385 | 0.492 | 0.386 | 0.491 | 26 MB | 0.958 [0.874, 1.050] | 0.976 [0.895, 1.065] | 0.07 | yes |

### wikidata, 4 threads (210 MB out; ratios: arm / mibz2-workers-lazy, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 12 | 0.151 | 0.181 | 0.491 | 0.575 | 39 MB | 1 | 1 | 0.04 | yes |
| cand | 12 | 0.142 | 0.164 | 0.465 | 0.545 | 39 MB | 0.900 [0.834, 0.970] | 0.954 [0.882, 1.033] | 0.11 | yes |
