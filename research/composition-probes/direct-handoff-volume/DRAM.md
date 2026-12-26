# At the historical traffic level, what would 83.88 ms require?

The old decoder region moved **3.457 GB for 0.839 GB of output**
on the i9. Keeping those bytes at the target wall time would
require **41.21 GB/s**. The fastest of 24 matched microbenchmark
conditions sustained **33.80 GB/s** at its median. At that rate the
budget is 2.835 GB, short by **621 MB (18.0%)**. This comparison
is conditional on the 0.5.35 traffic and that particular rate.
It is not a bandwidth measurement of 0.5.38 or a hard hardware limit.

[Rule](DRAM-RULE.md) at `e17057671` · [Code](dram.py) ·
[All counters and times](dram.txt). The analysis uses existing i9
evidence only, leaving the [original verdict](../../../docs/journal/2026-12-23-contended-first-touch.md)
and every first-touch stop intact.

## Within the counter runs

Physical read and write counts from the integrated memory controller
converted from MiB to decimal GB. All values below use the same
repetition for bytes and time. Clocks end before dropping the result.
The worker masks and route differ on the two sets of calls.

| API request | Repetition | Read GB | Write GB | Call ms | Total GB/s |
|---|---:|---:|---:|---:|---:|
| 10 unrestricted | 0 | 1.511 | 1.940 | 135.453 | 25.48 |
| 10 unrestricted | 1 | 1.533 | 1.938 | 135.956 | 25.53 |
| 10 unrestricted | 2 | 1.512 | 1.944 | 136.139 | 25.39 |
| 8 pinned | 0 | 1.900 | 1.958 | 189.924 | 20.32 |
| 8 pinned | 1 | 1.859 | 1.943 | 189.024 | 20.11 |
| 8 pinned | 2 | 1.900 | 1.965 | 189.976 | 20.35 |

At ten the median ratio occupies 75.4% of the reference rate.
The 8-request stream uses 0.402 GB more in median total, largely in
reads. It is a different implementation and placement. Both amounts
include background activity. The drop alone, in its own three
separate runs, has a median 0.066 GB and is excluded throughout.
The seven time-only trials give 135.885 and 189.716 ms medians
respectively. There are no pairs between the time and counter phases.

The reference is the maximum median over the shared and separate,
fresh and populated, paced and unpaced arms at widths 1, 4 and 10
with counters. The maximum here is the unpaced four-worker separate
populated cell. The old 33.93 figure used separate medians of reads,
writes and time-only trials, with shared pages at four the largest.
Neither is the logical rate of the [December 7 calibration](../../../frontier/deltas/2026-12-07-i9-bandwidth-budget-result.md).
The micro shape keeps the 932 long blocks for 838,765,216 bytes,
omitting 35,568 small-block bytes. At ten with a shared destination
it moves 1.083 GB fresh and 1.677 GB populated without pacing,
or 1.085 and 1.678 paced. Those runs include synthetic copy traffic.
They cannot specify a decoder stage's share of the 3.457 GB.

## Limits on the inference

| Assumptions for request 10 | Time for the bytes (ms) | Excess over target capacity (MB) |
|---|---:|---:|
| Median bytes, highest median control rate | 102.26 | 621 |
| Smallest observed bytes, highest individual control rate | 102.02 | 614 |
| 10% less traffic | 92.03 | 276 |
| 10% higher rate | 92.96 | 338 |
| Both 10% changes | 83.67 | −8 |

The nominal discrepancy survives either sensitivity alone. Both
together remove it. Holding the reference rate fixed, background
traffic of 4.55–4.67 GB/s during the three calls could account for
the whole nominal shortfall. The system-wide counters cannot
separate that traffic from decoder traffic. Dirty lines may cross
the bracket. The API counters enclose the operation by 110–189 µs.
Using each event's own duration gives 25.45 GB/s at ten and 33.77
at the best control, with a 624 MB shortfall. For the free-only
runs the clock order reverses because the timer encloses both
controller commands.

This is a constraint on simultaneous work. Adding 102 ms to CPU
time or calling their difference idle time would double count.
A fresh controller reading on ranks-era code would distinguish
a continuing bandwidth constraint from a historical one. No
second measurement request, no credit for bytes in a movable handle
and no reason here to reopen the old page placement changes.

## Reproduction

Keep `origin/evidence` and the archived recipe commit locally. If
the latter is missing, it is reachable by object ID.

    git fetch --no-tags --no-write-fetch-head origin 4ec4a8a9d54f55b70a46588425b4cca259a730f9
    python3 -B "$P/dram.py" | diff -u "$P/dram.txt" -

All 836 records checked, including 81 controller rows. The archived
scorer aborted after data collection on missing `map_pages` for
the decoder. The published score reproduces exactly with the
single [reader correction](../../explorations/contended-first-touch/score.py#L121-L123).
The original runner calls its CLI on import. The first reader
draft stopped at argument parsing. The final reader reconstructs
the order independently. The original runner reuses a prepared
×4 file when present. Its receipt hashes ×1, and the in-situ
probe records successful return and length. There is no independent
archive digest of that ×4 file or returned vector. All ten forecast
checks held, with the aggregate priors already known.
