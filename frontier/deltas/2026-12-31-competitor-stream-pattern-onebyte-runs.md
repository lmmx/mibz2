claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/competitors/2026-12-31-stream-pattern-onebyte-runs-0.5.42

# 0.5.42 beside nine decoders on the i9: streaming the pattern, one-byte and runs files

The fifth of six runs, and the first in which mibz2 is not ahead throughout. **pbz2 streams the one-byte and runs files faster.**

| file | clear leads | slower than pbz2 | not separated | mibz2 at 10 workers | fastest other there |
|---|--:|--:|--:|--:|---|
| 7-byte pattern | 20 of 20 | 0 | 0 | 1.32 GB/s | lbzip2, 0.86 GB/s |
| one byte repeated | 0 of 20 | 14 | 6 | 1.42 GB/s | pbz2, 2.08 GB/s |
| random-length runs | 3 of 20 | 10 | 7 | 0.98 GB/s | pbz2, 1.46 GB/s |

"Slower" means that the 95% interval of mibz2's throughput over pbz2's is wholly below 1.

- **One byte:** 20% slower at 1 worker, 29 to 35% slower from 2 to 10.
- **Runs:** 6% slower at 1 worker, 30 to 36% slower from 2 to 10. mibz2 clearly leads at 17, 19 and 20.
- **More workers make mibz2 slower on both files:** from 1 to 10 workers, one byte goes from 1.86 to 1.42 GB/s and runs from 1.47 to 0.98. pbz2 falls much less, from 2.32 to 2.08 and from 1.57 to 1.46.

These files decode in about 5 to 20 ms, so start-up and hand-over between threads may weigh heavily. The run does not measure that.

The harness's 10 ms sampler was off for this run, so its timing error is not in these figures.

incidents: none
