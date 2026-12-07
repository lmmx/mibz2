
### onebyte, 1 thread (40 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.041 | 0.046 | 0.043 | 0.047 | 52 MB | 1 | 1 | 0.24 | yes |
| cand | 12 | 0.042 | 0.047 | 0.044 | 0.046 | 51 MB | 0.995 [0.880, 1.124] | 0.989 [0.898, 1.090] | 0.12 | yes |

### onebyte, 4 threads (40 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.046 | 0.051 | 0.049 | 0.054 | 52 MB | 1 | 1 | 0.20 | yes |
| cand | 12 | 0.044 | 0.055 | 0.047 | 0.056 | 52 MB | 0.985 [0.888, 1.093] | 1.019 [0.954, 1.089] | 0.21 | yes |

### pattern, 1 thread (39 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.074 | 0.093 | 0.074 | 0.095 | 12 MB | 1 | 1 | 0.15 | yes |
| cand | 12 | 0.070 | 0.092 | 0.072 | 0.091 | 12 MB | 0.973 [0.872, 1.087] | 0.942 [0.846, 1.049] | 0.11 | yes |

### pattern, 4 threads (39 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.037 | 0.040 | 0.126 | 0.142 | 43 MB | 1 | 1 | 0.23 | yes |
| cand | 12 | 0.036 | 0.040 | 0.126 | 0.133 | 41 MB | 0.958 [0.861, 1.067] | 0.958 [0.916, 1.002] | 0.20 | yes |

### random, 1 thread (16 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.249 | 0.299 | 0.252 | 0.295 | 24 MB | 1 | 1 | 0.07 | yes |
| cand | 12 | 0.231 | 0.272 | 0.232 | 0.265 | 24 MB | 0.949 [0.887, 1.015] | 0.940 [0.885, 0.998] | 0.06 | yes |

### random, 4 threads (16 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.094 | 0.101 | 0.297 | 0.323 | 61 MB | 1 | 1 | 0.18 | yes |
| cand | 12 | 0.082 | 0.102 | 0.272 | 0.319 | 62 MB | 0.955 [0.895, 1.019] | 0.975 [0.927, 1.025] | 0.18 | yes |

### records, 1 thread (19 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.266 | 0.306 | 0.265 | 0.304 | 24 MB | 1 | 1 | 0.06 | yes |
| cand | 12 | 0.297 | 0.344 | 0.296 | 0.338 | 24 MB | 1.073 [0.946, 1.216] | 1.066 [0.938, 1.212] | 0.06 | yes |

### records, 4 threads (19 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.101 | 0.112 | 0.333 | 0.369 | 64 MB | 1 | 1 | 0.20 | yes |
| cand | 12 | 0.092 | 0.113 | 0.313 | 0.378 | 63 MB | 1.010 [0.923, 1.105] | 1.039 [0.978, 1.103] | 0.11 | yes |

### runs, 1 thread (20 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.024 | 0.028 | 0.025 | 0.029 | 31 MB | 1 | 1 | 0.27 | yes |
| cand | 12 | 0.022 | 0.027 | 0.025 | 0.028 | 31 MB | 0.917 [0.807, 1.043] | 0.979 [0.895, 1.070] | 0.17 | yes |

### runs, 4 threads (20 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.028 | 0.034 | 0.032 | 0.036 | 32 MB | 1 | 1 | 0.27 | yes |
| cand | 12 | 0.029 | 0.033 | 0.032 | 0.035 | 32 MB | 0.986 [0.898, 1.082] | 0.992 [0.922, 1.068] | 0.12 | yes |

### text, 1 thread (32 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.147 | 0.164 | 0.145 | 0.162 | 25 MB | 1 | 1 | 0.10 | yes |
| cand | 12 | 0.141 | 0.158 | 0.144 | 0.150 | 25 MB | 0.950 [0.845, 1.068] | 0.944 [0.846, 1.052] | 0.11 | yes |

### text, 4 threads (32 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.060 | 0.068 | 0.215 | 0.227 | 69 MB | 1 | 1 | 0.17 | yes |
| cand | 12 | 0.061 | 0.068 | 0.212 | 0.230 | 69 MB | 1.017 [0.949, 1.090] | 1.013 [0.956, 1.073] | 0.19 | yes |

### wikidata, 1 thread (210 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.501 | 0.537 | 0.499 | 0.527 | 27 MB | 1 | 1 | 0.07 | yes |
| cand | 12 | 0.514 | 0.556 | 0.502 | 0.546 | 27 MB | 1.030 [0.955, 1.111] | 1.017 [0.947, 1.093] | 0.08 | yes |

### wikidata, 4 threads (210 MB out; ratios: arm / mibz2, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 12 | 0.189 | 0.202 | 0.641 | 0.705 | 83 MB | 1 | 1 | 0.07 | yes |
| cand | 12 | 0.179 | 0.204 | 0.628 | 0.700 | 84 MB | 0.997 [0.924, 1.076] | 0.972 [0.908, 1.042] | 0.08 | yes |
