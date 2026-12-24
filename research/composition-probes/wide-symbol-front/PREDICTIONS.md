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

## First timing run, and the confirmation it needs (written after that run, before the next)

Nine paired rounds (seven for distinct) at 1, 4 and 10 threads on the VM's 4 cores. Binaries:
0.65 to 0.83 at 1 and 4 threads, but shared libraries at one thread read 0.777 [0.734, 1.273], so
nine rounds do not satisfy the rule there. The A/A control itself moved as far as 0.92 and 1.13.
Distinct Wikidata at 10 threads read 1.076 [1.013, 1.103], a loss beyond that interval. Ten
threads on four cores is not a cell the rule names, but it is not ignored: the confirmation
includes it.

**Confirmation, frozen now:** 25 paired rounds, A/A beside the arm, at 1 and 4 threads on `elf`,
`so`, Wikidata x1 (first 14 MB) and 150 distinct blocks from another chunk (`c01`), and at 10
threads on both Wikidata inputs. The rule above decides on these cells. A Wikidata cell counts as
a loss if its interval lies above 1 and so does its interval against the A/A arm.

## Verdict on arm A as first built, and the rescue (written before the rescue is timed)

**Arm A as built: STOP by its rule**, on two cells of the confirmation. Shared libraries at four
threads read 0.826 [0.773, 0.879] against a bar of 0.85 at the upper bound, and `text` runs 1.0026
of the base's instructions against 1.002 (Wikidata 1.0010 and 1.0012). The other binary cells pass:
0.664 [0.653, 0.669], 0.739 [0.721, 0.785], 0.755 [0.736, 0.778]. The distinct cells were not run:
a cut that starts inside `c01` has no stream header. They use the first 150 blocks of `c00` below.

Both misses have a cause that can be removed:

1. **Two compilations of the vector front**, one with the side list and one without. A block with
   no symbol 256 then runs the shipped loop. Expected instructions on Wikidata and `text`: 1.0000.
2. **Arm B.** Counted: 22,000 RLE1 runs a block in `text`, 21,000 in source, 58,000 in shared
   libraries, nearly all of at most 32 bytes. Two library calls each is about 0.5 ms of a 6.6 ms
   text block, over the 5% bar, so it is built: pieces of at most 32 bytes copied and filled at a
   fixed width inside the block's own destination, and `find_runs` taking every run of a 62-byte
   window from one bitmap instead of rescanning after each.

**Rule for the composed arm (A split, with B).** Outputs exact. `elf` and `so` at most 0.85 at the
upper bound at 1 and 4 threads. `text` and `rust` on the direct route (one worker) below 0.97 at the
upper bound. Instructions on Wikidata x1 and distinct at most 1.002. No Wikidata cell a loss as
defined above. 25 rounds. A miss is final for the composition; the parts that pass alone may
still be proposed alone, and the miss is reported with them.

## The committed code, end to end, with breadth (written before this run)

The composed arm passed every cell of its rule (numbers in the README). Its raw rows were not
kept, only the medians and intervals. So the committed source is built again and timed again,
rows kept in `rows.tsv`, with breadth inputs added: `py`, `md`, `mix`, `random`, `runs`, `pattern`.
Public API only (`decode`, `decode_parallel`), A/A beside it, 25 rounds.

**Rule.** `elf` and `so` again at most 0.85 at the upper bound at 1 (`decode`) and 4 threads, or the
end-to-end claim is withdrawn. A loss is an interval wholly above 1, both against the base and
against the A/A arm; a loss on any Wikidata cell stops the change, and one on a breadth cell is
repaired or stops it. Expected: Wikidata, `random` and `runs` 1.00; `py` and `md` 0.95 to 1.00.
