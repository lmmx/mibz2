# `decode_parallel` on one to seven threads: the whole-block pool into its own fresh output

Registration, rule and predictions for `bench-decode-parallel-low-thread-i9`, written on 24 December
2026 before any workstation timing of the candidate. Investigation
`decoder-composition--decode-parallel-low-thread-pool`. Owner direction of the same day: pursue the
low-thread improvement separately from the parked output-buffer API (#3899), which nothing here uses.

## Question

From 0.5.36's candidate on, `BzReader::parallel_in_memory` decodes on the whole-block pool at pinned 1
to 5 threads and unpinned 2 and 3 (#3910). `decode_parallel` still runs the stream decoder there. A
caller who wants the whole output in one `Vec` is therefore better served by the reader and
`read_to_end`. Does `decode_parallel` gain as much from the same pool, and at which placements?

## Candidate

At the placements under test, `decode_parallel` runs the pool and appends each verified block, in
order, to one fresh `Vec` on the calling thread (`pooled::par_fused::decode_whole`). No `unsafe` is
added or changed.

- **Contract:** a fresh contiguous `Vec`, the same bytes, the same `Error` (kind, block and bit), no
  partial output. Whatever the pool does not accept goes to the stream decoder from the first byte not
  delivered, so that decoder words every error. The pool's buffers are freed first.
- **Memory:** the first reservation is the shipped one, `4 x input` or 1 MiB, then doubling, and the
  rest is given back at the end.
- **Threads:** pinned one CPU a core, as many cores as threads. On a shared affinity, one more than
  the threads asked, as the shipped route (workers and a scanner) and the reader's pool both have.
- **Left alone:** the direct route (8 or more), unpinned 1, pinned 6 and above, quotas, machines of
  fewer than 8 cores unless pinned, forced plans, CPUs without the kernels.

## Design

- **Arms:** `shipped` (`decode_parallel` at the base commit in `run.sh`), `pool` (`decode_parallel`
  here) and `reader` (the base's `parallel_in_memory`, `read_to_end` into a new `Vec`). The reader
  informs; it decides nothing.
- **Placements under test:** pinned 1 to 5 (`p1`-`p5`); unpinned 2 to 7 (`u2`-`u7`).
- **Guards for the routes left alone:** pinned 6 and 10, unpinned 1, 8 and 10.
- **Inputs:** Wikidata; 331 distinct Wikidata blocks (250 MB out); Wikidata x4 from 4 threads; text;
  runs, pattern, one byte, random, records; 32 files of four blocks each.
- **Damaged inputs:** 546 damaged copies of three small files at every placement in both builds, whose
  results are compared by digest; and Wikidata with one bit near its end flipped, timed at every
  placement under test.
- **Order:** one process at a time, 12 rounds, a cell's arms back to back in rotation and reversed in
  alternate rounds. A process decodes its input three times on Wikidata, six on the small inputs, and
  twice on the 32 files and the damaged one. Wikidata, text and every guard run again in builds of both
  commits with branches aligned to 32 bytes.
- **Recorded in every row:** the affinity (cores and CPUs) and CPU quota found, and the route each call
  took: `stream` if a stream decoder was built during the call, else `direct` where the dispatch admits
  that route, else `pool`.
- **Reported:** time of the call and of freeing its output, the first call alone, process wall and
  CPU, peak RSS.

## Rule (`score.py`, tested by `test_score.py`)

Ratios are `pool / shipped`, geometric means over rounds with 95% t intervals, on the mean over a
process's calls of call plus free. **A placement passes** when all of these hold:

1. Every Wikidata cell, in both builds: the interval is below 1 and the ratio at most 0.97. The first
   call is not slower beyond its interval.
2. Text, in both builds: not both slower beyond its interval and above 1.015. Other inputs: the same
   with 1.05.
3. Peak RSS on every input, the damaged one included: not both above 1.10 and more than 16 MiB higher.
4. The late error takes at most 2.0 times as long, by the point estimate. The cost to expect is
   1 + `pool / shipped`: the pool's decode, then the stream decoder's. So 2.0 is a cost accepted here,
   not evidence that it is small, and the rule can catch only overhead beyond those two decodes.

**The run:** `VOID` if a row has wrong bytes, a wrong error, a missing arm, a chosen dispatch, a CPU
quota, an affinity that is not its placement's, or the wrong route: the candidate must take the pool
at every placement under test and at no guard, and the base nowhere. `HOLD` if any damaged input gives
a different result at any placement, if nothing is admitted, or if a route left alone is `SLOWER`
(above 1.01 beyond its interval in both builds) or `UNCLEAR` (a Wikidata interval reaching above 1.02
in both builds). A loss in one build alone is the code's placement, and is reported. Otherwise
`ADMIT(placements)`, with the two constants.

**What follows, fixed now.** The constants are upper ends of ranges, so only the unbroken run of
passing placements from pinned 1, and the one from unpinned 2, are admitted: unpinned 4 failing ends
that range at 3 whatever 5 to 7 do. They are lowered to that before any production proposal. If a
guard alone holds the run, the placements' results stand as recorded, nothing is proposed, and the
loss on that route has to be explained and measured again under its own registration. `ADMIT` opens the ordinary production acceptance (policy
gates, review at the final head, heavy CI); it merges nothing. The run says nothing about the 10 GB/s
target, nor about macOS or Windows.

## Seen before registration

A 4-vCPU VM, six rounds, exploratory, over shipped `decode_parallel`: Wikidata 0.60, 0.52, 0.52 and
0.80 pinned at 1 to 4; x4 at 4, 0.83 [0.80, 0.86]; text 0.96, 0.87, 0.91, 0.87. The direct route forced
at the same widths tied with the pool, and it adds an output bound, so it was not chosen.
The i9 on 0.5.35's kernels, the reader's pool over the *stream reader* (#3958): Wikidata 0.590, 0.548,
0.519 and 0.851 pinned; 0.411, 0.458, 0.900 and 0.855 unpinned at 2, 3, 4 and 6 (x4 0.940 and 0.903).
A smoke pass on four vCPUs, single samples: late errors at 1.2 to 1.7 times, and 14 to 23 MiB more
memory than the shipped route on the damaged file. The pool's buffers have been freed before the
fallback since then. The limit in rule 4 was first drafted as 1.8 and set to 2.0 after that pass, before registration: a
pool that gains 10% makes a late error cost 1.9 by arithmetic alone.

Under `RLIMIT_AS`, Wikidata at 1, 2 and 4 threads: at none of seven limits from 200 to 1200 MiB does
the shipped route finish where the pool aborts. The pool finishes at 500 MiB where the shipped route
needs 800 (one thread). Both abort on a failed allocation, as `Vec` does.

## Predictions

The shipped whole-output route is not the stream reader: from 2 to 4 copier threads settle its output,
where the pool copies on the caller alone. So the unpinned gains at 4 and above should be smaller than
the reader's.

| placement | Wikidata | Wikidata x4 | text |
|---|---|---|---|
| p1 | 0.60 (0.54-0.66) | | 0.95 (0.90-1.00) |
| p2 | 0.54 (0.48-0.61) | | 0.89 (0.83-0.96) |
| p3 | 0.52 (0.46-0.60) | | 0.88 (0.82-0.96) |
| p4 | 0.85 (0.78-0.93) | 0.88 (0.81-0.96) | 0.87 (0.80-0.95) |
| p5 | 0.87 (0.78-0.97) | 0.90 (0.81-1.00) | 0.86 (0.78-0.96) |
| u2 | 0.45 (0.38-0.54) | | 0.90 (0.84-0.98) |
| u3 | 0.48 (0.42-0.58) | | 0.89 (0.82-0.97) |
| u4, u5 | 0.93 (0.85-1.02) | 0.97 (0.89-1.07) | 0.84 (0.77-0.94) |
| u6, u7 | 0.91 (0.82-1.02) | 0.96 (0.87-1.07) | 0.80 (0.72-0.92) |

- `p1`-`p4`, `u2` and `u3` pass. `p5` probably does. `u4` to `u7` are open, x4 the likeliest to fail.
- `pool / reader` is 0.96 to 1.04 where the reader has the pool (`p1`-`p5`, `u2`, `u3`).
- Peak RSS is at or below the shipped route's on Wikidata. CPU on text rises, by up to 1.6 times at
  `u3`; the rule reports it and does not judge it.
- Late errors take 1.4 to 1.65 times as long at `p1`-`p3`, `u2` and `u3`, and 1.75 to 1.98 above.
- Routes left alone: unchanged, 0.99 to 1.01.

## Changed after independent review, before any workstation timing

Review 6492656887 found no defect in the source and four gaps here, all closed above: rows did not show
that the pool ran, `ADMIT` could name a range that no constant expresses, a guard could hold the run
on code placement alone, and the memory and late-error rules left out cells. The first draft's damaged
inputs at `p5` had not reached the pool on the 4-core VM; the dispatch is now supplied there, and
checked.

Review 6492845085 passed the design. After it, still before any workstation timing: current master was
merged and made the base of both builds (#3628 had changed the direct route, which the guards measure;
the candidate's own source did not change), the scorer's tests came to cover the printed verdict, and
the recipe's queue row was added, which its validation at the pin needs. Arms, cells, rounds, limits
and predictions are the same.

About 55 minutes, `expect=70m`. One attempt; a void run is repeated only for a named and fixed cause.
