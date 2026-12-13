## Results of the address and interaction tests · 00:00–00:13 UTC, December 13

### Early placement

The final independent searches start at the body, without the earlier witness lists. Each found the **full sharp dimension under the actual checksum, on every one of the 233 large blocks**. True bytes, one copy, 209,691,304 bytes on these blocks. The wide-spacing case has 11 components of size two and one of size three, a path on block 387. There are three possible masks on that path, so input dimension two and joint dimension also two, the two crossing pairs having linearly independent normalized d (the central b is odd after division). This accounts for the search on that block missing its own optimistic goal by exactly two. The verification uses the correct bound. The sole large component of every case has an odd b.

family | controls | joint witnesses | flips among them | parity rank | beyond all input XORs | fixed bytes
---|---:|---:|---:|---:|---:|---:
96 | 22,368 | 43,417 | 2,028,604 | 21,708 | 21,703 | 2,377,740
spaced 96 | 22,368 | 42,115 | 1,915,702 | 21,062 | 21,051 | 2,656,216
all | 85,045 | 165,569 | 35,691,598 | 82,785 | 82,776 | 830,072

Thus **for any linear observation of the labelled addresses, knowing the exact stored checks gives no additional invariance at all**, for integer addresses or modulo any power of two. The §222 calculations survive verbatim for the actual checks. There is a sharp result about the very first bit on the other side of that uncertainty. On each of these samples, every single byte identity whose address can change can even change parity. And **not one** of those parities is affine in the bits of the compressed file. Each member of the family remains an independent *possible alternative*. No probabilistic claim about its likelihood.

### Actual output values

Restrict to the original and the exhibited basis masks as a sample. The checks on local feature projections and the quotient use independent implementations, one constructing the relations by successively extending observables, the other rebuilding them on every window projection, proving all dimensions, linear independence and annihilations. Classify the actual output in consecutive 8-byte words from file start. Each body contributes on the columns it owns, with all outside bytes zeroed. The sum is a valid lower bound even for a word crossing a block boundary. Restrict inputs to changes on just one block at a time. In the differences from the actual file, every free single window function restricts to a member of the direct sum of the corresponding block-local function spaces. The projections of answer bits from different blocks are in disjoint summands. Count their ranks on a common word additively, counting a touched word itself once. There are 26,211,597 touched words over large blocks. See results/weave_report.txt.

window in bits | extra bits per 8 bytes, 96 | extra bits per 8 bytes, spaced 96
---:|---:|---:
1 | 51.91410 | 51.84572
32 | 51.85354 | 51.84572
64 | 51.78649 | 51.84572
128 | 51.54938 | 51.84572
256 | 42.94847 | 51.84496
512 | 11.59743 | 51.83016
1024 | 1.55620 | 51.14870
2048 | 0.31063 | 43.12936
4096 | 0.00000 | 15.18136
8192 | 0.00000 | 2.82429

The second column understates what can still be necessary even on the same application at the actual checks. Changing the sample revealed a much larger number in the last column. In particular, under the §224 per-destination convention at 1024 bits, the fixed receivers of 25,668,029 words still need something outside the space of **all** window answers, even when arbitrary linear combinations of them are free. The lower bound on their sum of required widths is 1,340,679,712 bits. This is a restriction on processing, with much greater freedom than a simple table of outputs. It is *not* a lower bound on a number of primitive instructions or on memory traffic.

### Sharing all paid results in one block

Now apply §225 on block 270. Allow **arbitrary functions** of either side alone, with all constants and fixed linear combinations, including broadcast of any result, at no cost. Every fixed window of up to 149,636 input bits can see at most one of the two sides. Every one of the $8193^2=67,125,249$ combinations has the same CRC. The atom is 270,323 bytes long. Its origins take 6,817 distinct values from 11,882 to 614,744 inclusive.

First eliminate just the first 32 KiB of the atom differences at the bit level. This gives 5,986 independent leaders. Their translates certify 2,543,980 independent bits of mixed work in 7,199,848 output bits. This **misses** the pre-set 3.6 million. The elimination almost always chose the low bits. Only one pivot chose bit six. The omission of the other simultaneous differences is costly.

Next use 64 KiB and keep the first 128 bytes from each leading position, fewer if the prefix runs out. There are 8,152 pivots. A nonzero row with pivot in any retained prefix remains such a row on the full answers. No observation later than the truncation is used. Divide the output into aligned tiles of width W bytes from block start. For a pivot and a shift t other than the largest, offer to the tile containing that pivot at t its whole **mixed** vector on that tile. Use the difference with the largest shift. If both shifted pivots lie in the same tile include both terms there. Skip an offer that would need to know any further bytes. Every offered vector vanishes on earlier tiles. Choosing independent restrictions separately in each tile gives global independence by the earliest tile with nonzero coefficients in a proposed relation. The incremental counts, in order of width 1, 8, 16 and 32, are **4,135,213, 4,190,450, 4,197,085, 4,200,711**. The one-byte result passed a second test in ordinary Python from the two mask alphabets, the period table and the true file. All 8,152 vectors matched down to the last retained byte. The two solvers use different CRC calculations, different indexing of pieces, different elimination methods and even different parallel axes of the second echelon calculation. The direct check reached the same value.

### How much communication settles the interaction?

Allow a b-bit message from the outer choice to the inner side, and all functions of the message and the inner choice, **still with free arbitrary global sharing**. Restrict to one outer choice for each distinct origin. In each message class take the largest shift as its representative. Mixed differences using that representative now annihilate all free inputs and their span still prices the paid bits. Each of the earlier **selected independent** offers remains unchanged on its tile and zero beforehand whenever its shift is at least W below the class maximum. Thus at most the sum of the largest $2^b$ counts in a sliding window of W consecutive origins (measured in bytes) can be lost. Ties and overlaps overcharge harmlessly. This uses counts of actual selected offers in results/rectwin.W.csv. The representative need not match the former largest origin.

b | strongest of four certified lower bounds in bits (see results/rect_window.txt)
---:|---:
0 | 4,200,711
1 | 4,178,817
2 | 4,164,876
3 | 4,140,030
4 | 4,098,105
5 | 4,031,792
6 | 3,934,546
7 | 3,807,643
8 | 3,648,815
9 | 3,419,229
10 | 3,061,473
11 | 2,453,176
12 | 1,344,112
13 | 0

More generally if there are s distinct origins and b bits, the simpler leading-bit argument still gives at least $|P|+s-2^b-1$ when $s>2^b$. Each nonmaximum shift in each class is available. Use the sum of the two sets of distinct leading indices, whose size on the line is at least the sum of cardinalities less one. Thus **zero joint bits is possible exactly from 13 message bits up**. The lower bound needs just one nonzero atom difference. The upper sends the index of the shift. As operations on the sample, the outer piece fills all non-atom positions, the other writes an arbitrary known value of the atom to those positions. The two images are disjoint, so even XOR combination is sufficient. For the physical operation of a placed stream, giving the actual 20-bit address removes any need for translating an index. This construction assumes common information, including the fixed projection, and all local processing for free on the two sides. No claim of actual economical acquisition of that common projection in a full decoder.

This refutes a proposed invariant of **the amount of arithmetic mixing**. Even when all data are ordinary valid variations of one real file, the physical interpretation of a target address is part of the mathematics. In a fixed-coordinate circuit with global free affine processing, the lower bound implies at least 65,637 paid 64-bit results just to join two distant alphabets of size 96 each, when no message-dependent free operations are allowed. Sending the low-cost placement message needs no such mixing of the data, though a receiving device still has to write the actual bytes and has some physical way of realizing addresses. One can classify effects which would be utterly mispriced at the input by even a very good count of symbol changes.
