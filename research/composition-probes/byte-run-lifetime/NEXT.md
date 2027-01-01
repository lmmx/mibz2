# Distinct rescue R, fixed before further construction

The initial primary screen is frozen at 2af4a176c. S passes the 10% later
and batch speed conditions there, yet S/reader is 0.976 and 0.985 with
intervals crossing parity. F/S changes sign. No fresh claim follows.
A separate scratch for *small* blocks alone was already stopped on
24 December. No retry of that configuration.

There is a cost built into S. Its defensive rle::plan before calling
unrle can read an entire block twice and materialize up to 180,000 runs.
For r4 it could revisit virtually all 39 MB of input to the stage.
The micro census gives about 22 ms for this planning and over 60 ms
on text in a cold-source sample. This part is avoidable, independently
of the 170 MB of avoidable scratch initialization. Test a separate
single-caller composition only, **R**.

1. Reuse S's explicitly returned Vec. On the first call use the original
   decode. On the recycled path take the **existing scratch.rle** lane
   for ranked walks. This is an independent Vec, normally used on
   non-in-place fallback. Its contents are dead before a new block.
   Small inputs on the other routes can keep using scratch.ll. No new
   buffer field or block size policy. Expect about 1 MB logical zero
   extension on x1 if reached, and under 2% on its own.
2. Before planning a tight tail, try to reserve **capacity only** for
   the format's maximum expansion of this one block, at most 46,620,000
   bytes. If that would cost extra virtual space beyond 1 GiB of total
   capacity, or the fallible reservation fails, do S's exact plan.
   No second allocation of a complete result. Never resize or write
   these speculative bytes. Retain S's shrink guard. Unlike an unlimited
   guess from the compressed file this is local, bounded, and fallible.
   It can increase address-space pressure, cause additional remaps and
   on systems lacking mremap be a poor trade. Preserve every failure.
3. Price R as a standalone test against the unchanged release, reader
   and S. Predict R/S 0.96–1.03 on x1 and faster on r4, negligible if
   the history already has room for the worst case. Expect no meaningful
   new fresh route. R must pass the original later and batch rules against
   release and meet the >3% reader rule for a new speed API recommendation.
   Test x1 with 8 process pairs per layout, four calls. Run r4, text,
   random, r20, r255 and giant at three pairs per layout (3 calls) as
   guards. Flag >5% later regressions vs release. Repeat the sequential
   limits, no new failures allowed. Same affinity, statistics, output
   checks and memory thresholds as before. No changes to parallel routes,
   no transfer of a verdict to other endpoints, no machine request.
   If R fails, preserve the simpler result separately and reassess at
   +60. Allow 20 VM minutes for R including build and checks.
