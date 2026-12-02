# Constant image bands with affine repeated words

**Operation:** `affine-repeat-absorbing-composition`. **Disposition:** exact
reference algebra, a compact symbolic witness and a scoped linear obstruction.
This changes the representation in the unit-rotation example from
[stopped-return composition](2026-12-02-stopped-return-composition.md); that
translation-only result remains valid. No decoder speedup, current Atlas price
or production acceptance is established.

## Contract and composition

Fix a nonempty byte word W shared by the whole operation. A band on integer
source rows [lo,hi) carries

    destination(x) = a*x+b,       a in {0,1}
    emitted_word(x) = W^(c*x+d)
    original_steps(x) = e*x+h.

Bands partition [0,n), destinations stay in that domain, and the last two
expressions are nonnegative integers. Counts and steps are independent: a source
can emit zero copies while taking a positive original step. The representation
admits constant images as well as translations; it is generally not bijective.
Python integers are exact. The input must certify its words and steps against
the base operation; structural validation cannot establish that provenance.

For f followed by g, substituting f's destination into g gives

    a' = a_g*a_f                 b' = a_g*b_f+b_g
    c' = c_f+c_g*a_f             d' = d_f+c_g*b_f+d_g
    e' = e_f+e_g*a_f             h' = h_f+e_g*b_f+h_g.

The map slope remains zero or one. Word concatenation is exact because
W^u followed by W^v is W^(u+v). Original-step counts add independently. The
algebra is therefore closed and associative by function substitution and
ordered concatenation. Associativity is semantic; record partitions and
singleton coefficient choices need not be identical.

For each f band, a constant image selects exactly one g band. A translation
image is split at the g boundaries strictly inside it, with cuts pulled back
to original source coordinates. If Bf and Bg are input record counts,

    Braw = Bf + sum over g boundaries c of mu_translation(c),

where mu counts only nonconstant f images crossing c. This is an exact raw
piece count, before adjacent records with identical coefficients are coalesced.
Constants never incur boundary multiplicity. In general Braw <= Bf*Bg; the
earlier additive bijection bound is not assumed. Validation costs O(Bf+Bg),
and binary searching the initial g interval for each f band plus traversing
its intersections costs O(Bf log(Bg+1)+Braw) record operations. Arithmetic
bit complexity depends on coefficient size.

The [reference](../../../research/permutation-product-probes/affine-repeat-absorption/check.py)
implements validation, composition, nonnegative integer powers and a small
emitting consumer. Only the differential oracle expands rows. A composition's
result is never an orbit transcript or a list of emitted words.

## Escaping the homogeneous rotation obstruction

Let p(x)=x+1 mod n, with every original edge emitting W, and stop at anchor
zero. For the k-step absorbing power, put t=min(k,n-x) for x>0. Row zero
stays at zero and emits/takes zero. Other rows map to (x+t) mod n, emit W^t
and take t original steps. Thus there are at most three bands:

- the anchor singleton;
- unsaturated rows [1,n-k), when nonempty: translation by k, count/steps k;
- saturated rows [max(1,n-k),n): constant destination zero, count/steps n-x.

For k>=n-1 only the anchor and saturated band remain (n=1 needs one).
The initial tail singleton uses coefficients -x+n for counts and steps.
Although a constant count is equally correct on that singleton, the affine
encoding lets ordinary coefficient-equality coalescing recover the saturated
band at every square. This choice is derived from the input family, with no
expanded output or inferred oracle distances.

Composition intersects at most a constant number of bands here, and binary
powering therefore uses O(log k) record operations and O(1) live records, with
O(log(n+k)) bit coefficients. The n=10^12, k=n witness completed using 52
compositions, at most three coalesced records and four raw pieces per
composition; its final two records answer symbolic destination/count/step
queries exactly. No trillion-row array or emitted word was built. Taking the
initial p edge from anchor zero and then this absorbing map gives its first
positive return: destination zero, W^n, n original steps.

Translation-only absorbing powers require min(n,k+2) records in the prior
example. Allowing constant images alone does not encode varying words; the
affine repetition count is the second necessary change. This result removes
that representation obstruction for this explicit family, not the cost of
writing n*|W| output bytes.

## A linear obstruction still holds for arbitrary permutations

Common repeated labels do not guarantee a compact absorbing result. For n>=4,
assign first-arrival distances to rows in the order

    d = [0, 1, n-1, 2, n-2, 3, n-3, ...].

These are all distances 0..n-1 exactly once. Define p to send the row of
distance d>0 to the row of distance d-1, and the anchor (distance zero) to
the row of distance n-1. This is one n-cycle with every edge labelled W.
After n absorbing steps every row has destination zero, exponent d(x) and
original-step count d(x).

No three consecutive values of this zigzag sequence are collinear. The first
triple has second difference n-3>0; subsequent alternating high and low
centres have strictly alternating nonzero second differences. A band with
an affine exponent can therefore contain at most two rows. Any representation
of this final map using the stated bands needs at least ceil(n/2) records,
even if arbitrary signed exponent slopes and optimal partitioning are allowed.
This is a lower bound in this representation, not for arbitrary encodings.
The checker constructs the cycle and verifies distances for every n=4..128.

The word restriction also matters: `a` followed by `b` and `b` followed by `a`
have equal length and symbol counts but unequal words. A count-only replacement
cannot encode general heterogeneous labels. A common repeated word must be
known or certified, with that cost charged; no such detector is supplied here.
The homogeneous unit-rotation family is a finite-permutation witness, not
claimed to be a BWT-derived workload.

## Evidence and paid costs

The [investigation](../../../research/permutation-product-probes/affine-repeat-absorption/investigation.md)
was registered at `de782a20`, before the reference at `ff894ba2` was executed.
Both draw on baseline `ed9ce09139c2015fc86a993a9ee80ada61a710e8`.
Raw output and resource records are in its `data/` directory. The first shell
wrapper failed before running Python because `/usr/bin/time` was absent;
that output remains. The Python-accounted second run had zero failures:

- 2,238 exhaustive total-map/label pairs on n<=3 and 4,000 seeded compositions;
- 64,353 associativity rows;
- 4,129 exhaustive permutation/anchor cases through n=5, checking 20,179
  stopped rows and 10,449 first returns, including multiple cycles and zero
  or multibyte emissions;
- 49,536 unit-rotation rows, the trillion-row symbolic witness, 125 linear
  counterfamily sizes, and rejection of 12 malformed input fixtures.

The run used 2.109035 CPU seconds and 10,624 KiB peak RSS, within the frozen
300 CPU-second/512-MiB budget. These are resource observations, not a benchmark
comparison. Reproduce with
`python3 research/permutation-product-probes/affine-repeat-absorption/check.py`.

An implementation review then replaced per-piece binary searches with one
initial search and a forward band cursor, matching the record bound above.
Run 3 at `55fe4fb9` returned identical result JSON in 2.409051 CPU seconds and
10,624 KiB RSS; total test CPU was 4.518086 seconds. Both executions remain.
There is no performance verdict from these resource-accounting runs.

Charge W's literal bytes, every band and endpoint index, simultaneously live
inputs/raw output/coalesced output, and the output itself. Under checked 64-bit
coordinate/coefficient bounds, one packed record could use 57 bytes: two
u64 endpoints, one slope byte, five signed 64-bit coefficients. An endpoint
index adds eight bytes per band. These are proposed field counts, not measured
Python allocation; arbitrary-size integers and allocator overhead remain
charged in the reference. Native arithmetic would need checked intermediate
products and sums. No word DAG or dense row table is retained by the operation.

A constructor can use this algebra where constant-image fibres have affine
arrival distances and a certified common repeated word. Discovering those
fibres from real run-space maps, supporting noncommuting labels, and comparing
the complete paid construction/consumption/memory cost remain open. This
receipt supplies a falsifiable primitive and a narrowly escaped obstruction,
without prescribing a new claim, hardware run or production change.
