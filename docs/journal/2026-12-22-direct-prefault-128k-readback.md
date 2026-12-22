# First-call output pages: 128 KiB requests on the i9 (22 December 2026)

Claim `whole-output-provisioning`; investigation `decoder-composition--direct-prefault-128k-i9`, #3884.
Question: does requesting `decode_parallel`'s output pages in batches make a **first call** faster?
Buffer reuse on repeat calls is a different question with its own recipe (#3892) and is not judged here.

## The run

- `bench-direct-prefault-128k-i9`, once, on the i9-10900K, 20:28 to 20:45 UTC. Pin
  `0dab3963ded0d13b81f68b6768cb3692a93da33b`, decoder source v0.5.35, review 6459620244.
- Bundle `direct-prefault-128k-i9/run-20261222T203020Z.tar.gz` on `evidence`, sha256
  `75e71046b2d8156861a5c243027b6015397df5103977ad8324b56120d40faaf7`, as its receipt says.
- The registered scorer, rerun at the pin on the raw rows, prints the archived verdict exactly.
- The result it had to follow, `bench-direct-prefault-r2-i9` (SLOWER), was already on master
  (2026-12-22-fresh-output-matched.md, section 10). The predictions were frozen before either result.

## Result: SLOWER by the frozen rule

`VERDICT_128K: SLOWER`, `VERDICT_BLOCK: SLOWER`, `HEAD_TO_HEAD: 128K-BEATS-BLOCK`. Call time, 10 threads,
12 paired rounds:

| default build | plain, ms | 128 KiB / plain | block / plain | 128 KiB / block |
|---|--:|---|---|---|
| Wikidata x4 | 139.5 | 0.9911 [0.9701, 1.0126] | 1.0249 [1.0016, 1.0487] | 0.9671 [0.9544, 0.9799] |
| 1,200 distinct blocks | 233.0 | **1.0103 [1.0012, 1.0194]** | 1.0312 [1.0201, 1.0425] | 0.9797 [0.9690, 0.9905] |
| text-x8 | 66.6 | 0.9793 [0.9502, 1.0093] | 0.9929 [0.9629, 1.0239] | 0.9863 [0.9626, 1.0106] |

- **Size of the loss:** the 128 KiB class rests on distinct blocks, by a narrow margin. Its size is about
  1% there and unresolved on x4. The aligned build, which never decides, is flat on both: 1.0060
  [0.9834, 1.0292] and 1.0007 [0.9867, 1.0149]. "No gain" is the firm reading; "1% slower" is not.
- **Process wall** agrees: 0.9919 [0.9733, 1.0110] and 1.0094 [1.0023, 1.0165]. Peak RSS is within 0.3%.
- **Block-sized requests** lose again, so the first run's result replicates.
- **Other load:** one x4 round had 0.82 of a CPU in use elsewhere, during a plain row. Without rounds
  above 0.3 the 128 KiB ratios are 0.9993 [0.9858, 1.0130] and 1.0100 [1.0000, 1.0201]. This look was
  not registered and changes no verdict.

## Against the predictions

| predicted | measured | |
|---|---|---|
| 128 KiB / plain 0.94 (0.90-0.98) on both | 0.991, 1.010 | wrong |
| block / plain 0.97 (0.94-1.00) on both | 1.025, 1.031 | wrong |
| 128 KiB / block 0.97 (0.93-1.00) | 0.967, 0.980 | right |
| kernel cycles, 128 KiB / plain 0.65-0.88 | 0.974, 0.925 | wrong |
| L2 store misses, 128 KiB / block 0.60-0.88 | 0.868, 1.017 (aligned 1.045, 0.972) | not confirmed |
| offcore store requests, 128 KiB / block 0.65-0.92 | 1.31, 1.32 | wrong, opposite sign |

The registered matrix reads "both at or above 1.00, kernel cycles down little" as: page-fault entry on
this machine is too cheap to repay the requests. x4's point estimate is just below 1, so the match is not
exact, but the counters agree with that row. System CPU fell by a median 33 and 46 ms a call and user
CPU rose by 11 and 33 ms. The 256 KiB L2 explanation for the smaller request is not supported.

## What follows

- **Closed:** batched page requests on fresh output, at block size and at 128 KiB, on this route. The VM
  gain (0.93-0.94) did not transfer. No production candidate.
- **What is left of the cost:** requests avoid only the fault entries. The kernel still allocates and
  zeroes every page: 231 to 254 ms of system CPU remained of 265 to 298. Only not taking new pages
  removes that, which is what the buffer-reuse recipe measures.
- **Not ruled out:** huge pages for the output, other kernels, and machines with dearer faults.
