claim: scanner-input-window-i9-queue
by: claude-code
outcome: partial
evidence: origin/evidence f6cb63f37328c7d942d7b2a96c4013ceebcd7062 (bench-scanner-input-window-i9/20261225T084608Z-f6ae46080cb8-batch-0001.tar.gz, sha256 95cf9db1f5e448f088b647819bff473a6dc99544fcc9bb5af988132fe1b7a320) at f6ae46080cb8187922c047ae6d346ee5ee74a711, exit 0

# Reading compressed input where it arrived: Wikidata 4% to 7% faster from 8 threads, STOP on text at two

`bench-scanner-input-window-i9`, PR #4025, 25 December 2026, 08:46 to 09:14 UTC, i9-10900K, 16 paired rounds of `BzReader::parallel` over a file. The candidate is 43139885; the base is master at 3d04bf96 (0.5.37 with #3992). By the rule frozen before the data the verdict is **STOP**. Both bundles' digests match, and `score.py` with its registered digest gives that verdict offline.

Candidate over base, geometric mean of paired wall ratios with 95% interval:

| threads | Wikidata x4 | Wikidata x1 | `text` |
|---|---|---|---|
| 1 | 0.995 [0.991, 0.999] | 0.995 [0.993, 0.997] | 1.000 [0.997, 1.002] |
| 2 | 0.987 [0.979, 0.995] | 0.992 [0.980, 1.004] | **1.096 [1.013, 1.186]** |
| 4 | 0.973 [0.963, 0.983] | 0.975 [0.960, 0.990] | 1.009 [0.982, 1.037] |
| 8 | 0.947 [0.943, 0.951] | 0.957 [0.948, 0.966] | 1.013 [0.989, 1.038] |
| 10 | 0.945 [0.942, 0.948] | 0.956 [0.951, 0.962] | 1.004 [0.984, 1.025] |
| 12 | 0.935 [0.912, 0.959] | 0.960 [0.955, 0.965] | 1.000 [0.980, 1.020] |
| 16 | 0.926 [0.907, 0.946] | 0.946 [0.925, 0.968] | 1.001 [0.977, 1.025] |
| 20 | 0.958 [0.920, 0.997] | 0.955 [0.902, 1.010] | 0.979 [0.953, 1.005] |

`random` is level at every count. Peak memory on Wikidata x4 is 11% to 18% lower.

**The cell that refuses it.** `text` at two threads takes about 16.5 ms or about 20.5 ms, with the same CPU time. The late kind held 11 of 16 rounds with the change and 5 of 16 without. The benchmark confines two threads to two CPUs, where the decoder's threads share them, so the 4 ms may be a scheduler tick. The run holds no scheduler trace, so that is an inference. On a 4-CPU VM confined the same way, both builds have late decodes, and over 2,500 rounds the change is 1.008 [1.002, 1.013].

**The machine.** The runner takes other work between a cooperative run's batches. This run's batches were active from 08:46:53 to 08:59:49 and from 09:01:42 to 09:13:58. `bench-stream-dispatch-i9` started at 09:00:20 and its end was published at 09:00:39, so the two did not overlap.

**What's next.** #4025 does not merge on this result. PERFORMANCE-POLICY section 2 allows a flagged primary loss one re-run. It is registered on #4025 as `bench-scanner-input-window-text-i9`, 640 rounds of that cell with its own frozen rule, and waits for review. The comparison with #3923's pool waits until the code is settled.

incidents: none
