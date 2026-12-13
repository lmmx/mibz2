# The interaction carried by one address

Independent foundations inquiry, December 13, 2026. This is a finite separation on one real body of the Wikidata pin. [The projection](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md) supplies a way to expose independently programmable links. [The previous separation](../ports) used synthetic files. Here the receipt, answers and argument are different.

* Two alphabets of 96 local choices, the closest changed bits **149,636 bits apart**. A Cartesian product of **8,193 by 8,193** legal variations of block 270, including the actual file. No changed code lengths, headers, primary or checks.
* Give away arbitrary functions of either alphabet alone, and arbitrary fixed linear logic and sharing over the binary field. To produce the answer in fixed positions requires **at least 4,200,711 bits of joint results**, allowing any circuit size, depth, shared intermediate results or fanout. This is a lower bound even with one gate allowed to compute an arbitrary joint bit.
* Permit the two sides to exchange a short transcript and give them arbitrary functions of their own inputs and that transcript. **Exactly 13 bits** in the worst case suffice to reduce the required joint results to zero. Twelve bits, even interactive, cannot do so. With twelve bits sent one way from the early alphabet to the late one, at least **1,344,112** joint bits are still needed.
* The computational meaning of the 13 bits is simply an **origin for a write**. A single displaced stream provides the entire interaction. No need to compute the mixed data bits in registers. This prices the expressive power of a particular operation. It neither prices the work of learning the underlying projection nor saves the cost of the actual writes.

## Two independent sets of real inputs

Take body 270 counting from zero, chosen for having the most of the safe four-action sites in the linked study. It occupies compressed bits [57,732,208, 58,604,240), block magic through EOB. It gives 899,981 separate output bytes. Select two regions of the entropy tape, and one interval [440010,710333) in the true answer. The latter has length 270,323. Call it the atom.

The first list of [sites](sites.txt) is in the **late** region. Its sites exchange only pairs of heads strictly inside the atom. The second list is in the **early** region and exchanges only pairs strictly outside. Indices in these lists count entropy symbols from zero. The test checks the full property, without trusting any rule used to pick the two lists.

At a site, change four positive move ranks, presented here as ranks before adding one for transmission,
$$
         (p,q,t,u)\ \longleftrightarrow\ (q,p+1,t,3-u)
$$
with $1\le p<q$, $t\ge 2$ and $u$ one or two. The first two emitted letters trade places. The last two and the exit list agree on every incoming alphabet. The checks include the incoming alphabet at every site, every code length, actual bit positions and disjointness. Thus any subset of the changes is an actual compressed block of unchanged extent and histogram.

In the stable occurrence map from L to F the two distinct adjacent letters carry their occurrence targets with them, and no other position changes. In the chronological direction, the inverse map exchanges two heads. At the two heads the F letters agree. At every potential cut the preceding spelling already ends in a state safe for the next byte, checked on the original order. Specifically there is no outstanding count and the first letter differs from any ongoing run letter. This condition persists after exchanging heads. Thus each piece can be treated as a fixed word with the same length after the last run expansion in all orders.

The [inner list](inner.txt) consists of 8,192 masks on the late alphabet, the [outer list](outer.txt) of 8,192 on the early one. Add zero on each side. One mask per line in base64, 12 bytes, low bit of the first byte for the first site. These records contain switch choices only. Check all 193-piece traversals separately on each side. In each inner reading require a single path through the atom, unchanged length and the **original CRC of the atom**. In each outer reading keep the original atom, require one full lap and the original block CRC. The atom moves intact. Its origins take 6,817 distinct values from 11,882 to 614,744. These properties are rechecked from the pin.

Any inner can be used with any outer. Replacing the atom preserves the traversed path since it connects the same ends and consumes the same internal pieces. It preserves the checksum because an interval of a given length determines an affine CRC action whose linear part depends only on that length and whose constant follows from one evaluation. Stream checks remain unchanged too. Thus all **67,125,249** combinations are legal. This step is a proof by composition. Two independent direct checks also tested selected combinations as ordinary compressed streams.

The proof search itself used many unrelated reference tours. On a small chosen alphabet, cut a temporary lap into halves. Retain sublists of chords strictly inside or strictly outside. Enumerate single paths separately. Match the inner CRC change to the outer error relative to the target, shifted back over the **new** suffix following the substituted word. Hash on that 32-bit value. Rebase again for variety. The masks and checks make success independent of the search heuristic, elapsed time and reproducibility of that search.

## Pricing interaction with arbitrary sharing

Let X select an inner value and Y an outer placement. Include all separate functions of X or Y and all fixed affine gates for free. These include all functions of any fixed window of up to 149,636 consecutive input bits. Any other gate may introduce arbitrary bits, priced by their result width. All later affine combinations and broadcast of these results remain free. An arbitrary joint gate may consume earlier results. Representing a selector, adaptive wiring or a conditional write for free would change this model.

Write $Z(X,Y)$ for the actual answer in fixed binary positions. For any vector of observations, form its mixed differences by adding the four corners at $(i,j),(i,0),(0,j),(0,0)$ over the binary field. The kernel on scalar functions consists exactly of sums of separate functions. One direction follows by cancellation, the other by solving the equation for entry $(i,j)$. Therefore the rank of the resulting matrix, with pairs $(i,j)$ as rows and fixed observation positions as columns, is the minimum number of joint bits required. Each paid bit adds at most one dimension to the space spanned modulo the free functions. Conversely a basis suffices because joint bits are allowed to be arbitrary. This argument counts **all the columns at once**, with completely free reuse.

View byte vectors as polynomials in z with eight binary channels. Let $W_i$ be the value of the atom, and $T_j$ its new origin. The non-atom bytes depend only on j. Thus the mixed rows are
$$
                (z^{T_j}+z^{T_0})(W_i+W_0).
$$
Choose the maximum available shift as $T_0$. Consider any linear combination v of the atom differences. It supplies a mixed row in the span for *every* other shift. Only the prefix of v up through the tested position is needed to know the prefix of this row.

Take the first 65,536 bytes of the atom differences and eliminate by first nonzero bit. There are 8,152 pivots. A first calculation using only 32,768 bytes and the leading bit rather than its whole byte missed my initial 3.6-million target with 2,543,980. The strongest bound below uses the following additional independence.

Divide the output into aligned tiles of W bytes from this block's beginning. Offer the shifted v to the tile containing its first nonzero byte at shift $T_j$. Use the restriction of the **whole mixed row** to the tile, including the second translate if it falls inside. Skip a row if unrevealed bytes of v might matter. Every offered row vanishes in every earlier tile. Thus independent restrictions chosen in each tile give globally independent vectors, by the first tile appearing in any proposed relation. These tiles are a technique for certifying rank. The circuit need have no such layout.

| W in bytes | Offers | Certified independent joint bits |
|---:|---:|---:|
| 1 | 55,564,032 | 4,135,213 |
| 8 | 55,564,032 | 4,190,450 |
| 16 | 55,564,032 | 4,197,085 |
| 32 | 55,564,032 | 4,200,711 |

[Python verifier](check.py) does the one-byte test in parallel across all positions using bit sets and an eight-row echelon calculation. [C++ verifier](window.cpp) uses a separate local echelon calculation by tile, and can reproduce all four rows. A different implementation from the research record checked the same origins, pivot indices and the first 128 bytes starting at each pivot, truncated at the end of the tested prefix. SHA-256 of the resulting text file of vectors is e632cbd26b7e12b1866a860ae3b8c54e192e6006b321e8c005378a8b228ca31c.

## The information which removes interaction

Allow a deterministic b-bit worst-case conversation before the calculation. All functions of one input and the transcript become free. A transcript has a rectangular domain. If that rectangle has two distinct inner words and two distinct origins, its four corners yield a **nonzero** mixed difference. Indeed multiplication by the sum of two distinct monomials cannot kill a nonzero finite word difference. For zero paid bits each transcript must therefore have only one inner word or only one origin. Restrict to one representative per origin and at least 8,153 distinct inner words (from the pivot rank). Counting entries gives at least 6,817 leaves. Thirteen bits suffice by sending the index of the origin to the inner party. This proof is for actual communication. A helper with both inputs sending joint advice could cut out nonrectangular sets.

For a one-way message from Y, there is a stronger quantitative lower bound. Again restrict to one Y per origin, then group the shifts by message. Within each class re-form the mixed rows using its own maximum shift as representative. These rows annihilate every newly free function. Each previously selected independent restriction survives unchanged on its tile if its shift is at least W smaller than that class maximum. The proof using the earliest tile still holds for the surviving set. For each possible maximum count the **selected rows** originating in the W consecutive byte positions up to and including that maximum. Lose at most the sum of the $2^b$ largest such counts. Overlaps only weaken the bound. Take the strongest available result across the four tile widths.

| Bits sent | Joint bits still required, at least |
|---:|---:|
| 0 | 4,200,711 |
| 1 | 4,178,817 |
| 4 | 4,098,105 |
| 8 | 3,648,815 |
| 10 | 3,061,473 |
| 11 | 2,453,176 |
| 12 | 1,344,112 |
| 13 | 0, attainable |

[Full calculations](prices.txt). The 13-bit answer is exact for this family with an agreed list of possible origins. An ordinary writer can use a direct 20-bit address instead. The outside writer fills the parts before and after the gap and the other writer places its atom in that gap. Their two fixed-coordinate contributions have disjoint support.

## What this tests

The transformation is from millions of necessary joint result bits to one placement. A fixed circuit emitting 64-bit joint results would need at least 65,637 of them under the zero-communication convention. A physical machine supporting a variable address on a stream can realize the entire interaction as part of positioning the output. Free functions after communication are a deliberate change of expressive power. There is still a full write of the atom, plus its source and the rest of the answer. Neither elapsed time nor the number of processor instructions follows from this calculation.

In particular this family gives away knowledge of where to cut. It uses two sets of only 96 hidden choices in one real block, with enormous common data left available. The verifier acquires the words by dense processing on the actual body. It has no claim to cheap discovery. The result concerns the work left by the join and a formulation in which that work disappears. It does not show that the whole compressed input decomposes economically into such independent tasks.

## Reproduce

Use the pinned single Wikidata copy, SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915. Python 3.11+ standard library. Keep assertions enabled. For the optional C++ check use GCC C++20 on little-endian x86-64. Run here, with an unused private directory in OUT.

~~~sh
python3 -B check.py "$WIKI" --emit "$OUT"
g++ -std=c++20 -O3 -Wall -Wextra -Werror window.cpp -o "$OUT/window"
"$OUT/window" "$OUT/leading" "$OUT/shifts" "$OUT/log" 0 >"$OUT/prices.txt"
cmp prices.txt "$OUT/prices.txt"
~~~

The first step uses the actual transmitted bits and equality of checks for **every** candidate on both sides. It also checks the original, the first of each list and twelve combinations through libbz2. Read the actual block with the standard framing for one block. To additionally perform the longer libbz2 replay on all one-sided changes and 1,024 combinations use

~~~sh
python3 -B check.py "$WIKI" --all --pairs 1024
~~~

The long replay was checked with a separate C++ caller, all 17,408 alternatives, 15,666,869,248 decoded bytes, comparing every byte to the predicted order. The section numbers and prior hypotheses remain in the independent private research record.
