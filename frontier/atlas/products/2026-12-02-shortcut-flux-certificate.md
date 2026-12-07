# Shortcut flux distinguishes a permutation from a first-return map

**Operation:** `shortcut-flux-certificate`. **Disposition:** proved exact operation,
sparse event reference and constructive counterexamples. No decoder timing,
compact cycle-index claim, online price or production adoption is established.

The [selective partial contraction](2026-12-02-selective-partial-contraction.md)
contract permits independently exact, overlapping shortcuts. Such shortcuts need
not form a permutation, and a permutation of retained rows need not be their
first-return map. This certificate makes those distinctions executable before a
consumer assumes cycle coverage. The circulation identity and winding numbers are
classical; the contribution is their explicit positive-orbit-arc contract, sparse
implementation and falsifiers for this labelled-permutation setting.

## Contract and divergence identity

Let p be a finite permutation of original integer coordinates, A any subset, and
q:A -> A. For each x in A a positive integer k(x) certifies
q(x)=p^k(x)(x). The associated source word is the concatenation of the original
source words along these k(x) steps. Empty and multibyte words are permitted;
k(x) is a step count, never a byte count. The navigation certificate below checks
endpoints and counts against cycle coordinates. It **does not** certify supplied
word contents; that remains an explicit upstream obligation.

For each original row v, let c(v) count, with multiplicity, occurrences of its
outgoing base edge among all the proposed shortcut arcs. A shortcut may make
several full turns. If d_q(v) counts shortcut destinations equal to v, then

    c(v) - c(p^-1(v)) = 1_A(v) - d_q(v).

Proof: one arc contributes +1 at its source, -1 at its destination, and zero to
the difference elsewhere. Internal visits cancel, including every complete turn
and the case where source equals destination. Summing the finite arc identities
proves the formula. This is an identity about traversed edges, not distinct rows.

Consequently q is a bijection on A **if and only if** c is constant on each base
cycle. On a cycle disjoint from A that constant is zero. On a cycle meeting A,
positive lengths force a positive integer constant m. This statement uses that
there is exactly one arc starting at each A row and all endpoints are in A;
without those assumptions, constant flux has a different meaning.

## Exact first returns and winding decomposition

The proposed arcs are precisely the positive first returns to A if and only if
c=1 on every base cycle meeting A. Necessity follows because the successive
first-return arcs partition that cycle's edges. For sufficiency, if an arc met
an A row y before its declared end, it would traverse y's outgoing edge;
the positive arc starting at y traverses that edge again. This contradicts c=1.
Thus no arc skips an anchor. This also proves cyclic anchor order and once-only
coverage. An empty A is a valid empty map; cycles it misses are not certified as
covered. A marked row outside A still requires a separate entry adapter.

When q is bijective, let D be one of its cycles lying on a base cycle C of length
L. Concatenation of its arcs follows p continuously and returns to its starting
row, so

    w(D) = (sum over x in D of k(x)) / L

is a positive integer. Its emitted word equals w(D) copies of the base-cycle word
starting at that row, with arbitrary empty/multibyte source words allowed.
Summing lengths over all shortcut cycles in C gives

    sum_D w(D) = m,       number of shortcut cycles in C <= m.

The certificate reports each shortcut cycle in original coordinates and its
winding w. It does not replace a decoder's requested-byte stopping rule; a
consumer that deliberately emits a bounded prefix may use a winding shortcut
without claiming it is a once-only first-return tour.

## Equal flux does not determine shortcut topology

On the same six-row rotation p(x)=x+1 modulo 6, consider these two valid bijections
on all rows, with every arc length at most six:

- q(x)=x+2 modulo 6 with k(x)=2 has cycles (0,2,4) and (1,3,5).
  Each winds once; total flux is two everywhere.
- q has cyclic order (0,2,1,3,4,5), with outgoing lengths respectively
  2,5,2,1,1,1 along that order. It has one cycle winding twice; total flux is again
  two everywhere. In particular it does not preserve the original anchor order.

Both have the same base permutation, anchor set and exact coverage profile.
Neither is a first-return map. This refutes using bijectivity, total covered
length, or even the complete edge-flux profile to infer shortcut cycle count or
once-only output. The second example emits the original six-row word twice.
For constant-step shortcuts k=s on a length-L base cycle, the familiar special
case has gcd(L,s) shortcut cycles, each winding s/gcd(L,s); arbitrary row-dependent
lengths require the actual q-cycle traversal.

A separate collision witness uses A={0,2} with 0 -> 2 in two steps and 2 -> 2 in
six. Flux is two on ranks [0,2) and one on [2,6); q is not bijective. Changing the
second arc to 2 -> 0 in four steps makes flux exactly one and gives the correct
first-return map. These are arbitrary finite permutations, not BWT-validity claims.

## Sparse algorithm and the cost of its coordinates

The standalone [reference](../../../research/permutation-product-probes/shortcut-flux-certificate/check.py)
provides two entry points:

- `certify_ranked(lengths, ranks, arcs)` accepts **upstream-certified** base cycle
  lengths and each anchor's (cycle ID, rank). It validates distinct, bounded ranks,
  positive integer lengths, original source/destination coordinates, common base
  cycles, and endpoint congruence. It cannot verify an unseen p or its labels.
- `certify(permutation, arcs)` first validates and indexes the entire supplied p,
  then calls the sparse operation. This adapter pays O(n) expected dictionary
  work and O(n) retained coordinates. Its cycle arrays are explicit original-row
  order, not a compressed conjugacy or an uncharged orbit transcript.

On a cycle of length L an arc starting at rank r decomposes as k=tL+s, 0<=s<L.
Add t to the cycle-wide baseline. The remaining s outgoing edges form one cyclic
interval, split into at most two ordinary intervals. Each adds endpoint events;
a sorted sweep produces maximal constant-flux segments. The constructor performs
no loop over k and no word expansion. Endpoint indegrees independently check
bijectivity. Only for a bijective q, an O(|A|) traversal reports its cycles and sums
their integer windings; totals are accumulated in one pass.

With a=|A| and C supplied cycle lengths, this costs O(C+a log(a+1)) comparisons
and expected dictionary operations and O(C+a) input/output/scratch words, apart
from any upstream coordinate construction. At most four event updates per arc
and two boundary positions per touched cycle are required. Each segment has three
integer fields; each sparse rank has a source ID, cycle ID and rank; each arc has
a source, destination and positive count. Charge event dictionaries, sorting,
indegrees, visited set, cycle row lists and coexisting input/output, including
Python object overhead. Arbitrary-precision division, addition and integer storage
cost depend on bit length; the giant cases are not constant-time bit-complexity
claims. Original word dictionaries, certification and eventual output bytes are
additional costs, never hidden in this certificate.

This is not claimed faster than simply checking endpoint indegrees, or comparing
each arc with the next anchor in sorted cycle rank order. Those simpler checks
suffice for bijection and first-return classification respectively. The additional
output is the exact overlap/gap profile and winding decomposition, without
replaying sum k(x) base steps. A shortcut constructor can use it as a diagnostic
oracle; a consumer can use the winding certificate to reject an unsupported
once-only-cycle assumption. No new mandatory adoption gate is introduced.

## Evidence and limits

Baseline de1d0ac55d7c39ada2c83bed1618b1022dae5f53; pre-data question/budget
08b80ff7da; first implementation 86ed7eebd1; sparse-interface refinement and
second implementation 624cc6bd2e. Run 1 and Run 2 are retained beside the
[investigation log](../../../research/permutation-product-probes/shortcut-flux-certificate/investigation.md).
The final code differs from the second implementation only by formatting.

Run 2 compares both entry points with independent edge-by-edge traversal:

- 40,224 exhaustive compatible-map cases: all finite permutations, every anchor
  subset and compatible destination choice through n=4, with each positive arc
  given zero or one extra full turn. It includes 7,312 bijections and 443 exact
  first-return maps, with empty cases included.
- 2,000 seeded sparse-coordinate cases through n=64, including guaranteed
  bijections, multiple base cycles, and empty/multibyte source labels. The oracle
  checks ordered emitted words for each bijective shortcut cycle.
- 29 malformed map, coordinate, rank, step and endpoint fixtures rejected.
- Explicit equal-flux topology and collision witnesses, a missed-cycle case,
  and an arc of 6*(2^80+1) steps represented with zero residual events.
- A supplied 2^80-row cyclic coordinate system with two anchors certifies its
  first-return map with three event positions. Its coordinate certificate is an
  assumption; no base permutation of that size was constructed or validated.
- Zero failures. The two runs together used 4.845 CPU seconds; maximum recorded
  RSS was 9,344 KiB. These are resource-budget observations, not speed comparisons.

Reproduce with `python3 research/permutation-product-probes/shortcut-flux-certificate/check.py`.
The data manifest pins both raw outputs and the final code. This establishes the
mathematical and executable reference contract. It does not prove a Rust/compiler
refinement or a useful decoder break-even. A future sparse constructor may supply
certified cycle coordinates cheaply; otherwise the full O(n) adapter remains paid.
