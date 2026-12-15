# The information that must enter a part of an answer · 23:08–23:12

The conditional separation is strong but deliberately prices **every** fixed operand option. What remains if arbitrary adaptive communication, coding and movement are allowed, at the price of crossing a real cut? Here is an unconditional result for the family of §215. Its central point is that even the *initial placements* need not be literal.

Let $D=A d$ where $d=kQ/2$. Take D independent fair message bits, grouped as $X_0,\ldots,X_{A-1}$ of d bits each. These and an independent uniform a-bit c generate a completely valid compressed input, of fixed length, constant CRC and other fixed fields. Let the prescribed output groups u be allocated to sites. By §215, a site which has to produce the whole output group u must collectively know $X_{J_a(u)\oplus c}$. We may supply c to all sites for free.

The initial state at each site may be an arbitrary function of **all** X before learning c. This includes arbitrary linearly or nonlinearly coded caches. It also covers fixed placements of the actual bits of the file, even though some depend on c. By the affine observation in §215 every such bit becomes independent of c on subtracting its known c-dependent constant. In particular one can admit the file at the specified sites without paying even for this transformation. Fixed code, layout and public information are free. If a site learns new information depending on X by observing a data-dependent placement **after** c is available, this has to count as communication, including choices of address, time or silence if informative.

Take any set of sites U. Let F be the fraction of whole output groups assigned inside U and let Z be their collective initial state. Use the complete observation entering U, including anything learnt by observing the outside. Assume this observation can be recorded by a conditionally prefix-free description given c and Z, with expected bit cost W. An input-independent schedule with fixed-capacity links qualifies automatically. More generally one can just price its conditional entropy. Allow arbitrary free local computation and arbitrary communication internal to U. Then
$$
                     W\ \ge\ F\,(D-H(Z)).
$$
One can replace $D-H(Z)$ by the sharper $H(X\mid Z)$.

**Proof.** Give the sites shared randomness for free, conditioning throughout on any such random choices independent of X and c. For a fixed c, the required set of group indices is E. By zero-error reconstruction the entering information has entropy at least $H(X_E\mid Z)$. In the chain rule for the latter condition also on every earlier indexed group, not just the earlier required ones. The result is at least $\sum_{i\in E}H(X_i\mid X_{<i},Z)$. Each index is required with probability F, so averaging gives the claimed result. This entropy argument works for a receiver that emits the answer progressively and immediately forgets its earlier output. Its whole output transcript is a function of Z, c and its entering observation.

### Several cuts charge simultaneously

For K equal domains each owning $A/K$ output groups, with collective prior states $Z_j$, sum the inequalities. Total expected entering information across them is at least
$$
                 D - \frac1K\sum_j H(Z_j).
$$
So even with arbitrary coded placement of total entropy budget $\rho D$, at least $(1-\rho/K)D$ must enter. If $1\le\rho\le K$ is integral this is exact for the abstract placement question on these files. Assign each group of messages to any $\rho$ distinct domains. After c is known send each missing message group straight to its receiver. A domain with its required groups can synthesize all its own output, since the CRC adjustment is public and the other groups are irrelevant to its images. With unrestricted local computation this attains equality. The initial *knowledge* of the messages is granted in this upper bound. It is distinct from their acquisition from raw bits. When charging a fixed original file layout, the sum of entropies is bounded by its size and also by the total number of different underlying message bits represented in each domain, summed over the domains.

Now put one contiguous recipient u at each leaf of a binary tree of depth a. A transfer pays one bit per edge traversed and direction. A fixed schedule and even an adaptive procedure with complete border transcripts priced as above are covered. At depth t sum the incoming costs over all $2^t$ equal subtrees. For the entire computation the corresponding edges at all these depths are disjoint. If the sum of initial state entropies at leaves is at most $\rho D$, with no uncharged internal information, the expected total cost is at least
$$
              D \sum_{t=1}^a (1-\rho/2^t)_+ .
$$
The same single distribution gives all these lower bounds. For fixed replication and $a,k$ both proportional to h this is $\Omega(N\log N)$ **bit-edge uses**, including on the actual family of scaled compressed files with fixed primary, full CRC and single output, even with arbitrary coding and without a network-coding conjecture. Fixed single-copy bit placement has bounded replication on the asymptotic family since the compressed size is $O(N)$ and $D=\Theta(N)$. A trivial collection to the root and delivery of each answer bit to the required leaf is a matching order upper bound. Control traversal overhead and local work are not charged. The same proof works for any prescribed family of nested ownerships of whole output groups, or a weighted sum of allowed cut metrics. Arbitrary unit-cost direct communication between any two addresses does not pay this metric.

The obligations are therefore not conserved across all organisations. A factor of order log N in this geometry can come solely from insisting that many places actually receive their output. With one receiver holding the whole file there is no such lower bound on communication. With a free change of initial placement after c, assign each site exactly its eventual group and the bound fails. Charging a common transmission once even when it enters multiple subtrees also changes the question. The cut result is about information *at its use*, regardless of the number of arithmetic operations performed on it.

### Exact costs of every tree cut without replication

A sharper conclusion holds for $\rho=1$. Apply the same argument to the complementary domains at each depth t. Each leaf belongs to $K-1$ of those complements, $K=2^t$. Thus the sum of the state entropies there is at most $(K-1)D$. Their total incoming lower bound, which now uses just the **upward** direction of these edges, is at least $(1-1/K)(KD-(K-1)D)=(1-1/K)D$. The exact minimum expected distance charge with this setup grant is therefore
$$
               2D\,(a-1+2^{-a}).
$$
For the upper bound take one copy of each message at a fixed leaf. Send it directly along the tree to its recipient after c. Every depth contributes exactly this expected cost while the receiver uses no other group's messages. Even adaptive nonlinear coding cannot improve it. This conclusion needs all initially stored entropies together at most D, a materially stronger premise than a single copy of the **compressed file**, which has redundant bits. For $1<\rho$ the incoming estimate alone need not be sharp for all tree edges at once.
