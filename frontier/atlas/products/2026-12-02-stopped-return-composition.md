# First-return stopping preserves an additive bound under an anchor condition

**Operation:** `absorbing-labelled-return-compose`. **Disposition:** exact
reference operation, proved scoped refinement bound, and finite cost witness.
There is no consumer timing, online decoder price or production adoption claim.

## Contract and the question resolved

The existing [labelled composition](2026-12-01-labelled-band-composition.md)
operation composes bijections with disjoint image bands. Its additive band bound
cannot be used for an arbitrary noninjective map. Stopping paths at anchors does
make intermediate maps noninjective, but it has a stronger property that recovers
the bound after adjacent anchor identity bands are coalesced.

Inputs are a permutation p of integer coordinates [0,n), finite source byte
words L(x), and a nonempty anchor set A represented by maximal ordered intervals.
The first return on A maps x to the first p^t(x) in A for t>0, emitting
L(x) || ... || L(p^(t-1)(x)). Empty and multibyte words, fixed points and multiple
cycles are allowed. Each cycle meeting A retains its cyclic anchor order; a cycle
disjoint from A produces no return query. A marked start outside A has a first
arrival only if its cycle meets A. Following one return cycle is not by itself a
certificate of a decoder's requested output length or coverage of other cycles.

The standalone [reference](../../../research/permutation-product-probes/stopped-return-composition/check.py)
provides `compose` for total, possibly noninjective interval translations,
`absorb` for freezing anchor intervals, and `first_returns` for a band-only
first-return construction. It reuses the established composition probe's exact
word DAG and band records. Dense rows occur only in the falsifier, not these
three operations. The existing sparse rank adapter is unchanged.

## General composition: pay for boundary multiplicity

Let f and g partition [0,n) into Bf and Bg translation bands, with constant
source words. Images must remain inside [0,n), but may overlap. For each interior
source boundary c of g, define mu(c) as the number of f image intervals that
contain c strictly in their interior. Intersect each f image independently with
g's source partition, translate the pieces back, and concatenate the words.
Every image-internal boundary creates precisely one new source piece. Hence

    Braw = Bf + sum_c mu(c) <= min(n, Bf * Bg).

This is the exact pre-coalescing count, including coincident source endpoints.
It also gives Braw <= Bf + mu_max * (Bg - 1) when Bg>1. The reference uses binary
search to find the first intersecting g band and emits subsequent intersections
in source order. With validated inputs it takes O(Bf log Bg + Braw) record
operations plus word interning; validation adds O(Bf+Bg). No global monotone image
sweep is assumed, because the images can overlap.

A concrete general-map failure of the old additive bound is
f = [0,1,2,0,1,2], with the same one-byte word on every source. It has two bands,
both with image [0,3). Let g be identity with word `a` at row zero and `b`
elsewhere. Its two bands have one boundary at c=1, crossed twice. Composition
needs four bands, exceeding Bf+Bg-1=3. All four are semantically necessary:
within each f band the emitted word changes, and between them the displacement
changes. This is a total-map example, not a BWT-derived permutation example.

## Why absorbing powers retain the additive bound

Define g_A(x)=x with empty word on A, and g_A(x)=p(x), emitting L(x), elsewhere.
For every k>=1, g_A^k has two invariants:

1. Each destination outside A has at most one preimage. A path ending outside A
   never hit A, so its source is uniquely p^(-k)(y).
2. On A it is identity with empty word. Coalescing identical displacement/word
   records therefore removes every source boundary between consecutive anchors.

Consider composing f=g_A^k with h=g_A^l, where h has no source boundary internal
to a contiguous anchor component. If two f image bands both crossed an integer
boundary c of h, each would contain both destination rows c-1 and c. Both rows
would then have multiple preimages, so invariant 1 puts both in A. But invariant
2 excludes an h boundary between those consecutive anchors. Contradiction.
Thus mu(c)<=1 for every h boundary and

    Braw <= min(n, Bf + Bh - 1).

The images need not be disjoint. The exact sufficient condition is that every
second-map boundary has an adjacent non-anchor row with unique preimage under
the first map. It is weaker than bijectivity, but not permission to apply the
bound to unrelated hybrid shortcut maps. Artificial retained cuts inside A
invalidate this proof; the reference coalesces identity/empty-word bands before
every square. Unequal word-DAG IDs are never treated as semantic inequality;
the anchor's empty word has one canonical ID, which is sufficient here.

For a first return, take one p edge from each anchor, then absorb for a horizon
at least n-1. A return exists within n original edges because p is a finite
permutation. `first_returns` squares to a horizon >=n, composes p with that map,
and restricts its sources to A. Exact word concatenation and empty emissions on
A prevent overshoot. It validates the original permutation, source/image bounds,
and nonempty disjoint maximal anchor intervals. The finite oracle also checks
outside starts and distinguishes unreachable cycles explicitly.

## The additive bound is not a compact-intermediate guarantee

Take p(x)=(x+1) mod n, A={0}, and one identical byte at every row. For k>=1,
all rows whose forward distance to zero is <=k map to zero. Distinct such rows
have different displacements and therefore need separate translation records,
even if one were to ignore the labels. The remaining active rows share one band;
row zero is the identity anchor. Precisely

    B(g_A^k) = min(n, k+2),   n>=2, k>=1.

The final first return restricted to A has one band, emitting n bytes and
returning to zero. At n=64, k=32 the intermediate has 34 bands, and k=64 has 64,
against one final band. Repeated squaring reduces the number of rounds, not the
number of intermediate records. This is a scoped obstruction to claiming compact
absorbing intermediates merely from a compact final return, not a lower bound
on every first-return constructor.

## Evidence, costs and next use

Baseline: `cb6fc017f0441e3878387bc6c75c908c36661396`. The frozen question/budget
was committed at `2c545007`; the proof-derived positive refinement preceded all
execution at `de83b31d`. The band-only entry point was checked at `1ab4f55a`; the
rotation witness was added at `90a9bdb2`. These are preserved on the contribution
branch. The [investigation log](../../../research/permutation-product-probes/stopped-return-composition/investigation.md)
retains the initial question and amendments. No novelty claim is made for
absorbing maps, first returns or interval intersection themselves.

- All 5,898 general-map/binary-labelling composition pairs through n=3 reproduce
  destinations, ordered words and the exact multiplicity formula. The explicit
  n=6 general-map counterexample passes separately; no minimality claim.
- All permutations/nonempty anchor subsets through n=6 with repeated and
  row-distinct labels, 32,512 n=7 prefix cases and 1,000 seeded cases through n=64
  give 398,595 absorbing squares and 422,329 exact anchor returns, with no bound
  violations. The band-only entry point reproduces each oracle result.
- 699,835 reachable marked starts match ordered words and destinations;
  143,272 unreachable starts remain outside A. Unit labels also check exact
  return lengths. Eleven malformed map/anchor fixtures are rejected.
- 4,158 rotation powers and 63 final returns match the analytical counts.
- Zero failures. The final main suite used 31.50 CPU seconds and 12,032 KiB peak
  RSS; the separate rotation check used under one CPU second. These are resource
  budget observations, not comparative performance evidence. All three runs
  stayed within the frozen 300 CPU-second/512-MiB limits; Run 1 is retained.

Reproduce the main suite with `python3 research/permutation-product-probes/stopped-return-composition/check.py`;
import the same file and call `rotation_witness()` for the size family.
Raw JSON, resource records and SHA-256 manifest are beside the code under `data/`.

Packed accounting may reuse the prior 20-byte band and 17-byte DAG-node layouts
under their bounded integer widths. Charge every live band, all retained DAG
nodes and literal payloads, the anchor component directory (two endpoints per
component), the second-map endpoint index (one endpoint per band), simultaneous
input/output powers, hash capacity, allocator overhead and emission stack.
The Python implementation retains intermediate DAG nodes, and the full-domain
powers also process cycles that do not meet A. Word expansion still costs its
full output size. No decoded transcript or dense rank table is the product.

A constructor can use this as a checked stopping primitive and a falsifier for
its claimed fragment bound. The next useful refinement is to avoid materialising
settled full-domain fibres when only anchor returns are requested, while charging
any discovery or restricted-domain bookkeeping. That is an opening for the
existing constructor programme, not a new obligatory study or hardware run.
