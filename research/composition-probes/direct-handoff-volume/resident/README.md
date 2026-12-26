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
