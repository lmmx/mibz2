# Anchor components determine the best return horizon on a unit rotation

**Operation:** `unit-rotation-anchor-component-minimax`. **Disposition:** exact
selector, return-navigation reference, and scoped structural counterexample.
No measured product, decoder speedup, current constructor price or adoption
claim. This is an elementary finite-cycle allocation result, not a novelty claim.

## What the selector provides

The existing [selective labelled first-return reference](../../../research/labelled-interval-contracts/README.md)
proves that return paths partition the cycles meeting the anchors, so their
step counts sum to the covered rows. That fixes the mean but leaves the maximum
uncontrolled. The new operation selects anchors in the explicit family
p(x)=(x+1) mod n, making the cost of a short return horizon precise. It can serve
as a compact oracle or matched structural fixture for a constructor that advances
one original step per round. It does not select optimal anchors for an arbitrary
permutation or a BWT interval dictionary.

Inputs are n>=1 rows, m anchors with 1<=m<=n, and c cyclic components. When m<n,
1<=c<=min(m,n-m). Return times are positive: a fixed point returns in one step.
A component may wrap across n-1 to 0. The canonical constructor avoids that
seam, yielding exactly c disjoint maximal half-open intervals in original
coordinates, with 0 anchored and n-1 unanchored. For m=n the sole allowed c is 1
and every return is one. Empty anchors are outside this operation's contract.

`construct(n,m,c)` returns this anchor set; `optimum(n,m,c)` gives the exact
minimum possible maximum return, minimum sum of squared returns, and maximum
possible maximum return at the same parameters. `minimum_components(n,m,H)`
returns the least c permitting all returns <=H, or None when impossible.
`next_return(x)` returns the original destination and positive step count for
an anchor x; it rejects other rows. `histogram()` returns exact multiplicities.
See the [executable API example](../../../research/permutation-product-probes/rotation-anchor-minimax/README.md).

## Sharp bounds and construction

Write U=n-m. For m<n, the circle alternates c nonempty anchor runs with c
nonempty gaps of nonanchors, of sizes g_1,...,g_c whose sum is U. Every internal
anchor in a run has return one. Its last anchor crosses the following gap,
returning in g_i+1 steps. Consequently the complete histogram consists of
m-c returns of one and the c values g_i+1, including their multiplicities.
This is also a direct original-coordinate proof of conservation: total return
steps are (m-c)+U+c=n. Ordered labels are not involved in this identity.

Let U=cq+r, 0<=r<c. Then exactly:

- minimum maximum return = 1+ceil(U/c);
- minimum squared sum = (m-c)+(c-r)(q+1)^2+r(q+2)^2;
- maximum maximum return = U-c+2.

For the first bound, some gap is at least ceil(U/c). Construct c-r gaps of q
and r gaps of q+1 to attain it. For the second, if g_i>=g_j+2, moving one
nonanchor from i to j reduces the squared sum by 2(g_i-g_j-1)>0. Repeating
this exchange reaches the balanced gaps, proving the global minimum. For the
third bound, the other c-1 positive gaps consume at least c-1 nonanchors;
putting all remaining nonanchors in one gap attains U-c+2. Anchor-run lengths
do not change these returns; the constructor chooses m-c+1 anchors in the
first run and one in every other run. It emits c intervals in O(c) arithmetic
operations without visiting the n rows.

For H>=2, a horizon H is possible with c components precisely when U<=c(H-1).
Thus c_min=ceil(U/(H-1)), feasible exactly when c_min<=min(m,U). H=1 is
impossible unless m=n; full anchors require one component for every H>=1.
These are exact feasibility statements, not estimates from average density.
They also recover the unrestricted-cardinality lower bound ceil(n/m) when
as many components as needed are permitted.

## Matched counterexamples and coordinate caveat

At n=68,m=c=4, the balanced anchor set {0,17,34,51} gives four returns of 17.
The skew set {0,62,64,66} gives returns 62,2,2,2. The mean is 17 in both.
Permutation, labels, anchor count, component count, total original visits and
interval-selector field counts are identical. The different maximum is purely
the gap allocation. Dictionary contents/bytes and runtime are not controlled
or claimed equal; this is not a causal speed measurement.

More generally, m=c and U=c^3 give balanced maximum c^2+1 against skew maximum
c^3-c+2: their ratio grows proportionally to c. Even density, mean and component
count together do not identify the actual return tail. They determine sharp
extrema. With the same n=68,m=4 but only one component the best maximum is 65:
short returns can demand many coordinate intervals even for a two-band rotation.

Counting linear intervals as cyclic components is wrong at the seam. For
n=6 and A={0,5}, two linear singleton intervals form one cyclic component.
The actual times are 5 and 1; incorrectly using c=2 predicts an unattainable
maximum of 3. The reference explicitly distinguishes these counts. Translating
an anchor set to include a desired marked row preserves cyclic components and
all times but can add one linear interval; that mapping and record remain paid.

## Labels, cycles, and paid costs

This family has one cycle; source-label words may be empty or repeated without
altering step counts. It preserves emit-before-transition order when consumed
by the existing labelled first-return constructor. The new selector itself
retains no label transcript or dictionary. Nonuniform labels still require
that constructor's discovery, concatenation, validation and storage; even
uniform labels do not make the expanded output traffic free. The reference
checks emitted bytes against the original labelled walk. No claim extends
the minimax formula to arbitrary cycles, a general interval exchange, or valid
BWT-derived instances. A two-band permutation with arbitrary labels need not
be a valid BWT image.

Construction and validation use O(c) records/work; histogram computation is
O(c) traversal plus O(d log d) sorting for d<=c+1 distinct return lengths.
The general `AnchorSet` can have c+1 linear intervals at the seam. Its binary
search directory costs one extra start per interval; a point query costs
O(log(c+1)) comparisons and O(1) arithmetic, and rejects nonanchors.
`m` and `components` properties recompute their sums in O(c). Closed formulas
use a constant number of integer operations. For coordinates below 2^64,
interval endpoints plus duplicated starts occupy 24 field bytes per linear
interval, before Python/object/allocator overhead; this is a packed-layout
account, not an implemented allocation measurement. Histogram, gap and output
lists are additional O(c) storage. Counts of squared returns can require 128
bits even when coordinates fit 64 bits. Python uses exact arbitrary-precision
integers, so arithmetic cost depends on log n. At c=Theta(n), the selector is
linear-size: no universal compression guarantee follows.

## Frozen evidence

Baseline: `4806dd53761e9683208bef209b1a1e68aacb5310`.
Pre-execution [registration](../../../research/permutation-product-probes/rotation-anchor-minimax/registration.md):
`3ec84b09`; tested implementation and checker: `7f78bc25`.
The [manifest](../../../research/permutation-product-probes/rotation-anchor-minimax/data/SHA256SUMS)
pins the source and raw files. One executed invocation, zero failures:

- all 8,178 nonempty subsets for n=1..12, with 45,057 dense return comparisons;
- 173 grouped global extrema, 346 balanced/skew constructed witnesses and
  728 horizon-feasibility comparisons against exhaustive sets;
- 1,538 exact destination/word comparisons through the existing first-return
  implementation, on every subset through n=7 with two label families;
- 20 malformed-input rejections, including Boolean-as-integer cases;
- five balanced/skew parameter pairs, and a 10^18-row symbolic witness using
  exactly 1,000 intervals for 10^9 anchors, maximum return 999999999000001.

[Raw output](../../../research/permutation-product-probes/rotation-anchor-minimax/data/run1.json)
and [resource accounting](../../../research/permutation-product-probes/rotation-anchor-minimax/data/run1-resources.json)
record 0.245 CPU seconds, 0.266 wall seconds and 12,672 KiB peak RSS on this
execution environment. These are verification resources, not a speed benchmark.
Reproduce using the command in the API README. The existing frozen negative
results and production gates are unchanged.

A concrete next use is a matched constructor comparison on these balanced/skew
families, charging selector storage and actual label construction, to determine
whether elapsed cost follows maximum rounds, total n visits, or another property.
The theorem alone resolves only the horizon/selector tradeoff; it creates no
new adoption, hardware-run or catalogue obligation.
