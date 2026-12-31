claim: release-0-5-39
by: claude-code
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261227T220253Z.tar.gz` at 1a5d4254 (sha256 f38af608…9dd97d), whole-output `release-scaling/decode-parallel-20261227T221429Z.tar.gz` at d82d4fa9 (sha256 1fcb6cd0…e26100), in-memory `release-scaling/in-memory-20261227T222128Z.tar.gz` at 0668b2c1 (sha256 fedca519…a2c1ac), x4 `release-scaling/decode-parallel-20261227T224630Z.tar.gz` at 496c2760 (sha256 471ae5e9…38ebf0)

# 0.5.39 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ended with exit 0 on the i9-10900K at queue pin bb2c986b, with 0.5.39 (5678c94b) against 0.5.38 (d89d109f); the in-memory run times 0.5.39 alone. Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. Every cell returned the same bytes. Ratios are 0.5.39 over 0.5.38, as the geometric mean of paired ratios with a 95% t interval.

**Whole-output Wikidata x4, released tags** (`api_s`, twelve rounds, every CPU allowed): 10 threads **0.976 [0.959, 0.993]**, medians 124.5 against 126.2 ms, 6.74 GB/s; 20 threads 0.992 [0.964, 1.021]. One copy: **0.979 [0.969, 0.989]** at 10 and 0.995 [0.974, 1.017] at 20. #4111's own run had 0.992 [0.988, 0.995] on x4, inside this wider interval, so 2.4% is not evidence of more than that change gave there.

**Release scaling** (`BzReader::parallel`) and **whole-output `decode_parallel`**, Wikidata x1, ten rounds each, one CPU a core up to 10 threads. Peak memory is the same paired geometric mean:

| threads | reader, wall | reader, CPU | reader, peak memory | `decode_parallel`, the call (`api_s`) |
|--:|---|---|--:|---|
| 1 | **0.935 [0.930, 0.940]** | 0.935 [0.930, 0.941] | 1.05 | 1.021 [0.998, 1.045] |
| 2 | **0.951 [0.941, 0.961]** | 0.938 [0.931, 0.945] | 1.04 | **0.960 [0.931, 0.989]** |
| 4 | **0.949 [0.920, 0.979]** | 0.940 [0.934, 0.946] | 1.07 | **0.949 [0.923, 0.975]** |
| 8 | 0.998 [0.985, 1.011] | 0.947 [0.937, 0.957] | 1.06 | 0.996 [0.977, 1.015] |
| 10 | 0.993 [0.985, 1.001] | 0.939 [0.921, 0.956] | 1.01 | 1.016 [1.005, 1.028] |
| 12 | 0.935 [0.872, 1.003] | 0.931 [0.888, 0.975] | 1.03 | 0.971 [0.890, 1.058] |
| 16 | 1.037 [0.974, 1.103] | 0.969 [0.915, 1.027] | 1.02 | 0.987 [0.976, 0.997] |
| 20 | 1.024 [0.968, 1.083] | 0.938 [0.916, 0.960] | 1.03 | 1.021 [0.949, 1.098] |

- **One loss:** `decode_parallel` on one copy at 10 threads pinned one to a core is 1.6% slower, 48.2 against 47.4 ms. With every CPU allowed the same input is 2.1% faster. This run does not say why they differ.
- **Clock modes** (`clock_modes.py analyze`, reader): at 16 and 20 threads each release has one and two slow samples; same-mode pairs give 1.031 [1.001, 1.062] and 1.029 [0.998, 1.060] of 0.5.38's time, so the reader may be slightly slower there. At 1 thread the tool puts every 0.5.38 sample in one mode and every 0.5.39 sample in the other, which is the 6.5% step itself: CPU time falls by as much.
- The reader's steps at 1, 2 and 4 threads clear the §5b bar, so the attribution ledger gains one row, naming #4027.

**In-memory reader:** on x4 at 10 pinned threads its two variants moved in opposite directions from 0.5.38's record. Lent runs at 7.89 GB/s against 7.76. **The plain variant (`read`) is about 5% lower, 6.84 against 7.21 GB/s,** while the streaming reader held at 6.03 in both runs; its saving over that reader, paired within each run, falls from 16.3% [15.3, 17.4] to 12.1% [11.3, 12.9]. The two releases' figures come from separate runs and no paired comparison of them exists for this reader, so this is a possible regression, neither shown nor ruled out. "Which API should I use?" now quotes 0.5.39's leads over the streaming reader on one copy: 44%, 9% and 10% at 1, 2 and 4 threads (38%, 8% and 10% before).

**Pages:** the Pass 1 and move-to-front pages and the 26 December post say that the readers have the new front since 0.5.39. The CHANGELOG gains one line with the released-tag figures.

Open: the plain in-memory reader on x4 at 10 threads, above; the live History page check after the site rebuild, and the claim close.

incidents: none
