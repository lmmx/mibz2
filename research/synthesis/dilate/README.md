# Completion by inserting virtual positions

12 December 2026 · [Question](STATE.md) · [Constructor](lift.hpp) · [Projection](repair.hpp) · [Checker](lift.cpp)

A section leaves two complementary sets of holes, entrances in L order and exits in F order, of equal mass. Between them each acquired F interval translates onto an equal L interval, spelling a fixed letter. Can interrupted paths with common letters be made one path and the interruptions dealt with in the consumer?

Take two consecutive acquired intervals in L spelling the same letter, separated by a positive number h of entrances. Assume the corresponding F intervals abut. Bridge the interruption by inserting h positions at their common F boundary and extending one translation over the interruption. Newly inserted F positions also lie somewhere on the L axis. At an interior gap of an L interval, enlarge its partner identically and pass the insertion to the corresponding gap in F. At any free L opening the positions become new entrances there. If the opening itself is to be bridged, add the insertion to that bridge's width instead.

An ordinary interior gap has a unique inverse among ordinary steps. Initial gaps between F intervals have no such inverse. Thus these ordinary paths terminate and share no internal gap. It suffices to trace one gap per proposal, recording the L location reached. The graph on proposals has outdegree at most one. The insertion at j must have size

    size(j) = h(j) + sum of size(i) over i arriving at j.

A directed cycle contradicts positivity by summation. In its absence this system has a unique solution by adding from leaves. Deleting one bridge on each cycle and making it an opening suffices, and for this construction is a minimum deletion. Each opening receives insertions sorted by the original gap they reached. Within a bridge the new positions occur in the order of the old entrances with child lists inserted at their arrival gaps. There is no ambiguity at the same gap by disjointness.

Read the resulting lists at all free openings. Keep the original entrance ordinals and an amount to skip. A child adds the length of its ordinary path plus one. Every shifted entrance follows exactly this many virtual steps, then begins its original path. This follows backwards along the chain of insertions, from a free opening to the original entrance. No original exit has moved relative to another one. Original acquired rows still translate to their original images in the enlarged coordinates. Hence every real response is the suffix of a completed response and the global added area is the sum of individual skips. There is no need to **expand** a virtual position. The example implementation builds a grammar on the enlarged widths, cuts its entrance list by the reorder map and suppresses skipped subtrees while spelling.

All 148,330 synthetic checks passed, including 31,851 with proposals and 14,028 with cycles of proposals. The checker compares individual projections to a dense oracle where available. It matches full-lap and complete finite RLE1 admission, with 37,129 successful outputs. All 431 pinned blocks pass under each of three policies, bytewise including CRC. [Results](lift.csv) over the 233 large blocks, once. Negative cost means the native width threshold, positive cost the [selection objective](../predict/README.md).

| Selection | Proposals | Dropped | Ordinary steps | Virtual area | Remaining strips | Induction steps | Extra cuts for projection |
|---|---:|---:|---:|---:|---:|---:|---:|
| −16 | 90,904 | 1 | 1,618,640 | 10,402,333 | 664,118 | 2,517,934 | 54,454 |
| 16 | 2,038,394 | 526 | 33,690,414 | 1,048,303,550 | 567,812 | 2,816,031 | 2,977,433 |
| 32 | 1,894,788 | 439 | 25,180,230 | 911,393,124 | 332,362 | 1,781,161 | 2,917,632 |

The virtual area is logical and the additional cuts are real. At price 16 this implementation also uses 481,299,461 binary search probes during proposal tracing. This fails as a cheap means of simplifying the geometry. It suggests discarding the inserted positions and retaining only the right to use a [slice of a shared word](../slice/README.md).

Run `bash research/synthesis/dilate/replay.sh "$w"` from the root with w from [fixture preparation](../diagonal/replay.sh). These are trusted-input probes.
