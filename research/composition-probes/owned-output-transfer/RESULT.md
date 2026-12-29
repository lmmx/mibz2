# Held-out confirmation and risks

The unchanged source and eligibility rule are on eca175eb9. All 288 new
processes returned the exact independent reference through the direct
attempt with four workers. No major faults. All three arms passed the
VM mechanism screen. This does **not** establish an i9 improvement.

## What disappeared

Medians of nine calls. Decimal MB. Fills count bytes actually requested
by the conditional resize at the page-tape writer. The extra handoff
charge is twice the actual short payload plus full array initialization
plus twice the enum entry size for every ticket. The latter two are
conservative accounting allowances, not DRAM counters. The unavoidable
result, core dictionary and CRC streams are not counted as savings.

|input and arm|tape fill MB|charged total MB|minor faults|peak KiB|first allocation + growth µs|
|---|---:|---:|---:|---:|---:|
|x4 stock|151.24|151.24|211804|894808|8.05|
|x4 ring|14.73|15.65|210581|890216|9.53|
|x4 joint|14.97|15.89|210687|890496|8.20|
|d1200 stock|94.11|94.11|223425|978052|11.29|
|d1200 ring|9.62|10.19|222571|974372|9.94|
|d1200 joint|8.98|9.54|222306|973480|9.04|

x4 ring published 26,608 B in short payloads. It removed 135.59 MB
after charges, but only 1,223 faults. At the **old** 1.14 µs per fault
this is ~1.4 core-ms total, or 0.14 ms at ideal ten-way balance.
Only the traffic and resulting cache behavior could plausibly make this
a substantial x4 improvement. A2 shows exactly why that prediction can
fail. Both Wikidata sets already complete in one epoch. Coverage alone
changes neither initial request there. Its low wall median on these
files is evidence against reading VM timings as physical effects.

|different growth workloads|epochs|explicit growth traffic MB|minor faults|first allocation + growth µs|
|---|---:|---:|---:|---:|
|alerts stock|2|8.73|19542|4842.93|
|alerts coverage|1|0|19415|5.87|
|trail stock|2|148.65|83464|146591.56|
|trail coverage|1|0|64103|5.55|
|trail joint|1|0|65305|5.84|

Alerts lost the eager tail fill. Trail avoided copying 74,324,000 B
(read and write). The corresponding change in the initial request was
74,772,264 to 239,456,250 B. This saves real work on a separately
generated expanding suffix, not on all files. No sum of effects.

## Counterevidence

* Alerts coverage took 23 CPU ticks vs 18 and 97.6 vs 65.6 ms wall.
  Decoy used 294.79 vs 71.68 MB virtual space for a 61.45 MB result.
  All candidates had 19 vs 16 ticks there. A non-lazy global allocator
  could actually initialize those extra bytes, or fail later under
  address-space pressure. No universal allocator claim.
* On mixed, all four first requests are 127,664 B. The old plan-based
  projection depends on which jobs are already done at the epoch join.
  Three epochs instead of two occurred in 3/9 base, 4/9 ring, 6/9
  coverage and 5/9 joint, with a 4,096,000 B extra prefix copy at the
  candidate medians for coverage and joint. This is a real cost even
  where the initial hint does not fire. Keep the guard.
* Boundary paid 333,000 B of charged queue traffic to deliver 102,500 B
  under ring. Minor faults barely moved. Small stream guards matter.
* These are measured logical operations, not a bandwidth estimate. A
  realloc can move storage internally. No physical IMC was exposed here.
  Median x4 VM wall was 950/911/873/917 ms (base/ring/coverage/joint).
  Even the no-growth control moved a lot. Separate free was 44/42/41/49 ms.
  There is no supported i9 speed claim.

Recompute with `python3 confirm.py results/held.jsonl`. The independent
arithmetic and git-apply reconstruction are in results/crosscheck.txt.
See results/held.txt for every guard, worker-plan time (summed spans,
not CPU), peak, shrink, drop and clock ticks. One tick was 10 ms.
