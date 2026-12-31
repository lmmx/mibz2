claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/competitors/2026-12-31-stream-text-records-random-0.5.42

# 0.5.42 beside nine decoders on the i9: streaming source text, binary records and random bytes

The second of six runs. mibz2 clearly leads all 60 tests (three files, 1 to 20 workers), but by far less than on Wikidata. The fastest other decoder is pbz2 from 2 workers up, and a bz2-ng port at 1.

| file | mibz2 at 10 workers | against pbz2 there | narrowest lead |
|---|--:|--:|---|
| source text | 0.79 GB/s | +70% | +48% at 5 workers |
| binary records | 0.29 GB/s | +35% | +20% at 9 workers |
| random bytes | 0.27 GB/s | +35% | +14% (11 to 17) at 9 workers |

**mibz2 stops scaling at 6 to 8 workers on these files**, which hold 8 to 16 MB. pbz2 still gains to 9 on records and random, which is where the lead is narrowest.

The page's chart gains a view with a scale for each file: on one GB/s scale, these files are 5 to 15% of Wikidata's height.

incidents: none
