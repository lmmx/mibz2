# Overlapping shortcut dispatch: an exact oracle and a suffix-closure certificate

An exact labelled shortcut can be locally longest and globally inferior.
The finite-horizon reference below minimises dispatch visits; its explicit
orbit unrolling makes it an offline oracle, not a compressed decoder product.
It extends the overlapping-shortcut contract in
[selective partial contraction](2026-12-02-selective-partial-contraction.md).
That receipt's measured consumers and frozen verdicts remain unchanged.

## Contract and source pins

Input is a finite permutation p, a departure label at each original row,
a marked start s, a requested output length H, and certified shortcuts.
A shortcut at x stores length d >= 2, destination p^d(x), and precisely the
ordered labels at x, p(x), ..., p^(d-1)(x). Unit fallback is always available.
Each dispatch costs one visit. The last dispatch may emit a prefix, and its
final state must be p^H(s); no assumption of a single cycle or H <= n is made.
These are finite-permutation semantics, not a compressed-input validator.

- Source master: `ed9ce09139c2015fc86a993a9ee80ada61a710e8`.
- Frozen contract: `37e6900b`, [investigation README](../../../research/permutation-product-probes/shortcut-dispatch-oracle/README.md).
- Implementation and evidence: `72740b42`, [oracle.py](../../../research/permutation-product-probes/shortcut-dispatch-oracle/oracle.py),
  [verify.py](../../../research/permutation-product-probes/shortcut-dispatch-oracle/verify.py),
  [results.json](../../../research/permutation-product-probes/shortcut-dispatch-oracle/results.json).
- Initial results are preserved separately; the README records the subsequent
  suffix-closure proof falsifier before its run. No timing was collected.

## Exact shortest-dispatch operation

Unroll original-coordinate rows x_t = p^t(s) for t=0,...,H.
At offset t, fallback advances one; a shortcut of length d advances
min(d,H-t). Let D(H)=0 and

    D(t) = 1 + min D(t + a), over all available advances a at x_t.

The graph is acyclic because a >= 1. Backward induction proves that D(t)
is the minimum number of remaining dispatches: every legal first dispatch
has one of those destinations, and every minimizing continuation is legal.
Storing its choice reconstructs a path. Certification makes each emitted
word the corresponding literal orbit segment. Concatenation, including the
last prefix, therefore preserves exact labels and original final row.
Repeated original rows at different offsets remain distinct DP states;
merging them without the remaining horizon would be incorrect.

The same operation is weighted interval scheduling on the unrolled orbit:
a selected interval of length a saves a-1 fallback visits, and selected
interval interiors cannot overlap. This concerns actually taken visits,
not the static sum of shortcut lengths or coverage.

## Longest-first has no constant approximation bound

For H >= 4, take an H-cycle labelled by its row numbers, start 0, and emit H
labels. Supply only shortcuts (0,2) and (1,H-1). Longest-first takes (0,2),
then H-2 unit steps: H-1 visits. Taking one fallback then (1,H-1) needs two.
Thus greedy/optimal = (H-1)/2 is unbounded as H grows. The example uses
one shortcut per row; multiple choices at a source are unnecessary.

This is a generic finite-permutation family, not a claimed valid BWT family
or a measured decoder slowdown. Its literal word storage grows with H;
it proves a dispatch obstruction, not compression value. Requiring bounded
word lengths changes the possible ratio and is outside this unbounded claim.

## A sufficient repair: suffix closure

Suppose each shortcut of length d at x has, at every interior position
p^j(x), a one-visit suffix of length d-j (unit fallback suffices for length
one). Then longest-first is optimal for this unit-cost model.

Proof: let greedy's first endpoint be g in unrolled offset coordinates.
If an optimal path reaches g exactly, replace its prefix with greedy's
single visit. Otherwise an optimal interval crosses g. Since greedy was
longest at the starting offset, that crossing cannot be the optimal path's
first interval. Replace all visits through that crossing with one greedy
visit followed by its available suffix, clipped at H if necessary. Two
visits replace at least two, ending at the same offset. An optimal path
therefore exists with greedy's first choice. Induct on the remaining horizon.
The argument applies at repeated cycle rows and to ties as well.

This is a certificate condition, not a free construction technique. Explicit
suffix closure can add O(sum d) records; storing each suffix word literally
can require O(sum d^2) labels before deduplication. Shared-word slices reduce
word copying only if their descriptors, indexing and access costs are charged.
A final-output prefix rule alone does not supply these internal suffixes.

## Optimal savings is monotone, but neither submodular nor supermodular

Let F(S)=H minus optimal visits when the available shortcut records are S.
Adding records cannot remove a path, so F is monotone. For H=6 on a 7-cycle,
use intervals a=[0,3), b=[2,6), c=[3,6), with the literal labels certified.

| S | empty | a | b | c | ab | ac | bc | abc |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| F(S) | 0 | 2 | 3 | 2 | 3 | 4 | 3 | 4 |

Adding a to {b} gains zero, while adding it to {b,c} gains one: diminishing
returns fails. Adding a to empty gains two, while adding it to {b} gains
zero: increasing returns fails. Consequently a submodular-greedy guarantee
cannot be inferred for this visit-saving objective solely from exactness,
coverage, or availability of overlapping shortcuts. This result concerns
selection of records; a dictionary-selection objective with shared words,
construction costs or restricted BWT families requires its own analysis.

## Reproducible checks and charged costs

Run `python3 research/permutation-product-probes/shortcut-dispatch-oracle/verify.py`.
It checks the stored JSON instead of overwriting existing results.

- 224,669 exhaustive cases: every permutation n=1..4, per-row absent or one
  shortcut of length 2..n, every start and H=0..2n. Row-distinct labels test
  ordering; 4,674 cases have strictly worse greedy visit counts.
- 1,000 seeded cases with binary labels, arbitrary cycles, multiple records
  per row and horizons up to 3n; seed 20261202. Original-coordinate path
  enumeration agrees with DP, and both consumers match literal output/state.
- 1,000 suffix-closed versions have equal greedy and optimal visit counts.
- Ten malformed permutation, certificate or query cases are rejected.
- Constructive H=4,8,16,32,64,128,256 cases give optimal=2 and greedy=H-1.

The implementation validates the permutation using sorting (O(n log n))
and checks every stored shortcut label (O(sum d)). It materialises H+1 rows,
H+1 costs and H choices, then inspects
O(H + sum over t of number-of-shortcuts-at-x_t) options. Reconstruction
stores O(H) output and at most H path entries. The grouping index costs
O(n+m) references for m records; source records contain sum d labels plus
source/destination metadata. These are abstract counts, not measured Python
heap bytes. The independent checker also pays path-enumeration memo storage.
The oracle has already traversed the requested orbit and therefore cannot
claim to accelerate that first decode. Its role is to bound avoidable
*dispatch* visits for a candidate set and expose unjustified greedy assumptions.

**Disposition:** exact reference operation and scoped counterexamples, with
a sufficient greedy-optimality certificate. No paid speed, memory saving,
current Atlas price or adoption result. The useful next distinct question is
whether an existing BWT/run-derived candidate set has cheap suffix closure,
or a bounded-lookahead dispatcher recovers a material part of this oracle's
gap after its selection, metadata and output costs are paid. Existing
constructor/composition investigations may use the oracle without adopting
its orbit transcript as their representation.
