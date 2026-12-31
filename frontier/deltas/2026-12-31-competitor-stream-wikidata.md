claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/competitors/2026-12-31-stream-wikidata-0.5.42

# 0.5.42 beside nine decoders on the i9: streaming Wikidata

The fourth of six runs. mibz2 clearly leads at every count from 1 to 20 workers.

| workers | mibz2 | fastest other decoder | mibz2 is |
|--:|--:|---|--:|
| 1 | 1.00 GB/s | bz2ng, 0.25 GB/s | 3.9 times as fast |
| 4 | 3.24 GB/s | pbz2, 0.56 GB/s | 5.8 times as fast |
| 10 | 5.36 GB/s | pbz2, 0.45 GB/s | 11.9 times as fast |
| 20 | 4.62 GB/s | lbzip2, 0.43 GB/s | 10.6 times as fast |

No other decoder passes 0.65 GB/s, which pbz2 reaches at 6 workers. mibz2 is fastest at 10 workers and 13 to 15% slower from 11 up, where the decoders may use the whole machine.

lbzip2's times at 1, 2, 4, 8, 10, 12, 16 and 20 workers come from 0.5.42's own scaling record, made the same day on the same machine. The other twelve counts are new.

incidents: none
