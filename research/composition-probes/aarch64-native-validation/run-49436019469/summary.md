## NEON/PMULL (mibz2) against portable kernels (mibz2-scalar), native aarch64

    rustc 1.99.1 (58cf8f9c3 2026-10-13)
    binary: rustc
    commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67
    commit-date: 2026-10-13
    host: aarch64-unknown-linux-gnu
    release: 1.99.1
    LLVM version: 23.1.1
    cargo 1.99.1 (5f94df478 2026-08-27)

### onebyte, 1 thread (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.015 | 0.015 | 0.016 | 0.017 | 29 MB | 0.789 [0.779, 0.800] | 0.806 [0.794, 0.817] | 0.15 | yes |
| mibz2-scalar | 10 | 0.019 | 0.019 | 0.020 | 0.021 | 29 MB | 1 | 1 | 0.00 | yes |

### onebyte, 4 threads (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.018 | 0.019 | 0.020 | 0.021 | 29 MB | 0.871 [0.858, 0.884] | 0.881 [0.867, 0.895] | 0.00 | yes |
| mibz2-scalar | 10 | 0.021 | 0.022 | 0.023 | 0.024 | 29 MB | 1 | 1 | 0.07 | yes |

### pattern, 1 thread (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.036 | 0.037 | 0.038 | 0.038 | 11 MB | 0.473 [0.456, 0.490] | 0.483 [0.467, 0.500] | 0.04 | yes |
| mibz2-scalar | 10 | 0.074 | 0.077 | 0.076 | 0.079 | 11 MB | 1 | 1 | 0.05 | yes |

### pattern, 4 threads (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.014 | 0.017 | 0.051 | 0.053 | 38 MB | 0.853 [0.786, 0.926] | 0.795 [0.772, 0.820] | 0.17 | yes |
| mibz2-scalar | 10 | 0.018 | 0.019 | 0.066 | 0.067 | 36 MB | 1 | 1 | 0.26 | yes |

### random, 1 thread (8 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.117 | 0.118 | 0.119 | 0.120 | 22 MB | 0.878 [0.871, 0.885] | 0.880 [0.873, 0.887] | 0.00 | yes |
| mibz2-scalar | 10 | 0.133 | 0.135 | 0.134 | 0.136 | 22 MB | 1 | 1 | 0.02 | yes |

### random, 4 threads (8 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.042 | 0.043 | 0.131 | 0.133 | 48 MB | 0.888 [0.866, 0.910] | 0.898 [0.893, 0.904] | 0.12 | yes |
| mibz2-scalar | 10 | 0.048 | 0.048 | 0.146 | 0.148 | 49 MB | 1 | 1 | 0.04 | yes |

### records, 1 thread (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.149 | 0.150 | 0.151 | 0.151 | 22 MB | 0.851 [0.844, 0.857] | 0.852 [0.845, 0.858] | 0.05 | yes |
| mibz2-scalar | 10 | 0.173 | 0.176 | 0.174 | 0.177 | 22 MB | 1 | 1 | 0.01 | yes |

### records, 4 threads (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.049 | 0.051 | 0.164 | 0.166 | 54 MB | 0.912 [0.876, 0.949] | 0.865 [0.853, 0.876] | 0.20 | yes |
| mibz2-scalar | 10 | 0.055 | 0.056 | 0.188 | 0.193 | 57 MB | 1 | 1 | 0.12 | yes |

### runs, 1 thread (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.009 | 0.010 | 0.011 | 0.012 | 18 MB | 0.830 [0.814, 0.845] | 0.850 [0.836, 0.865] | 0.26 | yes |
| mibz2-scalar | 10 | 0.011 | 0.012 | 0.013 | 0.014 | 18 MB | 1 | 1 | 0.00 | yes |

### runs, 4 threads (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.012 | 0.013 | 0.014 | 0.015 | 19 MB | 0.890 [0.870, 0.911] | 0.904 [0.886, 0.922] | 0.20 | yes |
| mibz2-scalar | 10 | 0.013 | 0.014 | 0.015 | 0.016 | 19 MB | 1 | 1 | 0.13 | yes |

### text, 1 thread (16 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.085 | 0.086 | 0.086 | 0.088 | 17 MB | 0.701 [0.699, 0.703] | 0.705 [0.703, 0.707] | 0.03 | yes |
| mibz2-scalar | 10 | 0.121 | 0.122 | 0.123 | 0.124 | 17 MB | 1 | 1 | 0.05 | yes |

### text, 4 threads (16 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.030 | 0.031 | 0.106 | 0.106 | 56 MB | 0.783 [0.752, 0.816] | 0.786 [0.779, 0.794] | 0.17 | yes |
| mibz2-scalar | 10 | 0.037 | 0.039 | 0.134 | 0.136 | 50 MB | 1 | 1 | 0.12 | yes |

### wikidata, 1 thread (210 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.466 | 0.468 | 0.467 | 0.469 | 26 MB | 0.479 [0.477, 0.481] | 0.480 [0.478, 0.482] | 0.02 | yes |
| mibz2-scalar | 10 | 0.973 | 0.977 | 0.975 | 0.978 | 26 MB | 1 | 1 | 0.01 | yes |

### wikidata, 4 threads (210 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.134 | 0.136 | 0.503 | 0.507 | 82 MB | 0.577 [0.564, 0.590] | 0.632 [0.630, 0.634] | 0.07 | yes |
| mibz2-scalar | 10 | 0.234 | 0.238 | 0.795 | 0.801 | 75 MB | 1 | 1 | 0.00 | yes |
