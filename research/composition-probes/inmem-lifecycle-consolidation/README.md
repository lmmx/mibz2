# One lifecycle for the in-memory reader's block pool

`BzReader::parallel_in_memory` and the internal `pooled::par_fused::decode_into_with_stats` share one
pool of threads that each decode whole blocks. Five research branches changed how that pool starts,
hands over blocks and wakes its threads. This investigation reconciled them into one change to
`src/pooled/par_fused.rs`, and registered two i9 runs: a diagnostic of an old 13.58 ms discrepancy
between those two entry points, and a screen of the change. **The diagnostic ran on
27 December 2026: the gap comes back, and hashing is 10 of its 13.6 ms ([results](results/gap.md)). The
screen has not run.**

**The change is parked** (Louis, 27 December 2026) and is not in the library. Its source is commit
0ba617824c503251e6487e805a7a14240048cdec, kept in the history of PR #4119 (`refs/pull/4119/head`).
No Wikidata gain was resolved locally, and the screen as registered
[could not resolve the one forecast on x4](results/gap.md#what-it-means-for-the-lifecycle-screen).
Anyone reviving it should register a more precise screen first. `decode_parallel` has its own lifecycle work (#4113) and is not touched.

## The parked change

| | before | after |
|---|---|---|
| threads | one set scans for block starts and is joined, a second set decodes | one set does both, with a barrier between |
| taking a block | one lock to recycle the last buffer, another to take the next | one lock for both |
| blocks under 64 KiB | the shared lock, to count them | no lock before the block is published |
| waking workers | `notify_all` when the window opens | at most one wakeup for each block that a delivery makes claimable; all, once none are left |
| freeing a refused buffer | under the lock | after it |

The window, the 32 MB ready-byte cap and the buffer pool's limit are unchanged. No branch of the
swarm's window or cap reductions is in it, and neither is `split-flatq`. The file still forbids
`unsafe`.

## What was taken from each branch

| branch | taken | left out, and why |
|---|---|---|
| `inmem-lent-adapter-coordination` (3c6f59cb) | the single lock for take and recycle; freeing outside the lock; small blocks counted without it | its two sets of threads; the calling thread's private spare buffer and moving cursor, left out to keep the state small |
| `par-fused-pool-lifecycle` (f9b8d0e8) | one set of threads, woken one at a time | the chain in which each woken worker wakes the next, replaced by a count; its patch hangs or leaks threads when a scan panics |
| `par-fused-single-phase-lifecycle` (1701fe6e) | one set of threads, with the scan's result published once | leaks its threads when a scan panics |
| `inmem-lent-sched-lifecycle-20261226` (6eb5ea55) | one set of threads; a scan that stops early when the pool halts | the window and cap reductions, which regressed; hangs or leaks on a panic |
| `inmem-lent-lifecycle` (9e4220bb) | the single lock for take and recycle | wakes one worker for each delivery even when several blocks open; hangs or leaks on a panic |

The panic is an input whose `AsRef` panics on its second use, with three workers. Master and this
change neither hang nor leak on it; the first branch was not tried. It is a
defect of unmerged research code, not of a release.

## Correctness

- `cargo test --release --lib -- pooled::par_fused read::in_mem`: 18 of 18, with new tests for
  cancellation at every stage, early drop, end of input, corruption, short inputs, mixed block
  sizes, bounded memory under a stalled reader, panics and falling back in mid-stream.
- `model.py` runs every interleaving of small pools (`results/model.txt`): twelve cases hold, and
  each of four deliberately broken wakeup rules is caught.
- An independent review of the wakeup and ownership rules found no blocker in the first version
  and two smaller faults: workers stayed asleep after the last block was claimed, and a refused
  scan kept its lists. Both are fixed in 0ba61782, which the same reviewer then checked, by
  breaking each property in turn and seeing a test fail.
- Machine code (`i9/parity.py`, `results/parity.txt`): in each layout 336 library functions, the
  decoding kernels among them, are identical before and after, and as many use 256-bit
  instructions. What differs is the pool, code inlined into it, and one table of CPU topology whose
  instructions differ but not their number.
- The full suite and the other heavy checks passed with the change in place, at 6db96b4c. Miri did not
  run: its path filter leaves this file out. A failed thread spawn was reasoned about but never provoked.

## Local timings: screening only

A shared four-CPU virtual machine, the first version of the change (59d27cf1), a fresh process, the
public reader and the decoder-only consumer. Ratios are the change over master, `api_s`, with 95%
intervals. The pool was forced to the i9's worker count.

| input | 4 threads | 10 threads |
|---|---|---|
| Wikidata x4 | 1.011 [0.984, 1.037] | 0.966 [0.929, 1.005] |
| Wikidata x1 | 0.943 [0.884, 1.005] | 0.975 [0.940, 1.012] |
| runs | 0.914 (resolved) | 0.890 (resolved) |
| onebyte | 0.951 (resolved) | 0.859 (resolved) |

**No Wikidata gain is resolved here.** Voluntary context switches on x4 at ten threads fell from
4,556 to 1,430. Text, records, random and pattern were unresolved. Peak memory of the final change,
at ten threads: 7.6 against 6.9 MB on `runs`, 10.3 against 9.8 MB on `onebyte`, 24.5 against 27.2 MB
on `records`, 49.8 against 52.6 MB on `text`.

## The 13.58 ms, recomputed from the archived runs

Wikidata x4 at ten threads on the i9. Both numbers are medians of different runs on different days,
from harnesses that differ in at least five ways.

| run | what it timed | median | geometric mean | spread (s.d.), runs |
|---|---|---|---|---|
| 0.5.38 History, lent reader | public reader, every byte hashed, first decode in the process, one CPU a core, idle start | 108.07 ms | 107.98 ms | 0.64 ms, 10 |
| #3789, retained ranks | internal pool, block ends only, second decode, all CPUs, spinning start | 94.49 ms | 95.73 ms | 3.94 ms, 16 |

- The gap is **13.58 ms by medians and 12.26 ms by geometric means**: the second run is skewed.
- The "9.43 ms residual" subtracts a third number, for the difference in decoder source. Depending
  on which of two runs and which average supplies it, the same subtraction gives **8.31 to 9.43 ms**.
  It crosses sessions, so it attributes nothing.
- In the History run the calling thread was busy for about 0.10 s of 0.108 s, against 0.09 s for a
  worker. That is consistent with hashing on the calling thread costing time. It is not proof.

These recomputations change no historical record and no curve.

## The cell

`i9/cell.rs` is one timed decode, built into every compared source. `api_s` runs from the call until every
byte is delivered and the workers have ended. The hashing consumer is ab's own hash, copied, on the
calling thread. The CPU inside the span, `api_cpu`, is printed but is not
part of the scored samples.

## Run 1: `bench-inmem-lent-gap-i9`, a diagnostic

Ten threads, Wikidata x4, 23 arms side by side, 46 rounds in two batches. 0.5.38's source is crossed
over all sixteen combinations of four factors:

| factor | #3789's | History's |
|---|---|---|
| API | internal pool | public lent reader |
| consumer | block ends (**decoder-only**) | ab's hash of every byte (**full hash**) |
| state | the process's second decode (warm) | its first (fresh) |
| CPUs | all | one a core |

#3789's source and master (d870a2a5, before #4111) run at both corners. #3789's source
uses its pool only when a process may run on both CPUs of a core, so its public arm on one CPU a core
is given 0.5.38's nine workers directly. That arm shows what its decoder does there, not what its
reader would have chosen, and no part of the gap rests on it. The dry run asks every public arm's own
source which pool it gets on the i9. The two historical harnesses run as they were, and
History's runs twice: after the same 100 ms spin as the other arms, and after 2 s of sleep, since its
own runs started from a settled machine. `score.py gap` splits today's gap into the source, each
factor's Shapley share, the harnesses and the idle start, and these add up exactly. Whatever part of
13.58 ms does not come back is reported as **not reproduced**, and attributed to nothing.

- Decoder-only and full-hash cells are never pooled, and neither stands for fresh whole-output
  `decode_parallel`, which this run does not measure.
- Byte identity is separate: before timing, every build writes every input through both APIs and its
  SHA-256 must match bzip2's. An untimed hash follows each timed decode, except in the two
  History arms, whose hash is inside the span as it was then.
- The API's share includes one thing that is not the reader: the internal function frees its scratch
  memory before it returns, inside the span, and the public reader after it.
- Forecast, mostly from archived CPU time and partly guessed: a gap of 13.5 ms, of which hashing
  7.0, source 4.1, harnesses 1.0, idle start 0.5, the rest under 1.
- It adopts nothing. One attempt.

## Run 2: `bench-inmem-lifecycle-i9`, the screen (parked, never queued)

The change against its base (d870a2a5), fresh public reader, eight inputs, four threads pinned one a
core and ten unrestricted. (Unrestricted, four to seven threads do not take this pool on the i9.)
Both code layouts with the decoder-only consumer, the default layout with the full hash: six arms, 48
rounds in four batches.

- **Faster** needs Wikidata x4 or x1 at ten threads, decoder-only: both layouts below 1 and the 95%
  interval below 1.
- **STOP** if neither is: the change is dropped as a speed change, with no repeat and no extension.
- **LOSS**, for Louis, if it is faster and something loses: a Wikidata cell whose interval lies above
  1 (97.5%, shared over the eight cells), another corpus the same at 95% and by more than 1.5%, or
  peak memory up by more than 5% and 4 MiB.
- **PASS** otherwise. It sends the change to the normal gates and adopts nothing.
- A cell that shows neither a loss nor a bound within 1.5% is listed as unresolved, never as level.
- Forecast: 0.996 on x4, 0.990 on x1, about 0.90 on `runs` and `onebyte`. So x4 will probably not
  resolve, and the verdict turns on x1.

## Time

Both runs report each child's whole CPU time, because the runner otherwise takes the untimed check
decode for another program and waits 2 s after every run. An earlier version of these registrations
had that fault, and the review found it. One real round of each on the local machine
waited once, before its first run, and took 34 s for the 23 arms and 28 s for the screen's 96 runs. So
the runs should take about 30 minutes each, or less on the i9, with their builds. The diagnostic would just about
fit its limits even with every wait. The screen does not:
if the waits came back it would hit its time limit and end as failed.

## Files

`i9/plans.py` writes the registrations, `i9/arms.py` builds the arms and checks identity,
`i9/child.sh` runs one arm, `i9/parity.py` compares the machine code, `i9/cell.rs` is the timed decode, `i9/score.py` holds the frozen rules, and
`i9/validate.py gap|lifecycle --dry` checks all of it without a clock.
