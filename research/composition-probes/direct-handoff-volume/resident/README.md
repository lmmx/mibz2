# What fits in the released address ranges?

[Decision rule](../RESIDENT-RULE.md) at `3b0f7c218`.
Use Linux with procfs showing the process's **own** maps, 4 KiB
base pages, and the same scratch root as [the worker experiment](../team/README.md).
The reader rechecks all compressed and independent reference hashes.
It derives the source budget from the previously verified plans **after**
execution. The staged decoder uses the normal candidate search.

    d="$P/resident"
    python3 -B "$d/test_ranges.py"
    python3 -B "$d/harness.py" "$S" stage
    python3 -B "$d/harness.py" "$S" build
    python3 -B "$d/harness.py" "$S" run
    python3 -B "$d/account.py" "$S"

The [staging script](harness.py) checks the original tree and, for T,
the patched source hashes before adding the observations. One process
per case, isolated working directories, `create_new` for each sample.
[The observer](observe.rs) never dereferences a destination pointer.
It copies `/proc/self/smaps` through a fixed stack buffer. The numeric
output address and maps stay in the private scratch root. The only
fields taken from `/proc/self/stat` are `minflt` and `majflt` of the
thread group, excluding child processes. No elapsed or CPU clocks.
The [reader](account.py) checks the order of the fault counters and
complete map fields, and requires a single unchanged output address,
one successful epoch and the specified public output at return.

## Reading the report

`faults` starts at the beginning of `entry` and ends at the beginning
of `returned`. The nominal page count is the output size rounded up,
ignoring address alignment. `entry` in this row counts minor faults
from the start of the initial calibration to the start of `entry`.
The next three counts split `minor` at `reserved` and `work`. The
`observed` diagnostic sums increments **inside** all nine snapshots,
including calibration and post-return samples. Do not subtract it.
The snapshots themselves, unrelated activity and delayed thread
cleanup can affect the observations.

`disappear` gives address bytes mapped at the first sample and absent
at the second. The next pairs of bounds give RSS and private dirty
bytes that could occupy this space at the first sample. The last
column is the signed RSS change across all mappings, after minus
before. `work → carry` brackets the state drop, `carry → shrunk`
the truncation and shrink, `shrunk → returned` the last interval
including destruction of decoder scratch, and `verified → freed`
the caller's later drop after verification. A temporarily unmapped
and reoccupied address does not contribute to disappeared space.

`destination` reports the same extrema over the output, except at
`reserved` where the whole speculative length is selected. Lower
bounds use only pages entirely inside the selected region. Upper
bounds count pages touched even partially by that region. Where
Linux groups the destination with adjacent storage, the map total
alone may leave some page identities unresolved. A threshold inside
a nontrivial interval is marked `unknown` if both outcomes are possible.

[The arithmetic check](test_ranges.py) groups all 124,416 five-page
placements by what the observer can know. It checks both extrema of
resident and dirty counts against enumeration for 109,824 direct and
complement intervals. Four additional tests cover holes, unmapped
destinations, partial pages and equal thresholds. These tests passed
before interpreting the new workload data.

## A separate page check

The [follow-up rule](../PRESENCE-RULE.md) at `fc2995c4c` leaves
the original smaps intervals as measured. Use a little-endian Linux
host where an unprivileged process can read its own pagemap. In the
separately staged build [pages.rs](pages.rs) reads it at offsets
corresponding to the six live extents immediately after each map
sample. The observer uses only bits 63 and 62. Status 2 is present,
1 swapped, 0 neither. There is no access to the contents of the
allocation through its address. This changes the observation cost,
so keep these calls separate.

    python3 -B "$d/test_presence.py"
    python3 -B "$d/harness.py" "$S" stage --presence
    python3 -B "$d/harness.py" "$S" build --presence
    python3 -B "$d/harness.py" "$S" run --presence
    python3 -B "$d/presence.py" "$S"

In [the reader](presence.py) a flag and an uncovered address cannot
both occupy the same page. For each virtual mapping separately, take
the observed present and swapped counts away from those in smaps.
The residual counts must be nonnegative and together fit in the
pages outside the sample. A discrepancy invalidates interpretation,
for example if a shared zero page shows as present but absent from
RSS and no other pages can account for the difference. None of these
samples is atomic. An overlap of the output's last page with the
speculative tail is counted entirely as output.

The [edge tests](test_presence.py) include 21,465 reference partitions
with exact and inexact page endpoints, no tail, holes, overlapping
maps, invalid or missing statuses and contradictory residency counts.
The shrink check distinguishes losses in the surplus from those
elsewhere. No addresses or masks are copied into the repository.

## Combining counts and private dirty status

Run the separate [reader](dirty.py) on the completed presence files,
keeping the staged source trees in place.

    python3 -B "$d/dirty.py" "$S" | diff -u "$d/dirty.txt" -

The reader verifies [the rule](../DIRTY-RULE.md) with 19,530
synthetic clean, dirty, missing and witness placements, 140 sharp
extrema, 2,556 partial-page examples and 546 independently sliced
truth files. The real data recheck the completed epoch in each staged
source, the returned byte count, immutable truth digests, payload
alignment, nonzero witnesses and per-map anonymous dirty and resident
counts. [Results](../PRESENCE.md) are specific to those observed
processes.
