# When does another worker have to see the result?

13 December 2026. [Question before the trial](PLAN.md) · [Direct acquisition](cause.hpp) · [Dates and releases](plan.hpp) · [Real threads](time.cpp) · [Previous source clocks](../prefixes/README.md) · [D's baseline](https://github.com/lmmx/mibz2/blob/ad3fc0d6e/research/composition-probes/line-rendezvous/README.md)

**The least number of collective meetings can be computed from the original discovery. A different admission order saves far more meetings than a better use of the same order. The better meeting count did not establish a wall advantage.** The control with independent whole blocks is essential. These timings cover a supplied x1 copy program on a shared Xeon VM. They exclude both its construction and the final reader.

## What one date has to know

Take the [online O policy](../line_dates/stream.hpp) with aligned output. Keep its eight logical workers folded onto four by reduction modulo four. Within a block and date each physical worker's list is one event. The earlier date of any conflicting pair has priority. Require two accesses to the same 64-byte line, at least one writing, to occupy different phases when their workers differ. A phase is a group of events with no communication until a collective barrier at the end. Workers execute their own events in order, so two on the same worker may be in the same phase. Only matching destination writes, prior dependencies and ownership are constrained. The seed values are ready at time zero.

For event (t,i) keep, for each other worker j, the greatest date of an earlier conflicting event there, or zero. Taking only the latest is sufficient by the fixed local order. These entries can be made at issue. No command graph, lane synchronization or list of other consumers is needed in the construction.

1. As a source is first discovered, accumulate the maximum date per folded worker of the commands it contains. Pass these maxima to the outer frame at closure. Include the maxima in every later use of this source. They cover every real data intersection, and all of them are earlier by O's readiness test. An initial implementation omitted the close notification of tiny definitions that issue no copy. The new optional small callback balances these frames. The older [opening-ordinal calculation](../prefixes/discover.hpp) needs no such callback.
2. Keep, at each **destination endpoint line**, the earlier issued writers' dates and workers. At most eight commands touch a line since writes are disjoint and each has length at least nine. For a new command with highest destination line y, inspect line y and the source endpoint lines strictly above y. For every pair of different workers there, update the later date with a requirement on the earlier one. The issue order and date order can differ.
3. Why no reader list? Earlier destinations can meet the new write only on y. A reader issued earlier could touch the new write only on y as well. In that case the earlier reader itself writes y, so is already present. A writer whose line is wholly interior to its write already has a true overlap with any read there. Any external writer sharing a line with a source touches an endpoint. At y itself the consumer's own write pays the comparison. This accounts for all cross-worker pairs even if an earlier issue must run second.

[Direct run](trial.cpp), [census](meet.csv). Reconstruct from the wire with the strict-width traversal and quartet changes. Independent audit expands all lines of reads and writes, recording the latest earlier read and write per worker in date order. Every threshold matches. Replaying all copies verifies all bytes and block CRCs. The parser checks the stream. 431 blocks, 1,962,331 commands supplying 186,630,309 bytes. The 2,373 block dates contain 9,159 nonempty worker events with 24,332 nonzero obligations on earlier worker dates. Obtaining those summaries took 8,016,477 endpoint contacts and 1,924,415 nonzero internal worker entries in this implementation. It still builds the inverse and assigns workers.

## Exact collective bounds in two different models

**Fix the sequence of block dates**, with a single phase per date. Convert each threshold to the corresponding earlier position in that sequence. Leave the current phase open until such a position is within it. Then a barrier immediately before this event is compulsory somewhere from that earlier position to here. Placing it as late as possible is optimal by interval stabbing. The demands forcing successive barriers are disjoint. Count the terminal meeting too. If different workers may instead advance independently through the same event order, give each event the maximum of one, its own previous phase and one plus the phases of all its required events. This is both an attainable phase and a lower bound by induction. These are optima for these granules and fixed conflict orientations. They need not minimize any elapsed cost.

**Change interblock order** while preserving each block's worker lists. For block i compute its minimum number of phases hᵢ by the same recurrence in isolation. Require admissions in order and release at meetings in prefix order. Charge each block its output length from admission to release, including blocks with only seeds. Enforce both a block count and byte bound. Let j be the earliest index for which j through i fit simultaneously. Write Fᵢ for the first phase boundary acknowledging all blocks through i, with F₋₁ = 0. Then

    Fᵢ = max(Fᵢ₋₁, Fⱼ₋₁ + hᵢ).

All earlier blocks before j have to be released by admission of i. Its own execution still takes at least hᵢ phases. Conversely admit i at Fⱼ₋₁, use its isolated earliest phases offset by that date, and concatenate independent lists on each worker inside each phase. No two blocks share storage. The admission dates are nondecreasing and the live suffix fits by construction. This attains **every earliest prefix date simultaneously**, even with unequal sizes. It assumes completed inputs available, zero admission time and unlimited work per phase. Actual completion time, number of worker instructions and total memory need separate accounting.

[Calculated schedules](cases.csv) · [Driver](cases.cpp). At group eight, D's Q and F have 2,373 and 594 meetings. G, optimal common cuts on that exact list, and L, separate progress, both need 536. Each can extend across a group boundary, so neither enforces eight live blocks. E and R with the rolling eight-slot limit take 543. With a rolling 6,300,000 B limit, R takes 360. This permits up to 14 charged blocks including the tiny ones. The F list peaks at 6,299,955 B in this accounting. The limit describes logical participation, with all physical buffers already reserved.

## What actually ran

All arms reuse the same destination addresses, poisoned copies of the real seed outputs, and the same per-block operand arrays. Four pinned OpenMP threads, GCC 14.2, active waiting, CPUs 0 through 3. Time from before the start barrier until worker zero observes the last barrier. A worker-zero timestamp after each meeting gives the first certification of block one and the length-weighted prefix certification time. Block zero is seeded. Every trial restores buffers and checks every output byte outside the clock. Per-thread CPU clocks include the start barrier and active waiting. They do not isolate useful work. No consumer, scanner, order verification or output loans in the timing.

| Arm | Meetings | Sum of maximum lane bytes | Ticks to first in model | Peak active bytes |
|---|---:|---:|---:|---:|
| S, one block at a time | 2,373 | 47,613,984 | 208,915 | 900,000 |
| F, groups of eight | 594 | 47,250,819 | 1,041,691 | 6,299,955 |
| B, rolling at 6.30 MB | 360 | 47,224,417 | 1,440,850 | 6,300,000 |
| P, B with first participating block alone | 365 | 47,233,694 | 208,915 | 6,300,000 |
| U, P with one phase per original date | 369 | 47,199,580 | 208,915 | 6,300,000 |
| W, whole block per worker | 62 | 50,522,108 | 822,448 | 3,600,138 |

U ignores the threshold graph for its choice, although the common harness still constructs and audits it before timing. W takes successive groups of up to four blocks needing copies. A worker replays each complete block in date order from the same operand arrays. W changes assignments. P and U hold new admission until the first participating block finishes and then resume the rolling policy. All other multiworker arms retain the same per-block workers and list orders.

One warmup round and twelve balanced rounds, then **a separate thirty-round repeat** launched before the pause because the variation was large. Same executable and processor placement. No exclusions among measured rounds. [First raw](time.csv), [conditions](conditions.txt), [reduction](results.txt). [Repeat raw](again.csv), [conditions](again.txt), [reduction](extra.txt). Median milliseconds and paired ratios to F.

| Arm | First ms | First / F | Repeat ms | Repeat / F | Repeat wins / 30 | Repeat first block / F |
|---|---:|---:|---:|---:|---:|---:|
| S | 26.59 | 1.079 | 27.40 | 1.053 | 12 | .189 |
| F | 31.95 | 1 | 25.05 | 1 | | 1 |
| B | 28.88 | 1.086 | 25.62 | 1.000 | 15 | 1.485 |
| P | 26.90 | 1.150 | 23.96 | .987 | 18 | .191 |
| U | 45.37 | 1.180 | 24.27 | 1.000 | 15 | .207 |
| W | 28.12 | 1.024 | 22.47 | .928 | 23 | .663 |

The repeat's B/F ratio spans .558 to 2.165 even excluding the two extremes. In the earlier run B won only 2/12. The shared cgroup recorded 33 and 95 additional throttled periods over the enclosing windows including preparation. No assignment to arms is possible. Protecting the first block consistently changed that particular latency relative to F. The supposed value of the expensive threshold graph is especially weak given that P and U differ by only four meetings. **No paid speedup or i9 result.** This is a reason to retain the admission law and a strong whole-block control. It gives little reason to carry a dedicated threshold graph into a real reader on present evidence.

## Reproduction

After [fixture recovery](../diagonal/replay.sh), from the repository root with absolute paths, GCC, C++20, AVX2, PCLMUL, BMI2, Python 3 and OpenMP, use

~~~sh
bash research/synthesis/meetings/replay.sh "$scratch" "$data"
bash research/synthesis/meetings/replay.sh "$scratch" "$data" price '0 1 2 3'
~~~

The first checks the constructor, model and archived reductions. The second additionally runs both timing lengths into scratch, recompiling the same sources. Set the four allowed Linux CPU IDs in the last argument. The thin replay wrapper was assembled for handoff. The constituent programs were run separately in this session. No queue or workstation job belongs to this experiment.
