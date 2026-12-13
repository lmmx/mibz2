# A definition tells every worker how far it must get

[Hypothesis](PLAN.md) · [Clock](lanes.hpp) · [Discovery](discover.hpp) · [Direct executions](actual.csv) · [Prices in the model](totals.txt)

**The last required position on each lane comes from just one number at opening and a vector at closing.** This works for an interval of arbitrary results. In the strict-width inverse, it gives all waiting obligations of a copy right at its birth without inspecting the body or any incidence list. Acquiring the real waits still leaves hundreds of thousands of them. The result changes what I would count as an elementary unit of coordination.

## A receipt without any future use in hand

Use [the same strict-width discovery](../line_dates/README.md). Issue commands serially in discovery order for disjoint destinations from right to left. Each source is the first appearance of a completed word strictly to the right of the new destination. It consists of seeds and zero or more previous commands. On opening a word keep the number b of commands issued. At closure all commands it contains are exactly those issued after b up to that moment. No outside command straddles its boundary. For each worker j keep the ordinal Lⱼ of its latest command. Store

    Mⱼ = Lⱼ if Lⱼ > b, else 0.

The vector gives the exact latest internal writer on each worker. It does not count visits to words while constructing the source. A use can be independent of a whole subtree even if its enclosing worker has performed a great deal of other work.

Assign **one worker to any two writers touching a common line**, even if they will be issued at different times. At the next descending destination compare its highest line to the low line of just the previous command. If they meet use that worker again, otherwise choose freely. Any overlap with an earlier writer implies overlap with the last. No line with a reader can subsequently have a writer on another worker. Such a line would have to be the reader's own highest written line, already claimed by its write.

At closure include b in M if nonzero and its lowest line is the top source line. It is then the latest preceding writer sharing that line. At use include the most recent writer on the bottom source line so far. A table updated at the two destination endpoints suffices. Indeed an external writer above or below the source can only share an endpoint, and any completely interior writer needed is already covered by M. If the endpoint lies strictly inside a writer, its overlapping bytes make that writer internal. One writer per line makes earlier contenders redundant. These two additional observations are individually [necessary](tiny.cpp) on seed-only examples. The resulting vector is exact at issue, including obligations on the consumer's own lane.

## Implicitly paid waits

Give every worker a chain in issue order. Add dependencies from all indicated writers. At a new command the implicit previous same-worker command is fixed. For each other claimed writer omit it if its completion is known from that previous command or from any of the other indicated writers. Keep the rest. The vector of what a command knows is the componentwise maximum over those retained predecessors and the implicit predecessor, then its own entry becomes its new ordinal. This is the transitive reduction across workers. Any earlier path into the command must use one of the specified last edges. Later commands cannot add a path back. Thus every retained wait is necessary **if the exact causal order is to be preserved** with no new precedence. A stronger common wait can often replace many. One publication of the ordinal can serve arbitrarily many receivers.

[Real first appearances](check.cpp) at F4 aligned and half-line bias and P8 aligned. Use just the reduced waits to run one worker to its first forbidden action, then the next, cycling from the last worker. This is a simulation, not parallel threads. Independently collect every earlier writer of every line and check the owner invariant, all vectors before transitive reduction, minimality and output availability. Every byte and block CRC matches on three full executions. The earlier bit reader verifies the pinned stream. The [separate model](cost.cpp) receives donor boundaries from the completed fixture. It predicts the same regions, waits, publications and ideal times for each block. [8,192 small independent programs](tiny.txt) also checked under address and undefined behaviour sanitizers.

## Why not just run that schedule?

[Full census](cost.csv). x1, all 431 blocks. Cost one per copied byte. New destination component goes to the least work so far (L), earliest finish so far with zero cost for a signal (F), earliest finish charging 256 to cross a retained edge (R), or earliest start of this first action including that charge (P). Tie by lowest index. Reprice the resulting fixed graph at several delays. A crossing requires the producer to have finished at least that many ticks earlier, taking maxima over retained edges. No serial cost for testing, preparing or issuing signals in this price. All seeds already present.

| Rule | Lanes | Sum heaviest lane | Longest paths at 0 | At 256 | At 1024 | Wait edges | Releases |
|---|---:|---:|---:|---:|---:|---:|---:|
| L | 4 | 46.84M | 58.26M | 66.48M | 99.70M | 232,445 | 166,853 |
| F | 4 | 47.81M | 53.53M | 61.01M | 93.46M | 237,982 | 169,010 |
| P | 4 | 48.12M | 53.86M | 57.65M | 83.97M | 231,801 | 163,318 |
| F | 8 | 24.80M | 30.98M | 38.53M | 68.26M | 384,730 | 215,493 |
| P | 8 | 25.08M | 31.24M | 34.93M | 57.99M | 373,522 | 208,318 |

Aligned. 373,860 components, maximum length in copied bytes 17,980. F4 has 1,558,448 claims on other workers. Its own earlier knowledge removes 1,320,188 and simultaneous claims remove just 278 more. The [supplied four-way dates](https://github.com/lmmx/mibz2/blob/ad3fc0d6e/research/composition-probes/line-rendezvous/README.md) cost 47.61M same units and 2,373 collective meetings at one block at a time. O at eight workers costs 24.41M. Even charging zero for signalling, these fixed line assignments and choices of work order have paid too much in dependency length. This is an objection to these schedules, not a lower bound on all permanent ownership choices. A sharply different question is how to learn **when a collective meeting is unavoidable**, while retaining O's ability to change the owner over time.

Run `bash research/synthesis/prefixes/replay.sh "$scratch" "$data"` after [fixture recovery](../diagonal/replay.sh).
