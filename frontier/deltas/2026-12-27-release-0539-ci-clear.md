claim: release-0-5-39
by: claude-code
outcome: partial
evidence: candidate 2f3ac8b45dab3e743fa06650f25617b37aac66a8, base d89d109f5d5f2458df3f8b4fb45db764ed0a9d83; Benchmark run 52081695880; Test run 52079907412; Fingerprint run 52066655976 and Miri run 52066655999 at 47946bf9; review 6520233972 on PR #4130

# 0.5.39's candidate passes CI, and Wikidata is 5% faster than 0.5.38 there at 1, 2 and 4 threads

**Checks.** Test, Pre-commit and AB recipe validation passed at the candidate. Fingerprint and Miri carry over from 47946bf9 under RELEASING section 2b: from there to the candidate only docs, frontier records and `bench/workstation-queue.txt` changed, and neither check reads those. The site build at the candidate was cancelled by a later push; it is needed before publication, not for the i9 runs.

**Paired Benchmark against v0.5.38** (EPYC 7763, 4 CPUs, 10 rounds, streaming reader). Candidate over base, wall time:

| input | 1 thread | 2 | 4 |
|---|---|---|---|
| Wikidata | 0.950 [0.915, 0.986] | 0.946 [0.934, 0.958] | 0.950 [0.941, 0.960] |
| text | 0.999 [0.990, 1.009] | 1.029 [0.989, 1.071] | 0.994 [0.964, 1.024] |
| records | 1.008 [0.995, 1.021] | 1.010 [1.002, 1.018] | 0.980 [0.959, 1.002] |
| random | 1.012 [1.001, 1.023] | 1.025 [0.987, 1.064] | 1.013 [0.999, 1.028] |

- **Two losses are resolved,** `random` at 1 thread (1.2%) and `records` at 2 (1.0%). Both are within the 1.5% that PERFORMANCE-POLICY section 2 rule 2 delegates, with Wikidata faster in every cell. The notes must list them.
- **`text` at 2 threads is unresolved** at 1.029. The i9 preflight covers `text`.
- `pattern`, `onebyte` and `runs` show no wall change beyond noise.
- **Peak memory on Wikidata is 4.4% to 6.3% higher,** 1 to 2 MB.
- Every output is byte-identical.

**Whole-output decoding: indirect evidence.** The review of #4130 points out that #4104's i9 run timed v0.5.38 beside master with #4027, whose `src/` is that of #4111's stock arm. The reviewer reads 0.9996 [0.9959, 1.0033] on Wikidata x4 at ten threads from 24 pairs; this record has not recomputed it. #4111 then took 0.9918 [0.9884, 0.9951] of that same source. The two were separate runs, so they are not multiplied into a figure for the release.

**Next:** the registered sweep, once #4119's and #4113's i9 runs have gone. `ready/bench-recalibrate-0537-r3` points at 1167b7d6 and `ready/bench-release-preflight` at bfca5ad9, both already run, so each signal must supersede the old commit.

incidents: none
