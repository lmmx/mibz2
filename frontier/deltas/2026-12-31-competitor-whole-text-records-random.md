claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: bench/competitors/2026-12-31-whole-text-records-random-0.5.42

# 0.5.42 beside nine decoders on the i9: source text, binary records and random bytes into one buffer

The third of six runs. mibz2 clearly leads all 60 tests (three files, 1 to 20 workers), by about as much as when it streams the same files. pbz2 is the fastest other decoder from 2 workers up.

| file | mibz2 at 10 workers | against pbz2 there | narrowest lead |
|---|--:|--:|---|
| source text | 0.75 GB/s | +76% | +50% at 5 workers |
| binary records | 0.28 GB/s | +34% | +21% at 9 workers |
| random bytes | 0.27 GB/s | +34% | +21% at 9 workers |

**From 10 to 11 workers, source text drops from 0.75 to 0.59 GB/s** (0.59 to 0.62 from there to 20), while records and random gain 6 to 8%. Up to 10 workers each has a core of its own; above 10 they may use the whole machine. The run does not show why source text loses by it.

incidents: none
