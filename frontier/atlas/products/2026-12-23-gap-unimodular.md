# Acquire a labelled tour by solving for adjacent differences

**23 December 2026 · gap-unimodular · obstruction receipt.** The reduced
integer system below is exact. Its explicit matrix and one implicit
Krylov implementation both **STOP** on Wikidata. This is a different
operation from the atlas F1a/F1b/F4a contractions. It would replace the
construction *and* the chase by absolute placement. No prebuilt timing,
admission to the catalogue, hardware run or decoder change.

Source 0164e72d0a7fc7e0924d649e4dd2917b80239f30. [Freeze and reproducer](../../../research/permutation-product-probes/gap-unimodular/README.md)
(freeze 591e5bb38), census implementation 51b540e220bf634eab984df7eec8a373138fce80,
formal module, oracle, raw counts and pricing db02b6c7e6fb6f6e886ded2e95bb22bfd94f82dc.
All paths below refer to that [probe](../../../research/permutation-product-probes/gap-unimodular/).

## Specification and examples

Input is a permutation T on ordered rows, a marked row p, and nonempty
byte words W[i] on the **forward** edges T(i) → i. At the validated
MTF/RLE2 boundary use T = LF and W[i] = the single L[i] byte.
The output before RLE1 is the first n bytes of the repeated forward walk
from p. Only then settle RLE1 and CRC-32/BZIP2 in order, as in the
[decoder algebra](../../../docs/journal/2026-12-20-decoder-algebra.md).
Truncation can split a word. In particular the last count may be missing.
Use the existing first-return law to replace T by LF restricted by first
return to any ordered section containing p. Concatenate each incident
path in forward order and keep the original n. This is the pointed cycle
term of the [species split](../../../docs/journal/2026-12-05-algebra-of-computational-structures/species-structural-algebra.md).
Unmarked cycles contribute no bytes. The oracle requires a validated
primary, independently of Open eligibility.

* L = baa, p = 0. LF = [2,0,1]. Deleting the equation for 0 leaves
  x[1]−x[0] = x[2]−x[1] = 1. One unknown gives x = [0,1,2].
  Place b at x[2], a at x[0], a at x[1], giving aab.
* L = bbaa, p = 0. LF = [2,3,0,1]. The other cycle would imply
  x[1]−x[3] = x[3]−x[1] = 1. Fall back to the marked period ab twice.
* L = aba, p = 2. LF = [0,2,1]. Even the period need not divide n on
  arbitrary columns. The forward finite take gives bab. L = abb, p = 1
  gives bbb via a fixed point. These tiny cases need no Open premise.

## From translations to an integer inverse

Write m for the row count (n on raw L) and w[i] for word length. Anchor
x[p] = 0. On each other row require

    x[i] − x[T(i)] = w[i].

When T is one cycle the uncut edges form a path starting at p. For
**arbitrary signed integer** RHS, summing along the path gives a unique
integer solution. With positive lengths these are exactly the exclusive
byte offsets. The omitted word W[p] runs from x[T(p)] to the total
length. Each word occupies a disjoint interval, so scattering whole
words is safe after solving and certifying the system. Any other cycle
would telescope to zero with strictly positive sum, hence no solution.

Partition the ordered rows into the singleton p and k nonempty uncut
intervals, each with constant w and unit translation T(i+1) = T(i)+1.
Raw L runs split at p suffice by LeanBwt.BWT's lf_const_run_translate.
On arbitrary labelled maps, even adjacent literals in a forward F bucket
are guaranteed only strict increase by LiteralMonotone. Test translation
and length separately. Distinct words of the same length are allowed.
The solve never squares Ψ or assumes that its [few descents survive](../../../docs/journal/2026-12-22-psi-closure-decay.md).

Let d[j] = x[j+1]−x[j]. Adjacent equations in a piece differ by
d[j]−d[T(j)] = 0. Thus the full system is equivalent to one equation
per uncut piece (take its first row) and these gap equalities. On the
m−1 gaps draw j → T(j) for each interior gap. The graph is a partial
injection with m−1−k arcs. A gap cycle would give a T-cycle missing p.
If a gap cycle is found, immediately use the forward reference.
Otherwise there are k directed paths, including isolated vertices.
Assign each gap the ID c[j] of its terminal, numbering terminals in
ascending order. All gaps of that path share the value g[c[j]].

For a representative i let lo = min(i,T(i)), hi = max(i,T(i)).
The reduced row A[i] counts the IDs in [lo,hi) with sign sgn(i−T(i)).
Order equations by increasing i. Solve Ag = b for the k representative
weights b. Recover x by prefixing d[j] = g[c[j]] and subtracting the
prefix at p. Two consequences follow.

1. **Unimodularity.** For one cycle, assign any integral b to whole
   pieces. The path solution above induces integral g with Ag=b.
   A is square and hits every coordinate basis vector over the integers,
   so has an integral inverse and determinant ±1. Conversely, after
   excluding gap cycles any multicycle system must be singular, since
   an invertible A would solve the positive RHS. Thus even a mod-2
   invertibility check suffices for this structural test. This is not
   a claim that the positions themselves are recoverable from one bit.
2. **Support bounds.** Every terminal in [lo,hi) forces a different
   nonzero coefficient, since all contributions have one sign. Each row
   has at most min(k,hi−lo) nonzeros. The lower count can be computed
   directly from the positions of run breaks, before acquiring any chain
   interiors. It requires two terminal-rank queries per representative.

[Gap.lean](../../../research/permutation-product-probes/gap-unimodular/Gap.lean)
checks the interval equivalence, placement along a forward path, the
missed-cycle contradiction and integer existence/uniqueness given a
decreasing depth to the cut (Lean 4.37.1 Std, warnings fatal). The
chain count, determinant corollary, support and Krylov arguments here
are paper proofs. The Lean file takes the translation fact as a premise.

The [8 December toehold argument](../../../docs/journal/2026-12-08-exchange/1526-chatgpt.md)
transports relative samples. This system **acquires** them without a
sample oracle. The [earlier Krylov obstruction](../../../docs/journal/2026-11-22-neon-teamwork-paradigm.md)
uses the minimal polynomial of a permutation. A here is generally not
a permutation and the RHS is fixed, so that lower bound cannot be reused.

## Constructor and cost

From MTF run lengths and byte counts, bucket prefix sums and stable
per-byte cursors give the LF starts of r runs. Including the primary split,
k ≤ r+1. Terminal positions and representatives need O(r+256) work and
space. Two binary searches per row give the support screen in O(r log r),
or sweep LF starts in bucket order and source starts in input order for
O(r+256). The concrete census expands LF. Constructing the predecessor
array and walking each chain once costs O(m) work and storage. An explicit
matrix can then be filled in O(k² + sum(hi−lo)) operations, with O(k²)
entries, and solved as in oracle.py in O(k³) arithmetic operations
(big-integer bit costs extra). Implicit Av prefixes v[c[j]] once, then
differences at the representative endpoints, O(m+k) per vector.
Both routes still owe the solve, certification, prefix offsets, scattered
writes, n-byte take and final sink. Singular fallback pays for the failed
attempt plus the original walk. The count screens grant all those extra
operations for free.

**Single-vector, zero-start Krylov screen.** Put b = ones for raw L.
If [b, Ab, …, A^128 b] has rank 129 over F₂, its odd minor proves the
same independence over the rationals. Were the solution a combination
of b through A^127 b, multiplication by A would contradict independence.
This also rules out such a combination over integers modulo a power of
two. Thus at least 128 matrix applications are needed by this specific
generator of candidate spaces. The native probe builds these columns
modulo two, inserting each into a bit-packed echelon basis until dependence
or the cap. The rank calculation uses no known placements. Ascending
terminal and equation order matter. Reordering either side, blocking,
preconditioning, reusing computed prefixes or changing the basis can
escape the model.

The native [census](../../../research/permutation-product-probes/gap-unimodular/blocks.tsv)
scans the SHA-256-checked 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
corpus from bench/wikidata.json with the pinned block-costs.tsv routing.
All 431 block CRCs and 209,700,196 final bytes agree with the decoder.
The 198 non-Open blocks bypass the proposed solve. For all 233 Open
blocks one cycle was verified and the independent tour witness satisfied
the reduced equations, prefix positions and labelled placement.
This tests a witness on real blocks, not an end-to-end large solve.
The exact finite Bareiss oracle actually solves or falls back on 3,586
binary L/primary combinations, their 3,586 induced sections and 5,039
weighted permutation cases. [Exact log](../../../research/permutation-product-probes/gap-unimodular/exact.txt).
It also checks CRC rejection and truncated and maximal-count RLE1.

| Wikidata ×1 | k total | mandatory nonzeros | nonzero upper | rank 129 |
|---|---:|---:|---:|---:|
| First 117 Open | 7,632,802 | 156,248,824,153 | 418,804,257,002 | 117 |
| Last 116 Open | 7,508,583 | 156,330,438,626 | 419,043,056,563 | 116 |

[Price script](../../../research/permutation-product-probes/gap-unimodular/price.py)
and [raw output](../../../research/permutation-product-probes/gap-unimodular/cost.txt)
use research/cost-map/results/i9-prices.json and i9-floors.json from the
base. Grant 1,049.434 CPU-ms, the *entire* default 10t_direct x4 median
stage sum from pass1 through spelling, including all chase_or_walk.
This intentionally generous historical cost-map cell is not a current
S* wall forecast. One 4 B read per explicit nonzero or one 4 B ID read
per gap per implicit application, four copies. Even charging all reads at
two 32 B ports per cycle (4.881 GHz per core, 0.00320119 ns/B) gives:

| route | compulsory x4 bytes | optimistic CPU-ms | atlas seq_read_l1l2_byte at 0.006 ns/B |
|---|---:|---:|---:|
| Explicit coefficients | 5,001,268,204,464 | 16,010.001 | 30,007.609 CPU-ms |
| Implicit gap IDs | 429,460,334,592 | 1,374.783 | 2,576.762 CPU-ms |

These are conditional throughput counts. No elapsed-time prediction,
counter attribution or new memory price. Explicit coefficient storage
alone needs ≥2.639 GB even on the smallest Open case by this bound.
Both read floors exceed the credit, so no full native solver timing.
A distinct next question is whether a run-factored operator can apply
A without revisiting every interior gap. At 128 steps the optimistic
break-even is only 3.053 bytes per original gap per step *before* the
other costs. Neither STOP applies to a different operator or basis.
