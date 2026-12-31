claim: release-0-5-41
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261230T140330Z.tar.gz` at 2da20297 (sha256 6e2d94fd…9c98fcb), whole-output `release-scaling/decode-parallel-20261230T142040Z.tar.gz` at 28811495 (sha256 5ce575e9…cbc211), in-memory `release-scaling/in-memory-20261230T142712Z.tar.gz` at 2e0388d8 (sha256 a1b6fe2c…b72455), x4 `release-scaling/decode-parallel-20261230T141535Z.tar.gz` at f8f389d3 (sha256 359f77fa…5c1aea)

# 0.5.41 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin 00172d22, 14:03 to 14:51 UTC, with 0.5.41 (e2981453) against 0.5.40 (432979e7); the in-memory run times 0.5.41 alone. Each archive's SHA-256 equals its receipt. In the three paired runs every cell returned the same bytes. Ratios are 0.5.41 over 0.5.40, as the geometric mean of paired ratios with a 95% t interval.

**Whole-output Wikidata, released tags** (`api_s`, twelve rounds, every CPU allowed):

| input | threads | time ratio | medians, ms | peak memory |
|---|--:|---|---|--:|
| x4 | 10 | **0.926 [0.903, 0.950]** | 108.1 against 115.3, **7.76 GB/s** | 1.008 |
| x4 | 20 | **0.932 [0.907, 0.957]** | 108.3 against 115.3 | 1.007 |
| x1 | 10 | **0.935 [0.914, 0.956]** | 30.6 against 32.6 | 1.019 |
| x1 | 20 | **0.957 [0.937, 0.976]** | 30.7 against 32.4 | 1.021 |

**Release scaling** (`BzReader::parallel`) and **whole-output `decode_parallel`**, Wikidata x1, ten rounds each, one CPU a core up to 10 threads:

| threads | reader, wall | `decode_parallel`, the call (`api_s`) | `decode_parallel`, whole process |
|--:|---|---|---|
| 1 | 0.986 [0.969, 1.004] | 1.001 [0.973, 1.029] | 1.000 [0.974, 1.027] |
| 2 | 1.007 [0.983, 1.030] | 1.004 [0.984, 1.025] | 1.004 [0.989, 1.020] |
| 4 | 1.023 [0.977, 1.070] | 1.010 [0.984, 1.037] | 1.013 [0.992, 1.034] |
| 8 | 1.005 [0.987, 1.023] | 1.026 [0.999, 1.054] | **1.023 [1.001, 1.046]** |
| 10 | 1.001 [0.989, 1.013] | 0.997 [0.984, 1.010] | 0.995 [0.943, 1.049] |
| 12 | 0.993 [0.932, 1.058] | 0.927 [0.852, 1.010] | 0.947 [0.874, 1.025] |
| 16 | 0.987 [0.915, 1.066] | **0.952 [0.921, 0.984]** | 0.980 [0.958, 1.002] |
| 20 | 0.997 [0.922, 1.078] | **0.942 [0.921, 0.964]** | 0.988 [0.966, 1.011] |

- **One cell is a loss beyond noise:** eight pinned threads, whole process, 2.3%. The call alone is unresolved. Every run is in the fast clock mode, and CPU is 0.9% higher [0.1%, 1.8%]. It is one marginal cell among many, not followed up here. As in 0.5.40, the gain needs unpinned threads.
- **The accepted two-thread streaming loss** (0.4% [0.1%, 0.6%] over 640 rounds) is far inside this run's interval, so it neither confirms nor contradicts it.
- **The unpinned gains** agree with #4171's qualified 0.929 [0.926, 0.932] on x4 and 0.931 on x1 at ten threads. The 10 GB/s target is 83.88 ms.
- **No attribution row:** no release-scaling step clears the §5b bar.

**In-memory reader:** x4 at 10 pinned threads, lent 7.94 GB/s and read 6.92 (7.93 and 6.87 in 0.5.40's separate run). "Which API should I use?" now quotes 0.5.41's `Read` leads: 45%, 9% and 8% at 1, 2 and 4 threads. **Open:** the live History page, the downstream bump, and the claim close.

incidents: none
