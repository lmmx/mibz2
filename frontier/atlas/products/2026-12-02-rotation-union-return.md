# Exact arithmetic returns to disconnected rotation anchors

**Operation:** `rotation-union-return`. **Disposition:** exact reference with a
proof and finite falsifiers, plus explicit counterexamples to connected-anchor
band bounds. No corpus result, timing comparison or decoder speed claim.

## Contract and source

The input is a rotation p(x)=(x+d) mod n, with n>=1 and 0<=d<n, and a nonempty
canonical list of J ordered, nonadjacent anchor intervals inside [0,n). Every
source visit emits the same finite byte word W, which may be empty. Coordinates
remain original; the product contains translation bands with positive base-step
counts and implicit repeat labels W^k. It does not store expanded orbit words.
Fixed points, non-coprime d, multiple cycles and cycles missing the anchors are
legal. The marked-row entry operation returns the first nonnegative arrival or
None for a missed cycle. A consumer can stop partway through the last shortcut.
This is a mathematical rotation family, not a general BWT constructor or a new
malformed-decoder-input rule.

The operation extends the single-interval arithmetic constructor in PR #2337 at
`84c5986ac4f9ff3d31e4096af8f16690d687e630`, specifically
`research/permutation-product-probes/rotation-return-floor-sum/rotation.py`.
That source was provisional pending integration when used. Its Euclidean
floor-sum, threshold-count and maximum-residue kernels are copied unchanged;
union hit counting, clearance, marked entry and union dispatch are added here.
This neither changes that receipt nor repeats its completed research.

## Count first hits, then certify the whole band

Write C(c,t,b) for the count of residues (b+i*d) mod n below t, 0<=i<c. The
source floor-sum identity evaluates C in O(log n) arithmetic operations. For
A equal to the disjoint union of [a_j,b_j), the number of positive anchor visits
from x in the first c steps is

    H_A(c,x) = sum_j [C(c,b_j,x+d) - C(c,a_j,x+d)].

Disjointness prevents double counting. This count is monotone in c. At an
anchor x there is a return within the orbit period L=n/gcd(n,d), so binary
search on [1,L] finds the first positive k. Let y=p^k(x).

For each anchor left endpoint a_j, let

    M_j = max_{1<=i<k} ((p^i(x)-a_j) mod n),
    clearance_j = n-M_j,

omitting these terms when k=1. A maximum is found by binary-searching a threshold
count for the shifted progression; the reference never enumerates these i.
Let source_end be the right endpoint of x's anchor component and target_end
that of y's component. The next band has exact width

    w = min(source_end-x, target_end-y, min_j clearance_j).

**Why this is exact.** For i<k every intermediate residue z=p^i(x) is outside A,
so z is unequal to each anchor left endpoint. The first positive offset t at
which (z+t) mod n enters A is the minimum clockwise distance to one of those
left endpoints. For a fixed a_j this distance is n-((z-a_j) mod n). Taking the
minimum over intermediate steps gives n-M_j. Thus all offsets 0<=t<w still
avoid A until step k. The source and final-target restrictions keep both inside
their respective components with no final wrap, so p^k(x+t)=y+t. Every row in
the band therefore has the same first return k, displacement y-x and word W^k.

At the first excluded offset, either the source component ends, the final
point leaves its component (and hence A, unless the domain ends), or an earlier
step reaches an anchor left endpoint. In the last case the first return becomes
strictly earlier. This proves maximality of each contiguous constant-k,
constant-displacement band within A. Advancing x by w enumerates all bands.
Every anchor returns in its finite cycle, so the construction terminates and the
result is bijective on A, preserving cyclic anchor order in every visited cycle.

For an arbitrary marked row x, its cycle consists of coordinates congruent to
x modulo g=gcd(n,d). It meets [a,b) exactly when

    a + ((x-a) mod g) < b.

Testing this over the union proves reachability without traversal; a marked
anchor has zero entry steps, and other reachable rows use the same positive-hit
search. This distinguishes a missed cycle from a long return.

## Disconnected anchors change the band bound

The connected interval's at-most-three bands do not survive unchanged. The
first exhaustive witness in increasing (n,d,subset-mask) order is n=5, d=1,
A=[0,2) union [3,5), with four singleton bands. It already uses one cycle.

Even a proposed 2J+1 bound fails in the permitted multicycle contract: n=8,
d=2, A=[0,3) union [4,7), J=2, has six singleton bands:

| source row | return row | base steps |
|---|---|---|
| 0 | 2 | 1 |
| 1 | 5 | 2 |
| 2 | 4 | 1 |
| 4 | 6 | 1 |
| 5 | 1 | 2 |
| 6 | 0 | 1 |

Each consecutive anchor pair inside a component differs in return count or
original-coordinate displacement. Thus none of these six records can merge.
This second witness was extracted by an independent dense walk after the first
run observed six bands for two components. No universal optimal band bound is
claimed here; in particular, results for a connected or minimal rotation must
not be imported without their hypotheses. The constructor is output-sensitive.

## Costs and an explicit large family

For K output bands, construction uses O(K J log^2 n) arithmetic operations:
each first-hit query sums J interval counts, and each band's clearance checks
J shifted maxima. Canonical input validation is O(J); component lookup is
O(log J), included in the stated bound. Arithmetic pays O(log n)-bit operands
and intermediate products of up to twice that length. These are arithmetic
operation bounds, not a unit-cost or machine timing assertion.

Persistent state stores n, d, 2J interval endpoints, four integers per band and
one copy of W, plus ordinary Python object overhead. Constructor scratch is
O(J+K) fields, including the output builder; no n-row table or transcript is
hidden. Marked entry costs O(J log^2 n), with O(J) reachability inspection.
A consumer making Q shortcut visits costs O(Q log K) lookup operations and
arithmetic advancement, plus every requested output byte and its allocation.
Partial final visits use (x+used*d) mod n. Empty W still advances base steps.
Recognition of a rotation in decoder intermediates, choosing anchors, conversion,
nonconstant labels and any real decoder composition are additional unpaid work.

At n=2^60, d=1 and two singleton anchors {0,n/2}, the product has two records,
each returning after n/2 base steps. It is built with 1,440 floor-sum calls and
1,812 Euclidean rounds, without expanding any orbit or word. This is an
operation-count witness, not a speed benchmark. Four more large examples scale
small dense permutations by g=2^57: p(g*x+r)=g*p0(x)+r, so lifted bands and
marked-entry answers are verified from the small reference without enumerating
the large domain. These include non-coprime rotations, missed cycles and d=0.

## Reproducible evidence and scope

[Frozen registration](../../../research/permutation-product-probes/rotation-union-return/registration.md)
was committed at `8c913d54f` before implementation or data. Implementation and
falsifiers were committed at `209ba279d`; `data/run1.json` pins the full source
SHA-256. Run:

    python3 research/permutation-product-probes/rotation-union-return/check.py

The checker independently walks dense permutations and coalesces their return
records, then compares every band, source/image coverage, marked entry, and
full/partial constant-labelled consumer output.

- All 3,550 rotations/nonempty anchor subsets through n=8 pass; 25,902 marked
  entries and 60,344 consumers agree, with empty and multibyte labels included.
- With 500 seeded cases through n=100, totals are 4,050 constructions,
  51,110 marked entries and 94,131 consumers; zero failures.
- Five large integer constructions pass; 21 malformed contract/query fixtures
  reject. No production or unsafe code is changed.
- Run 1 uses 10.659416 CPU seconds, 11,648 KiB maximum RSS. Dense extraction of
  the six-band witness adds 0.014303 CPU seconds, within the frozen 180-second
  aggregate/256-MiB budget. These are resource observations, not comparisons.

The useful connection is exact disconnected-anchor induction without row
traversal, with explicit J/K charges and constructive counterexamples that
prevent overextending the connected result. A future constructor can use it
where rotation structure and disconnected anchors are already available;
real-corpus prevalence and paid consumer value remain unknown. No new hardware,
mandatory follow-on claim or adoption decision follows from this receipt.
