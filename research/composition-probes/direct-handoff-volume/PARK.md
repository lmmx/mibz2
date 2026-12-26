# Reusing scanners replaces thread starts with wakeups

[Rule](PARK-RULE.md) at `4d7e7b0b2` · [T](T-CHECKS.md) ·
[Traces](retire/all.txt) · [Readback](retire/park.txt) ·
[Synthetic checks](retire/park-test.txt)

Across six traced direct calls the original started 108 background
threads. T started 54. It delivered all 54 assignments, of which
**53 involved a successful wake of a parked scanner**. We can see
49 scanner waits begin before the caller enters output reservation.
The scope and channel contracts need neither these sleeps nor a
fixed duration for them. Trace ordering on this VM cannot measure
load or latency on the i9.

| Input and request | Layout | Control join waits, positive / raced | T caller waits for reports | T scanners woken | Of those, wait began before / during / after reservation |
|---|---|---:|---:|---:|---:|
| Held 256, 10 | Default | 3 / 0 | 1 | 9 | 8 / 1 / 0 |
| Held 256, 10 | JCC32 | 2 / 0 | 1 | 9 | 8 / 1 / 0 |
| ×4, 10 | Default | 3 / 0 | 4 | 8 | 8 / 0 / 0 |
| ×4, 10 | JCC32 | 0 / 1 | 3 | 9 | 8 / 0 / 1 |
| ×4, 20 | Default | 3 / 1 | 4 | 9 | 8 / 0 / 1 |
| ×4, 20 | JCC32 | 1 / 0 | 3 | 9 | 9 / 0 / 0 |

The **ninth wake forecast missed** in default ×4 at ten. One
worker has no recorded parker wait. Sending before a scanner has
parked can leave a buffered assignment. T has no native scanner
join waits. Neither zero such waits nor a single wake indicates
how many threads were launched. The original joins all nine
scanners even when the kernel never waits for a TID.

All recorded scanner wakes came from the caller **after** the
reservation syscall returned. The workers' waits that started
before it all finished after it. A wait can begin after the
mapping even though the caller already has all the reports,
because the scanner sends before it receives. These are strace
entry and return positions. A wait entry does not establish the
instant of enrollment in a kernel queue.

## Attribution

[The checker](retire/park.py) follows `sync_channel` with positive
capacity through the pinned array implementation to a thread-local
context. On Linux the parker waits privately on the maximum
32-bit word and wakes at most one thread. This distinguishes it
from a [pool broadcast](WAKE.md), a mutex wait on 2, and the
non-private TID waits at scanner join. Every successful parker wait
has exactly one positive wake at the same address within the two
syscall intervals. A carrier of this address can be reused, so
address equality alone would be insufficient.

The caller can park on a report before the reservation or on
scope completion afterwards. Both arms had five positive
completion waits over the six calls. Three T caller waits raced
and returned `EAGAIN`, two before the mapping and one later. Each
has one zero-result wake at the same address in the same phase.
These pairs do not establish ordering inside the kernel. Calls on
addresses with no observed wait cannot be identified as parker
wakes from their wake operation alone. This test relies on the
[observed call paths](team/team.rs) and signature, with no stack
sampling.

## What the screen can absorb

The original startup credit of 690 µs for nine saved launches
leaves 390 µs above the 300 µs threshold before paying delivery.
Charging the existing 140.9 µs once leaves 249.1 µs, twice leaves
108.2 µs. At 12–13 report and worker wakes on ×4, spreading that
remaining margin evenly would allow a further **19.16–20.76 µs**
per positive wake, **8.32–9.02 µs** with doubled charges.
Counting only the eight or nine scanner deliveries gives
27.68–31.14 and 12.02–13.53 µs. An actual saving also depends
on avoided join costs, unobserved channel work and overlap with
other threads. How much of the original's second launch wave
lies on the critical path is still unknown.

Recheck in the [trace scratch directory](retire/README.md), with
[the pinned source archive](EXIT.md) in `$S`. The reader matches
all twelve original trace digests before accepting the counts.
The synthetic reader needs no archives.

    python3 -B "$P/retire/test_park.py" | diff -u "$P/retire/park-test.txt" -
    python3 -B "$P/retire/park.py" "$S" | diff -u "$P/retire/park.txt" -
