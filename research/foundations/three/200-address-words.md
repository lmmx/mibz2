# A word spelled between addresses · 22:20–22:23

The important question after §199 is whether the dependence of a mathematical answer on **which address** asks for it can eliminate most of the actual cost of interpreting a word. The comparison groups were far too rare. Can *all* three-byte labels and links fit in a single 32-bit answer, with one familiar mask on the link path and just a few shifts on the spelling path? No dictionary, dispersed header, extra load, comparison, changing line or auxiliary controller.

An instance has m logical positions, a permutation P, and a label $w_x$ on the edge from x to $P(x)$. For D's case take a width of one to three plus that many symbols, an alphabet of 16,843,008 possibilities. Encode in 25 bits by using a flag for short words and a stop bit above the payload of a short word. An exactly three-byte label could use just 24 bits. At position X, a p-bit address, the low p bits of its single loaded word Y are the next address, the high $q=32-p$ are payload. Require $w_x$ to be recoverable from X and Y. Assign every position a t-bit colour C(x) in the low t bits of its address X. Each colour has capacity $2^{p-t}$. Given colours meeting capacity, placement is a simple count and increment per colour. No chronological order required even for writing the completed table.

### A shift with no global solution cost

Take $t=1+25-q$ for a 25-bit code. Give each edge one free bit $u_x$ and put
$$
 d_x=u_x+2\lfloor w_x/2^q\rfloor,\qquad
 C(x)=d_x\oplus(2C(P(x))\bmod 2^t).
$$
Here Y's high q bits carry $w_x\bmod 2^q$. The question of a cycle boundary condition vanishes. The shift operator is **nilpotent** after t shifts, so there is exactly one solution for any inputs, even on short cycles
$$
 C(x)=\bigoplus_{j=0}^{t-1} 2^j d_{P^j(x)}\pmod{2^t}.
$$
Read the high part of the label by shifting X right one, XOR with Y, keep the low t−1 bits. The rest is already in Y. This is an operation on **positions and values**, with no lookup outside that one loaded word. Each word participates in recovering the adjacent word too. The old address was available anyway. Even every comparison line could be discarded. Changing P to any power works with exactly the same formula and the original one-edge labels.

The free bits are a second construction. For independent fair bits on positions in cycles of length ≥t, the colour at each position is uniform, since the ith bit is that of $u_{P^i(x)}$ plus known data. The dependencies between nearby positions do matter. Each colour is an occurrence count for possibly different specified t-bit words on overlapping positions of a fair tape. Try p=19, q=13, t=13 on the real programs. Capacity 64, mean about 37.6 for a large block. For p=20, q=12, t=14 capacity still 64 and mean about half. For very short cycles the claim of uniformity does not hold. The actual packet sizes and placement failure conditions must be tested, with a physical comparison on success. There is also a genuine issue of acquiring all the colours economically. The finite radius may still make that too expensive. Try not to commit to a naive iteration.

A possible refutation would be that a local decoder simple enough to beat today's receiver can only be acquired by an entire exposed orbit, or requires an occupancy so low that the old costs are simply recreated by placement. A successful response would have to lower both setup and critical read cost. The first question concerns mathematical feasibility at all.
