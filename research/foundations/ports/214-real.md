# The communication device in bzip2, even with a fixed checksum · 23:04–23:08

This uses the bzip2 grammar itself. For the asymptotic statement allow a large block with widened size, primary and selector-count fields, leaving the 32-bit CRC, MTF alphabet, code lengths and selector grouping alone. The finite version below is intended for the real format, including the decoder's checks. The parameters are those of §213, $h=a+b$, $M=A B=2^h$. Take $a\ge1,b\ge6$. The new output has $N=10(h+1)M$ bytes.

### The contiguous recipient

Move the last J in §213 to the start. Write $J_1,J_2$ for the two segments in that construction, each of h layers followed by one separator step. Use **ten** segments in order

$$
 J_1,\ J_2,\ \Pi,\ J_1,\ J_2,\ J\Pi^{-1}J,\ +1,\ I,\ I,\ I.
$$

Here I has all controls zero. The first six compose to the identity, the whole ten still increment. Thus the f trace from the same designated starting point is in order of x from 0 to M−1. Now $x=uB+r$ and J sends it to $J_b(r)A+J_a(u)$, writing $J_k$ with a subscript k for reversal on k bits when applied to an integer. So **contiguous** output group u contains the complete set of images of the local B-lane butterfly g, with
$$
            g=J_a(u)\oplus c,\qquad v=J_b(r).
$$
All $B$ input lane numbers v occur once within this group. The ordinary output reverses the whole trace. In particular the recipient groups are intervals of the actual output, at known addresses, independent of the messages and of c.

### Exactly one four-bit symbol per rank

Alternate bit letters (0,1) and (2,3) with layer depth, the same way in each segment. The ten additional separators are 4 through 13. In forming the row keys of §213, label the first d high bits of a lane by the corresponding pairs from layers $d-1,\ldots,0$. Then append the segment separator. Prepended keys are again exactly the receiving keys. At the leaves of each segment the order is lane order because the tags are the same for all those leaves. At depth zero the roots are last in the column. All keys, list lengths and ranks in the construction, including the primary $N-10M$, are fixed independently of the data. Single orbit follows exactly as before.

There is no RLE1 event, since no two successive emitted letters agree. Look instead at L. Its pieces are fixed strings of all ten distinct separators in cyclic order and adjacent pairs of a designated bit type, each with one of each letter. This follows because the depth-h keys for a given lane have the same h bit tags regardless of segment. All runs have length at most two. If the first position happens to be 0 it is followed by 1. Consequently the MTF/RLE2 stream has **one symbol per position**. A move of positive rank i uses code symbol $i+1$ and an isolated zero uses RUNA, symbol zero. A pair of equal letters in L cannot be an initial run of the initial stack head. At a pair the first positive rank or zero is determined by its orientation and the previous pair of its type, if any. In fact all previous *whole pairs* and separator strings between visits of this type move fixed sets of symbols. The second symbol belongs to the same test, and the whole pair again resets that type. At a separator use the same distinct-set reasoning, with no dependence on any pair orientations. This includes taking the initial stack into account on first use. Thus each token is a function of at most **two** switch values at fixed positions. A switch appears as a pair in $\Pi$ and a pair in the reflected segment. Each pair can affect MTF tokens just at itself and the next pair of its type.

All 14 letters occur. Use two identical full Huffman trees of 16 codewords, each of length 4, with constant selection of the first table in groups of 50. EOB is 15. Thus outside the checksums all fields are constants or fixed-size local functions. This is a statement of constructibility with fixed wires even at the original compressed source. No promise to have computed a rank histogram or a clock on behalf of the inverse.

### The checksum

Reserve g=0. In that one group choose zero local controls except for 32 pairs in the last local layer. These 32 free bits will suffice to make any desired CRC, for an explicit infinite progression of h and the indicated finite tests. First calculate the CRC when they are all zero. Only the images in the third through fifth segments need any settings of the short butterflies. The sixth exits to x itself. Within a segment all h bit values emitted are the low to high bits of the **output lane**. In particular once the result of $\Pi$ is known, every remaining word at that lane is known. From the source settings each group computes its own B images on a fixed network per group by sending the b-bit initial v through all b layers, switching on the control, with the known v then at its result number. To get the CRC contribution, that terminal knows both v and the result. With c fixed it therefore knows the text addresses and all the bytes of that lane. Use an arbitrary local function to compute its contribution to the linear part of the 32-bit CRC. XOR via a binary tree and apply the known length correction. This calculation before the switch settings go to the purported circuit uses $O(M b^2+M)$ bit capacity, bounded degree, with no change in graph as c varies.

Changing one free bit flips just the high bit of the $\Pi$ result on its two lanes. In $J_1$ this flips just the low bit of its result, by the mirror XOR rule. In $J_2$ the resulting reversal again has just its low bit flipped. All later segment results are unchanged. Put $L_*=10(h+1)$ and let $G=X^{32}+\texttt{0x04C11DB7}$ denote the ordinary polynomial generator over the two-element field, the hexadecimal integer denoting the low coefficients. In the f trace a flip of the low bit of byte i changes the final CRC by $X^{32+8i}\bmod G$, since i is the number of later bytes after reversal. Initial state and final complement cancel. Take pairs at consecutive local r positions $r=2j,2j+1$, for $0\le j<32$. They have been brought to an adjacent pair in the last local layer by the b−1 previous rotations, since v is reversed and all those controls are zero. The changes of the CRC are precisely
$$
  X^{32+8(L_*Bu_0+2(h+1)+h-1)}
  (1+X^{16}+X^{8(h+3)})(1+X^{8L_*})
  (X^{16L_*})^j
                 \pmod G ,
$$
where $u_0$ is the recipient of the reserved group. These contributions are additive even under simultaneous flips. The leading factor is a unit since G has constant coefficient one.

It suffices to check the 32 columns with the leading factor removed for independence. **No assumption of primitivity of G is needed.** Check once for e.g. h=12. Since X is invertible in a finite ring, it has finite positive order. All h congruent to 12 modulo this order have the same check. This gives arbitrarily large instances with b any suitable fraction of h. Solve the nonsingular 32-bit system, a fixed-size computation, and send the 32 free bits with the other controls. The second CRC is then the same prescribed constant because there is just one block. This also keeps the length of the compressed input fixed for all messages and all permutations considered.

The lower bound of §213 now uses $(A-1)B/2$ independent messages. Every other detail is unchanged up to constants including the source-side computation to set the CRC. There is no path length assumption on how the alleged circuit uses the syntax. It can exploit the entire restricted family and any internal consequences whatsoever.
