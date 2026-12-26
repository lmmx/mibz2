# Packing the same work gets at most about 7.05 GB/s

**26 December boundary correction.** Here “same work” must include
worker CPU charged through the child's process reading, including
any cleanup after return. A Rust scope ends the borrowed jobs but
can leave thread-local destructors running. The original next sections
are preserved. Their upper limit strictly within the API needs an
additional cleanup allowance. See the [corrected identity](EXIT-RULE.md).

This is a conditional ceiling for the archived 0.5.38 ×4 calls. It
tightens the [original occupancy estimate](LEDGER.md), while the time
inside block brackets on this release remains unknown. The [rule](OCCUPANCY-RULE.md)
is `91c5f47f2`. [All rows](occupancy.txt) and the [reader](occupancy.py)
are reproducible with `python3 "$P/occupancy.py" | diff -u "$P/occupancy.txt" -`
from the repository root. Units below are ms or worker-ms.

| Request and file | API median | Proxy hole | Median E−W | Median upper limit | Extra-error upper limit | Median CPU floor |
|---|---:|---:|---:|---:|---:|---:|
| 10 ×1 | 36.404 | 4.446 | 12.327 | 6.978 | 8.078 | 295.24 |
| 20 ×1 | 36.311 | 4.425 | 12.761 | 6.959 | 8.060 | 293.00 |
| **10 ×4** | **125.768** | **4.948** | **8.650** | **6.686** | **7.786** | **1,190.48** |
| 20 ×4 | 126.022 | 5.114 | 11.884 | 7.596 | 8.696 | 1,184.26 |

A hole is uncovered worker time divided by ten. Compute each limit on
one row before taking medians. The 10 ×4 limits are 6.332–7.708 ms
across all twelve calls, the 20 ×4 limits 6.788–8.610 ms. Predictions
for both medians, all rows and the four E−W medians held. The mean
at 10 ×4 has 1,266.557 worker-ms available, at least 1,198.423 spent
on the call, and at most 68.137 uncovered. The small discrepancy
from rounding the displayed values is immaterial.

## What the extra clock buys

The release archive at `004d9c30673c` has a useful outer measurement.
The benchmark's `examples/ab.rs` has the same blob in the release,
dispatch and original source. It records parent timestamps immediately
before and after spawning, waiting for and closing the child census.
The interval E includes taskset, startup and exit. The child measures
W around `decode`, with T around the decoder alone. The main thread
reads the whole file, hashes and drops the vector serially. All worker
threads must join inside T. The unpinned child has no held spinner,
no decoder subprocess and no other helper except the sampler. The
observed names agree. A census can miss short-lived workers and is
used as a check only.

`child` reports Q from process user and system CPU less the sampler's
own thread reading. That reading is cumulative from thread birth and
includes sampling inside T. `Threads::finish` requests a stop only
after W ends, then joins. Only the sampler's post-reading tail could
still be in Q. Assign its CPU the entire E−W and the child's main
thread **all** E−T, even time spent waiting on the other. Calling CPU
in the API C, this gives

    C ≥ Q − (E − T) − (E − W)
    10T − C ≤ 9T + 2E − W − Q

W and Q each have 0.05 ms rounding uncertainty. T has 0.0005 ms.
Allow an extra 0.004 ms for the microsecond time values. Add 0.1085
worker-ms to the second inequality. For the first use the low end
of T. Checked separately with integer nanoseconds. The extra-error
case adds 5 ms to E and takes a further 1 ms off Q, widening the wall
limits by 1.1 ms. Absolute Unix clock steps or larger CPU accounting
errors would need a new allowance. The other release run with pinned
1 and 8 has no parent stamps, so this bound cannot be applied there.

## Consequence for the 83.8801 ms goal

The median of per-call savings and the saving in median time need
not coincide. Perfect packing at the same CPU cost leaves a median
time of **at least 119.0484 ms**. Thus the median can fall at most
6.7196 ms, for at most 7.046 GB/s based on that median. Even the
extra-error case leaves at least 117.9484 ms or 7.112 GB/s, requiring
**at least 340.683 worker-ms** to disappear. This comparison holds
per-call work fixed, uses ten active places and makes no claim about
a future sample distribution.

CPU time includes cache stalls, kernel work, spinning and active
dispatch. Reducing those costs can save more than the occupancy
hole. A worker doing unneeded work is busy. This is why removing a
second pass over data can matter even with a small hole and why an
exclusive direct-stage ledger is still worth collecting.
