# Prospective prices after diagnostics, before decoder variants

Baseline, rules and endpoints in PLAN.md stand. Training at cdb2ccaaf. All
prices below are predictions, in elapsed ms per 209.70 MB unless noted.
A 4 KiB-page model has 51,196–51,197 pages (depending on offset), not 51,197
proven i9 faults. A moved clock sample can include scheduling, allocation,
remaps or other kernel activity. Treat the removable fraction as unknown.

| arrangement | forecast and disposition |
|---|---|
| perfect pre-reserve only | VM saves 0–6 ms remap and early heap movement, keeps about 51k faults. No size oracle in a bzip2 header. |
| initialize final storage, then write it | VM buys 100–120 ms of touch plus 25–45 ms of append. Not an improvement. |
| discover lengths and copy spans | hot micro 16.38 plan + 7.60 edit vs 10.62 fused scan/copy. No allocation remedy. |
| delete all duplicate literal writes, inspection and CRC for free | i9 at best 208.11 ms if kernel unchanged, ratio 0.9115. Impossible oracle. Even moving from 64 stores per 62 bytes to exact stores saves only ~3% of literal traffic. |
| return an owned output allocation explicitly (S) | No zeroing, no second final buffer. At 70/90/100% of RLE kernel saved on i9, later calls 203.9/196.9/193.4. Break-even for -10% later is 65.4%, for four calls including the first 87.2%. VM later 0.75–0.87 of decode. |
| S plus existing queued-rank hot settlement (F) | Removing a cold CRC (~24 VM ms), writing verified blocks once to the final Vec, still paying the copy and extra work in the walk. Predict 0–5% extra over S, i9 later 192–201, compared with 228.33. Cold calls use the release route. |
| reader into prior Vec | sequential read_to_end already appends without a second copy. Predict within 5% of S. Distinct API and partial-error contract. |
| 2–4 requested workers | reuse in the ordered block drain removes fresh pages but pays a serial copy instead of two VM copiers. Predict 0.85–1.06 later on x1, little at 2, no direct-path claims. |

No new threads at one. S and F accept one spent Vec by value, never retain a
pool, discard capacity over 1 GiB, no partial output on failure. Guard against
growth from an arbitrary high-water mark by sizing tighter near capacity.
For parallel calls preserve production on empty, high and direct routes.
Treat the 2–4 extension independently. No code changes to existing streaming
algorithms, C4 or their experiments.

## Freeze for uninstrumented release builds

* Primary S and F separately vs literal release decode, x1, 12 paired
  processes per layout D and J, affinity one CPU. Four consecutive calls
  per process with prior result consumed after verification. Cycle order
  including release sequential reader with same prior allocation. First
  call, mean of last three and four-call sum separately. Use geometric
  mean of paired time ratios, paired percentile bootstrap (10k, seed 42).
  Report call-only as i9 and include frees separately. Hash and lengths
  checked outside every timing, exact differential checks independently.
  No rejection of slow rows. Keep every verdict. No standalone fresh gain
  expected. A warm result requires PLAN gates on later calls, a batch
  result the same on the four-call sum. Reader comparison measures
  incremental value. Avoid recommending a duplicate API for speed alone
  unless >3% over reader in both layouts with upper <1.
* Separate release and patch builds, defaults, J adds the project's
  fused+jcc+jmp boundary 32. Same harness and input placement. Guard
  decode_parallel at 1,2,3,4 requests with matched affinities, 10 and 20
  oversubscribed. The single calling thread and parallel(1) are distinct.
  Also exercise text, random, contraction, expansion and long runs at
  1–4. At least 3 pairs for breadth, 5 on parallel x1 at 1–4. Flag any
  >5% point slowdown. A slow parallel or fused arm cannot be hidden by
  aggregation. No high-thread admission based on this VM.
* Stress mixed sizes both ways and under RLIMIT_AS with cores disabled
  for failure cases. No mismatched bytes/errors, new failure under tested
  limits or >10% peak RSS increase on x1. Compare rule on median process
  peaks per primary cell. Report hard cases separately. Retain the
  preliminary and rescued results separately if a repair is needed.
