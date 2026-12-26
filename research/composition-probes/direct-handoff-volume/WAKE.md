# What the queue asks the kernel to do

On the traced ×4 public direct calls **15,091 of 15,184 broadcasts
woke no sleeping thread**. The other 93 woke 395 waiters. This
locates dispatch work. It does not measure i9 contention or establish
which notifications can be skipped. Rust can be between checking a
condition and entering the kernel when a notification arrives.

[Prior and bounds](WAKE-RULE.md) at `e3a74bc82` ·
[All records](retire/wakes.txt) · [Analysis](retire/wakes.py).
A second look at the same twelve direct traces, with the original
hashes checked. No further decoder runs. Both roles, both layouts,
one process per case. The shaped calls have another scheduler.

## Work forced by the source

[`Pool::take` and `Pool::worker`](../../../src/placed/contiguous.rs#L351-L410)
do the following in a successful single epoch with no failed attempt.

| Source actions | ×4 | Held 256 |
|---|---:|---:|
| Plan and finish assignments | 3,448 | 512 |
| Worker terminal takes | 10 | 10 |
| Mutex entries for the above and for publication and return | 6,906 | 1,034 |
| Broadcasts at a finish assignment | 1,724 | 256 |
| Additional broadcasts on publication at the front | 44–1,724 | 7–256 |

Mutex entries omit condition-wait reacquisition. They need not enter
the kernel. The lower bound follows by charging each plan assignment
to the current missing front. That front must publish, and at most
40 distinct assignments can be charged to it. The small state check
explored all distinct successful transitions at up to three workers,
including cases beyond a full window. All 30 systems (14,659 states)
meet the bounds. One worker always gives two broadcasts per block.

At the [frozen replay prices](DISPATCH.md) a plan publishes at the
front if it finishes strictly after the previous finish assignment.
Ties complete as a batch before new assignments. At ×4, ten places,
391 of 1,724 publish there (22.68%, forecast 5–70%). Total 2,115.
At eight there are 411 such publications and 2,135 in total.
At one every publication qualifies. All five service shapes at ten
give 2,071–2,115. The traces below had fewer. The replay has a
different clock, no tracing, and no scheduling interruption.

## What returned from the kernel?

| Public direct | Calls | Broadcasts per call | Zero total | Positive total | Threads woken | Wait raced |
|---|---:|---:|---:|---:|---:|---:|
| ×4 | 8 | 1,875–1,910 | 15,091 | 93 | 395 | 132 |
| Held 256 | 4 | 278–294 | 1,113 | 30 | 196 | 13 |

Every call passed the 90% forecast. On ×4 the smallest fraction
was 98.99%. Up to nine threads woke on one notification. No sampling
of the i9 scheduler, waiting fraction or time per notification.
In particular, tracing can lengthen the mutex hold around a wake.

[The pinned Rust condition variable](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/sys/sync/condvar/futex.rs#L23-L52)
increments the generation before
[waking all](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/sys/sync/futex/unix.rs#L102-L107).
In each bracket from output reservation to shrink the reader requires
one qualifying private address. On that address there are only
`FUTEX_WAKE_PRIVATE` calls with the full signed count and matching
`FUTEX_WAIT_BITSET_PRIVATE`. The successful waits on generation j
must number exactly what the next increment's wake returns. This
matches **every generation** on all twelve traces. Other waits
returned `EAGAIN`, when the value was already different.

A notification can return zero and still be needed. A worker reads
the generation under the mutex, unlocks it, checks again and enters
a wait only if still unchanged. Some protected transitions are not
visible in this trace. Any future attempt to suppress notifications
must reason from the guarded queue state. It cannot rely on detecting
empty returns after the fact.

## Price sensitivity

Give every legal broadcast credit and take no charge for replacement.
At the upper count of 3,448, a 0.30 ms change requires **87 ns per
broadcast** with fully serial exposure or 870 ns if evenly shared.
Closing the 41.89 ms gap through broadcasts alone would require 12.15
or 121.48 **µs** respectively. At the lower count, 23.69 or 236.92 µs.
These amounts include any effects on others. They are break-even
prices. The trace cannot separate useful signaling from redundant
work or supply a service cost. Do not add these figures to a stall
or occupancy estimate. The [three chosen tests](PRICES.md) stand.

After completing the [trace](retire/README.md) and [block](S-HARNESS.md)
checks, run

    python3 -B "$P/retire/test_wakes.py"
    python3 -B "$P/retire/wakes.py" "$S" | diff -u "$P/retire/wakes.txt" -

[Negative controls](retire/test_wakes.py) reject missing, ambiguous,
overlapping or implausibly counted broadcasts, incorrect generations
and unexpected errors. All three tests passed.
