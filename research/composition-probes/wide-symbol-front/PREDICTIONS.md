# Frozen before any timing of a changed build (24 December 2026, base `8cc3954e`)

Question: what does the direct route spend on full blocks that Open refuses, stage by stage, and
which part is not the inversion? The inversion itself is `difficult-block-fallback`'s (a sibling).

## What was already measured (shipped code, stage timers in a throwaway tree, one VM core)

Per full block, microseconds, minimum of the rounds:

| input | front (MTF and runs) | inversion | RLE1 plan and finish | whole block |
|---|--:|--:|--:|--:|
| Wikidata, refused by Open | 544 | 3,961 | 389 | 5,805 |
| source text (`rust`, ordinary blocks) | 751 to 1,179 | 3,000 to 5,100 | 1,060 to 1,370 | 6,000 to 7,700 |
| `/usr/bin` executables | **7,900 to 9,700** | 3,300 to 4,300 | 670 to 1,640 | 14,600 to 16,200 |
| shared libraries | **1,600 to 9,500** | 2,700 to 4,300 | 370 to 1,860 | 6,400 to 16,500 |

The slow front is `front_scalar_compact_with_syms`. `front_compact` leaves the whole block to it when
the side list `pos256` is not empty, which needs a block that uses all 256 byte values. Before the
one-byte handover (#3399) the vector front took these blocks: 16-bit symbols hold 256.

## Arm A: the vector front reads `pos256`

The placeholder in the byte stream is 255, so the symbol already reaches the far move. There, and
only there, look at the side list and move index 255 instead of 254.

| | predicted |
|---|---|
| front, `/usr/bin` blocks | 0.25 of shipped (0.18 to 0.35) |
| `decode_parallel`, one and four workers, `/usr/bin` | 0.62 (0.50 to 0.75) |
| shared libraries | 0.70 (0.55 to 0.85) |
| Wikidata x1 and 1,200 distinct blocks | 1.000: no block uses all 256 values |

**Rule.** GO to a production PR if every output is exact (all corpora here, damaged inputs with the
same error, block and bit); both binary corpora are at most 0.85 at the upper 95% bound at one and
four workers; and Wikidata x1, distinct, and `text` run at most 1.002 of the base's instructions.
Otherwise STOP. A timing loss on Wikidata beyond noise is a STOP whatever the instructions say.

## Arm B: the direct route's RLE1 finish on many short pieces

`Buffer::finish` makes one `memcpy` and one `memset` call for each RLE1 run. Count the runs first.
**Rule.** Build it only if the counts put at least 5% of a source-text block in those calls. GO if
`text` and `rust` are below 0.97 at the upper bound at one worker, with Wikidata as in A.

Everything here is a 4-core VM with a 2 MiB L2. None of it is an i9 result.
