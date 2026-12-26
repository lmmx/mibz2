# Minimum phase lengths inside the older stage ledger

26 December 2026. [Prediction](BARRIER-RULE.md), [checked first-call
records](barrier.txt) and [original accounting](LEDGER.md). Reproduce
from the repository root with

    p=research/composition-probes/direct-handoff-volume
    python3 -B "$p/barrier.py" | diff -u "$p/barrier.txt" -

The caller's scan bracket exceeds the **mean** of the other nine in
all six records. That alone implies at least 1.16 ms per place in the
default discovery phase spent doing something other than scanning.
Some can be useful thread setup. An unobserved slower worker could set
an even later barrier. The split does not identify idle time or imply
an i9 win for the [team experiment](team/README.md).

## Two bounds

In `3c8918fa`, `harness/patch.py` puts a magic guard in `candidates`,
and a role guard inside `Pool::worker`. See
[the instrumentation](../../explorations/stage-counters-i9/harness/patch.py).
The decoder joins discovery before allowing any block service. Each call
has one outer guard on the caller and 18 worker guards, the nine others
in each scope. A nested thread guard increments depth and keeps the
caller's role. The measured caller therefore contributes to both phases.

Let M and B sum the exclusive scanning and block elapsed times respectively.
For each phase define its floor as the larger of the caller's sum and
the other nine's total divided by nine. Call the two floors L and D.
A phase must accommodate both contributions, and these phases cannot
overlap. This proof needs neither identical per-block time nor a guess
about which worker finishes last. Maxima come **before** the mean.

| Mean of three first calls, ms per place | default | JCC32 |
|---|---:|---:|
| Active scan M/10 | 2.769 | 2.832 |
| Minimum extra discovery capacity L − M/10 | 1.162 | 1.320 |
| Minimum extra service capacity D − B/10 | 0.537 | 0.068 |
| Remaining T − L − D | 7.885 | 8.754 |
| **Total outside block brackets** | **12.353** | **12.974** |

Numbers rounded separately. The mean discovery interval lies in
[3.931, 11.816] or [4.152, 12.906] ms respectively, since it must
leave room for D. The **mean** ceiling on time saved by removing work
outside both fixed-role phase floors is 7.885 or 8.754 ms. Every
foreseen range on layout means held. One JCC32 pass leaves 9.173 ms,
so a 9 ms ceiling would fail as a per-call claim. If service can be
reassigned perfectly but scanning stays unchanged, the mean ceiling
on savings after discovery is instead 8.422 or 8.822 ms. These
counterfactuals keep existing bracket durations. Removing work from
within a bracket, or speeding up memory accesses, changes the problem.

## Calibration is a measured part of X

The [driver](../../explorations/stage-counters-i9/harness/stage_counters.rs)
starts the wall clock before the outer guard. Each new
[thread state](../../explorations/stage-counters-i9/harness/stage_perf.rs)
times 64 empty reads before setting its first stage clock. Those 1,216
reads lie within the wall and outside all accumulated stage intervals.
Their counts match the 19 guards and the time fits inside both role
residuals in all six calls. They average only 0.053 or 0.055 ms
equivalent. The largest individual value is 0.0572 ms, below the 0.2
forecast. They cannot explain most of the unbracketed time.

| Alternative partition, ms per place | default | JCC32 |
|---|---:|---:|
| Active scan | 2.769 | 2.832 |
| Other inside guards | 2.762 | 2.836 |
| Calibration before guards start charging | 0.053 | 0.055 |
| Still unbracketed | 6.769 | 7.251 |
| **Same total** | **12.353** | **12.974** |

The two partitions overlap. In default the caller leaves only 0.034 ms
outside its stage stack and calibration while the other roles leave
67.652 worker-ms. The latter includes up to nine unoccupied places
during caller-only phases and the uninstrumented ends of worker
lifetimes. Counter setup, shutdown, slowest-worker skew and serial work
are still mixed. The release has different kernels and no such clocks.
Keep the whole current 0.5.38 split open.
