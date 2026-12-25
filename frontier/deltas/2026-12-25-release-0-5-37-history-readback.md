claim: release-0-5-37
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261225T082001Z.tar.gz` at 17b6af9a (sha256 c9089e05…76bca8cf6), whole-output `release-scaling/decode-parallel-20261225T092709Z.tar.gz` at b90c93c4 (sha256 0e04213f…be4a48), in-memory `release-scaling/in-memory-20261225T093739Z.tar.gz` at 6e3d2ba4 (sha256 74c8ab30…4fe09c), x4 `release-scaling/decode-parallel-20261225T101037Z.tar.gz` at 617cb6f0 (sha256 bf8bd237…e337909)

# 0.5.37 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs passed on the i9-10900K at queue pin 72dc6885, with 0.5.37 (72607217) against 0.5.36 (89156737); the in-memory run times 0.5.37 alone. Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. Every cell returned the same bytes. Ratios are 0.5.37 over 0.5.36, as the geometric mean of paired ratios with a 95% t interval.

- **Release scaling** (streaming reader, Wikidata x1): 2T 0.606 [0.590, 0.624], 10T 0.986 [0.978, 0.993], 12T 0.986 [0.917, 1.060], every other count level. Table and clock modes in [the scaling readback](2026-12-25-release-0-5-37-scaling-readback.md).
- **Whole-output `decode_parallel`** (`api_s`, Wikidata x1, ten rounds):

| threads | the call (`api_s`) | whole process (`wall`) | CPU |
|--:|---|---|---|
| 1 | 1.007 [0.977, 1.037] | 1.006 [0.977, 1.037] | 1.007 [0.977, 1.037] |
| 2 | **0.648 [0.633, 0.663]** | 0.686 [0.671, 0.700] | 0.645 [0.638, 0.652] |
| 4 | 1.001 [0.982, 1.021] | 1.004 [0.983, 1.025] | 1.000 [0.993, 1.007] |
| 8 | 1.019 [1.000, 1.038] | 1.009 [0.991, 1.027] | 0.999 [0.993, 1.004] |
| 10 | **0.933 [0.874, 0.995]** | **1.055 [1.017, 1.094]** | 0.977 [0.966, 0.989] |
| 12 | 1.026 [0.960, 1.096] | 1.027 [0.960, 1.097] | 1.016 [0.980, 1.052] |
| 16 | 1.001 [0.969, 1.035] | 0.992 [0.975, 1.009] | 0.996 [0.969, 1.023] |
| 20 | 1.001 [0.985, 1.017] | 0.991 [0.974, 1.008] | 1.001 [0.986, 1.016] |

- **Whole-output at 10 pinned threads points two ways.** The call is 7% faster, and the process around it takes 5.5% longer. In eight of ten rounds the call took about 48 ms against 0.5.36's 53, while the process took about 91 ms against 85; in the other two the call was slower (56 and 60 ms). So the extra time falls outside the call, somewhere in the harness process, and the record does not say where. This is the cell #4052 changed (six workers for seven). The cause is not known and nothing here tests it. No gain is claimed for it in the release notes.
- **Whole-output at 8 threads** is 1.019 [1.000, 1.038], touching 1, and the plan there is unchanged; not read as a loss.
- **In-memory reader:** its own speed is level with 0.5.36's record, and its lead over the streaming reader at 2 pinned threads falls from 43.1% to 7.6% [5.6, 9.5] on x1, because the streaming reader went from 1,052 to 1,723 MB/s. At 1 and 4 threads the lead is 40.7% and 11.1%, and x4 at 10 threads, lent, is 7.77 GB/s (7.75). The figures for the two releases come from separate runs. "Which API should I use?" and the in-memory post quoted the old lead and are corrected.
- **Released-tag Wikidata x4** (`api_s`, twelve rounds, unrestricted): level.
  - x4 10T 1.000 [0.986, 1.013], 135.7 ms, 6.18 GB/s;
  - x4 20T 0.999 [0.997, 1.002], 135.5 ms, 6.19 GB/s;
  - x1 10T 0.999 [0.972, 1.027], x1 20T 1.005 [0.985, 1.025].

  `record_release_x4.py --require v0.5.37` accepted it into `bench/release-decode-parallel-x4/20261225T101030Z-72dc6885dc2b/`. These cells are unpinned, so neither retune applies to them: #4052 is for exactly 10 pinned threads and #4046 for exactly 12 unpinned ones.

The CHANGELOG gains one sentence with the released-tag figures.

Open: the live History page check after the site rebuild, the downstream bump in lmmx/wikidata-pq (outside this session's repository access), and the claim close.

incidents: none
