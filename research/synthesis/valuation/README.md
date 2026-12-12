# Paying for delivery of a program of owned placements

12 December 2026 · [Experiment plan](PLAN.md) · [Actual constructor](../owners/README.md)
· [Archive and controls](../reader/README.md)

**The supplied program works well in this reader. Its acquisition
does not.** Removing the real MTF front in addition makes a large
difference in serial, almost no median wall difference with three
workers or with the oversubscribed ten. This is an oracle cross on
a Xeon VM, not a new paid floor. The distinction matters because
the projected preparation needed to fit even a generous local budget
is radically different from the work of this constructor.

## What the oracle gives

[Export](pack.cpp), [measurements](programs.csv). On the 233 large
blocks run the full constructor from maximal L runs with the primary,
including the diagonal count tests, labels, four contractions,
ownership, placement and W=16 values. Supply **the resulting final
program** to the reader. The generator never borrows decoded bytes
from the reference for the program. It compares answers separately.
Small blocks take the normal decoder.

Normalize an unordered list of disjoint literal writes by marking
both ends of every physical span by XOR. Adjacent endpoints cancel.
Fill an initially empty temporary byte array from the writes,
then read the maximal literal intervals in order by the marked ends.
Store 20 bits of destination and 12 of length, cutting at 4,095.
Split copies at wraps of either end and emit them in dependency
order as three 20-bit fields in one 64-bit word. Neither sort nor
byte dependency graph. This reference still pays for dense address
space during normalization.

| Initial graph | Logical literal placements | Packed writes | Packed copies | Literal bytes | File bytes |
|---|---:|---:|---:|---:|---:|
| Letters | 3,398,801 | 961,203 | 1,973,746 | 24,291,495 | 43,932,799 |
| Order eight | 2,486,483 | 735,052 | 1,403,719 | 32,124,792 | 46,301,276 |

File sizes include 28 bytes per block, no vector capacity charges.
In the export process, sums of elapsed times on one VM thread
over **one** copy.

| Initial graph | Starting data from runs, ms | Routing and ownership, ms | Layout, ms | Normalization, ms |
|---|---:|---:|---:|---:|
| Letters | 367 | 5,298 | 134 | 117 |
| Order eight | 7,015 | 1,158 | 51 | 90 |

These omit input extraction, entropy, MTF, final execution, delivery,
CRC and some destruction. Reject both methods of building the
program. For scale in the serial reader below, **all** of the
difference between the paid edited tour and the supplied letter
program is roughly (1774−628)/4 = 287 ms per copy. The letter
preparation takes about 5,916 ms and even its last two steps spend
251 ms. This is an order-of-magnitude comparison of different
executables, not a model of replacing one stage in situ.

## Reader contract

[Adapter](patch.py) · [Interpreter](supplied.rs) · [Schedule](screen.py)
· [Identity](check.csv). Use the same scratch-archive public reader
driver as in the earlier five-way trial. Reuse the earlier exact
control binaries here. All builds are separate binaries with rustc
1.99.1 and fat LTO. No production edits. No new unsafe operations.
The three supplied cells retain the real Huffman scanner. They
bypass inverse construction, walk and RLE1 for eligible blocks.
`zero` and `order8` execute the real Runs front, explicitly exposing
its records to a compiler barrier. `early` also skips that front,
using the length from the letter program on the parallel route.
For each lookup identify this **known fixture only** by stored
block CRC and primary, and check encoded length where available.
All large CRC keys are distinct in one copy. This is not a
method of validating arbitrary inputs. The supplied data may
encode essentially the whole answer.

Preload four physically separate arrays per program. The occurrence
counter selects a different set of arrays on every repeat of the
compressed data. No reuse within one measured x4. Each successful
run checks **four uses of every one of the 233 entries**. The first
diagnostic failed this check because the parallel route used
decode_owned. Both paths are covered in the measured build. Catalogue
construction, residency and warming are outside the clock. Selection,
all array reads, output initialization, positioning and copies are
inside. A literal writes at least 16 bytes, in increasing address
order with guard space, so extra physical writes hit only uncommitted
bytes. Short copies can use two overlapping endpoint writes. Every
copy reads a completed disjoint source. The usual block CRC over
the completed output, stream checking on the public parallel route,
delivery and fold are all paid. Checks of all 838,800,784 bytes,
1,724 blocks, sum 2207528678264994632 on every arm and route.
A timed process warms up on x4 then runs x4 once. It checks counts
and fold in both and compares metadata. Timing checks do not reread
the plaintext.

## Results

[Raw](times.csv), [medians and ranges](score.txt). Each arm in
each position twice, every directed predecessor pair twice within
rounds, 12 rounds per route. Ordinary serial scanner and worker
in one process, public lazy three workers with window 12 and
ten-request reader with window 40. The VM provides four cores of
quota and five visible logical CPUs. Timing variance is large.

| Route | Stock | Tour | Edited tour | Zero | Order eight | Early |
|---|---:|---:|---:|---:|---:|---:|
| Three | 776.8 | 719.6 | 720.1 | 333.8 | 360.7 | 347.2 |
| Serial | 1873.8 | 1805.9 | 1774.1 | 627.9 | 625.3 | 426.4 |
| Ten | 665.2 | 693.0 | 626.9 | 340.8 | 356.1 | 344.0 |

Wall ms medians above. Paired ratios below, with number lower in
parentheses.

| Route | Zero / stock | Zero / edited | Order eight / zero | Early / zero | Early / zero CPU |
|---|---:|---:|---:|---:|---:|
| Three | .431 (12) | .454 (12) | 1.084 (4) | .991 (6) | .703 |
| Serial | .338 (12) | .334 (12) | 1.016 (5) | .689 (12) | .686 |
| Ten | .496 (11) | .514 (11) | 1.076 (3) | 1.029 (6) | .670 |

At three workers the early/zero range is .875–2.363. The serial
range is .632–.777. The earlier cut really does remove process CPU
work. It does not buy a similar change in the parallel medians.
Peak process footprint at three workers rises from 95,168 KiB
stock to 259,634 KiB zero. The extra resident streams matter.
Reducing top visits from 3.39M to about 84k by changing the initial
graph is also not rewarded by a clear speedup at the final interface.
This test cannot identify which resource controls the parallel
reader. No inference of an i9 crossing is warranted.

## Reproduce

In this directory set w to an empty absolute path, data to the
[fixture root](../diagonal/replay.sh) with gold from bzip2. g++ 14.2,
rustc 1.99.1. [Payload hashes](hashes.txt) and [completed rounds](run.log).
The build recreates the straight control binaries too.

~~~sh
bash program.sh "$w" "$data"
bash build.sh "$w"
python3 screen.py "$w" "$data" >run.log
python3 score.py times.csv >score.txt
~~~
