# The background workers leave measurable room

**26 December boundary correction.** The lower limit on unoccupied
capacity holds with worker cleanup after return too. The upper limit
below counts worker CPU charged through the child's process reading.
For a limit strictly inside the API add any such cleanup divided by
ten. See the [corrected identity](EXIT-RULE.md).

On **0.5.38, Wikidata ×4 at ten**, the median uncovered capacity is
between **3.926 and 6.686 ms per place**, conditional on the clock
assumptions below. The lower end still exceeds 1.8 ms under the looser
accounting check. A scheduler cannot assume it will recover any particular
part of this. Even perfect packing of that CPU work leaves a large
[distance to 10 GB/s](OCCUPANCY.md).

[Rule](CALLER-RULE.md) `d08ac2aad`. [Reader](caller.py) and
[per-call table](caller.txt) reproduce with
`python3 -B "$P/caller.py" | diff -u "$P/caller.txt" -` on the
[verified release archive](LEDGER.md). The release clock order is
checked again. All 48 records passed. Every cell had the predicted
caller and lower-limit medians. All ×4 calls had a positive lower
limit. Both stressed ×4 medians exceeded 1 ms.

| File, request | Median caller ticks in ms | Median lower | Proxy | Median upper | Wider interval |
|---|---:|---:|---:|---:|---:|
| ×1, 10 | 55 | 3.235 | 4.446 | 6.978 | 1.135–8.078 |
| ×1, 20 | 50 | 3.117 | 4.425 | 6.960 | 1.017–8.060 |
| **×4, 10** | **220** | **3.926** | **4.948** | **6.686** | **1.826–7.786** |
| ×4, 20 | 225 | 4.203 | 5.114 | 7.596 | 2.103–8.696 |

## Why a sample at the end helps

In [`ab.rs` at the release harness](https://github.com/lmmx/mibz2/blob/004d9c30673c9481c5c61aa607afa5068c3df702/examples/ab.rs#L541-L675),
`sample_tasks` reads the two CPU counters from `/proc/PID/task/TID/stat`.
It sums user and system ticks per task and keeps their maximum per TID.
The harness also takes a synchronous sample after the timed work, before
joining its sampler. The label `main` is assigned to the process leader
by ID, even if the workers share its OS name. The filtered display would
lose a thread at or below 2% of the largest tick count. No caller was
lost. Only the caller value enters the new bound. The separate worker
ticks can miss almost an entire discovery wave.

Let Q be reported CPU after sampler subtraction. Write M for the last
observed cumulative caller ticks expressed in ms, T for API elapsed,
and Bkg for in-API CPU summed over everyone except the caller and
sampler. All the caller ticks, including those spent reading, hashing or
freeing, precede the process reading. The child runs no held spinner and
subtracts no decoder startup CPU. Thus, ignoring rounding,

    Bkg ≤ Q − M
    10T − (caller in API + Bkg) ≥ 9T − Bkg ≥ 9T − Q + M

The bound is valid even if other costs remain in Q. It needs no estimate
of the share of M inside T. A preempted or sleeping caller only increases
the left side. Sum-of-ticks truncation and an older final sample reduce
M and loosen the bound. We do **not** subtract a guessed half tick.

The assumptions are the Linux x86-64 100 Hz user tick interface used by
this harness, truncation of each cumulative CPU field to ticks, consistent
CPU accounting between the task stats and `getrusage`, and the elapsed
clock order. The sampler reports in microseconds. With the [previous
margins](OCCUPANCY.md), subtract 0.0585 worker-ms from the right side
before clipping at zero. The stress case also subtracts 21 worker-ms,
allowing 10 ms each of user and system overstatement and 1 ms more CPU
error. The upper limit uses the opposite error directions, separately.
The script recomputes all four inequalities in integer nanoseconds.

## Ledger update

At ten on ×4 the two limits on missing capacity, using **means** so
that terms add, give 41.19–68.14 worker-ms out of 1,266.56. This places
the call's CPU between about 1,198.42 and 1,225.38 worker-ms, including
active waiting, faults, serial orchestration and contention while scheduled.
The first 41.19 worker-ms can be attributed to lack of background CPU
occupancy alone. The lower and upper estimates of the total are inclusive,
so these are overlapping descriptions. Rounding the mean T by 0.0005 ms
can move the displayed capacity by 0.005 worker-ms.

A place can be empty while a stage's elapsed bracket is open. For
example, a preempted decoder still owns a block. The new bounds separate
busy from unoccupied capacity. They cannot measure the current elapsed
gap outside block stages, split discovery from the last block or select
a scheduling fix by themselves. That requires the matched diagnostic.
