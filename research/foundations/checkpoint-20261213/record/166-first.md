# Computing the first byte of a whole primitive file · 20:07–20:19

Here is the lift missing from §164. We have a P, Q, R region of $50J$ symbols, with J fixed, followed by the variable symbol 5 or 4 under S and a fixed EOB, as in §165. In that region pulses are A and fillers are 2. The only dependence on inputs is the exact location of some isolated ones in the bit tape, or alternatively some unary selectors. At this point the argument is still just about syntax. The next steps ensure an actual primitive cyclic output beginning with the program answer, with correct checksums that are the same under all choices. It is important not to *describe* a suitable compressed input using the answer.

### A bank of low pairs

Set $m=25J+1$. Prepare m positions each containing a pair of low values, 3 and 4. They will be entries of L in marker order. Use the fixed orientation 34 for the first pair. Every subsequent pair corresponds to two of the fifty-at-a-time symbols. Symbol 2 flips the top of the MTF list between those values. A at an even token position duplicates the current front once. All odd positions are symbol 2. Thus each pair is either 34 or 43. Its orientation bit is the parity of the pulses through the start of that pair. In particular the xor over all m orientations gets a contribution $(25J-i/2)\bmod 2$ from A at index i (starting at zero inside the P,Q,R region). Paired pulses in §165 contribute zero together. The unmatched pulse is at $50q$ in case 0 or $50q-6$ in case 1. Its two extra companions in case 1 are at $50J-4,50J-2$. Therefore the overall xor is the **fixed** bit $e=(J-q)\bmod 2$.

### Permutation determined on low rows before any high words are chosen

In a circular output every low letter (0 through 4) will be followed by a high word. Each high word occurs once as a named part, beginning with a marker from 249 through 253 used nowhere else. All other high letters are 5 through 248. High words in increasing lexicographic order and their preceding letters in the text are

word | marker | L at the marker
:---|---:|:---
$H_0$ | 249 | 0
$H_1$ | 250 | 2
$H_2$ | 251 | 1
$B_{g,j}$ for $0\le g<m,\ j=0,1$ | 252 | the m oriented pairs
$H_3$ | 253 | 0 or 2 according to case 0 or 1

B words are strictly ordered by (g,j). The low letters are ranked by value and then by their following high word. First four ranks are lows 0,1,2 belonging to the H words, with one repetition. After these, rank the bulk by bit $s=\text{low}-3$, then g. In other words the successor of a bulk rank (g,s) is its high slot $(g,j=s\oplus b_g)$ for orientation bit $b_g$. Give each high word a **fixed** next low rank. For a bulk slot normally use $(g+1,j)$ with g taken cyclically and, at the wrap only, xor $e\oplus1$ into j. A full traversal of groups then exchanges the bit unconditionally. This is one cycle over all bulk low ranks. Break it immediately before $(0,0)$. The ending high slot is fixed, namely $(m-1,e\oplus1)$.

For the H words start the two texts with the respective prefixes
$$
 0H_3\ 0H_0\ 1H_2\ 2H_1,
 \qquad
 1H_2\ 2H_3\ 0H_0\ 2H_1 .
$$
In both, low ranks after $H_0,H_2,H_3$ are 2,3,0 respectively. After $H_1$ append the bulk traversal starting at $(0,0)$. After the fixed final bulk slot return cyclically to **rank 1**, the primary of both texts. Thus all high words lead to fixed low ranks. We have a single cycle with all low ranks and high words present exactly once. The unique H markers give primitivity.

The entire order of high rows is fixed. Compare high suffixes to first difference or the first low. If both reach low simultaneously use their fixed following low ranks. Those ranks are unique per high word. The L entries at all low rows are fixed by their unique preceding high word. Thus all dependence on the variable pulses in L resides in the displayed marker cells. The high-prefix part of L can be constructed by comparing known suffixes and following ranks without evaluating a single switch. The primary is fixed yet the first output byte is 0 or 1. The small histogram change is real. Changing the order of otherwise fixed counts would not achieve this.

### Actual lengths and checksums

Make $H_0,H_2,H_3$ of length 511 with bodies alternating 107 and 108. Change 32 low bits of $H_2$ starting at offset 300, using alternating bases 116,118. Make the CRC of the two H prefixes equal. The binary system has rank 32, directly checked. The separation is 1,024 bytes, so the common displacement factor $1+x^{8192}$ is invertible modulo the bzip2 polynomial. The map using those consecutive byte positions has full rank as in §145. Any common $H_1$ following the identical last low preserves equality.

Let a B word contain its marker then its slot number in a fixed width of base 64, alternating two disjoint alphabets in 111 through 238 on consecutive digits. Append seven adjustable bytes, each with five free low bits, using bases alternating 128 and 160. Solve to make the CRC of the word **with the next low** zero. This linear map also has rank 32 as verified by elimination. For the last slot one may do this with 3 even though it will end the text, since that slot always comes last. All complete B chunks have a common length and hence the same affine action on the CRC register. The suffix starts with 3, then the complete chunks in some order, then the fixed final word. Therefore the entire CRC is constant and can be computed on a reference ordering independent of every variable. These choices also exclude four equal consecutive bytes, so RLE1 makes no change.

### Exact selector alignment at a constant cost

For $t=0,\ldots,49$ let $H_1$ after marker 250 contain
* 109,105, then $A_i=5+i$ for $0\le i<50$ in order,
* $D_i=55+i$ for $0\le i<50$ in order, inserting another $A_i$ immediately after $D_i$ for $i<t$,
* 106 then 107 through 248 in order.

This supplies all remaining alphabet values. It changes the ordinary entropy count before the two-cursor region by **exactly t** compared with t=0. Indeed 105 and 106 are unique guards, so the relative order and predecessor letters of all other rows outside the guarded region stay fixed. The interior consists of the consecutive rank sets headed by A and D. Predecessors at $A_i$ are the preceding A or the guard, possibly also $D_i$. At $D_i$ they are the last A if $i=0$, otherwise $D_{i-1}$ or $A_{i-1}$. All adjacent ranks in this interval have distinct predecessors, including either side of the join of A's to D's. Neither exterior neighbour matches. The last low row has a high predecessor outside these ranges and the next row starts at 105, with predecessor 109. Thus each extra occurrence costs a positive move, independent of the exact ranks. No code length assumption has been used in this *number of symbols* argument. The patch of $H_2$ is common to all t since $H_1$ is a common suffix of the two prefixes.

Encode the fixed L row prefix through the first pair using a fifth table N of 256 codes of length eight. Choose t to make the entropy count there divisible by fifty. Before that first pair the last three L entries are 0,2,1 and every earlier one is high. Thus the MTF order after the pair begins $(4,3,1,2,0)$. Only the first two names can change in the P,Q,R part. The terminal low 0 or 2 consequently needs entropy symbol 5 or 4 respectively, as supplied exactly by the S construction. The end code, block CRC, stream CRC and padding are fixed. All selectors can be generated from their specified table choices. The full MTF/RLE2 symbol count and answer length in bytes are independent of the input. The final two letters 0 or 2 are alternatives for **one** L position, not a choice of primary field.

One may determine the entire fixed prefix by taking any orientations with first straight and xor e, case 0, computing its BWT and the entropy count at t=0, then recomputing at the desired t. No advice depending on variable inputs. The B words and prefix cost $O(m\log(m+2))$ ordinary bytes, hence polynomial size under §165. For a logspace uniform construction, use repeated comparisons of known high suffixes, including following low ranks. The calibration, CRC, MTF recoding, selector packing and pulse-address arithmetic need only logarithmic workspace. One can additionally run a nominal program on constants without using the actual setting.

### Class and scope

The upper bound is even direct. On valid scaled inputs one logarithmic-space pass with finite tables, the two cursors and MTF, digit counters and a fixed number of histogram entries determines the first byte by rank of the primary. Use the histogram of pre-RLE1 bytes, undoing randomization on the first emitted byte if needed (the construction itself uses none). In particular the first byte is preserved by expanding a legal RLE1 stream. §146's general simulation supplies a more conservative upper bound as well.

Thus the first-byte decision is L-complete under logspace-uniform projections in the naturally scaled nonrandomized model (and L/poly-complete under nonuniform projections with that convention). Only numerical fields and capacities need scale, with a polynomial block cap. Even the **pre-inverse** question whether there is a second zero in the histogram can express the full computation. No claim about a fixed 900,000-byte cap as an asymptotic family. This observation should discourage treating the scan in general as a fixed-width control followed by a uniquely hard inversion. It gives no quantitative lower bound for the i9 or the actual bit patterns on the pin.
