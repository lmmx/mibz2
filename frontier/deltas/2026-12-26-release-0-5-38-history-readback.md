claim: release-0-5-38
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261225T224747Z.tar.gz` at 2c86a58c (sha256 c935fdbd…f461b2), whole-output `release-scaling/decode-parallel-20261225T225923Z.tar.gz` at 561f8823 (sha256 08813cc6…67ede9), in-memory `release-scaling/in-memory-20261225T230622Z.tar.gz` at 1d32e4c0 (sha256 61dcb0e0…1f2b9c), x4 `release-scaling/decode-parallel-20261225T233125Z.tar.gz` at f16f7db2 (sha256 355dee14…2a3b83)

# 0.5.38 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin 004d9c30, with 0.5.38 (d89d109f) against 0.5.37 (72607217); the in-memory run times 0.5.38 alone. Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. Every cell returned the same bytes. Ratios are 0.5.38 over 0.5.37, as the geometric mean of paired ratios with a 95% t interval.

**Release scaling** (`BzReader::parallel`) and **whole-output `decode_parallel`**, Wikidata x1, ten rounds each, one CPU a core up to 10 threads:

| threads | reader, wall | reader, CPU | reader, peak memory | `decode_parallel`, the call (`api_s`) | whole process (`wall`) |
|--:|---|---|--:|---|---|
| 1 | 1.001 [0.991, 1.010] | 1.001 [0.991, 1.010] | 1.00 | 0.989 [0.965, 1.012] | 0.989 [0.967, 1.012] |
| 2 | 0.986 [0.973, 1.000] | 0.990 [0.987, 0.992] | 0.92 | 0.992 [0.970, 1.015] | 0.989 [0.967, 1.011] |
| 4 | 0.982 [0.951, 1.014] | 0.991 [0.983, 0.999] | 0.90 | 0.983 [0.960, 1.007] | 0.991 [0.972, 1.011] |
| 8 | **0.967 [0.952, 0.983]** | 0.989 [0.982, 0.996] | 0.96 | 0.966 [0.933, 1.000] | 0.988 [0.967, 1.011] |
| 10 | **0.957 [0.953, 0.962]** | 0.982 [0.975, 0.990] | 0.96 | 0.973 [0.931, 1.017] | 0.982 [0.933, 1.034] |
| 12 | 1.009 [0.924, 1.103] | 1.005 [0.960, 1.052] | 0.95 | **0.937 [0.912, 0.964]** | 0.956 [0.941, 0.973] |
| 16 | **0.929 [0.893, 0.968]** | 0.965 [0.941, 0.990] | 0.96 | **0.932 [0.921, 0.944]** | 0.975 [0.950, 1.000] |
| 20 | **0.914 [0.876, 0.954]** | 0.954 [0.926, 0.982] | 0.96 | **0.935 [0.922, 0.948]** | 0.970 [0.943, 0.998] |

- **Clock modes** (`clock_modes.py analyze`, reader): at 8 and 10 threads every sample is fast. At 16 and 20 threads 0.5.37 has one and two slow samples and 0.5.38 none, so the pooled ratios flatter 0.5.38; same-mode pairs give 0.945 [0.931, 0.960] and 0.936 [0.911, 0.961].
- **The reader at 12 threads is unresolved.** 0.5.38's median is lower (45.2 against 47.1 ms), but four of its ten rounds took 51 to 61 ms against one of 0.5.37's. This run does not say why. #4025's own run had 0.960 [0.955, 0.965] there over 16 rounds.
- The reader's steps at 8, 10, 16 and 20 threads clear the §5b bar, so the attribution ledger gains one row, naming #4025: its own i9 run split it from the other two decoder merges.
- **Released-tag Wikidata x4** (`api_s`, twelve rounds, every CPU allowed): x4 10T **0.917 [0.903, 0.932]**, 125.8 against 136.0 ms, 6.67 GB/s; x4 20T **0.922 [0.912, 0.932]**, 126.0 against 136.5 ms, 6.66 GB/s; x1 10T **0.935 [0.917, 0.953]**; x1 20T **0.922 [0.910, 0.934]**. `record_release_x4.py --require v0.5.38` accepted it into `bench/release-decode-parallel-x4/20261225T233119Z-004d9c30673c/`.

**In-memory reader:** its own speed is level with 0.5.37's record (x4 lent at 10 pinned threads 7.76 GB/s, against 7.77). Its lead over the streaming reader on x4 lent there falls from 26.7% to 22.1% [21.8, 22.5], because the streaming reader is faster. The figures for the two releases come from separate runs. "Which API should I use?" quoted 0.5.37's leads on x1 (41%, 8% and 11% at 1, 2 and 4 threads) and now has 0.5.38's (38%, 8% and 10%); the in-memory post gains a dated update.

The CHANGELOG gains one line with the released-tag figures.

Open: the live History page check after the site rebuild, the reader review, the downstream bump in lmmx/wikidata-pq (outside this session's repository access), and the claim close.

incidents: none
