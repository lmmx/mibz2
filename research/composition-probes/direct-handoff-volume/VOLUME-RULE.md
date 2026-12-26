# How many bytes does the planner hand to a finisher?

26 December. Diagnostic extension to [the ownership audit](LEDGER.md).
No fourth intervention, elapsed test, change to the review pin,
placement or early-length scheduling. Searches through `a60552acc`
included `local-finish-schedule`, `epoch-edge-scratch`, `consumer
locality`, `same-worker`, `foreign finish`, `buffer recycling`,
`code tape`, `program volume`, `buffer traffic`, `handoff volume`,
`worker migration`, `producer and consumer` and `carrier footprint`.
The [earlier experiments](../local-finish-schedule/README.md) and
[stops](../../../frontier/dead-ends.tsv) remain in force.
No spelling, CRC, copy kernel or strip work. Study ownership at the
completed plan boundary. Read immutable lengths and traverse the
page list in a private audit build only.

## What is counted

* Report Rust layout sizes of the queue items and headers separately
  from heap storage. A move of a handle does not deep-copy its target.
  No inference from Rust type size to machine stores.
* At every successful plan, count the actual u16 tape bytes visited,
  full space of the used pages, taken next-page edges, segment
  descriptors, slots, widths and long storage exposed in a live
  Program. Traverse the segment lists by their first, last and count
  fields, checking page bounds, uniqueness and code range. Check
  one code per link including the routes without ranks. Compare
  both to the ranks link count where available and independently to
  the older cost-map m on the ×1 and ×4 shapes. Any mismatch between
  versions is evidence to record, never a reason to pad the counts.
* For other routes count used `pre` and live runs only. Keep separate
  the memory still allocated for reuse in the buffer, including any
  inactive Program and page slack. Measure vector capacities in the
  specific one-buffer witness. Treat the exposed lengths as a stock
  available to a finisher. Some entries may be dead. This stock is
  not bytes actually read, CPU cache lines or a traffic ceiling on
  repeated accesses.
* Test the original source and S, each in both pinned layouts, all
  ten inputs, via the [same per-block oracle](S-HARNESS.md). Compare
  each block and every returned byte, CRC, candidate and stream chain
  to the independent records. Require identical logical stock per
  block across roles and layouts. Check each of the four copies
  including the seams. A capacity difference alone is diagnostic.
  No decoder may use a saved index. Keep per-block rows in scratch
  and export aggregate checks and hashes only.

## Forecasts and decision

The cost map gives 26,567,581 codes and 115,382 used pages on ×1.
Predict 212,540,648 tape bytes on ×4, 11–19% of that much again
or less in page slack (upper prediction 19%, point 11%),
100–180 MB for slots plus widths, and 300–540 MB in total live
stock, including the non-Program routes. Use decimal MB. Expect
a queue handle below 128 bytes, and total inline `Plan` plus
`Buffer` storage, counted once per assignment, below 0.2% of
stock. Expect 1.18–1.23 GB tape on the distinct prefix and a
strictly larger tape-to-output ratio there. Predict the Program
route accounts for over 99% of ×4 live stock and over 95% of
distinct stock. No ownership fractions inferred from VM scheduling.

The reviewed meter reports only changed-owner job count and output
bytes. Plan a separate rule before applying stock bounds to that
pair. Do not change the registration or verdict. No result here
alone can revive the local-finish intervention or price a wall gain.
