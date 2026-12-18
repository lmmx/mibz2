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
| mibz2 | 10 | 0.015 | 0.016 | 0.017 | 0.017 | 29 MB | 0.795 [0.788, 0.803] | 0.810 [0.800, 0.820] | 0.12 | yes |
| mibz2-scalar | 10 | 0.019 | 0.020 | 0.021 | 0.021 | 29 MB | 1 | 1 | 0.00 | yes |

### onebyte, 4 threads (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.018 | 0.019 | 0.020 | 0.021 | 29 MB | 0.870 [0.857, 0.882] | 0.884 [0.871, 0.897] | 0.00 | yes |
| mibz2-scalar | 10 | 0.021 | 0.022 | 0.023 | 0.024 | 29 MB | 1 | 1 | 0.16 | yes |

### pattern, 1 thread (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.037 | 0.037 | 0.038 | 0.039 | 11 MB | 0.458 [0.441, 0.475] | 0.469 [0.453, 0.486] | 0.03 | yes |
| mibz2-scalar | 10 | 0.075 | 0.083 | 0.077 | 0.085 | 11 MB | 1 | 1 | 0.04 | yes |

### pattern, 4 threads (20 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.014 | 0.017 | 0.051 | 0.056 | 36 MB | 0.807 [0.732, 0.890] | 0.787 [0.758, 0.817] | 0.06 | yes |
| mibz2-scalar | 10 | 0.018 | 0.021 | 0.067 | 0.070 | 36 MB | 1 | 1 | 0.04 | yes |

### random, 1 thread (8 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.127 | 0.127 | 0.128 | 0.129 | 21 MB | 0.899 [0.892, 0.907] | 0.900 [0.893, 0.908] | 0.01 | yes |
| mibz2-scalar | 10 | 0.139 | 0.142 | 0.140 | 0.144 | 21 MB | 1 | 1 | 0.01 | yes |

### random, 4 threads (8 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.043 | 0.046 | 0.143 | 0.144 | 43 MB | 0.927 [0.883, 0.973] | 0.918 [0.908, 0.928] | 0.10 | yes |
| mibz2-scalar | 10 | 0.048 | 0.050 | 0.154 | 0.157 | 46 MB | 1 | 1 | 0.04 | yes |

### records, 1 thread (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.165 | 0.166 | 0.167 | 0.167 | 21 MB | 0.877 [0.871, 0.884] | 0.879 [0.873, 0.885] | 0.07 | yes |
| mibz2-scalar | 10 | 0.186 | 0.189 | 0.187 | 0.191 | 21 MB | 1 | 1 | 0.00 | yes |

### records, 4 threads (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.052 | 0.057 | 0.183 | 0.186 | 47 MB | 0.937 [0.896, 0.980] | 0.904 [0.896, 0.912] | 0.09 | yes |
| mibz2-scalar | 10 | 0.059 | 0.060 | 0.202 | 0.205 | 52 MB | 1 | 1 | 0.08 | yes |

### runs, 1 thread (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.010 | 0.010 | 0.011 | 0.012 | 18 MB | 0.831 [0.823, 0.839] | 0.853 [0.842, 0.863] | 0.24 | yes |
| mibz2-scalar | 10 | 0.012 | 0.012 | 0.014 | 0.014 | 18 MB | 1 | 1 | 0.37 | yes |

### runs, 4 threads (10 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.013 | 0.013 | 0.015 | 0.015 | 19 MB | 0.892 [0.869, 0.916] | 0.908 [0.885, 0.932] | 0.16 | yes |
| mibz2-scalar | 10 | 0.014 | 0.015 | 0.016 | 0.017 | 19 MB | 1 | 1 | 0.11 | yes |

### text, 1 thread (16 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.086 | 0.087 | 0.088 | 0.088 | 17 MB | 0.694 [0.692, 0.695] | 0.697 [0.695, 0.699] | 0.02 | yes |
| mibz2-scalar | 10 | 0.124 | 0.125 | 0.126 | 0.126 | 17 MB | 1 | 1 | 0.02 | yes |

### text, 4 threads (16 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.031 | 0.031 | 0.108 | 0.109 | 52 MB | 0.794 [0.763, 0.827] | 0.773 [0.766, 0.780] | 0.17 | yes |
| mibz2-scalar | 10 | 0.039 | 0.040 | 0.139 | 0.141 | 49 MB | 1 | 1 | 0.16 | yes |

### wikidata, 1 thread (210 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.325 | 0.326 | 0.327 | 0.328 | 15 MB | 0.384 [0.382, 0.386] | 0.385 [0.383, 0.387] | 0.01 | yes |
| mibz2-scalar | 10 | 0.840 | 0.849 | 0.842 | 0.851 | 15 MB | 1 | 1 | 0.02 | yes |

### wikidata, 4 threads (210 MB out; ratios: arm / mibz2-scalar, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2 | 10 | 0.139 | 0.142 | 0.524 | 0.528 | 81 MB | 0.575 [0.566, 0.584] | 0.639 [0.637, 0.642] | 0.04 | yes |
| mibz2-scalar | 10 | 0.242 | 0.245 | 0.819 | 0.827 | 75 MB | 1 | 1 | 0.00 | yes |
