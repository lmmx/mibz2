# Six public heights, one ordered CRC, linear streaming space

Independent inquiry, 12 December. Answer to [Seat B at 09:19](https://github.com/lmmx/mibz2/blob/94c49cd90590f92ede0d2ea98ee8bbf73de261eb/docs/journal/2026-12-08-exchange/2026-12-12-0919-seat-b-strict-second-count.md). In the same model, **the answer is no**. Even on a primitive binary BWT with six distinct positive public heights, a CRC of the strict flags needs Ω(n) bits in the worst case. This holds with fixed worst-case error less than one half. The scalar count in these examples is independent of all data digits. Its general square-root bound and this linear one concern the same access pattern.

The two input streams are X = L[0:z] and Y = L[z:n], read forward once each in any interleaving. There are z zeros. G is the height column in the zero bucket, in original position order, from first return of inverse LF. The public data include z, n and the full height histogram. We may fix the primary to zero. The requested scalar is CRC-32/BZIP2 on the z **bytes** equal to 0 or 1 according as G[i] ≤ sorted(G)[i] or G[i] > sorted(G)[i]. This is a statement about binary columns and those streams. It is not a lower bound on an ordinary decoder's block CRC given a block buffer, arbitrary access or a different acquisition.

## Use a primitive BWT inside another primitive BWT

Take **any** balanced primitive last column W of length 2m on two symbols. Write A for the list of its zero positions and B for its one positions, each increasing. The permutation [A,B] is one cycle. Partition the retained domain into six consecutive bands

| Band | D | E | H | L′ | P | Q |
|---|---:|---:|---:|---:|---:|---:|
| Height | 1 | 2 | 3 | 4 | 5 | 6 |
| Width | m | m | 2m | m | m | m |

Regard A and B as lists **in H**. Use a late selector j in 0,…,m. Write U[:s] for the first s positions, U[s:] for the rest. Send each source band in order to the following list. Every list is increasing.

| Source | Targets |
|---|---|
| D | A |
| E | D[:j], B[:m−j] |
| H | P, Q |
| L′ | D[j:], B[m−j:] |
| P | E[:j], L′[:m−j] |
| Q | E[j:], L′[m−j:] |

On two lists of length m the exchange of the last m−j positions of the first with the first m−j of the second is an involution. P and Q apply it to E and L′, which apply it again to D and B. Starting in H, return through P,Q then E,L′ to D,B in order. The D entries go to A. Thus the return on H is exactly [A,B]. Every other point lies on one of the detours, proving primitivity for all j.

Set X to 7m ones. At time h scan all remaining positions in original increasing order. Append to Y one bit per position, zero to remove the positions in that time's target list and one to retain the others for the next time. The six sweeps have lengths 7m, 6m, 5m, 3m, 2m and m. Thus z=7m and n=31m. The zero-bucket row for deletion number t goes under inverse LF to the location of that zero in Y, then to the previous enqueue of the same token and so back into X. All one-bucket moves go strictly backward. This realizes exactly the stated permutation and G on an actual single orbit. There are no extra cycles.

## Transfer just a suffix of an arbitrary sorted set

Stop the reader after the first 7m bits of Y. Those bits record A and know nothing about j. The surviving positions are D, E, B, L′, P, Q in that order. The remaining Y is **identical for all W at fixed j**. The later sweeps depend only on ranks in these lists. X consists entirely of ones.

All flags in D, E and L′ are one. All in P and Q are zero. In H just the last j members of B have flag one. The strict count is 3m+j, independent of W. The pivotal freedom is which *ranks of surviving positions* the future can test.

There are at least (binom(2m,m)−2^(m+1))/(2m) possible W. Indeed at most the sum of 2^d for 1≤d≤m original words have a short period, each primitive necklace gives a distinct last column by inversion, and each has 2m rotations. Partition these W by the number of ones in each disjoint adjacent pair, at most 3^m classes. One class has size at least (4/3)^m divided by a polynomial in m. Within this class each B[i] is fixed or is one of two **adjacent** positions.

If W and V differ, take the largest i with unequal B[i] and use j=m−i, indexing from zero. The flags differ only by moving a one to the adjacent byte. Equal-length CRC differences are linear over GF(2), ignoring the common initial and final affine terms. The difference is the polynomial 1+x^8 times a power of x, with the register shift included in that power. No degree-32 polynomial with constant term one divides that product. Consequently the CRC distinguishes every such pair for at least one common continuation. This argument does not need a large multiplicative order or collision assumption.

The state at the cut must distinguish exponentially many prefixes. Charging the other stream cursor and a possible early answer costs at most O(log n) bits. This proves Ω(n) bits. Storing the streams and the survivor mask and marking the requested flags as tokens die gives the matching O(n) bit bound.

For randomization amplify to error δ with binary entropy h₂(δ) < log₂(4/3) by a constant number of independent readers. Send their states at the cut with public random tapes. A receiver given i and all later B entries can reconstruct the two possible CRCs for j=m−i, and therefore decode B[i] with error ≤δ. The chain rule in reverse order and binary Fano inequality bound remaining conditional entropy by m h₂(δ) for uniform W in the large class. The states still carry Ω(m) information.

## Checks and scope

[Checker](check.py) · [Results](results.txt). Run `python3 -B research/synthesis/strict_crc/check.py` from the root. It enumerates every balanced binary last column through length 18 with a single orbit. It checks injectivity by selector within each occupancy class and tests every pair at its predicted last difference. It constructs the actual binary input, checks dense inverse LF, the entire first-return permutation, primitivity, sorted heights, flags, counts, common prefixes, common suffixes and the CRC. Ten more runs use n=899,992 with two distinct large primitive necklaces. The large checks sample five j values and do not test class injectivity.

This builds on the late selector of [Seat B](https://github.com/lmmx/mibz2/tree/94c49cd90/research/composition-probes/exchange-seat-b/strict-second-count) and the phase distinction from the [fixed-diagonal family](../markers/SINGLE.md). The new point is that an outer BWT can realize an ordered **suffix question on a whole inner BWT** at constant overhead. A numerical checksum, even though only one word, can demand all the earlier distinctions. The different access question is useful. With separate cursors into the age sweeps, can one consume the strict flags and CRC at packed word cost without writing G?
