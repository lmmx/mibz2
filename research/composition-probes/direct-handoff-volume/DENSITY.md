# When the overlap list stops being sparse

[Grid rule](DENSITY-RULE.md) at `f3bbf1cf0` ·
[Cost rule](DENSITY-COST-RULE.md) at `1034b6ff6` ·
[Block ledger](results-S/density-blocks.tsv) ·
[Checks](results-S/density.txt) · [Counters](results-S/density-cost.txt)

**In the 22 most demanding members S removed 4.9–6.1% of
instructions from the wire bracket.** Finding and writing the
overlap list consumed 79–81% of the gross saving at the charged
price. On the 44 lowest-density members it used about 6%. The
[Wikidata figure](S-COUNTS.md) was 15%. These are guest counts.
They do not establish a wall improvement on any of the three.

## Input and checks

The standard six controls never reached the new code. Five
additional input families vary adjacent repeats, first-stage
run length encoding and the sorted column. Each is crossed with
eight probabilities, two alphabets and three bzip2 levels.
Concatenating 240 one-block streams exercises recycling after
both success and refusal. The frequency of any shape here is
a property of the grid.

| Adjacent run lengths | Members | Paid recovery | AA / bands | Key reads / original |
|---|---:|---:|---:|---:|
| 1 or 2 | 48 | 16 | 51.75% | 45.76% |
| 2 or 3 | 48 | 19 | 40.90% | 37.48% |
| 4 or 5 | 48 | 32 | 26.72% | 24.92% |
| 1 or 17 | 48 | 21 | 1.49% | 3.11% |
| Always 1 | 48 | 12 | 0.01% | 1.04% |

Ratios of sums on members reaching recovery. Among these, 14 have
empty overlap lists. The largest individual fraction of overlapping
bands was 87.86% (156). Key reads ranged from 0.11% (68) to 85.78%
(166). All denominators on this path are positive. Even the family
with no adjacent repeats produces 11 overlap records. Intervals
can span gaps, and circular adjacency at a transform boundary is
not constrained by the linear sequence.

All four audits (control and S, default and JCC32) agreed block by
block. They checked exactly 4,525,329 packed links and 109,660
overlap records on the changed path plus all per-letter starts.
All output bytes matched the original input and independent
libbzip2 readback. The reader checked offsets, level, length,
stored CRC and bit-aligned combined CRC. Each public build
returned the complete 143,735,497 bytes on the four requests,
the forced route, growth and intentional refusal with fallback.

All 960 mutations agreed, including error kind, block and bit.
All flipped block CRCs failed, all truncated streams failed
and all malformed second headers gave trailing data. Payload
damage gave 169 CRC errors, 55 overlong blocks, 12 unfinished
runs, three truncations and one selector overrun. The summary
parser initially expected two fields after every error tag.
It now also checks the stored checksum on all 409 CRC errors
and the computed one against the original frame on deliberate
CRC-only flips. No decoder outputs were regenerated. All 14
predictions on the grid held.

## What the writer actually did

Only 40 of the 100 members that reached recovery ultimately
returned a Program. The rest returned 41 settled, 15 runs and
four literal results. A failed capture has already paid for
that wiring. [A separate check](CAPTURE-RULE.md) distinguishes
the path to each Program. This comparison keeps every paid
recovery, including the discarded ones.

| Keys vs original | Blocks | Ir default | Ir JCC32 | U default | U JCC32 | Recovery / gross, default | JCC32 |
|---|---:|---:|---:|---:|---:|---:|---:|
| ≤10% | 44 | .7085 | .6941 | .6654 | .6536 | .0599 | .0577 |
| >10% through 50% | 34 | .7827 | .7682 | .7428 | .7307 | .3575 | .3462 |
| >50% | 22 | .9511 | .9395 | .9085 | .8990 | .8063 | .7903 |
| Sum of the three | 100 | .7824 | .7685 | .7404 | .7290 | .3416 | .3314 |

U is instructions plus twelve times simulated conditional misses.
The first four result columns divide trial by control. The last
two divide the inclusive recovery U by the saving before recovery.
All 24 expectations held. Combining the three counts does not restore
predictor and scratch history across cohorts. Group means can conceal
losses on individual calls. See the [individual rule](INDIVIDUAL-RULE.md).

## Reproduce

Use the original [S staging](S-HARNESS.md) and installed Valgrind
3.24. The scripts need Python 3.11 or newer and GNU cmp. The two
input files are generated locally. No staged build is replaced.
Pass `--debug DIRECTORY` to `count` for out-of-tree libc symbols.

    for phase in generate audit public mutants verify
    do
        python3 -B "$P/density.py" "$S" "$phase" || exit 1
    done
    cmp "$S/density/density-blocks.tsv" "$P/results-S/density-blocks.tsv"
    for phase in prepare count verify
    do
        python3 -B "$P/density_cost.py" "$S" "$phase" || exit 1
    done

[Generator and byte checks](density.py) · [Profiling and arithmetic](density_cost.py)
