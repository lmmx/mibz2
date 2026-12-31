claim: competitor-scaling-i9-queue
by: claude-code
outcome: done
evidence: bench/competitors/2026-12-31-whole-pattern-onebyte-runs-0.5.42

# 0.5.42 beside nine decoders on the i9: the pattern, one-byte and runs files into one buffer, and the whole campaign

The last of six runs.

| file | clear leads | slower than the fastest other | neither |
|---|---|---|---|
| 7-byte pattern | 1 to 10 workers | none | 11 to 20 |
| one byte repeated | 2, and 11 to 20 | 1, 7, 8, 9 | 3 to 6, and 10 |
| random-length runs | 2 to 5, and 11 to 20 | 1 | 6 to 10 |

The largest losses are at 1 worker, against bz2ngrs: 34% on one byte and 31% on runs. The other three are 5 to 6%, against pbz2.

**The campaign: seven files, two output contracts, every count from 1 to 20, 280 tests.** mibz2 clearly leads 218, is slower than the fastest other decoder in 29, and 33 are neither. It clearly leads every test on Wikidata, source text, binary records and random bytes. All 29 losses are on the one-byte file (18) and the runs file (11), and 24 of them are when streaming, all against pbz2.

A clear lead is a 95% interval wholly above the rival's throughput and at least 5% on average; "slower" is an interval wholly below it.

incidents: the last run started while the 0.5.43 release thread believed it was held. Its hold tag was deleted directly at 22:18:36 UTC, by whom is not established. The machine was free, and no other run was delayed.
