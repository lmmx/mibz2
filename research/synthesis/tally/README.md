# The aggregate by backward action

12 December. [Question and design](PLAN.md) · [Separated streams](../extent/README.md) · [Clock](../clocks/README.md) · [Two-queue comparison](compare.txt)

Can a worker reserve its exact output capacity and count its edits before choosing any phrases, without finding the count sites? **Yes conditional on a single marked orbit.** The single-lap qualification cannot be ignored on hostile input. The same split coordinates required almost twice as many probes for the aggregate as for all five rows in the earlier experiment.

## An adjoint for a greedy decision

Let P be the forward permutation, x emits F[x]. Consider starts in marked order. At each possible start i there is a fixed span s(i) ≥ 1 which would be taken if it is free. No earlier decision changes its identity as a candidate. Only whether the start itself is available can change. Compute any additive contribution w(i) of accepting it. Define M(i,j) = 1 when candidate j lies strictly later and within i's span. All other entries are zero. At most one predecessor whose span contains j can have been taken. Hence for the actual decision vector u

    (I + transpose M) u = 1.

The matrix is unit triangular in finite order, though that order may be difficult to acquire. To learn the total, evaluate

    (I + M) z = w
    transpose u · w = sum z.

Equivalently z(i) is the difference of the greedy suffix scores from processing i free and skipping i. To see it, subtract the two suffix scores. All differences from the next candidate up to the first free one telescope to the subtracted z's. In particular there is no need for coefficients of exponential size. This is an identity over any abelian group for finite scores. It does not justify commutation of spelling or CRC through unknown placement.

The backward equation can be solved in any coordinates in which one can pull constant-valued regions through M. The implementation starts every component unknown and makes sweeps that assign a component when all its successors were known on entry. The last sweep number is bounded by the longest dependency path in vertices, apart from an empty case. A long chain can be a bad instance. Equal-value adjacent components can be merged between sweeps. This simple realization may also perform many empty interval intersections.

## On a BWT

For a letter a put G(t) = C[a] + rank(a,t) with an exclusive boundary t. The inverse image of [l,h) under one step emitting a is [G(l),G(h)). Take three preimages of the F bucket a to get all cyclic a⁴ starts. Handle n<4 separately. Delete any start with the primary p at distance 1, 2 or 3. Mark a start reaching p at distance 4 as a terminal error if taken, with no successors. All other starts carry the span five. Pull back the ordered letter cuts by four steps to group starts by the letter b immediately after a⁴, without finding the row of b. Give them weight (b−1,1,0), the terminal candidate (0,0,1). Start the final sum at (n,0,0).

The first coordinate is the exact output length on a finished parse, the second is the number of actual edits and the last reports an unfinished token. A second start can only occur four positions later if b differs from a. If b equals a we test all four shifts. These tests are preimages of the current z intervals by G, restricted to their weight intervals. No edge crosses the primary. [Implementation](interval.hpp). Neither a point query for P nor an assignment to each start nor even an individual edit decision is required. Intervals may of course become singletons. The theory assumes a full lap. The harness uses the [independently checked fixtures](../diagonal/DIAGONAL.md) and [checks](tiny.cpp) the lap densely on synthetic cases. A decoder would have to verify it at its own expense, refuse excessive growth, and withhold data and errors in the meantime.

## What it cost

From a column of maximal runs, [inventory](inventory.hpp) stores the two letter counts (before and within), the run endpoints of a packet for each letter present, and a common origin per packet. At a cut through the packet, the number of a's to its left within it lies between the excess over the space to the right (at least zero) and the lesser of total and space to the left. Propagate envelopes through monotone preimages. Discard empty possible intersections and settle constant cuts after clipping. Otherwise reveal the order inside a packet and recompute exactly. Even rereads of opened packets charge the actual run steps. A packet with only one letter is already known. The inventory constructor sees **every** run.

[All 431 blocks](actual.csv), [totals](report.txt), [harness](trial.cpp). One copy. Exact 209,700,196 output bytes in aggregate, independently checked sizes per block. 12,029 edits and no conflict, 1,938 initial weight intervals. Lazy access shown below.

| Runs per packet | Letter entries | Distinct packets opened | Runs in them | Individual run steps | Inventory binary probes |
|---:|---:|---:|---:|---:|---:|
| 8 | 11,867,513 | 9,555 | 76,212 | 175,006 | 1,850,580 |
| 32 | 6,709,472 | 20,316 | 647,190 | 1,494,284 | 2,049,707 |
| 128 | 2,513,894 | 19,911 | 2,527,230 | 7,999,623 | 1,864,266 |
| 512 | 859,356 | 12,465 | 6,249,287 | 35,402,027 | 1,441,010 |

The 32-run bill already includes 107.35 MB of logical letter entries at 16 bytes each. This is a poor reason to build such an index. The [adversarial controls](tiny.txt) cover 16,042 full laps, 11,282 with overlaps, 2,287 unfinished, 96,252 checks at three widths with both query policies, up to 75 sweeps.

What if the split into thick strips and thin occurrence queues has been acquired for another reason? Use exactly the [old split model](../diagonal/queue.cpp) in [this check](queue.cpp). This is after fixing the runs and their offsets. Both tests build the split and still need the two extra packed prefixes on thick strips, the stable thick order and flat thin queues. The actual worker uses different paged storage. [Per block](queue.csv).

| Question | Rank | Select | L strip probes | Thick order | Thin probes | Total |
|---|---:|---:|---:|---:|---:|---:|
| All five ranks, before finite filtering | 77,336 | 48,116 | 1,089,709 | 713,341 | 663,765 | 2,466,815 |
| Aggregate including errors and conflicts | 195,498 | 0 | 2,205,941 | 852,091 | 1,630,881 | 4,688,913 |

These queries are different. Given the five ranks the finite filtering and greedy decisions remain to be done. No earlier experiment had to do much of this on the fixtures. There is no physical case for replacing the richer query with this particular aggregate evaluator. What remains interesting is the backwards calculation on a partially disclosed structure, especially if a second consumer already paid for exactly those cuts. The question from [the release study](https://github.com/lmmx/mibz2/blob/31ff444f9/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1608-physical-release.md) is stronger. A worker advancing by a few probes may have to wait for the very next compressed job.

Reproduce with `bash research/synthesis/tally/replay.sh "$w"` on an absolute [fixture directory](../diagonal/replay.sh). Includes UBSan for synthetic tests. No timing or target measurement.
