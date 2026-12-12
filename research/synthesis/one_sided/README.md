# Two trees without constructing the trees

Independent synthesis, 12 December. [The local cover theorem](COVERS.md) gives a useful optimum and a test for the price of forgetting geometry. This note is about obtaining the operands. A two-ended algorithm reproduced every byte and CRC on the 431 pinned fixtures without endpoint elimination. A diagnostic instruction comparison strongly rejects its current implementation for speed.

## The first idea that failed

The [incoming-word theorem of 5 December](../../../docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md) gives determinacy even on equal rotations. The [marginal recurrence](../anonymous/README.md) counts finite cuts at which any candidate extension would be inserted. How many letters would determine all the ordering decisions?

At each word that is also a dictionary prefix, keep the sorted sources of all occurrences extending through that prefix. Ignore occurrences ending earlier. A stop spells precisely that word, a continuation spells a longer one. Give a free oracle for the next k encoded **letters** of every source, measured from the end of the tested prefix. Only tied groups with both populations can remain mixed. The [oracle](oracle.cpp) builds the true dense order and cyclic LCP, identifies the dictionary nodes by their lengths and prefix ranges, and counts adjacent stop/continue switches within tied groups. Slots are counted once at every relevant trie node, so some sources count several times.

| Free continuation | Mixed slots | Mixed groups | Switches unresolved by that key |
|---:|---:|---:|---:|
| 0 | 38,257,447 | 84,431 | 395,141 |
| 1 | 23,268,851 | 128,071 | 353,109 |
| 4 | 5,665,486 | 63,064 | 119,030 |
| 8 | 3,193,650 | 33,781 | 68,488 |
| 32 | 1,118,977 | 16,534 | 28,845 |
| 128 | 199,939 | 3,687 | 5,501 |
| 1,024 | 299 | 26 | 27 |

The [233-block census](oracle.csv) reproduces the one-digit mixed group count. One switched pair needs 8,787 digits. The result rules out this short-key test as a complete classifier. A different observable can decide those cases. In particular the actual interval geometry can carry the order for free *once it has been acquired*.

To see this on the raw line put U(x) empty at an L gap. On a heavy wire put U(l+i)=U(f+i)·a. Neighbouring U values inside that wire agree just when their parents agree, since the common last byte cancels. At a boundary involving a heavy piece the two suffix bytes differ or only one word is empty, by maximality of the original runs and isolation of the primary. Along an L gap all words are empty. Hence on every maximal contiguous plateau of U, the raw origin is a translation. The 5,987,158 plateaux include 544,612 initial gaps. There is no opportunity to forget origins *within* a plateau. On the compact thin-F line, forgetting geometry and keeping only spelling gives 497,322 constant runs including terminal bytes. There are 405,146 constant runs in retained-source order. Both numbers omit a cost for restoring the correspondence.

## An acquisition rule from two forests

Follow the definitions in [COVERS.md](COVERS.md). Each history cell is the path from an L gap to a wire's current lane interval. Each future cell is the path backwards from an F gap. Along each physical path the history widths decrease weakly, the future widths increase weakly. Award each step to its larger side, breaking all ties the same way. A parent of a winning cell also wins on at least that path. This certificate holds before choosing any final band.

On a single wire this rule costs at most twice the optimum. The incidence components are trees. At a common boundary a new component begins. Each other boundary introduces one vertex and one edge. Outside a single-edge component every degree-one interval is strictly inside its only neighbour in the sense of being a proper subinterval, hence cannot win. The nonleaves form a path, since only the first and last opposing intervals meeting an interval can reach other neighbours. A path through all t nonleaves extends at each end to a leaf, including when t=1. It supplies a matching of at least floor((t+2)/2). This argument uses intervals. For an arbitrary dictionary of strings, a single suffix with many different parents of greater mass can induce many local winners.

[Descent](descend.hpp) schedules candidates in decreasing width, testing if all their lanes are already covered from the opposite end. If so that cell and its descendants need never be bought. If a full history would win on some lane, all of its ancestors have already been bought, so it will be offered and cannot be suppressed. The same applies from the other end. This proves exact acquisition of the width rule. Failed histories are spliced with all covering futures. Each surviving cell is kept in an ordered index. On the [large blocks](descend.csv) the exact rule with left ties takes 4,994,612 offers and 4,581,075 purchases. There are 5,613,617 interval inspections **after** upper bounds in balanced search trees. The coarsened rule using log2 width classes takes 4,812,068 purchases. The all-left limit recovers 5,442,546.

## Retire a contact immediately

Think of the two unfinished ends of a path as each offering a particular wire traversal. A ticket has an end, a wire, a lane interval, the compact origin, and the spelling so far. A ready pair in the same lanes of the same wire needs just one more step. Start from both gap systems, completing the zero-step overlaps immediately. Advance the widest offered interval. Where it overlaps opposite tickets on the same wire consume those lanes from both, append the wire letter once and join the two words and origins. Send only the unmet lanes to the adjacent wires. Their indices are found by a static interval directory. No completed interval is consulted. No unmatched forwarded lane can hit a terminal gap, because its opposite root would have met it on this wire.

In the [first implementation](meet.hpp) use the actual remaining width. Opposite tickets can shrink but cannot split, since the mover is at least as wide as each. Within one next wire B the image of a move can leave at most one interval for a fresh ticket. Indeed an opposite ticket there came from a purchase in B at least as wide as this move. Intersecting that purchase with the current image removes at most an end, or everything. Later trimming by other same-side tickets cannot affect the current lanes, which are disjoint from those other tickets. Terminal gaps are separate from B. The checker asserts that two residual fragments are never sent to the same next wire. Each contact ends exactly one final band, since consecutive trajectories with the same itinerary and endpoints in the same gap components cannot have differed at any earlier split. On any accepted path, each step is taken exactly once. Retired area, computed from final words and multiplicity, must equal purchased area and the number of heavy sites. This detects invisible heavy cycles. A separate primary-lap test on the remaining thin transitions is still needed.

[Actual width receipts](meet.csv) give 4,469,163 purchases, 0.56% above optimum. At most 4,462 tickets were live, but one direction in one wire held as many as 312. The algorithm pays for ordered maps, a schedule, word nodes and a sort of the contacts by the compact F clock.

### Reduce the mutable interface to two slots

Keep a ticket's *original* interval (the theoretical class in the corresponding one-way forest) as well as its live part. Schedule by original width. On forwarding, intersect the whole translated original with the new domain to obtain the next original, keeping only the live part for actual work. Immediately continue any unchanged original width. A smaller original touches one of the next wire's endpoints, because it is a strict clip of an interval at a boundary. Since distinct cells in one direction on that wire are disjoint, **only two nonroot tickets per side per wire can ever wait**. When a ticket touches both ends, one slot suffices. Root tickets can be interior. They have a different index, already supplied by the exit test on the current image. In one gap the intersecting opposite wires have consecutive ordinals. Thus one bias per gap plus the ordinal of the current wire in that order gives the root ticket.

A contact of two pending cells is their full original intersection. Any earlier trimming on one side came from a different cell in the other partition. It cannot remove lanes in this intersection. Therefore a pending opposite ticket loses at most one end, by original-width order. A nonroot opponent itself touches a wire endpoint, so it can only clip the mover from an end. In particular a mover more than its own width from both ends can skip the mutable interface entirely. The residual is an interval until it hits the next static partition. This proves the induction without an ordered index. It also reproduces the full width-rule count, since a ticket has live lanes at purchase exactly when it wins somewhere, and every step on the way to a winning lane wins there as well.

[Two-slot constructors](ends.hpp), [receipts](ends.csv), [checks](ends.log). Ties to history take 469,565 root offers and 230,131 extra scheduled tickets, 338,546 of all tickets retire before purchase. Of 4,581,075 moves, 4,219,925 continue without rescheduling. They still contribute to 4,538,181 static lookups. The mutable interface is considered on 1,484,513 moves, with 2,053,786 end tests, 73,785 nonroot meetings and 294,931 root meetings. Both tie choices are checked separately against the two fully materialized forests, the direct band tracer and all 431 libbzip2 outputs with CRC. All these indices, original widths, live bounds, gap biases, ordinal inversions, the schedule of all offers including canceled ones and final contact sorting are actual costs.

## What the machine screen says

The [billing harness](bill.cpp) supplies both orders of heavy wires and the two gap lists, 233 large blocks. It collects construction from that input to the equivalent forward word DAG and compact origins, including allocation and freeing local scratch. Both results remain live for a band-wise comparison against direct tracing, which runs outside collection. The [receipt](bill.txt) gives **1,740,421,323** instructions for the two-slot implementation and **376,340,708** for the simple C++ endpoint splice. The former spends 916,516,075 inclusive in advance alone. The arithmetic superiority to either one-way tree is irrelevant to competing with another construction law. Stop this scalar implementation for performance. These are Callgrind Ir on a local VM. The verifier and the sparse correction and masked consumer are separate. No i9 time estimate follows.

For ordinary rechecks prepare a scratch path with the [diagonal replay](../diagonal/replay.sh) and run `bash research/synthesis/one_sided/replay.sh /tmp/synthesis-replay`. AVX2 is used in the billing build, BMI2 and POPCNT in the delivery checks. With Valgrind 3.24 and headers available the optional bill from this directory is

```sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -g -O3 -DNDEBUG -mavx2 -I"$inc" bill.cpp -o /tmp/obill
/tmp/obill /tmp/synthesis-replay/blocks /tmp/wires.atl
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file=/tmp/obill.cg /tmp/obill /tmp/wires.atl
callgrind_annotate --inclusive=yes --auto=no /tmp/obill.cg
```

The temporary binary atlas is a same-machine fixture for cost isolation, containing plain records of checked inputs. The production bzip2 grammar and error behavior are outside that reader's contract.
