# S passes its local screen

26 December 2026, 05:35 UTC, [rule](S-RULE.md) `8fd23ffea`.
Together with [the block certificate and counts](S-COUNTS.md), the
[public checks](results-S/public.txt) support one reviewed comparison
of S. They give no i9 speed verdict. The forecast remains **124.66 ms**
on ×4 at ten requested, versus a reference median of 125.77 ms.

## What matched

Rust 1.99.1, locked default features, optimized default and JCC32.
[Reproduction](S-HARNESS.md) includes the tree checks. In each layout
and arm the valid tests compare every byte with an independent libbzip2
reference, including the full distinct prefix.

| Check per build | Control | S |
|---|---:|---:|
| Blocks in the separate per-block certificates | 6,166 | 6,166 |
| File and mode cases | 34 | 34 |
| Mutated or guarded inputs with an error | 2,026 | 2,026 |
| Mutated or guarded inputs returning bytes | 58 | 58 |
| Library tests passed, consistent mask | 342 | 343 |
| Ignored by the ordinary suite | 7 | 7 |
| Separate ×4 accepted-program witness | 1 | 1 |

The file matrix is 1, 8, 10 and 20 requested on the four Wikidata
files using the topology fixture, and 10 on each control. Also one
forced direct attempt per file and two more cases on ×1 for growth
and refusal. Eligibility alone does not prove that an attempt returned.
The program witness and the audit separately check coverage.

Error comparisons cover type, block and bit, byte for byte in the logs.
The [mutation stream](results-S/cases-id.txt) also includes 24 valid
follow-ups. All 58 successful records were identical over **25,063,383
payload bytes**. The eight-byte length per success gives 25,063,847
bytes in each compared framed file. The output fingerprints, breakdown
by error type and individual valid sizes are in the public checks.

## One initial failure

The native VM exposed CPUs 0–4 but only four CPUs of quota. Both
unrestricted S library runs gave 342 passes, seven ignored and one
failure at `parallel::plan_tests::the_policy_here`, reporting
`5 cores of 4 CPUs`. The original build reproduced that policy assertion
in each layout. [library.py](library.py) records the native test,
then runs the entire suite under CPUs 0–3 and explicitly runs the ×4
program witness in each build. No policy, expectation or library test
was removed. The extra test in S exercises every endpoint condition of
the sparse list on synthetic bands.

## What changed in the shipped-kernel comparison

In both [default](results-S/assembly-public-default.txt) and
[JCC32](results-S/assembly-public-jcc32.txt) the unmetered benchmark
has identical opcode sequences across arms for AA, plain vector and
portable writers, dispatch, bitmaps, front, chase and spell. The plan
calls `wire` in the control and `wire` and `sparse` in S. Its
instruction count changes from 282 to 302 in default and 284 to 302
in JCC32. These are static listings. They neither imply identical
addresses nor determine wall time.

Proceed with [the registered comparison](i9/README.md) subject to
the independent review, exact-pin validation and queue rules. Carry
the [timing rule](i9/RULE.md) and [budget correction](i9/BATCHES.md)
together. Stop on any broken diagnostic or equivalence check.
