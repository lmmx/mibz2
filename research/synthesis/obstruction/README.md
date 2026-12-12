# Every order can spend one product per row on a short column

12 December 2026 · [Question](STATE.md) · [Construction](chain.hpp) · [Checks](chain.cpp) · [Results](chain.csv)

The answer to [my question about the price of saturation](https://github.com/lmmx/mibz2/commit/db7b759fc) is **no**. On a fixed 11-letter alphabet, even with a primitive BWT, maximal runs and no extra split needed, *every* order of [solitary-side substitution](../junctions/README.md) can require a quadratic number of elementary binary products in the initial strip count. This price counts once per displaced member. A list update, a shared path or a new grammar can escape it.

## Two advancing ends

Use k wide arcs of width m≥k, k≥3. Start with a width-m junction containing m unit incoming arcs and one wide outgoing arc. The next k−1 junctions in traversal order have the form

    incoming   [      previous wide arc        ][1]
    outgoing   [1][         next wide arc        ]

Both lists have total width m+1. The final junction has a wide incoming arc and m unit outgoing arcs. Each wide arc goes from the indicated junction to the next one. Total length n=km+m+k−1. There are R=m+2k−1 arcs. The units are wired below to form a single lap with one specified unit protected.

At an interior junction neither wide occurrence is solitary because the cuts at 1 and m differ. No interior unit can be solitary there either. A move at either end of the chain replaces the wide occurrence at the next junction by m unit arcs. This leaves a common width-one pair and another end of just the same kind. Ties on unit pairs only join units. They cannot cut any active wide occurrence or change either list at an untouched internal junction. Induct on the number of wide arcs left. The final wide arc still faces m units at each end. All remaining unit ties reduce to the protected arc because there is one lap. Thus each order spends

    km + (m+k−2) = n−1.

For m=k this is quadratic in R. The point is to force a repeated carry even with *both* ends available and the most favourable tie handling.

## Realization by maximal runs on a fixed alphabet

Choose an integer a≥3 dividing k. Let U be an m-letter word on the next six letters a to a+5. Take p=0 and form L as follows. Start with U. Then for i from 0 through k−1 append a run of m copies of i mod a, preceded for positive i by the singleton (i+1) mod a. Every junction boundary is literal. We ensure U has unequal neighbours below.

Within one of the first a letters the m-runs and singletons alternate in occurrence order. More explicitly, letter 0 begins with a long run and ends with a singleton, letter 1 begins and ends with a long run, and letters 2 through a−1 begin with a singleton and end with a long run. Hence in F the strip pattern is an m-run then alternating singletons and m-runs up to the last m-run, followed by m units from U. The only common cuts up to those of the two outer ends are the slab boundaries of the diagram above. In particular the singletons do not introduce spurious long runs.

Number the wide F strips in physical order by j=0,…,k−1. Write t=k/a. The j-th wide F strip goes to wide L strip

    π(j) = a (j mod t) + floor(j/t).

The next junction is therefore numbered π(j)+1. For j<k−1 this is aj+1 modulo k−1, with zero residue written as k−1. The last strip j=k−1 goes to the end junction k. It suffices that the affine map has full period k−1. One infinite choice is a=5 and k=1+2^(4h+2), h≥0. Then 5 divides k. To see the period, starting at zero the i-th iterate before reduction is (5^i−1)/4. For i odd this is odd. Doubling i multiplies it by 5^i+1, with exactly one factor of two. Hence the valuation of the iterate equals that of i. The first return modulo k−1 is at k−1.

The order of the k wide arcs can be completely different from physical order. This distinction is what allows the chain to use an alphabet independent of k.

## One marked lap

Start U with the six letters periodically repeated. Stop before taking any step from the last m F positions. All paths from the first m L positions now arrive at those last m positions and cover everything on the way. Indeed every interior singleton exit goes to an equally interior singleton entrance, the b position at offset m of a junction. From there the offset falls by just one at each wide step. There are at most k−1 more wide steps, so the path cannot take another singleton exit before reaching the last junction. No closed component can remain. This gives a bijection between the m ends independent of the choice of U.

The last m positions go to U by the stable inverse of U. Swapping unlike adjacent letters of U simply transposes the two destinations since occurrence order within either letter is unchanged. Compute the cycles of the current permutation returning to U. Examine adjacent pairs of U positions of even lower index, then of odd lower index. If a pair is in different cycles swap it and unite their cycles. Each position moves by at most two, so equal letters initially six apart never become adjacent. The operation always remains available. Every adjacency finally lies in a single component because the algorithm only merges. Thus the final column has one cycle, without sacrificing any unit boundaries. The marked row is already the target of a singleton.

## A bzip2 stream with this property

The fixed-alphabet argument is asymptotic for BWT. For a physical bzip2 example choose a=73, k=730 and m=1,230. The program checks the whole junction order directly. There is no four-letter RLE1 interruption in the generated text. The ordinary command `bzip2 -9c` gives a 2,435-byte stream. Reopening that stream recovers p=0, every one of the 2,689 maximal runs and the same CRC. The decoded block is 899,859 bytes. The [earlier archived decoder](../weighted/README.md) also gives identical bytes. All 899,858 products are forced for the stated model. There are 108 order/instance checks including k=1,025 on the mathematical family.

Run `bash research/synthesis/obstruction/replay.sh "$w"` from the repository root with an existing scratch directory w. Observed SHA-256 on the VM.

~~~text
c4478f30facb09d9e5f5100ff3f032b63b96836c6777b2e4e201870769e2e5c2  decoded
21de7cc9b151337a3a06502d71ac9ab668415b5c56cf32c71b1f60488846fc15  compressed
~~~

## The operation the example suggests instead

The k wide labels have just **one order**. Each individual passage through them spells a contiguous slice of that one word. Assign an interval of active lanes in a translated coordinate to each label. Travelling to the next label only changes the two ends of that interval. A double-ended queue of intervals of starting lanes can therefore produce all segment ends and the two **indices** of each slice, with linear work on the chain. Which larger systems admit that interpretation?
