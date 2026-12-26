# A second large write in planning

[Rule](RECYCLE-RULE.md) · [Observed orders](volume/replay.txt) ·
[Reproduction](volume/README.md#following-a-carrier)

On ×4 the four ten-request traces initialize **142–152 MB** of
tape storage while planning. **87–88% of those bytes already fit**
in their allocations. Keeping each carrier's largest initialized
Program length could remove 123–133 MB of this particular work
on those fixed orders. This is a candidate for [pricing](TAPE-PRICE-RULE.md).
There is no new implementation or hardware estimate here.

A trace is one complete call on the local fixture. There are two
layouts, two variants and one order per case. Neither the distribution
of orders nor a difference between variants estimates a production
effect. All byte counts here are decimal MB unless specified.

| ×4 request ten | Carriers | Fills | Initialized | Fits current capacity | After ≤4 KiB job | First Program | Sum of maxima | Difference |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Default control | 44 | 678 | 152.22 | 134.65 | 130.20 | 11.48 | 19.45 | 132.77 |
| Default S | 42 | 667 | 141.62 | 124.26 | 120.17 | 11.34 | 18.95 | 122.67 |
| JCC32 control | 44 | 666 | 147.42 | 129.55 | 125.91 | 11.76 | 19.72 | 127.70 |
| JCC32 S | 44 | 655 | 143.52 | 125.01 | 123.38 | 11.84 | 19.70 | 123.82 |

The columns overlap. “First Program” counts the actual bytes added on
the first Program in each carrier's life. “Sum of maxima” charges the
largest required tape reservation per carrier. That is the exact total
growth if Program lengths never fall and start at zero. Its difference
from actual fill accounts for all initial work in that alternative.
The earlier [single-buffer recurrence](REGROW.md) matched every one-worker
transition, including 832 extensions and 203.396 MB across ×4. At eight
workers the measured byte counts span 140.74–155.55 MB. Twenty requested
still uses ten on this fixture.

The caller can have more than the 40-plan window in circulation.
A picked-up finish advances the front and takes the carrier with it.
That carrier returns only when the finish completes. On ×4 the four
request-ten calls use 42–44 carriers, with total final `pre` capacity
38.18–39.97 MB, distinct from the sum of maximum requested lengths.
Total maximum live non-Program lengths per carrier add up to just
10,262–11,346 bytes there. A high-water calculation does not establish
how much an actual allocator would retain.

## Where it transfers

With held 256, request ten, **first use accounts for 16.24–18.88 MB**.
Total fill is 27.67–29.73 MB versus 21.52 MB at one worker. High-water
separation could remove only 6.37–8.98 MB on the observed orders.
Other jobs' maximum lengths sum to 9.00–11.70 MB. On the long prefix
the corresponding first-use charge stays under 19 MB while repeated
fill grows to 208.08–214.89 MB. A longer call spreads initial
growth over more Programs.

On ×4 at ten, 1,341–1,374 of 1,724 jobs switched worker between plan
and finish. Only 660–688 of the 932 Programs did. Those switched jobs
named 190.95–200.45 MB of logical data including 147.62–155.12 MB of
tape. In addition, 965–1,022 returned carriers were handed to a new
planner on a different worker from the last finisher. Neither count
is a count of inter-core transfers. The critical path and traffic
effect are unknown.

## Decisions

All 52 calls returned the reference bytes. All 52,704 blocks matched
the signed records, the free stack, finish priority and four event
boundaries. The reader rejected [869 deliberate corruptions](volume/rejected.txt).
The minimum estimated difference at ten was 122,673,514 bytes, above
the 25 MB paper threshold. **One forecast missed.** The sum of maximum
tape lengths exceeded 20 MB at request twenty in JCC32 control with
46 carriers and 20,239,872 bytes. All other conditions met. Keep
the stopped construction and flat-tape work separate. Neither a page
fault nor a saved cache miss is implied by this result.
