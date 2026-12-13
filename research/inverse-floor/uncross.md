# How much rank information can a selective partition omit?

CR a · [Design ledger](PLAN.md) · [Results](uncross.txt) · [Per-block bounds](uncross.tsv)

**At least 133,554,313 intervals across the 431 blocks** are needed in the model below, 63.6863% of 209,706,557 raw positions. At least 14,115,309 of the 15,147,655 gaps between L runs must be interval boundaries. The two inequalities are simultaneous lower bounds. There is no assertion that either is tight.

## Exact scope

Give the algorithm a partition of sorted ranks into contiguous intervals, the L histogram of each interval, the numeric primary and the promise of a primitive single lap. The partition can be different on every block. For each interval v and preceding letter a, all occurrences of a in v must go by LF to a **single** interval. Call this closure. It is a property of the supplied histograms, since each such image is a contiguous range fixed by cumulative counts. It means the new interval can be determined by just the current interval and letter.

Require the facts themselves to force a unique raw message among primitive completions. No additional test of *why* this particular partition was selected is available. A selection rule communicating extra information, a stored CRC constraint, the actual compressed code positions, an unresolved choice at an arrival, or a joint computation which sees new information during traversal can take us outside this model. Intervals are mathematical units. No timing, minimum number of memory accesses or prohibition on implicit descriptions follows.

## Why a large fraction of gaps must remain

Index a gap by its left rank x. Call it free if x and x+1 are in the same interval. If L letters there agree, stable LF sends these two ranks to adjacent ranks. This gives an arrow to gap LF(x). The arrows are injective. They have no cycle, since a cycle would give identical infinite preceding strings at distinct ranks of a primitive word. So the n−1 gaps split into chains, each ending at a gap between two L runs. This includes chains of length one. Closure forces the image of a free gap to be free. Hence every free gap belongs to a chain with a free terminal.

For a terminal gap join the two ranks' positions on the marked lap by a chord. Two free terminal chords cannot strictly cross. Otherwise the two adjacent unequal-letter swaps within their respective cells split and rejoin a complete lap by the [two-swap calculation](gaporder.md). Both histograms and closure survive. The new last column gives a different primitive message, contradicting uniqueness. This part does not need the hard converse of the two-swap theorem.

Weight each terminal by its chain length. The number of free gaps is bounded above by the maximum weight of a noncrossing set of terminal chords. Giving every chord weight one instead bounds the number of free run boundaries. We allow chords to share endpoints and ignore all triple restrictions, even where such combinations are impossible.

## A certified relaxation

Bisect cyclic time after choosing an origin. Assign each chord to the first split separating its endpoints. To implement equal successive bisections, map time t to floor(t·P/n) with P the next power of two, then use the highest differing bit of the two mapped positions. Within one split every chord goes from the left half to the right. In order of increasing left endpoint, noncrossing choices must have weakly decreasing right endpoints. Sort equal starts by decreasing end. The maximum-weight subsequence under this test is exact for one split by a prefix maximum on reversed right endpoints. Sum over splits, dropping interactions between different splits. Thus the sum is an **upper** bound even if those maximizing sets could never coexist. Use the minimum bound per block from four origins at floor(j·n/4), j from zero through three. The weight and cardinality minima may use different origins.

The pin admits at most 76,152,244 free gaps by this relaxation. Subtract from the number of ranks, since every block has one more interval than closed gaps. At most 1,032,346 run boundaries can be free. Across the 233 large blocks alone the corresponding minima are **133,550,259 intervals and 14,112,273 fixed run boundaries**. Their fraction of ranks per block ranges from 46.695% to 85.9624% for the interval requirement.

## Additional scope of the connectivity argument

The same proof as for uniform windows extends to closed partitions. Regard the current interval as part of the periodic state. Along Ψ, list pairs of interval and F letter. These futures are sorted because interval labels and F are monotone, and within F the successor is increasing. Identical futures have identical periodic pasts, hence consecutive copies with matching preceding letters. Closure keeps two equal-letter rows of the same interval in one interval after LF, even for the nonadjacent outer letters in the triple argument. Histograms fix the directed multigraph of interval and letter transitions. A full lap implies connected support. Consequently the same peak reductions apply with cycle types distinguished by their periodic state sequences. The lower bound above uses only the explicit crossing obstruction.

[Small checks](uncrosstest.cpp) cover all partitions of all primitive binary necklaces through 11 and ternary through 8. Across 1,730 necklaces there were 389,213 cases, 67,130 closed and 30,405 uniquely specified among closed cases. Direct grouping by supplied facts agreed with the two-swap criterion. Every chain and weight inequality held, including comparison with exhaustive noncrossing selection. [Pin implementation](uncross.hpp) uses the complete L and phase for the proof calculation. Their acquisition is not priced.

From this directory with C++20, assertions, a writable root target directory, and the pin for the second line only.

    ./uncrosstest.sh
    ./payload.sh uncross
    python3 -B uncross.py

The last command alone reproduces the reductions from committed data. The exact optimum, amount of selective additional advice needed and any constructive decoder that escapes this model remain open at the owner-requested pause.
