# The whole-block pool as `BzReader::parallel`'s own dispatch

25 December 2026. `bench-stream-pool-predict-i9` returned `ADMIT all_10,all_8,all_20`
(`frontier/deltas/2026-12-25-stream-pool-predict-readback.md`): that justifies this registration, not the change. Two costs stood open there,
15.5% on Wikidata followed by text and five decodes of 110 to 130 ms too many.

## What the change does

From 8 threads, on a shared affinity of at least eight physical cores and with no CPU quota (`stream_pool_plan`, `src/parallel.rs`),
`BzReader::parallel(r, n)` decodes on the whole-block pool, a thread a core at most. Elsewhere, and through `parallel_with`, it is the stream decoder it was.
On one CPU a core it stays the stream decoder: that placement was not admitted.

**Text never enters the pool.** The feeder reads the input as before and looks at the headers of what it has read (`src/pooled/predict.rs`).
If the first blocks do not suit the pool, no worker is started and the stream decoder takes the input from its first block. If 16 blocks in a row do not, further on, the
pool finishes what it has begun and the stream decoder takes the chain where the run starts, reading on from the same feeder. It never goes back.
The stream decoder is the one `parallel_with` builds for the same threads on the same machine.
So nothing is read, or waited for, on the caller's thread, a failing or panicking source is reported as before, and what the header says is only ever a choice of speed.

On a 4-CPU VM at 10 threads `mixed` took 0.983 [0.962, 1.005] of the stream decoder, and its parts timed alone add up to the same. That machine does not show text's loss, so only the
i9 can say the loss is gone. `pattern` took 1.06 [1.04, 1.07] there at 10 threads, and 1.07 [1.05, 1.09] and 1.09 [1.07, 1.11] on the reviewer's VM: a fixed cost of a few ms. glibc maps a large buffer anew each time until one as large has been
freed. The stream decoder's reader frees its 4 MiB early; the pool freed nothing until the end. Freeing its 1.3 MB read buffer (982e9901) spared the blocks' buffers and not the workers' 3.6 MB ones: 1.02 [1.00, 1.03] here, but
1.06 [1.03, 1.08] and 1.07 [1.05, 1.10] for the reviewer. The hand-over now frees an untouched 4 MiB first. Mappings of 1 MB and over are then the stream decoder's 22 (31 before), and `pattern` takes 1.006 [0.991, 1.019] here.
Whether the i9 had the cost was not measured.

A single short text file has a small fixed cost on those VMs: 1.021 [1.009, 1.032] here at 10 threads over 350 rounds, 1.035 [1.023, 1.048] on the reviewer's, 1.5 to 2.5 ms, and level with eight copies joined. Growing the
window is not the cause (reserving it once changed nothing); the one copy into it is not ruled out. The contract times such a file at 12, 16 and 20 unrestricted threads.

**Known limit.** Text in runs shorter than 16 blocks stays in the pool and can still lose there. Blocks that hardly compress never hand over either: the feeder
stops at 8 MiB held, fewer than 16 of them. Random data is faster in the pool on the i9, so that costs nothing seen.

## Registration (`bench-stream-dispatch-i9`, about 110 minutes)

1. **The contract.** `bench/release_preflight.py run`, unchanged, this commit against its merge base (`base.txt`): Wikidata x1 and text at
   1, 2, 4, 8, 10, 12, 16 and 20 threads, five more corpora at 1, 8 and 10, 12 rounds. Its own judge applies PERFORMANCE-POLICY section 2. **It pins up to 10 threads to one CPU a core**, where
   this change does nothing, so its Wikidata gain can only show at 12, 16 and 20. Its 1-thread cell is `BzReader::new`, which is not touched.
2. **What the contract does not have** (`i9.py`): one decode a process under `perf stat`, arms alternated, 12 rounds and a dropped warm-up, 2 s settle, every output compared first.
   Baseline `serial`: the stream decoder as the base plans it, in the same binary.
   - Unrestricted at 8, 10, 12, 16 and 20 threads, arm `api` (`BzReader::parallel`): Wikidata x1, x4 and distinct-1200; text x8 and `mixed` (Wikidata x1, then text x8);
     `pattern` and random at 8, 10 and 20; zeros at 10. At 10 a second build, with branches kept off 32-byte boundaries.
   - Pinned to one CPU a core at 8 and 10, arm `pool` (the pool, which `api` does not choose there): the same three, and text, `pattern`, random and `mixed`. This is the contract's placement.

**Rule at a count**, as before with x1 and `mixed` now judged: Wikidata x1, x4 and distinct each have an upper bound of at most 0.95; no guard's ratio is above 1.05; text is not slower
beyond noise, or the best primary's conservative gain is at least three times its loss.

**Outcome.** `ACCEPT from=8` if every unrestricted count passes; `from=10` if only 8 fails, and the pool then starts at 10, which is a new head and needs its own exact-head review; otherwise `REJECT`. The change is accepted only if the contract's judge passes too.
`pinned=` names the pinned counts that pass. It justifies a later change that takes the pool there, which the contract must then judge; it does not alter this one. The readback states beside any headline that release scaling is unchanged at 1 to 10 threads. No decode is dropped from any ratio, slow ones included.

**The slow decodes.** Any decode 20 ms and 15% over its cell's median is listed with its counts against that median: `clock` (the same cycles at a clock at least a tenth lower), `work` (more
instructions), `stalls` (more cycles, the same instructions) or `waiting`. In the earlier runs the excess was about the same 110 to 130 ms whatever the file, with every thread busy, which a spell of
low clock would give and repeated work would not. That is a guess until counted. `work` would put the fault in the pool. `stalls` would not by itself, as two threads placed on one core, or another
process, also give more cycles for the same instructions. Over the three runs the stream decoder had none in 1,236 decodes (180 of them chosen by the header) and the pool 5 in 1,332, which chance alone gives about one time in 27.

**Reported, not judged:** CPU and peak RSS. No gain here may be added to another candidate's: a composition is measured.

**Predictions.** x1: 0.90 at 8 (0.87 to 0.93), 0.86 at 10 (0.81 to 0.92), 0.87 at 20 (0.83 to 0.91), and 0.83 to 0.93 at 12 and 16, which have not been measured. x4: 0.80, 0.80 and 0.74. Distinct: 0.77, 0.77 and 0.75.
Text (`text-x8`) and `mixed`: 1.00 and 0.95 at 10 (`mixed` 0.92 to 1.01); `pattern` 1.00 to 1.03. Pinned at 10: x4 0.80 to 0.87. The contract: 1.00 up to 10 threads, 0.87 (0.83 to 0.93) at 12, 16 and 20.
