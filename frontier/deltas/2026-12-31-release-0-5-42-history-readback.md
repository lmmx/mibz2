claim: release-0-5-42
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261231T130209Z.tar.gz` at 174166cb (sha256 7f71b6b7…7e9765f), whole-output `release-scaling/decode-parallel-20261231T131350Z.tar.gz` at e80691a4 (sha256 330c6a60…b5f4426f), in-memory `release-scaling/in-memory-20261231T122630Z.tar.gz` at 278fb814 (sha256 d1de4108…fbc12bcf), x4 `release-scaling/decode-parallel-20261231T122123Z.tar.gz` at d2a08ecf (sha256 c97f70fc…33776a90)

# 0.5.42 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin 62ef186e, 12:21 to 13:19 UTC, with 0.5.42 (139e39d3) against 0.5.41 (e2981453); the in-memory run times 0.5.42 alone. Each archive's SHA-256 equals its receipt. In the three paired runs every cell returned the same bytes. Ratios are 0.5.42 over 0.5.41, as the geometric mean of paired ratios with a 95% t interval.

**Whole-output Wikidata, released tags** (`api_s`, twelve rounds, every CPU allowed):

| input | threads | time ratio | medians, ms | peak memory |
|---|--:|---|---|--:|
| x4 | 10 | 0.978 [0.957, 1.000] | 104.2 against 106.6, **8.05 GB/s** | 1.000 |
| x4 | 20 | **0.962 [0.936, 0.988]** | 103.6 against 107.5 | 0.998 |
| x1 | 10 | 0.990 [0.971, 1.010] | 30.1 against 30.5 | 1.000 |
| x1 | 20 | **0.973 [0.959, 0.988]** | 29.6 against 30.3 | 1.001 |

**Release scaling** (`BzReader::parallel`) and **whole-output `decode_parallel`**, Wikidata x1, ten rounds each, one CPU a core up to 10 threads:

| threads | reader, wall | `decode_parallel`, the call (`api_s`) | `decode_parallel`, whole process |
|--:|---|---|---|
| 1 | 1.000 [0.994, 1.005] | 0.992 [0.960, 1.024] | 0.992 [0.963, 1.023] |
| 2 | 0.993 [0.981, 1.005] | 0.998 [0.980, 1.016] | 0.998 [0.981, 1.015] |
| 4 | 1.020 [0.996, 1.044] | 0.988 [0.973, 1.004] | 0.992 [0.973, 1.011] |
| 8 | 0.997 [0.982, 1.012] | 0.998 [0.986, 1.010] | 0.998 [0.986, 1.011] |
| 10 | 0.996 [0.987, 1.006] | **0.990 [0.981, 0.998]** | 0.958 [0.906, 1.013] |
| 12 | 0.983 [0.937, 1.030] | 0.986 [0.970, 1.003] | **0.984 [0.979, 0.989]** |
| 16 | 1.011 [0.946, 1.080] | 0.957 [0.878, 1.042] | 0.969 [0.901, 1.043] |
| 20 | 0.990 [0.934, 1.050] | 0.983 [0.964, 1.002] | 0.994 [0.985, 1.004] |

- **No cell is slower beyond noise,** in time, and no release-scaling step clears the §5b bar for an attribution row.
- **The x4 gain at ten threads agrees with the qualification** (#4187: 0.975 [0.972, 0.977] on x4, 0.988 [0.983, 0.994] on x1). At twelve rounds this run does not settle it alone. Every run in the x4 record is in the fast clock mode. The 10 GB/s target is 83.88 ms.
- **The ten-thread pinned cell is not claimed as a gain.** 0.5.42 ran three of its ten rounds in the fast clock mode and 0.5.41 none, which accounts for the 4% in the pooled whole-process ratio. In the seven same-mode rounds the whole process is 1.005 [0.987, 1.023] and the call about 0.991 [0.979, 1.004]. At twelve threads every run is in the fast mode, and the 1.6% on the whole process holds there.
- **The accepted `text` loss at one thread is not tested here:** these runs time Wikidata only.

**In-memory reader:** x4 at 10 pinned threads, lent 7.94 GB/s and read 6.77 (7.94 and 6.92 in 0.5.41's separate run). "Which API should I use?" now quotes 0.5.42's `Read` leads: 43%, 8% and 7% at 1, 2 and 4 threads. **Open:** the live History page, the downstream bump, and the claim close.

incidents: two of the four History signals were cancelled by `run-signal.yml`'s one-waiting-run limit and were sent again one at a time. No attempt was lost.
