# Forecast for the revised candidate `477c99dea`

Written 1 January 2027, 14:22 UTC. `FORECAST.md` and its candidate `69d30545f` stand as they were; that candidate was never queued.

**What changed.** The independent review of `69d30545f` found two slowdowns on files of very small repeated-text streams. Two changes answer them:

1. The sparse route starts at 65,536 rows. Smaller blocks stay with `Segmented`.
2. Behind blocks of less than 64 KiB the calling thread wakes waiting workers when half the window is free, when the ready bytes fall below their cap or when input is to be read, not after every block. So the reader is no longer #4233's byte for byte. This limits nothing: a worker that is awake claims as before.

**Already known when this was written.** Every VM reading in `RESULTS.md` for `69d30545f`; #4233's i9 result; and eight-pair VM readings, default layout, of an uncommitted build that lacked the last two wake conditions. Against 0.5.42 those read 0.99 to 1.00 on five small-stream files at 1 thread, 0.95 to 1.07 at 2 with every interval spanning 1, and 0.35 to 0.90 at 4. No other file had been timed with either change.

## VM, 4 CPUs, against 0.5.42

- No small-stream file slower beyond noise at 1, 2 or 4 threads.
- Every file timed for `69d30545f` within noise of its earlier ratio.

## i9, against 0.5.42

The ranges of `FORECAST.md` at 10 and 2 threads, unchanged, peak RSS included. None of the nine judged files has a sparse block under 65,536 rows that matters to its time. Wikidata has 197 blocks of a few bytes, among 431, and is the file most exposed to the wake-up change.

## What would falsify it

- `pattern-gen` at 10 threads above 0.60, as before.
- Output or error different from 0.5.42's on any input: stop.
- The 3% comparison with #4233's i9 figures is kept as a check and not as a falsifier of the route, because the reader has changed. If a file without sparse blocks is more than 3% from #4233's figure at 10 threads, the readback must say so and the forecast for that file counts as missed.
