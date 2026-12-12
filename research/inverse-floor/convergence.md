# Who can discover a common word first?

CO a. A single active trace is a property of one way of *discovering* the translations in [CI](effect.md). Its stack is not a certificate that the discovery must proceed in that order. In fact a completed earlier word graph is unnecessary for concurrent discovery.

## A width test before any shared access

Assume disjoint positive-length integer intervals, called strips, partition the ranks. Each translates by a constant and the images again partition them. A strip has a fixed output word, possibly empty. At least one chosen singleton lies on each orbit. Take each of these cuts as an entrance. Own its primitive and continue along the permutation up to but excluding the next cut. Consume the paths in the required permutation order later. Other singleton cuts may be chosen freely.

A lane has a current left endpoint x and width w, initially one. If the next w ranks do not fit a single strip, close the active definition. If they fit a cut, stop this path. If they exactly occupy a strip with the same width, execute its primitive **without consulting the memo**. Only when they fit a strictly wider strip D is its shared state relevant.

* If fresh, claim D. Keep the old displacement from its left endpoint, align to all of D and perform its primitive. Continue at full width.
* If already open, wait. If ready, use its word and translate using its saved exit plus the displacement.
* Closing a definition saves its length, effect and common exit and makes its spelling available to all other lanes. Return at that exit plus the saved displacement with the earlier width.

These are sequentially consistent logical actions. One issuer alternating between lanes suffices. A multithreaded implementation would additionally need to protect publication and visibility. None of the results below estimates the price of that implementation.

## Why the equal case really is free of contention

Define a mathematical body U(D) by following the entire width of a strip D of width greater than one, starting with its primitive. Stop where the image first no longer fits in a single strip. It exists because otherwise any one of the rows could be followed indefinitely without seeing a singleton. A shorter width fitting inside D can use all of U(D), since at each step translations act identically on the subinterval. After translating by the common exit it must test its own fit again.

As a proof device, start with every root path and write down the rules above with all strict calls expanded by these mathematical bodies. Within each body take all possible strict calls in the same way. This is well founded by increasing width. This ideal grammar is fixed before any choice of owner. Its expansion from the roots follows the original permutation exactly and visits each rank once. Conversely every concurrent lane executes a prefix of one of these fixed computations. At a wait it has learned no shortcut. At a closure it has the correct body by induction on completed strict calls.

One subtlety concerns the cost of exact-width steps. Could a primitive D both occur inside a different body of its width and be separately claimed? Consider the directed relation, separately at each width w > 1, from a strip A to any later strip B of width w in its full-width walk. The relation is acyclic. A cycle would carry all w offsets around a closed path without a singleton. Order the **called** bodies topologically in this relation. Every expanded primitive of a width-w strip is either the first step of its own body or a whole-strip step in another body of width w. A first called body has no earlier source of that second kind, so must occur w times by exact coverage. Inductively a whole-strip step in any earlier called body already spends all w occurrences and would prohibit even one call for this strip. Hence every called body occurs exactly w times and has no such external step. Each other width-w strip occurs exactly once as a whole-strip step in a called short body. The unit version follows from direct coverage.

As a consequence, every strip is issued exactly once as a primitive in the shortened computation. Calls from the bodies of width v to D carry v units of expansion flow per occurrence, those from the roots carry one. The sum at D is its width, independent of the interleaving. Every called body is opened once, the other calls reuse it. Only the physical donor, lifetime, and arrangement of the first appearances can change. Cutting at another singleton changes only where root paths split. No strict body can contain that step.

Finally, a wait points to a lane whose top width is at least that of the demanded definition, **strictly larger than the waiting width**. A nested stack increases as well. Cyclic wait is impossible, and any unfinished set of lanes has a productive member. Since the total number of productive actions is finite, the round scheduler terminates. A lane can publish the effect of a body without knowing its absolute logical position by normalizing the difference of its own two accumulators. No other lane reads its spelling before publication.

## Scope

The proof requires the coverage promise. A cyclic translation system with a closed orbit avoiding the cuts need not work. The implementation in this experiment starts from prepared, weighted strips and uses dense arrays and an independent single-cut audit. The proof provides no method yet to make all the memory accesses cheap, to predict each lane's eventual length, or to prove the coverage promise on general inputs for free.

## How much concurrency does this expose?

For every block, cut every s-th singleton in L order, starting at zero, and the primary. Supply no path lengths, donor labels, translated exits or cut successors. A free lane starts the next unassigned path in ascending rank order. In a synchronous round each lane has one turn in lane order. Start a path with its first primitive, emit one primitive including any opening, close one frame, use a published body, or terminate at a cut. These count one slot each. An encounter with an open definition loses a slot in every round up to its publication, including the initial probe. Slots after work runs out are also lost.

One copy, **22,532,290** successful actions at one cut per block. That is 15,148,124 primitives plus 1,969,838 closes plus 5,413,897 reuses plus 431 terminal observations. Charge all extra cut observations in the concurrent cases. The table uses the largest stride reaching 90% of the single-cut count divided by total available slots over all jobs. Where none qualified, use the best efficiency among the seven strides. Slots are abstract and explicitly do not stand for cycles.

| Lanes | Stride | Cuts | Rounds | Efficiency | Lost to waits | Lost to tail | Long copies from other lanes |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 4096 | 3,370 | 12,153,885 | 92.70% | 0.65% | 6.64% | 33.06% |
| 4 | 1024 | 11,315 | 6,149,971 | 91.60% | 1.57% | 6.79% | 55.90% |
| 8 | 256 | 43,114 | 3,095,364 | 90.99% | 2.81% | 6.03% | 75.02% |
| 16 | 64 | 170,296 | 1,560,244 | 90.26% | 4.52% | 4.54% | 88.73% |
| 32 | 16 | 679,151 | 840,320 | 83.79% | 8.30% | 5.38% | 95.46% |
| 64 | 16 | 679,151 | 497,105 | 70.82% | 11.31% | 15.74% | 96.99% |

Eight lanes with stride 64 actually attain 95.26%, using roughly four times as many cut records as stride 256. Within the eight by 256 case, the worst large block attained 72.08% and 153/233 attained 90%. One wait lasted **4,194** rounds. Averages can co-exist with serious individual dependencies. The same case moved 144,559,293 logical bytes across lanes by reuses, including short words. If each lane were given a fixed equally sized region for its measured worst final size the pool would take 1,358,248 bytes. The physical question is how to share a single output loan with no foreknowledge of these extents. Another is how much independent work one core can actually issue.

[All parameter cells](entrant.txt) · [receipts](entrant.tsv.gz) · [machine](entrant.hpp) · [test generator](entrantcheck.hpp). The 42 schedules per block match all scalar counts above and every recorded exit, length, raw mass and width-flow count in a separate single-cut trace. An independent expansion follows the rows individually to verify the terminal, length and mass of each path. The structural test does not emit the bytes. Small arbitrary exchanges cover 108,557 cycles in 37,037 accepted systems, three random interleavings each with random cuts, zero weights included. 90,361 schedules incurred at least one collision. All terminated with the same invariants. Sanitizer run and regular run agree.

    ./entrant.sh && python3 entrant.py
    g++ -std=c++20 -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic entranttest.cpp -o ../../target/entranttest
    ../../target/entranttest
