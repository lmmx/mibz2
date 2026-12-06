# Exact first arrivals by skipping homogeneous translation excursions

**Operation:** `arithmetic-homogeneous-band-excursion`. **Disposition:** exact
point-query reference with sparse original coordinates, a compact positive
certificate and a tight implementation-specific linear-work family. No decoder
timing, production adoption or general fast return-map constructor is claimed.

This implements the local arithmetic-skipping question left by
[nested return induction](2026-12-02-nested-return-induction.md). It avoids both
base-row expansion and the full-domain stopped maps whose intermediate fibres
can fragment. Arithmetic progression intersection is elementary; the useful
contribution is the checked labelled, weighted, sparse-coordinate operation and
its honest cost boundary, not a novelty claim for integer division.

## Contract

The [reference](../../../research/permutation-product-probes/homogeneous-return-skip/check.py)
accepts a permutation of a nonempty finite domain D inside integer coordinates
[0,n). Source bands partition D into sorted disjoint intervals; every band has
a translation d, finite byte word w and positive original-step weight v.
Image intervals must partition exactly D. Dense D is the default; sparse D
preserves original coordinates and charges its band directory, without rank
conversion or an orbit transcript. The source words and weights must already
be semantically certified by the caller; geometric validation does not prove
their provenance from another base permutation.

Anchors are sorted disjoint maximal intervals interpreted as their intersection
with D. A marked start must be in D. For a positive horizon h, the result is the
first positive anchor arrival within h map transitions, or the exact h-transition
nonhit: destination, transitions taken, sum of original-step weights and ordered
repetition records (source-word reference, repeat count). Empty words are allowed;
they contribute steps but no output record. A fixed point in the anchor returns
after one transition, never zero. Cycles missing anchors produce nonhits, not
completed returns. The default horizon |D| suffices to distinguish these cases;
the coordinate universe size n and emitted byte count are not cycle bounds.

This is a single marked-row query, not construction of all return bands. A
decoder still owes its output stopping rule, boundary-word truncation and coverage
of any other requested cycles. Expanding the returned words costs their full byte
length; the reference refuses expansion beyond an explicit byte budget.

## Exact excursion and stopping proof

Suppose the current row is x in band [l,r), with translation d. Until a source
leaves that band the path is x, x+d, x+2d, and every edge emits w with weight v.
The number of edges that can be taken with their sources still in the band is

    k = floor((r-1-x)/d)+1,             d > 0
    k = floor((x-l)/(-d))+1,            d < 0

For d=0, any remaining horizon stays in the band. Cap k by the remaining horizon.
The last destination may leave the source band; that edge is still charged to
its source word and weight. Validated image coverage ensures it lands in D,
including when it crosses a sparse-coordinate gap.

For d>0, anchor interval [a,b) is hit precisely at integer times satisfying

    ceil((a-x)/d) <= j <= floor((b-1-x)/d).

Intersect this with [1,k]. For d<0, replace the endpoints by
ceil((x-b+1)/(-d)) and floor((x-a)/(-d)). Search candidate anchor intervals in
travel order, starting by binary search; the first nonempty time intersection
gives the earliest arrival. Merely crossing an interval geometrically is
insufficient: the progression may miss every row in it. For d=0 test membership
at x. Thus no anchor is skipped. Take either that earliest j or all k edges,
append w repeated j or k times, and add v times the same count. Induction over
excursions proves destinations, ordered labels, positive transitions and weights
exactly match the row walk, with arbitrary cycles and sparse gaps.

## Costs and what this does not solve

Let r be input bands, a anchor components, E excursions actually taken and J
candidate anchor intervals inspected (or fixed-point membership queries).
Validation takes O(r log r+a) record operations and O(r+a) directory memory;
source/image validation uses interval endpoints, never dense rows. A query takes
O(E(log(r+1)+log(a+1))+J) integer-arithmetic operations and at most E repetition
records, plus the input words and directories. Sorting validation, input literal
payloads, simultaneous input/result storage and output expansion are real costs.
The Python integers have magnitude-dependent arithmetic/allocation costs; these
are record-operation bounds, not unit-bit-time or hardware claims. Each query
is priced separately; no amortised bound over every possible starting row is
established. Dense oracle arrays exist only in the differential checker.

For a +/-1 rotation with one anchor and two source-label bands, the entire
2^60-transition return uses two excursions and two repetition records. Different
labels on the exceptional wrap edge and weights three/ two remain exact. A
two-component sparse cycle with 2^60 rows in a universe of size 3*2^59 needs
four excursions and four records, with no coordinate remapping. These are exact
arithmetic certificates, not expanded-output benchmarks.

There is a tight opposite family. Let n=2m+1, p(x)=x+m mod n, A={0}, and use one
constant source word. The map has just two translation bands. The first excursion
is 0 -> m -> 2m; every remaining edge crosses between the two bands until it
returns to zero. Therefore E=n-1 despite two input bands and one return query.
Frozen n=31,127,511 cases give 30,126,510 excursions. This falsifies a universal
sublinear claim for this local operation. The separate modular floor-sum rotation
constructor in [PR 2337](https://github.com/lmmx/mibz2/pull/2337) uses a stronger
global primitive and is not contradicted or replaced by this observation.

Anchor scanning is also explicit: on the 256-row step-two rotation with every
odd row anchored, the even marked cycle never hits an anchor. The horizon-256
query uses four excursions but examines 252 candidate anchor intervals. Cheap
band skipping alone does not make a fragmented anchor directory free.

## Evidence and next use

Source baseline: ed9ce09139c2015fc86a993a9ee80ada61a710e8. Pre-data registration:
ba9a3189. Initial implementation: cd68b16c. The sparse extension was frozen after
the initial result at a6df1829, implemented at 6b64ed66, and retains the same total
300 CPU-second/512-MiB budget and all initial verdicts. The
[investigation log](../../../research/permutation-product-probes/homogeneous-return-skip/investigation.md)
and `data/` preserve both executed runs and the first, unexecuted timer attempt.

Run `python3 research/permutation-product-probes/homogeneous-return-skip/check.py`.
Final raw `run3.json` records:

- 83,588 exhaustive queries over every permutation and anchor subset through
  n=5 at every marked start, two word/weight regimes and full/truncated horizons;
- 4,000 seeded queries on 500 cases through n=128, including rotations and
  arbitrary cycle structures, with empty and multibyte labels;
- 8,310 sparse-coordinate queries on 500 seeded relabelled permutations;
- 20 malformed-input rejections; two dense huge and one sparse huge certificates;
- the alternating-rotation and residue-missing-anchor counterexamples above;
- zero failures. Both executed runs together used 5.226 CPU seconds; the final
  run peaked at 12,800 KiB RSS. These are budget observations only.

Use this as a local fast-forward primitive inside an exact sparse return query
or a constructor that already encounters long homogeneous excursions. Whether
real decoder-derived bands have enough such excursions after label/weight
refinement remains unmeasured. A next discriminating implementation can count E,
J and validation work on its existing exact band inputs before attempting a paid
decoder composition. This receipt neither requests new runs nor imports a price
into the Atlas catalogue.
