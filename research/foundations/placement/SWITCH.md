# A whole valid file as a switch program

It is easy to find a hard computation inside a decoder if allowed to specify what the decoder has to compute. It may be irrelevant. Ask just one ordinary **output bit**. Require primitive circular input, fixed primary, no randomization, true move list, true Huffman payload and selectors and true CRCs, including in the information given ahead of time. Can arbitrary computations still be presented as independent choices of bits? The argument with [movable words](../lastbit/README.md) has a substantial extension.

## Positions of the switches

Use groups g, two slots j=0,1 in each. The unknown in each group is $b_g$ in {0,1}. Some groups are permanently straight. A fixed bijection r from all slots to incoming ports $(g',s')$ provides the wires of the network. Starting from $(g,s)$ follow
$$
 (g,s)\longrightarrow(g,j=s\mathbin{\rm xor} b_g)
               \longrightarrow r(g,j)=(g',s').
$$
The first arrow goes to a slot. Require that the map back to incoming ports has just one cycle. We will ensure this *independently of the variables*. Choose an order on the groups, unrelated to the computation order. Require a straight group first and at least one straight group after every variable group.

For each slot prepare a high word $H_{g,j}$ over bytes 2 through 253 with a common initial marker 253 appearing only there. These words have fixed common length and are strictly ordered lexicographically by (g,j). In the circular text put
$$
       H_{g,j}\ s'
$$
for each visited slot, in visit order. This s' is the **next** incoming port number, fixed by r. Thus each whole chunk is fixed. The only variable is the order. Take the primary at one fixed marker. The words are unique so the text is primitive.

The ranks of rows starting with low symbols are ordered by (s,g), since each group occurs once after each s and its slot markers sort by g first. For any two rows starting in high words, compare through the first difference or first low. If both reach low together use the fixed order of their successor rows $(s',g')$ from r. Hence the order of **all** rotations is specified by the skeleton, before the choices. In particular all L entries are fixed except the final marker interval. At a low row we know the preceding slot by r. In that final interval the group supplies exactly
$$
      (b_g,1-b_g).
$$
The primary, alphabet histogram and total length do not vary. No arrangement of the lanes needs to be guessed.

## Header and variable payload

Make the high words avoid four equal consecutive bytes and include the whole high alphabet between them. To achieve a common CRC for the chunks one may append 32 consecutive bytes alternating between 92 and 96 with their low bits free, separated from neighboring high text by fixed guards. Their effects on the 32-bit CRC are linearly independent. Indeed up to an invertible shift they are powers $x^{8i}$ for $0\le i<32$ modulo the CRC polynomial $P=x^{32}+\cdots+1$. Rank 32 is checked by direct elimination in switchfile.py. Solve for any constant target including zero. Encode the identifier before the patch with alternating alphabets for consecutive digits. All changes are independent of the b's. The CRC update on an arbitrary initial register for every chunk is the same affine map, since the linear part depends only on length. Therefore CRC of a whole lap is constant. There is no RLE1 action. This preserves the validity of the full representation, including its **last** bits.

Take all 254 byte values and two identical complete Huffman tables with 256 codes of length eight. The prefix of the MTF payload before the marker interval uses only highs. After the first pair of lows both lows are at the front, top the most recently used. A variable pair follows 01. The 4 entropy symbols for it and the following 01 are
$$
  (2,2,2,2)\quad\text{or}\quad(0,2,0,2).
$$
Here symbol 0 is one RUNA for a single repeated front, 2 is positive rank one. There is never a longer streak. The same stack is restored. Hence a setting is communicated by exactly **two specified compressed bits**, in a fixed-length block, with no propagation of the input encoding obligation. All remaining compressed bits are fixed, including selectors, EOB and checksums. Flipping a setting does not necessarily preserve the circuit promise by itself. The actual stream families below only vary settings in combinations that preserve it.

## Any reversible switch schedule

Use W even lanes, indexed by pair g within a layer and port s. In each layer the disjoint switches act and are followed by one fixed permutation of lanes. This realizes any desired single conditional transposition by fixed relabeling. Include enough straight layers for the spacing condition. Run the program, a fixed observation layer, then its inverse using the same variables in reverse, undoing fixed wiring before undoing its switches. Add a fixed layer advancing the original lane by one modulo W before the next pass. Thus there is a single lap through all W lanes and all layers. Make the primary at a fixed slot sending lane zero to the initial layer of the first pass. To observe whether a computed lane belongs to a specified balanced subset use a fixed permutation sending just that subset to port 1 before the observation layer and undo it afterwards. The bit is the **low byte at one specified text offset**, independent of all settings. Extra lanes suffice to balance any subset. Padding or inverse layers do not need variable bits if they only do fixed wiring.

This gives a file encoding of any polynomial-size permutation branching program, with one projection per input-dependent compressed bit (a constant, variable or negation). An individual switch request and its reflected copy together change **four** bits. The definition of a branching program permits reading an input bit more than once. In a program with t switches including padding the text uses $O(t\log t)$ bytes for ordinary identifiers, and the compressed file at most that many up to a constant factor. Below I use an actual finite construction as a check on every restriction. The asymptotic statement refers to one naturally scaled block with the length bound increased and header counters, including primary and selector count, made wide enough. No conclusion about an infinite sequence of single standard BZh9 blocks is intended.
