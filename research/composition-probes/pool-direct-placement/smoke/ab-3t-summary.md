
### random, 3 threads (2 MB out; ratios: arm / mibz2-pooled-w, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-pooled-w | 2 | 0.021 | 0.021 | 0.045 | 0.045 | 24 MB | 1 | 1 | 0.07 | yes |
| mibz2-placed-w | 2 | 0.022 | 0.024 | 0.049 | 0.049 | 25 MB | 1.103 [0.676, 1.802] | 1.089 [1.033, 1.148] | 0.16 | yes |
| mibz2-placed-w-bulk | 2 | 0.025 | 0.027 | 0.051 | 0.053 | 25 MB | 1.261 [0.491, 3.235] | 1.186 [0.587, 2.396] | 0.05 | yes |

### records, 3 threads (2 MB out; ratios: arm / mibz2-pooled-w, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-pooled-w | 2 | 0.025 | 0.026 | 0.058 | 0.059 | 28 MB | 1 | 1 | 0.31 | yes |
| mibz2-placed-w | 2 | 0.024 | 0.025 | 0.057 | 0.060 | 31 MB | 0.963 [0.657, 1.411] | 1.007 [0.617, 1.644] | 0.18 | yes |
| mibz2-placed-w-bulk | 2 | 0.024 | 0.025 | 0.059 | 0.062 | 31 MB | 0.985 [0.499, 1.946] | 1.042 [0.557, 1.948] | 0.22 | yes |

### runs, 3 threads (3 MB out; ratios: arm / mibz2-pooled-w, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-pooled-w | 2 | 0.005 | 0.005 | 0.007 | 0.007 | 9 MB | 1 | 1 | 0.45 | yes |
| mibz2-placed-w | 2 | 0.005 | 0.005 | 0.008 | 0.008 | 9 MB | 0.961 [0.346, 2.667] | 1.109 [0.941, 1.307] | 0.06 | yes |
| mibz2-placed-w-bulk | 2 | 0.005 | 0.006 | 0.008 | 0.008 | 10 MB | 1.016 [0.355, 2.914] | 1.109 [0.805, 1.527] | 0.28 | yes |

### text, 3 threads (8 MB out; ratios: arm / mibz2-pooled-w, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-pooled-w | 2 | 0.025 | 0.026 | 0.065 | 0.070 | 37 MB | 1 | 1 | 0.28 | yes |
| mibz2-placed-w | 2 | 0.024 | 0.026 | 0.068 | 0.070 | 41 MB | 0.991 [0.633, 1.550] | 1.005 [0.260, 3.882] | 0.13 | yes |
| mibz2-placed-w-bulk | 2 | 0.026 | 0.026 | 0.066 | 0.068 | 43 MB | 1.012 [0.792, 1.293] | 0.973 [0.585, 1.616] | 0.45 | yes |

### wikidata, 3 threads (210 MB out; ratios: arm / mibz2-pooled-w, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-pooled-w | 2 | 0.145 | 0.155 | 0.425 | 0.458 | 36 MB | 1 | 1 | 0.17 | yes |
| mibz2-placed-w | 2 | 0.177 | 0.179 | 0.472 | 0.502 | 70 MB | 1.155 [0.568, 2.349] | 1.098 [0.942, 1.280] | 0.28 | yes |
| mibz2-placed-w-bulk | 2 | 0.198 | 0.201 | 0.551 | 0.575 | 238 MB | 1.300 [0.684, 2.473] | 1.258 [0.854, 1.853] | 0.07 | yes |
