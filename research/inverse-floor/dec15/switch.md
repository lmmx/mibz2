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

### Why the legal fraction is exact

Use the order k−1 binary de Bruijn graph with N vertices and the k-bit
states as its labelled arcs. A transition table that gives one cycle is
an Euler tour with a particular starting arc fixed. Last exits outside
the root form an arborescence toward the root. A directed cycle of last
exits could never be left after the last of them. Conversely prescribe
that tree. At each non-root vertex take the other exit first and the
tree exit last. Both root exits are fixed by the first arc. Following
unused edges must terminate at the root by balance. If some unused edge
remains then its non-root source still has its last exit. Following
those unused exits in the balanced remainder reaches the root, impossible.
This is precisely the point where one local choice per vertex suffices.

For adjacency matrix A, A^(k−1)=J (one path spelling any requested suffix).
So the Laplacian 2I−A has one zero eigenvalue and N−1 other eigenvalues
2, with multiplicity. The directed matrix-tree theorem gives each
cofactor 2^(N−1)/N, because the graph is balanced and the sum of principal
cofactors is 2^(N−1). Thus 2^(N−k) tables, as used above. This argument
counts tours with a fixed starting arc, not strings with free rotation.

### Even one recovered address has a price in input coordinates

The g⇄f transform is a bijection on the unrestricted binary cube.
Fix s disjoint consecutive intervals of length D=floor(N/s) at the
beginning of g. Ask for the one-step successor with low bits the final
index of each interval (known high bit zero). Their f values determine
all s interval parities by differences. Given B bits of arbitrary
summary including CRC, a decoder using **any number of adaptive rounds**
and reading at most h payload bits g can fully inspect at most floor(h/D)
intervals. For each fixed summary guess and leaf of the adaptive probe
tree, the other parities are still independent fair bits. Thus, by the
same union bound, at least (s−k−B)D g probes are necessary in the worst
case when positive. An aligned or unaligned 64-bit contiguous read
covers at most 16 g bits. An index with one parity per D bits and at
most D fresh g reads suffices for any one address. Taking s about twice
k+B gives a matching order of worst-case probes per address for systematic
sparse indexing when k ≲ B ≪ N. In this statement the original input
stays readable, only the index contents are free; building the index
itself requires a pass. The result does not apply to arbitrary auxiliary
computation left live without counting its state.

At k=19, t=8, s=1,024 and B=32, the r=1,2,4,8 bounds for f probes are
252,225 / 30,160 / 12,148 / 8,122. Corresponding full-subtree algorithms
use 261,120 / 30,720 / 12,288 / 8,192. For contiguous compressed reads
divide the f lower bounds by 17 and round up. The one-step parity bound
for 1,024 **other** equally spaced starts is 249,088 g probes. These are
distinct queries, not additive charges. The two facts distinguish
knowing which switch will matter from determining its value. A small
set of *nonadaptive* observations cannot jump very far in the first
problem. A small *cumulative* summary from an earlier scan can change
the answer in the second. Neither proof gives a lower bound on
Wikidata, a generic decompressor, DRAM traffic or elapsed time.

### Replay

[Generator](switch.py), [direct decoder](switch.rs), [generated
digests](streams.log), [checks](direct.log). From dec15 with Rust 1.90
and Python 3.12, use a new scratch location.

```sh
python3 switch.py /tmp/switches
python3 build.py /tmp/switchlib --stock
rustc --edition 2021 -O switch.rs --extern mibz2=/tmp/switchlib/libmibz2.rlib -o /tmp/feedback
/tmp/feedback /tmp/switches/*.bz2
```

The one-block recogniser checks exact magic, selector and length grammar,
symbols, fixed bits, sizes, trailer and both CRC occurrences, consumes
the final output for comparison and rejects a damaged CRC, truncation
and a changed fixed bit on every fixture. 39 independent single-cycle
streams, k=3…19. The parser makes no single-cycle assumption at runtime.
It works by the semantic iteration from the primary for n symbols,
including a short cycle. Rejection combines unsupported shapes and
errors, so this is no production error interface. The generator uses
the general MTF and isolated-zero spelling. libbzip2 via Python and the
repository reader check each byte independently. The decoder does
one additional 64-bit parity-index read and one overlapping physical
word read per feedback step. Both logical addresses follow from x.
All raw emission after the first k remains one serial dependency chain.
A smaller working set alone is no speed claim. The alphabet and table
choices are synthetic and deliberately extreme.
