# The whole-block pool on both placements, and text left to today's reader

25 December 2026. `bench-stream-dispatch-i9` returned `REJECT` (`frontier/deltas/2026-12-25-stream-dispatch-readback.md`). Wikidata x1 took 0.735 to 0.793 on shared cores at 8 to 20 threads, but text x8
took 1.102 at 8 and 1.097 at 16, over the limit of 1.05. Pinned to one CPU a core, where that change did nothing, the pool passed by name at 8 and 10. Louis chose one more test of a repaired build the same day. That verdict stands; this is a different build.

## What is new

1. **Text goes back whole.** The feeder reads the first chunk (1 MiB) and looks at the first header. If the blocks do not suit the pool, it gives the source back with the bytes it read, and ends. `BzReader::parallel` then
   decodes through the same constructor, threads and read loop as `parallel_with` (`Par::new`). In the rejected build the stream decoder read on from the pool's feeder instead. The choice is still never made on the caller's thread, and a source that fails or
   panics is reported as before. What is left over today's reader is one short thread and one copy of up to 1 MiB.
2. **One CPU a core.** From 8 threads on 8 cores or more, where the affinity is one CPU for each thread on cores of their own (`pinned_one_a_core`), the pool is now `BzReader::parallel`'s reader too. This is the placement of release scaling up to 10 threads.

Text that starts part way (`mixed`) is handed over as before: that passed at every count.

**The base has moved.** Master now has #4025, which made the stream decoder's scanner faster (Wikidata x4 0.945 at 10 threads). So ratios here are not comparable with the last run's, and the pool's gain should be smaller. This run measures the pool over that scanner; the two gains are not added.

**Why text lost is not proven.** Its decodes ran the same instructions in up to 1.5 times the cycles, never when pinned, which two threads on one core would give. This run counts, for each decode, how much of its threads' time their cores' other threads were halted (`alone`).
It is reported, never judged.

## Registration (`bench-stream-placement-i9`, about 110 minutes)

1. **The contract.** `bench/release_preflight.py run`, unchanged, this commit against its merge base (`base.txt`), 12 rounds, its own judge. The change now acts at 8 and 10 (pinned) as well as at 12, 16 and 20.
2. **The other cells** (`i9.py`): as in the last run, one decode a process under `perf stat`, arms alternated, a dropped warm-up, 2 s settle, every output compared first. Baseline `serial`: the stream decoder as planned, in the same binary. The arm is `api`, `BzReader::parallel`, everywhere.
   - Shared cores at 8, 10, 12, 16 and 20: Wikidata x1, x4 and distinct-1200; text x8 and `mixed`; `pattern` and random at 8, 10 and 20; zeros at 10. At 10 a second build, with branches kept off 32-byte boundaries.
   - Pinned at 8 and 10: the same three, and text, `pattern`, random and `mixed`.
   - 12 rounds, but **48 for text on shared cores**. In the last run today's reader alone moved by a tenth from decode to decode there, enough for 12 rounds to fail an unchanged route now and then. The limits are the same.

**Rule at a count**, unchanged: each of the three primaries has an upper bound of at most 0.95; no guard's ratio is above 1.05; text is not slower beyond noise, or the best primary's conservative gain is at least three times its loss.

**Outcome.** `ACCEPT` if every count of both placements passes. `PARTIAL all` or `PARTIAL pinned` if every count of only that placement does: the change is then cut to it, which is a new head with its own review and contract run. Otherwise `REJECT`. #3923 merges only on `ACCEPT` with the contract's judge passing.
No decode is dropped from any ratio. There is no second attempt at this build: if text fails on shared cores again, that placement is given up.

**Reported, not judged:** CPU, peak RSS, `alone`, and any decode 20 ms and 15% over its cell's median with its counts.

**Not covered.** Masks other than these two keep the stream decoder. Pinned 9, and machines of 8 cores or more other than the i9, take the pool without having been measured.

**Predictions.** Shared cores: x1 0.80 at 8, 0.82 at 10 and 12, 0.77 at 16, 0.78 at 20 (each give or take 0.06); x4 0.78 to 0.83; distinct 0.77 to 0.81. Text 1.00 at every count (0.97 to 1.03). `mixed` 0.88 to 0.99.
Pinned: x1 0.89 at 8 (0.84 to 0.94) and 0.79 at 10 (0.74 to 0.85); x4 0.87 and 0.75; text 1.00. The contract, whose times take in the whole process: x1 0.93 at 8 (0.88 to 0.98), 0.88 at 10 (0.83 to 0.94), 0.92 at 12, 16 and 20 (0.87 to 0.97), and 1.00 below 8.
If sharing is the cause of text's slow decodes, those above 1.9 thousand million cycles have a smaller `alone` than the rest, in both arms.
