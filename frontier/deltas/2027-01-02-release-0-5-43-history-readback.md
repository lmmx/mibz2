claim: release-0-5-43
by: claude-code
outcome: partial
verdict: history-recorded
evidence: in-memory `release-scaling/in-memory-20270102T020113Z.tar.gz` at 451945f0 (sha256 c75ba2af…d3abefb), scaling `release-scaling/run-20270102T030935Z.tar.gz` at 19c1e7e0 (sha256 151ca3de…070ab51), whole-output `release-scaling/decode-parallel-20270102T040648Z.tar.gz` at dc14efad (sha256 37f3db6a…20e0875), x4 `release-scaling/decode-parallel-20270102T041400Z.tar.gz` at 6024f8c1 (sha256 69b15a52…a9510ec)

# 0.5.43 History runs read back: in-memory, scaling, whole-output, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin ab7aaf6c, 02:01 to 04:18 UTC, with 0.5.43 (93c87c84) against 0.5.42 (139e39d3); the in-memory run times 0.5.43 alone. Each archive's SHA-256 equals its receipt, and every cell returned the same bytes. Ratios are 0.5.43 over 0.5.42, the geometric mean of paired ratios with a 95% t interval.

**In-memory reader, through `Read`, against the streaming reader over the same bytes** (ten rounds, pinned one a core, time saved):

| threads | 0.5.43, one copy | 0.5.42's own run | 0.5.43, x4 |
|--:|---|---|---|
| 1 | 41% [39, 44] | 43% [42, 44] | 41% |
| 2 | 6% [5, 7] | 8% [7, 10] | 7% |
| 4 | **21% [19, 23]** | 7% [6, 8] | **21%** |
| 10 | 10% [10, 11] | 11% [10, 12] | 11% |

The step is at 4 pinned threads, which is where this release moved the pinned boundary. The two releases' columns are separate runs, not a paired comparison. x4 at 10 pinned threads is 7.97 GB/s lent and 6.83 read (7.94 and 6.77 for 0.5.42). This run has no unrestricted cells, so the release's gain at 2 and 3 unrestricted threads rests on its qualification.

**Streaming reader and `decode_parallel`, Wikidata x1** (ten rounds each, one CPU a core up to 10 threads):

| threads | reader, wall | `decode_parallel`, the call (`api_s`) |
|--:|---|---|
| 1 | 0.993 [0.985, 1.002] | 0.999 [0.974, 1.025] |
| 2 | 1.002 [0.985, 1.020] | 0.993 [0.982, 1.005] |
| 4 | 1.023 [0.979, 1.068] | 1.001 [0.982, 1.021] |
| 8 | 0.988 [0.973, 1.003] | 1.008 [0.972, 1.047] |
| 10 | 1.004 [0.993, 1.016] | 0.998 [0.981, 1.014] |
| 12 to 20 | every interval spans 1 | every interval spans 1 |

**Released tags, every CPU allowed** (`api_s`, twelve rounds): x4 0.984 [0.958, 1.010] at 10 threads (105.2 against 105.3 ms, 7.97 GB/s) and 1.007 [0.992, 1.022] at 20; x1 1.007 [0.988, 1.026] and 0.996 [0.969, 1.023]. The 10 GB/s target is 83.88 ms.

- **Neither is claimed to have moved,** and no release-scaling step clears the §5b bar. On x4 at 10 threads the whole process is 0.981 [0.967, 0.995], all runs in the fast clock mode, but the call itself does not resolve it and the release does not change that path.
- **The whole-process 0.957 [0.905, 1.012] at ten pinned threads is clock mode:** 0.5.43 ran three of ten rounds fast and 0.5.42 none. The seven same-mode rounds give 1.004 [0.997, 1.012].

"Which API should I use?" now quotes 0.5.43's `Read` leads. **Open:** the live History page and the claim close.
