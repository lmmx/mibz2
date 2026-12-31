claim: release-0-5-40
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261229T175813Z.tar.gz` at 20733399 (sha256 a728cdcc…a629a8), whole-output `release-scaling/decode-parallel-20261229T180951Z.tar.gz` at 4dad9f66 (sha256 2011d49d…059d16), in-memory `release-scaling/in-memory-20261229T181741Z.tar.gz` at 482d12e3 (sha256 3eb9b10d…06a934), x4 `release-scaling/decode-parallel-20261229T184244Z.tar.gz` at d9e9feb4 (sha256 63ec7c56…115455)

# 0.5.40 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin 2791a628, 17:58 to 18:47 UTC, with 0.5.40 (432979e7) against 0.5.39 (5678c94b); the in-memory run times 0.5.40 alone. Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. In the three paired runs every cell returned the same bytes. Ratios are 0.5.40 over 0.5.39, as the geometric mean of paired ratios with a 95% t interval.

**Whole-output Wikidata, released tags** (`api_s`, twelve rounds, every CPU allowed):

| input | threads | time ratio | medians, ms | peak memory |
|---|--:|---|---|--:|
| x4 | 10 | **0.916 [0.899, 0.933]** | 114.4 against 125.7, **7.33 GB/s** | 0.977 |
| x4 | 20 | **0.906 [0.891, 0.923]** | 114.5 against 126.6 | 0.977 |
| x1 | 10 | **0.894 [0.878, 0.911]** | 32.5 against 36.0 | 0.932 |
| x1 | 20 | **0.903 [0.879, 0.927]** | 32.4 against 36.0 | 0.933 |

#4163's research build had 0.927 [0.925, 0.929] on x4 at ten threads against its own base. The released tags' interval includes that, so the larger estimate here is not evidence of a larger gain.

**Release scaling** (`BzReader::parallel`) and **whole-output `decode_parallel`**, Wikidata x1, ten rounds each, one CPU a core up to 10 threads:

| threads | reader, wall | reader, CPU | `decode_parallel`, the call (`api_s`) |
|--:|---|---|---|
| 1 | 0.982 [0.953, 1.013] | 0.982 [0.953, 1.013] | 0.994 [0.973, 1.015] |
| 2 | 0.990 [0.959, 1.021] | 0.984 [0.960, 1.010] | 0.992 [0.970, 1.014] |
| 4 | 0.976 [0.944, 1.009] | 0.981 [0.970, 0.993] | 0.982 [0.960, 1.004] |
| 8 | 0.998 [0.983, 1.014] | 0.993 [0.986, 1.000] | 0.983 [0.951, 1.017] |
| 10 | 0.992 [0.983, 1.001] | 0.988 [0.976, 1.000] | 0.997 [0.972, 1.022] |
| 12 | 1.036 [0.971, 1.106] | 0.995 [0.963, 1.027] | **0.902 [0.891, 0.913]** |
| 16 | 1.002 [0.917, 1.095] | 1.008 [0.957, 1.062] | **0.902 [0.875, 0.930]** |
| 20 | 0.993 [0.941, 1.048] | 0.971 [0.928, 1.015] | **0.900 [0.889, 0.911]** |

- **The gain needs unpinned threads here.** Pinned one to a core, up to 10 threads, no cell is resolved. **No cell is a loss beyond noise,** and the reader is unresolved at every count, including one thread, where CI's Benchmark had it 0.9% slower.
- **No attribution row:** no release-scaling step clears the §5b bar.

**In-memory reader:** x4 at 10 pinned threads, lent 7.93 GB/s and read 6.87 (7.89 and 6.84 in 0.5.39's separate run). "Which API should I use?" now quotes 0.5.40's leads: 43%, 7% and 7% at 1, 2 and 4 threads. **Open:** PyPI, waiting for macOS runners; the live History page; the claim close.

incidents: none
