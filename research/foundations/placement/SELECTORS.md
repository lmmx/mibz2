# Doing the computation where no data appear to change

Here are legal blocks in which **every single bit after the selector tape is fixed**. Even the number of unary bits is fixed. The answer is one of two ordinary, known strings. Which string? Its very first byte is the result of a computation on the selector ranks. No appeal to an unverified suffix, probabilistic inference or a well-chosen practice of a compressor.

* On real BZh9 a family of $2^{4498}$ files of 905,684 bytes each performs the binary inner product of two 2,249-bit vectors. Both answer strings have length 899,978 and the same CRC. Changing just eight bits of the selector ranks can change the first decoded byte.
* With the single block limit scaled as in [space](SPACE.md), this uses only linear space in the dimension, including the entire physical file and answer. The communication formulas for the queried byte in [law](LAW.md) apply to this family too. **Here they apply to the whole answer as well**, since the remainder can be produced after learning that byte. Separating the two inputs now uses a striped placement, in contrast to the single cut of [law](LAW.md).
* In the same model, selecting even one of two known answers in a fixed-payload family can encode arbitrary nonuniform $\mathrm{NC}^1$ computations by projections. In these examples the whole observation including the first byte is in that class when input size and template are known. Evaluate a product of permutations of a fixed set in a balanced tree. The more general first-byte problem might be harder.

## Terminal code that no earlier computation needs to interpret

For clarity here is the variant of [the last-bit example](../lastbit/README.md) from scratch. Take four words $H_0,H_1,H_2,H_3$ with distinct initial markers $102,103,104,253$ respectively. Bodies of 0,2,3 use all symbols from 3 through 101 between them and make their lengths including marker 511. Body 1 consists of a long filler over 3 through 101 followed by the interval 105 through 252 in order. Avoid four repeated consecutive equal bytes in the words. Form these two messages
$$
 0H_3\ 0H_0\ 1H_2\ 2H_1,\qquad
 1H_2\ 2H_3\ 0H_0\ 2H_1 .
$$
All alphabet entries 0 through 253 occur. Both primitive circular texts have the same order of the **named** high rows. Indeed the low rotations are sorted by their low letter and then the marker of the following word, and the low rows immediately following words 0,1,2,3 have fixed ranks 2,1,3,0 respectively. Compare high suffixes until a first difference or a low is reached. In a tie upon reaching low simultaneously, use those fixed ranks. Each primary is 1. All L entries coincide except the last (at marker 253). At the four markers L reads 0,2,1 and then respectively 0 or 2.

Make the CRCs agree by adjusting the low bits of 32 bytes of $H_2$ beginning at offset 300, with alternating bases 92 and 96. The CRC difference is linear in these simultaneous changes plus a constant. The matrix is invertible, directly tested. In fact the displacement of that word is 1,024 bytes, so the additional factor $1+x^{8192}=(1+x)^{8192}$ in the effects compared to a single occurrence is invertible modulo the CRC polynomial, which evaluates to 1 at 1. The common final $2H_1$ can be chosen freely.

Between markers 2 and 3 in sorted row order there are 148 rows beginning with 105 through 252. Their L entries are the final filler byte and 105 through 251 in order. These 148 distinct highs have now moved ahead of the ordered low list $(1,2,0)$. The final positive MTF rank plus one is 151 in the first message and 150 in the second. **Neither code occurs anywhere in the preceding bulk.** All high L entries before marker 0 are from 3 through 104 apart from 252 and 253, each used once. The small indices can only move behind those two additional highs and the two exceptional indices have high first-use ranks. The lows at markers 0,1,2 still have small ranks at that time. Within the final 148 intervening rows, 105 through 251 are first moves with precisely two greater bytes previously moved, giving entropy symbols 108 through 254. Thus the earlier occurrences of 150 and 151 are safely outside the last data group. The final move is unambiguously separate.

Take all code lengths 8 on the 256 entropy symbols with exceptions
$$
  (\ell_{150},\ell_{151},\ell_{152})=(9,7,9)
   \quad\text{or}\quad(7,9,9).
$$
The complete canonical codes are identical except on 150 and 151 where they exchange. In particular seven zero bits indicate 151 in type 0 and 150 in type 1. Give only table 1 the second type. Give tables 0,2,3,4,5 the first. Encode the entire symbol sequence including EOB once, under type 0 on the first message. That identical payload also spells the second message if we choose type 1 at the terminal move and keep type 0 at the two earlier uses.

## Program and readout

Operate on the first five tables in the initial order by ordinary selector ranks from 0 to 4. The sixth remains at the bottom. Run the program up to a given number of selectors safely before the earlier two occurrences. Select rank 5 then keep rank 0 as needed. This protects all remaining data with the fixed sixth table. At the group containing the terminal move select rank 1, thus asking for the top table of the program. A separate final EOB group, if any, may repeat that table. The program therefore **need never address its own output**. For the following programs the top at readout is 0 or 1.

Denote a unary selector by its total bit length d (rank d−1). For each index take four pairs in succession, choosing the second column for input bit zero and the third for one.

bit | 0 | 1
:---|---:|---:
x | 2 3 | 3 2
y | 3 3 | 4 2
x | 3 1 | 2 2
y | 2 3 | 4 1

Each pair consumes the same total bit length in either case. All four use 20 bits for eight moves. By direct composition the effect on the incoming five table positions is identity unless $xy=1$, in which case it is $(0\ 1)(2\ 3)$. Hence the desired inner product. Every x and y has four compressed-bit occurrences, with relative addresses respectively 1,2,12,13 and 7,8,16,18 from the start of that 20-bit instruction. No position depends on both inputs.

More generally use the recursion starting at identity recording, for each attainable pair (permutation,unary length) after t selections, any word witnessing it. Try each of five next moves. At **t=7, length 23** all sixty even permutations occur. This is verified in the accompanying code. Thus arbitrary width-five programs on even permutations compile into fixed-width choices, including the inverse and commutator operations in Barrington's theorem. Choose the alternative to identity in its final answer to be a five-cycle placing 1 at the top. Every variable bit is a literal, possibly negated. I use D. A. Mix Barrington, *Bounded-width polynomial-size branching programs recognize exactly those languages in NC¹*, JCSS 38(1), 1989, for the fixed-width reduction. Input length and the templates are public. On the fixed template family arbitrary remaining choices among the sixty are also evaluable by a balanced product.

In the scaled model there are enough safe selections with only linear growth. Take a common filler of t bytes with no adjacent equals on a fixed alphabet of size at least 8. At least $7^{t-1}$ choices. With fixed primary, MTF and alphabet the full entropy symbol string determines the first message, so for each large t one such choice has $\Omega(t)$ symbols. At most a constant number of groups at the end are excluded. Identifier, padding and numerical fields fit in the claimed size. This is an existence proof suitable to nonuniform projections. A constructive alternative is to interleave a delimiter with successive letters of an order-k cyclic de Bruijn word over a separate fixed subalphabet. Rows starting at delimiters in the filler are sorted by the following letters. For each possible context of length k−1 their preceding letters include all distinct letters, except for $O(k)$ instances at the ends. These context intervals alone yield linearly many changes. Other occurrences of the delimiter outside the filler interleave only constantly many extra rows. A fixed alphabet gives bounded ratio of successive lengths.

## Reproduction checks

selector_file.py, fork_payload.py, selector_file.txt. Audited by recomputing both BWTs via cyclic prefix doubling, checking primitivity, the single differing L entry, all code assignments, selector choices at sensitive groups, the emitted file against direct bit projection, then every answer byte via Python libbz2, mibz2 serial and its three-thread decoder. Size 6,000 includes the edge case of EOB starting its own group. All 340 pair assignments for dimensions 1 through 4 and 120 tests of the general programs with a fixed readout of a selected position. Fourteen trials at 899,978 bytes.

At full size there are 899,791 entropy symbols before EOB, 17,996 selectors, early exceptional group 17,993, final group 17,995, constant CRC 3d049b92. The 17,992 program moves use bits 427 through 45,406 inclusive. Everything else is fixed, including 7,198,336 payload bits. Two examples differing at zero-based file bits 428, 429, 434, 435, 439, 440, 443 and 445 give answers differing in 1,228 bytes starting with the first. Also checked with command-line bzip2. This is unrelated to compression quality.

**Consequence for an invariant.** One could ask whether the ambiguities of the data stream can be counted to predict the cost of deciding the answer. Every data symbol until the final move is the same. The two completed L columns and the final strings can be known in full. Nevertheless learning the decision can have communication complexity linear in the entire file, or can require just one bit, or with a different placement the intensive work could be done wholly within a small initial part of a header. Counting the unknowns at the answer interface cannot supply their acquisition cost.
