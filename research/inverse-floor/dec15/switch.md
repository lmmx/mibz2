# A future address can cost many more observations than it contains bits

Draft 12:25 UTC. Let k > t ≥ 1, N=2^(k−1). State x is a k-bit
rank. At each (k−1)-bit vertex u there is one switch f(u). The two
positions L[2u+b] are b xor f(u). Thus Ψ(a,u)=(u,a xor f(u)).
Over independent bits f, at least a 2^(−k) fraction give one cycle,
by the binary de Bruijn count 2^(N−k). A one-cycle switch table really
is a BWT column. The first k letters starting at x are x's bits.
Consequently rotations have the indicated sorted order.

For the s=2^(k−t−1) fixed starts x_i = 0^t 1 i with i a fixed-length
binary id, demand just Ψ^t(x_i), or equivalently their t letters after
the first k. At depth j from 0 through t−1 the switch name is
0^(t−1−j) 1 i b₁…bⱼ. All s complete decision trees are disjoint,
and their levels are disjoint. The first 1 marks the level. Sequential
access needs just t switches per start.

For a fixed set of q switches, even with arbitrary postprocessing, the
probability of predicting one path exactly on independent switches is
at most (q+1)/2^t, where q counts only observations in its tree. To see
this, let p₀,p₁ be the best conditional success probabilities in the
two children given their observations. Each is ≥ 2^(1−t). If observed,
the root selects a child uniformly, independently of both. If hidden,
success is at most max(p₀,p₁)/2 ≤ (p₀+p₁−2^(1−t))/2. Take expectations
and induct, starting with a trivial leaf. For the observed-root case use
q=q₀+q₁+1, for the hidden case use q=q₀+q₁.

The joint posterior factorises across trees, so exact joint prediction
is bounded by the product of these bounds, at most
((1+q/s)/2^t)^s for q total positions (AM-GM). Arbitrary B advice bits,
even choosing observation positions and predictors, buy at most 2^B
times that by union bound. Covering the single-cycle columns forces
**q ≥ s (2^(t−(k+B)/s)−1)**. Negative bounds give nothing.

## Arbitrary rounds

With r nonempty rounds of observation replace the bound by

**q ≥ r s ( 2^((t−(k+B)/s)/r) − 1 ).**

Proof. Fix one advice value and run on independent fair switches, truncating
to the alleged worst-case budget on bad inputs too. At a round boundary
condition on an observed transcript. Each current posterior path has its
own mass, unobserved switches are still independent, and posterior path
distributions across trees factor. Let M be the current maximum mass in a
particular tree. A batch of a new switches multiplies M in expectation by
at most a+1. Indeed, a consistent path through h new observations gains a
factor 2^h. Bound the expected maximum of these factors over surviving
paths by induction on the tree. An already known root takes one child.
A newly observed root takes twice one of the two child maxima, uniformly
and independently of the child answers. Its expected factor is bounded by
(a₀+1)+(a₁+1)=a+1. A still unknown root takes the larger maximum, bounded
by the sum minus 1 since each surviving maximum is at least 1. This gives
the same bound, with no assumption of equal prior masses.

Across the s trees the conditional maxima multiply. A batch of b new
switches has expected factor at most (1+b/s)^s. Induct on the remaining
rounds and budget, maximising over the first batch size b, since after it
there are at most q−b observations left for every outcome. AM-GM gives
(1+q/(rs))^(rs) in total. Prior joint mass 2^(−st), then use the same
union bound and legal fraction. For r dividing t, querying each full tree
of depth t/r from the current address in each round costs
rs(2^(t/r)−1). The converse nearly matches this. Randomness with
zero error and a worst-case bound can be fixed on this finite family.

## A real compressed family

Use primary 1 and symbols 0 and 1. A single cycle includes
10^(k−1) → 0^k → 0^(k−1)1. Thus the last two raw bytes are 1 and 0,
ruling out a terminal RLE1 quartet. The raw stream is a valid input
to the bzip2 RLE1 decoder, with zero and one as counts. No canonical
compressor convention is necessary. These are decoder inputs.

Binary MTF is a difference from the current front. For pair i, the
second rank is always one. The first is g₀=f₀ at the start and
gᵢ=1 xor fᵢ₋₁ xor fᵢ thereafter. Zeros are isolated, hence only
RUNA and the rank-one symbol occur before EOB. Choose two identical
length-2 canonical tables. Every pair now occupies four bits, gᵢ010.
Each observed g costs at most two f queries, no extra round. A 64-bit
contiguous input observation, even unaligned, costs at most 17 f
queries. All header and EOB data are fixed except for the 32-bit CRC,
duplicated in the single-block footer. Include that in B.

Conversely fᵢ = (i mod 2) xor parity(g₀…gᵢ). One bit per 64-bit input
word, compiled during the check of the fixed nibble bits, makes fᵢ
available from one word and its sparse parity. The last k raw bytes,
packed as bits, are the current rank. They directly select both loads
for the next transition. The feedback register is updated before RLE1,
even when a zero count emits nothing. No LF array, visited set, decoded
L, command dictionary, placed intervals or precomputed future addresses.
