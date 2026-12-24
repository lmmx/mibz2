claim: release-0-5-36
by: release-0-5-36
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261224T134153Z.tar.gz` at 828ab15f (sha256 7a7a48d8…232c5c), whole-output `release-scaling/decode-parallel-20261224T135330Z.tar.gz` at c016f6f7 (sha256 9c133dc7…cfba794), in-memory `release-scaling/in-memory-20261224T140039Z.tar.gz` at 3d0188bc (sha256 8cb42459…7d81a4b6), x4 `release-scaling/decode-parallel-20261224T142615Z.tar.gz` at 66cf7aab (sha256 62f2a7a6…3a6778e)

# 0.5.36 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs passed on the i9-10900K at queue pin 610c1839, with 0.5.36 (89156737) against 0.5.35 (de62367f); the in-memory run times 0.5.36 alone. Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. Every cell returned the same bytes. Ratios are 0.5.36 over 0.5.35, as the geometric mean of paired ratios with a 95% t interval.

- **In-memory reader** (`bench/release-in-memory/2026-12-24-…-0.5.36/`, ten rounds). This is where 0.5.36 differs. Against the streaming reader in the same run, on Wikidata x1, copied out through `read`:
  - 1 pinned thread takes 38.5% less time [36.5, 40.4] and 0.63 of the CPU: 973 MB/s, where 0.5.35's record is 588;
  - 2 pinned threads take 43.1% less [41.7, 44.5] and 0.59 of the CPU: 1.87 GB/s (1.04);
  - 4 pinned threads take 11.3% less [10.3, 12.3] and 0.97 of the CPU: 3.42 GB/s (3.01).

  x4 gives the same picture (36.6%, 43.1% and 9.9% less). In 0.5.35's own run the two readers were level at these counts. From 8 threads the route is unchanged and the figures are close to 0.5.35's: x4 at 10 threads, lent, is 7.75 GB/s (7.74). The figures for the two releases come from separate runs, so only the within-run percentages are paired. The low-thread route covers 1 to 5 pinned and 2 or 3 unpinned threads; this grid has no 3-thread, 5-thread or low-count unpinned cell.
- **Release scaling** (streaming reader, `last_byte_s`, Wikidata x1, ten rounds, `bench/release-scaling/2026-12-24-…-0.5.36/`): level.
  - 8T 0.992 [0.979, 1.005], 10T 1.000 [0.984, 1.017]; every interval from 2T to 20T spans 1;
  - 1T 0.992 [0.984, 1.000] touches 1, and is not claimed as a gain;
  - 12T to 20T are noisy, with intervals 14 to 16 points wide.
- **Whole-output `decode_parallel`** (`api_s`, Wikidata x1, ten rounds, `bench/release-decode-parallel/2026-12-24-…-0.5.36/`): level at all eight counts. 10T is 1.040 [0.980, 1.104], the widest interval; 20T is 0.999 [0.981, 1.018].
- **Released-tag Wikidata x4** (`api_s`, twelve rounds, unrestricted): level.
  - x4 10T 1.003 [0.987, 1.018], 137.4 ms, 6.10 GB/s;
  - x4 20T 1.007 [0.990, 1.024], 139.6 ms, 6.01 GB/s;
  - x1 10T 1.012 [0.986, 1.037], x1 20T 1.013 [0.993, 1.033].

  `record_release_x4.py --require v0.5.36` accepted it into `bench/release-decode-parallel-x4/20261224T142608Z-610c18390631/`.

The level whole-output results are expected. #3628 changes only outputs past `decode_parallel`'s first reservation; x4's 839 MB already fitted, so none of these corpora exercises it. Its gain is on record from its own acceptance run, not from History.

**Clock modes.** `clock_modes.py analyze` finds the two releases in the same modes. In the whole-output and x4 runs every sample is fast, except one of ten in each release at x1 1T. In release scaling, 1T to 10T are all fast; at 12T each release has one slow sample of ten, at 16T only 0.5.35 has one, and at 20T nearly all are slow (0.5.36 ten of ten, 0.5.35 nine). No pooled ratio moved, so there is no step to split by mode.

**The retired candidate's 8-thread loss.** The released build's streaming reader is level with 0.5.35 at 8 threads here, a second independent measurement after the preflight's 0.9918 [0.9832, 1.0004]. The 1.0182 at 06f2cce2 has not recurred.

Open: the live History page check after the site rebuild, the section 6a reader review, and the claim close.
