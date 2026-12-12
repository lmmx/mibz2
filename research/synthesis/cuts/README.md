# Use the previous arrivals in place of a lexical level

12 December 2026 · [Question](PLAN.md) · [Construction](reduce.hpp)
· [Checker](check.cpp) · [Edited](actual.txt) · [Unedited](summary.txt)

The [other inquiry](https://github.com/lmmx/mibz2/commit/7183587ef)
retains left-special contexts and gets down to 8.65M visits after
32 lexical levels. Can one skip those early layers? There is a
nonlexical alternative that arrives at similar sizes in just three
steps. It does not acquire the same classes. It uses the current
incoming intervals as classifiers for deletion, multiplication,
placement, the marked start and the *next* differential observation.
This is the particularly simple whole-child case of the earlier
[branching forest](../trees/README.md). It still pays to act
individually on the original runs, at a high price.

## Two partitions, one traversal

A strip is one occurrence of a word at equal width in two lists.
P leaves its F interval, emits its word and arrives in its L interval
at the same offset. Use a counting sort on runs and [change the
emission](../diagonal/DIAGONAL.md) at each selected count, splitting
the corresponding F interval and its L image. No separate cut at p.
Only for a single full orbit may these replacements be used for the
answer. For the projection rule the words are arbitrary, even empty.

In the increasing overlay mark F intervals meeting at least two
L intervals **active**. A whole F interval i inside L interval j
has exactly one parent j. In the children of j, the whole F
intervals occur consecutively in F order. At most two other pieces
remain, both terminal intersections with active F intervals, one at
either end. If there is only a partial intersection and no children
it can be the sole terminal. The merge assigns these terminals
consecutive ordinals in increasing physical order.

Take the active intervals as roots. Descend each tree in child order
from its root. A terminal emits one new strip. Its width is the
intersection width, its word the root-to-current inclusive path, its
F order the order of emission and its L order the saved ordinal.
No find, no rotation sort and no lookup by slot position. Indeed
all continuations on a child share the unique path to that child.
The translations preserve order. The terminal is the very first
return to the active set. Its location along the root interval is
the total width already emitted in that tree. The new two lists
therefore represent exactly the induced permutation, also when
labels happen to coincide.

At the moment the traversal enters the node containing p in F, note
the width emitted so far, plus p's local offset. This is the new p.
Add the length of the current prefix *before that node* to a skip
inside the marked word. This locates the cut in the new answer.
It works if it coincides with an endpoint or several successive
empty words. A saved mark can be translated after acquisition
using the same two quantities per node.

Concatenate the label of a first child directly onto the prefix.
For each later child append one copy of that prefix and continue
there. Terminals at internal nodes point into existing material.
The extension writes exactly the sum of the word lengths on all
leaf paths. A parent can name bytes in a path already extended
by arbitrary grandchildren. Only its original prefix length is
needed. Each edge's spelling here is a flat interval. In particular
the operation is executable without reconstructing a lexical context
or evaluating a recursive grammar at a demand.

For R strips, T coincident list starts and A active F intervals,
there are 2R−T intersections. Exactly R−A are whole children.
Thus the new list length is **R−T+A**. A pass takes O(R) word
work plus the indicated spelling. A remaining rootless parent
cycle has no other incident path into it. Widths cannot increase
around the cycle, hence are equal and every translation there is
a whole-interval bijection. If there is an active component the
input then fails the single-orbit requirement. Count visited nodes
to detect this case. If there are no roots keep the current two
lists. Otherwise the number of retained rows decreases on a single
orbit unless all intervals are active. All active would require
at least 2R intersections, impossible since T≥1. No logarithmic
pass guarantee is intended. A rotation by one can shed just one
rank per pass.

## What was and was not saved

Raw run geometry without edits in [levels.csv](levels.csv) uses a
dense ordering oracle, counting a full copy of each returned word.
[Actual construction](actual.csv) includes the early edits and uses
neither that directory nor that duplication. Totals over one copy
of all 233 large blocks.

| Passes | Input strips this pass | Processed overlaps | Remaining visits | New strips | Bank bytes |
|---:|---:|---:|---:|---:|---:|
| 1 | 15,149,717 | 18,493,510 | 67,383,388 | 4,412,859 | 23,197,651 |
| 2 | 4,412,859 | 6,270,663 | 25,432,190 | 2,170,327 | 36,285,700 |
| 3 | 2,170,327 | 3,580,136 | 10,418,855 | 1,628,024 | 55,437,534 |
| 4 | 1,628,024 | 2,723,954 | 4,901,886 | 1,282,640 | 83,736,600 |

At four bytes per visit and eight per strip in addition to bank,
the third and fourth read as 110.14 and 113.61 MB. This is just
a valuation of the interface. The reference uses different sizes
including two int arrays per visit for the last permutation, 12
bytes per strip plus order, a 20-byte node and a DFS stack.
The third pass has considered 28.34M overlaps cumulatively and
emitted 114.92 MB of material cumulatively. The combination of
label and order acquisition is therefore still very expensive.
[Callgrind](bill.ir) measured 8.992B instructions in [the C++
implementation](bill.cpp) from supplied runs on these blocks once.
The diagonal cost 780M, the initial list construction 1.594B, then
the three passes 5.540B, leaving about 1.08B for the final materialized
residual and emission. The profiler gave its brk segment warning and
the exact same output fold as native. CRC verification, gold reads,
block parsing and teardown excluded. This rejects the implementation
as a physical alternative. It is neither a time nor an i9 estimate.

Each intermediate answer is compared with a dense scalar computation
on [48,110 synthetic and 431 pinned cases](check.log). Short marked
orbits are refused, and finite unfinished tokens are flagged. On full
valid laps the cut result is compared for exact bytes. Pinned gold
bytes also come from the block files and the profile driver checks
the compressed block CRC independently after delivery. No hostile
input handling or production fallback is claimed.

## Reproduction

From here with [pinned fixtures](../diagonal/replay.sh) and C++17

    inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
    for t in start measure check
    do
        g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$t.cpp" -o "/tmp/cuts-$t"
    done
    /tmp/cuts-start /tmp/pin/blocks
    /tmp/cuts-measure /tmp/pin/blocks > levels.csv
    python3 totals.py > summary.txt
    /tmp/cuts-check /tmp/pin/blocks > actual.csv 2> check.log
    python3 actual.py > actual.txt

Optional profiling with GNU 14.2 and Valgrind 3.24 in PATH, vd
equal to the installation prefix and run_profiler a shell function
that runs valgrind --tool=callgrind with the supplied arguments

    source profile.sh /tmp/pin /tmp/cutsbill > bill.txt
