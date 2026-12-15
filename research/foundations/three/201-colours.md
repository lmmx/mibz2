# Distributed spare bits · 22:23–22:25

There are seven spare bits, not just one. Use h of them in $u_x$, and $7-h$ for the *ordinal* within the assigned class. Take $t=25-q+h$, capacity $2^{7-h}$ and
$$
 C(x)=(u_x+2^h B_x)\oplus (2^h C(P(x))\bmod 2^t), \quad B_x=w_x\gg q.
$$
The solution now depends on exactly $\lceil t/h\rceil$ successive positions, e.g. five when p=19, h=3, four at h=4, three at h=6. Single mask and XOR plus shifts still recover the upper label. Large h can give a much cheaper acquisition but then capacity is much tighter. The free bits need not be independent. Change one and it XOR-translates that position and a bounded predecessor chain. We can aim to repair only an occasional overload in the random version. A total of $2^p$ possible placement slots, capacity for at least $2^{19}$ ordinals of which only about 308,000 needed. The question is local feasibility.

First test occupancy with one deterministic pseudo-random seed, based on native slot identities with no relation to chronology. Charge arbitrary positions in an overloaded bin at one per excess. Then test a simple local repair. For each offending visit x, consider changing just its own h bits, recomputing colours affected. A monotonic move has the property that the total excess strictly falls. A sufficient condition is that every new destination has room even after all the moves into it. Try the other choices in circular order. The affected positions are adjacent on a *powered* orbit and may wrap. Short cycles may cause contributions to the same position more than once. Combine by XOR before testing capacity.

The cost to repair cannot be waved away. I am using the chronological list for the first experiment to see whether a mathematical assignment is possible. An actual constructor should deal with the powers of the abstract functional graph, or go directly from an inverse representation. Small numbers of repairs also admit a list of the affected endpoints by side scans. If this becomes essentially a hard matching problem at these widths, the extra shifts can be reconsidered.
