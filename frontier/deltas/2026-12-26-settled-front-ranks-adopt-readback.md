claim: decoder-composition--settled-front-ranks
by: claude-code
outcome: partial
evidence: `evidence` branch at cc4476ae5801453a1952c7dfad83e2ebe0e7a74c, settled-front-ranks-adopt/run-20261225T233546Z.tar.gz (sha256 a7dc09960eae0f68120d5e990148a3838b1e9b103c2f062ca8ba44fd0c241520); PR #4027 at 0a90f48941d6d591290a96fa698d1802145f380c; review 6510064085

# The front that writes Open's first pass, in the streaming reader: Wikidata 6% to 8% faster at 1 to 6 threads, ACCEPT

`bench-settled-front-ranks-adopt-i9` ran at the reviewed head on the i9-10900K, 25 December 23:35 to 26 December 00:40 UTC, exit 0. Both arms are the same source, without and with `settled-ranks`. Both have the Open kernel at 2 and 3 threads (#4028) and the scanner that reads its input in place (#4025), so none of their gain is counted. The digest and the commit match, the machine code is as registered, and `score.py` at the pin, rerun offline, prints the same verdict file byte for byte.

`BzReader`, candidate over base, geometric mean of 10 paired wall ratios with 95% interval, one CPU a core:

| input | 1 thread | 2 | 3 | 4 | 6 |
|---|---|---|---|---|---|
| Wikidata x1 | 0.941 [0.913, 0.970] | 0.941 [0.925, 0.957] | 0.942 [0.919, 0.965] | 0.917 [0.880, 0.955] | 0.933 [0.907, 0.961] |
| x4 | 0.934 [0.928, 0.940] | 0.932 [0.925, 0.940] | | 0.925 [0.911, 0.939] | |
| 3,532 distinct blocks | 0.935 [0.932, 0.937] | 0.941 [0.935, 0.948] | | 0.919 [0.916, 0.922] | |
| x1 in 100 kB blocks | 0.828 [0.824, 0.832] | | | 0.870 [0.857, 0.884] | |
| x1 in 200 kB blocks | 0.866 [0.854, 0.878] | | | 0.850 [0.838, 0.863] | |

- **From 8 threads there is no gain:** x1 pooled over 8 to 20 threads is 1.002 [0.991, 1.013]. CPU time still falls 5% to 6% there, but the serial scanner sets the pace.
- **Distinct blocks at 10 pinned threads read 1.0041 [1.0010, 1.0072],** above 1 by that cell's own interval. The rule corrects for 30 cells, and the pool of x4 and distinct at 10 threads is 0.999 [0.992, 1.006], so it is not a loss by the rule. It is recorded, not explained.
- **x1 at 16 threads reads 1.025 [0.983, 1.068]** because of one pair at 1.20. The other nine lie between 0.989 and 1.018.
- **Guards:** `text` is 0.993, 0.993, 0.996 and 1.000 at 1, 2, 4 and 10 threads. `runs` is 0.997 to 1.009 and `pattern` 1.003. `records` is 0.989 and 1.011 at 1 and 4 threads, `random` 0.985 and 0.987. No interval lies wholly above 1.
- **With branches aligned to 32 bytes** the gains hold: x1 0.924, 0.930 and 0.910 at 1, 2 and 4 threads.
- **Peak memory** is at most 1.069 of the base's, 6.2 MiB, on distinct blocks at 10 threads.

**Predictions.** Missed, all on the good side: x1 at 6 threads (0.933 against 0.98), x1 at 4 (0.917 against 0.94 to 0.98), and memory (at most 1.07 against up to 1.17, so the verdict is ACCEPT and not WEIGH MEMORY). `text` read slightly under its range. x1 at 16 threads read above its range, for the reason given. The rest held.

**CI's bench then found a loss this run could not see.** At ee3697ee, with the feature on by default (EPYC 9V74, 10 rounds), `random` is level at 2 threads, 0.992 [0.968, 1.018], but `runs` is 6.5% [4.0, 9.1], 8.0% [3.6, 12.7] and 7.1% [5.0, 9.2] slower at 1, 2 and 4 threads. That is past PERFORMANCE-POLICY section 2 rule 3. CI's `runs` is half the size of the i9's, and its only large block has 254,432 rows against a bound of 900,000. Its literals are 5.0% of the bound and 17.8% of its rows. The check for short blocks looked only from 8% of the bound, so the front read the whole block and the kernel then refused it. The i9's file has 505,000 rows there, which the check caught.

**Repair.** Every block the streaming routes ask about is now sampled, whatever its share of literals. The 16% limit is unchanged. On a 4-CPU VM with CI's file, `runs` goes from 1.083, 1.061 and 1.063 of the build without the feature to 1.001 [0.988, 1.014], 1.001 [0.988, 1.015] and 0.986 [0.972, 1.000] at 1, 2 and 4 threads (80 rounds). Wikidata x1 pays 0.19% more instructions, 2,772 M against 2,767 M, where the feature saves 7%. In a sweep of `runs`, `text`, `records` and Wikidata cut to 70,000 to 890,000 rows, only two `text` blocks, of 610,000 and 679,000 rows, are still read and then refused, once in their file.

**At the repaired head CI's bench agrees, with a small cost on `random`.** At 2565e5d3 (EPYC 7763, 10 rounds) `runs` is +0.6%, −0.4% and +0.8% at 1, 2 and 4 threads, each interval including no change, and Wikidata is −4.4% [−7.9, −0.8], −5.3% [−6.9, −3.7] and −6.9% [−8.7, −5.1]. `random` is 1.5% [0.7, 2.3] slower at 1 thread and 2.4% [1.6, 3.4] at 4, and unresolved at 2, +0.9% [−2.8, +4.7]. The i9 read it at 0.985 and 0.987 at 1 and 4 threads. PERFORMANCE-POLICY section 2 rule 3 accepts a secondary loss of up to 5%, and asks that it be listed.

**What stays open.** The i9 has not run the repaired source; its Wikidata cells carry over only as far as that 0.19% allows. How this composes with #3923's pool from 8 threads is not measured on the i9, and the two results must not be multiplied.

**What's next.** `settled-ranks` joins the defaults in #4027, at the repaired head with its own review, full CI and CI's bench.

incidents: none
