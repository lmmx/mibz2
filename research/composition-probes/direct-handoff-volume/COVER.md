# At least two fifths of the old gap was active

[Rule](COVER-RULE.md) · [Proof checks](context_bounds.py) ·
[All six first calls](context_bounds.txt) · [Clock evidence](CONTEXT.md)

On the archived 0.5.33 stage experiment, **at least 5.10 ms per
place** of the 12.35 ms default gap had active task contexts.
JCC32 gave at least 5.27 of 12.97 ms. These bounds survive moving
work between brackets due to offsets between the two clocks. They
assume the task-clock semantics described in the clock evidence.
Neither the minimum nor the remainder estimates removable work on
the shipping version.

## Fit the recorded activity into the available time

In the [driver](../../explorations/stage-counters-i9/harness/stage_counters.rs#L176-L205)
the main guard is created after starting the timer and dropped at
the end of the match arm. Only then does the driver take its elapsed
reading. The output survives the arm on repetition zero. The
[worker guards](../../explorations/stage-counters-i9/harness/patch.py)
are local to the scan or to the worker function within each scope.
The scanner joins explicitly before launching any decode workers.
Each decode job ends before its enclosing scope returns. Any later
native worker cleanup cannot include a live guard. On the caller,
nested guards reuse the existing state.

For each guard count enabled time from the **first** calibration
read to the last credited stage reading. The 64 calibration differences
and the stack meet at the same counter reading. The first and last
read are inside the call. No interval is counted twice. Sum these
enabled durations to A. Let B be recorded block elapsed time and
L = 10 × wall capacity. Even placing every recorded block instant
in an active interval, at most B of A can fit there. Thus

    gap                    = L − B
    minimum active in gap  = max(0, A − B)
    maximum inactive       = L − A

Here the minimum and maximum use only the information in those
totals. Unmeasured work can make actual inactivity smaller. A perf
task context can include page or interrupt handling, active stalls
and use of the instrument itself.

| First calls, mean worker-ms | Default | JCC32 |
|---|---:|---:|
| Ten-place capacity L | 1,568.733 | 1,571.737 |
| Recorded task time A including calibration | 1,496.253 | 1,494.648 |
| Block elapsed B | 1,445.204 | 1,441.994 |
| Gap | 123.530 | 129.743 |
| Minimum active in gap | 51.050 | 52.655 |
| Maximum inactive across the call | 72.480 | 77.088 |
| Minimum active fraction of gap | 41.33% | 40.58% |

Separating the roles also forces activity **within other overhead**
on the caller. Replace B in the overlap inequality by the caller's
capacity minus the caller's other bracket. The lower bound averages
7.264 and 7.635 worker-ms. All six exceed 5. This time is already
in the gap. It is not all serial. Some caller activity can run
alongside nine workers. The same test on the other nine or on
all ten together gives zero as a lower bound for activity in
that one bracket. It is the small unguarded part of the caller
alone that makes the stronger statement possible.

## Sensitivity and misses

The 39% forecast held on both nominal layout means. **The 8 ms
per-call limit missed**. One JCC32 pass (`td_l1a`) left an upper
bound of 8.122 ms per place. The other five bounds fell below
eight. The 8.122 figure does not establish that much actual idle
time. The means of the upper bounds were 7.248 and 7.709 ms.

The 100 ppm check lowers enabled and other time, raises block
time for the numerator and lowers it independently for the upper
denominator. It also allows the displayed wall to be 0.5 µs higher
per place. Each active fraction lower bound still exceeded 35%,
the smallest 39.17%. The layout bounds were 41.04% and 40.31%.
A deliberately much looser 1% error in both measurements leaves only
15.68% and 16.15%, as the subtraction uses two much larger amounts.

Reproduction includes 55,986 placements of activity over all block,
other and remaining partitions of up to six units, attaining the
individual extrema for each activity count. No adjustment of a
negative component or transfer across releases is needed.

    python3 -B "$P/context_bounds.py" | diff -u "$P/context_bounds.txt" -
