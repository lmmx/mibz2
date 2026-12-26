# Most of the measured coordination bracket was active

[Rule](CONTEXT-RULE.md) at `d33a6e545` ·
[Source and arithmetic checks](context_time.py) ·
[All 42 historical calls](context_time.txt)

On the old **0.5.33** instrumented direct route, subtracting all
block stages leaves 12.35–12.97 ms per place on layout means.
In that gap, 5.31–5.40 ms appear on the task-context clock during
scan and other overhead. Only about a quarter millisecond separates
**those two clocks** there. Far more capacity lies outside the
measured worker lifetimes. Its use remains unresolved.

## Two clocks, same observations

Only repetition zero kept the output until after the wall reading.
Take its three passes in each layout. The columns on the right split
elapsed time without identifying a specific wait. Units are summed
worker-ms. Divide by ten for fully shared wall equivalents.

| Default layout | Elapsed | Task enabled | Elapsed − enabled |
|---|---:|---:|---:|
| B, block work | 1,445.204 | 1,442.618 | 2.585 |
| M, magic scan | 27.693 | 27.688 | 0.005 |
| O, other including setup, queue and joins | 27.620 | 25.436 | 2.183 |
| Total guarded | 1,500.516 | 1,495.743 | 4.774 |
| Outside guards | 68.217 | unknown | unknown |

| JCC32 | Elapsed | Task enabled | Elapsed − enabled |
|---|---:|---:|---:|
| B | 1,441.994 | 1,440.109 | 1.885 |
| M | 28.319 | 28.314 | 0.005 |
| O | 28.364 | 25.707 | 2.657 |
| Total guarded | 1,498.677 | 1,494.130 | 4.547 |
| Outside guards | 73.059 | unknown | unknown |

All 42 direct calls agreed with the original lengths, report shape
and stack accounting. Only the six first calls have the expected
SHA-256 recorded. In both layouts scan and block work exceeded 99.8%
enabled, O exceeded 90%. Within O the background workers' combined
residual exceeded the caller's, 1.731 vs 0.452 and 1.624 vs 1.033
worker-ms respectively. The joint M+O residuals per place were
0.219 and 0.266 ms. All numerical forecasts held. No multiplexed
guard window on any pass. Core-pass cycles per enabled ns were
4.899 and 4.898 for the first calls and 4.882–4.910 over all 14.
The later repetitions include freeing the output. Their corresponding
mean guarded residuals were 5.119 and 5.089 worker-ms. Their much
larger unguarded remainders belong to that other lifetime.

## Why this differs from a wall or CPU accounting sample

The [instrument](../../explorations/stage-counters-i9/harness/stage_perf.rs)
reads a perf group opened on its own thread. It leaves it enabled
across all stage transitions. The [Linux v6.8 implementation](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c#L622-L644)
adds context time for an enabled event and accumulates running time
only when the counter is also active. The
[time source](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c#L1451-L1489)
for these non-cgroup events stops at
[context switch out](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c#L3301-L3328)
and resets its baseline
[on entry](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c#L3894-L3919).
The [group read](https://github.com/torvalds/linux/blob/v6.8/kernel/events/core.c#L5524-L5550)
returns both totals. Enabled equals running here. This says the PMU
was available, irrespective of how long a worker slept.

The enabled clock includes time spent taking measurements and running
kernel work. Interrupts, spinning, cache stalls and fault handling can
all be charged while it advances. Its source is `local_clock()`.
We assume the workstation kernel has these semantics and the
durations are comparable with Rust's elapsed clock, subject to the
sensitivities below. The stage archive gives the perf tool version
but no independent kernel pin. A [nearby run](../../../docs/journal/2026-12-23-contended-first-touch.md)
used kernel 6.8.0-57. This is a conditional task-context account.
No timing from the local machine enters it.

## A negative component is possible

Each group read comes before its elapsed mark. Let d be the amount
by which the task clock advances from the counter sample to that
mark. Activity between the two elapsed marks is enabled time plus
d(end) − d(start), ignoring clock scale differences. The offsets
cancel between adjacent intervals. On a small bracket they need
not cancel. CRC has **more** enabled than elapsed time in all six
first calls, by 1.132 and 1.096 worker-ms on layout means. Spelling
has the opposite sign, 1.129 and 1.127 worker-ms. These two costs
are interleaved. Some first-pass and fallback deltas are negative
in individual calls too. None is a negative wait.

There were 73,263 credited windows per call, exactly two per
nested entry plus 19 outer guards. Only the scan is a non-block child
of the root. Root windows number 9,581. Removing the ten scan visits
as boundaries leaves 9,571 continuous non-block intervals, surrounding
9,552 block intervals. The entire guarded sum has only 19 boundary
pairs, regardless of internal preemptions or sampling offsets.

| Elapsed minus enabled in worker-ms | Default | JCC32 |
|---|---:|---:|
| M+O with 100 ns variation | [1.23, 3.15] | [1.70, 3.63] |
| M+O with 1 µs variation | [−7.39, 11.76] | [−6.91, 12.24] |
| All guards with 1 µs variation | [4.60, 4.94] | [4.38, 4.72] |

Each interval allows another 100 ppm of the elapsed amount in the
clock comparison. `switch_ns` in the report is the average boundary
variation needed to touch zero after that allowance. The component
sign is uncertain at 1 µs. The all-guard result is more stable.
These are scenarios, with no empirical guarantee on the offsets.

No single queue waiting cost or modern speed ceiling follows from
these timings. Use [the original release bounds](EXIT.md) for the
other version. Reproduce from the repository root with

    python3 -B "$P/context_time.py" | diff -u "$P/context_time.txt" -
