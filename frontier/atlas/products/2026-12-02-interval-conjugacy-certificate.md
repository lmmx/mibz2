# Minimum translation-band conjugacy to a unit rotation

**Operation:** `minimum-translation-orbit-rank`. **Disposition:** exact reference
constructor, certificate, power query and label adapter, with a sharp scoped
compactness obstruction. No decoder speedup, BWT-validity claim, current price,
packed-memory result or production change.

## The exact minimum is visible before orbit traversal

Let p be one cycle on original integer coordinates [0,n), n>=1. Let
r(y)=(y+1) mod n. A conjugacy q is a bijection satisfying q(p(x))=r(q(x)).
Represent q by maximal nonempty integer intervals on each of which q(x)-x is
constant. These are ordinary translation bands, not affine or modular-affine
pieces. Define

    E = |{x : 0 <= x < n-1 and p(x) != x+1}|.

Then the **minimum possible band count over all such q is exactly E+1**.
Moreover, for any particular q its canonical band count is

    E + 1 + 1{z < n-1 and p(z)=z+1}, where q(z)=n-1.

The reference [constructor](../../../research/permutation-product-probes/interval-conjugacy-certificate/conjugacy.py)
attains the minimum with q(n-1)=n-1. It does not walk the original orbit when
long consecutive chains are present. Supplied input bands may be noncanonical;
redundant source cuts do not change E or the returned minimal q.

**Proof.** At each x<n-1 where p(x)!=x+1, q cannot have
q(x+1)=q(x)+1: that equality and the conjugacy equation, together with q's
injectivity, would force p(x)=x+1. Thus every one of these E positions forces a
band boundary. Conversely, if p(x)=x+1, the conjugacy equation says that q(x+1)
is q(x)+1 except at the unique wrap position z where q(z)=n-1. At that position
the difference is 1-n, giving one additional boundary if z<n-1. These exhaust
all possible boundaries. All n-cycle conjugacies differ by a rotation of the
rank coordinates, so choose the phase with z=n-1; the extra boundary disappears.
For n=1 the formula gives one identity band and no interior boundary.

This is a necessary-and-sufficient result in a specified representation model,
not a universal compression bound. It gives a cheap exact selector: count the
rows in non-+1 input bands below n-1 before allocating any q records.

## Construct and certify using chain endpoints

Cut the original coordinate line after every offending x. The resulting
K=E+1 intervals are maximal chains whose internal edges are x->x+1. Every chain
endpoint maps to a chain head: an interior target already has its predecessor
inside that chain, and bijectivity excludes a second incoming edge. Therefore
p induces a permutation of the K chain heads, and expanding its cycles gives
exactly the cycles of p.

Starting at p(n-1), traverse this endpoint permutation. Assign each visited
chain a consecutive rank interval of the same length. Its rank map is one
translation; source-sort these K records and image-sort them to get q and
q inverse. Exactly K endpoint lookups are performed. Returning early to an
already visited chain reports `MultiCycle`; a valid multi-cycle permutation
cannot be conjugate to a single rotation. This is an operation-domain decision,
**not a new malformed-input rule for mibz2**. The ordinary periodic and marked
multi-cycle BWT semantics remain unchanged.

The original map is validated by checking its source partition and sorting its
translated images to check a full image partition. This costs record work,
without enumerating rows. A finite `max_chains` cap refuses materialisation when
K is too large, before allocating its endpoints; such a refusal is explicitly a
resource result, not evidence about p's cycle count.

`certify(candidate)` validates the supplied candidate's bijection and overlays
its source bands with the constructed q. A candidate is another conjugacy iff
(candidate(x)-q(x)) mod n is constant. Both displacements are constant on an
overlay piece, so one difference per piece suffices. The iff follows because a
map commuting with an n-cycle rotation is a rotation: its value at one point
determines every other point. The candidate can retain redundant bands.

## Original-coordinate queries and ordered labels

For any integer exponent k, including negative k and complete repeated periods,

    p^k(x) = q inverse ((q(x)+k) mod n).

This gives an exact original-coordinate power query using two band searches,
not k dependent p lookups. No original coordinate is discarded, and an arbitrary
marked row remains an original coordinate. The operation supplies no hidden
n-entry rank or inverse directory.

Given a separate full partition into L source-word records, each carrying an
arbitrary finite byte word lambda(x), transport it as
lambda'(y)=lambda(q inverse(y)). Intersect its source intervals with q's source
bands, translate each piece and image-sort the result. There are at most
K+L-1 pieces before coalescing equal neighbouring byte words; all payloads and
directories are retained and charged. This is a pullback of labels, rather than
concatenation of path words, and reuses the interval-refinement principle in the
[labelled composition receipt](2026-12-01-labelled-band-composition.md).

The real `emit` consumer starts at q(mark), visits these cyclic label intervals,
repeats their words for the relevant number of **original steps**, and maps the
endpoint back. Empty words still advance steps; multibyte words do not change
step counts. Output order is exactly lambda(x), lambda(p(x)), ... . Each call
has a byte-allocation cap, but no claim of sublinear byte emission. Its loop can
still revisit every label interval every period. A heavily fragmented label
partition may amount to a reordered transcript; all those records and bytes
must be paid, and they are not called a compact product here.

## Two input bands can force n rank bands

For odd n>=3, take p(x)=(x+2) mod n. This is one cycle and has only two
translation bands. Yet p(x)!=x+1 at every x<n-1, so **every** translation-band
conjugacy to unit rotation has n bands. For n=5, p=[2,3,4,0,1]; the constructor
returns q=[2,0,3,1,4], whose displacements [2,-1,1,-2,0] all differ.
Small input band count therefore cannot justify promising compact orbit ranks.
The obstruction is stronger here than the generic additive composition bound.

It is also deliberately narrow: q(x)=(2 inverse mod n)*x mod n is a compact
modular-affine conjugacy, up to phase, with paid modular arithmetic. Direct
rotation powering p^k(x)=(x+2k) mod n needs no q at all. These explicitly escape
the translation-only model; the result is not a lower bound for every operation,
representation, constructor or decoder. It is not a retry of the historical
Open row-renumbering layout STOP in `frontier/dead-ends.tsv`.

## Costs, evidence and use

With B supplied p bands and K predicted chains, validation costs O(B log B)
comparison work; discovery O(B+K); endpoint lookup O(K log B); construction and
inverse sorting O(K log K). Retained rank state and construction scratch are
O(B+K) records in addition to the input; queries use O(log K) comparisons and
integer modular arithmetic. A supplied candidate with J bands is validated in
O(J log J), then checked in O(J+K). Label transport uses O(K+L) intersections
and O((K+L) log(K+L)) sorting; comparing/coalescing equal byte payloads also pays
their lengths. Integers pay their bit lengths, not an unconditional unit-cost
assumption. Hash-directory operations have expected constant lookup cost, not a worst-case
hash bound. Python tuple, object, hash-directory and sorting overhead is real;
there is no packed-byte or resident-memory saving claim. `emit` pays label-range
lookups, temporary repeated-word bytes, bytearray growth and the final byte copy.

The question, decision rule and finite budget were frozen at `550c2a7c`; the
first executable falsifier was committed at `a0d612e9`, before its execution.
Baseline/source pin: `c4c0a30821d3bdc7de837daa8252fb1bdaa737f8`.
The [investigation](../../../research/permutation-product-probes/interval-conjugacy-certificate/INVESTIGATION.md)
and [raw result](../../../research/permutation-product-probes/interval-conjugacy-certificate/data/finite.json)
retain the exact source hashes and seed. Run
`python3 research/permutation-product-probes/interval-conjugacy-certificate/check.py --check`.

- All 5,913 permutations through n=7, plus 300 seeded permutations through n=80
  and 100 generated chain fixtures: 6,313 cases. There are 994 single cycles and
  5,319 correctly rejected multicycle inputs.
- 11,217 rank phases obey the exact band formula and minimum; all candidate
  bijections through n=4 also agree with the independent conjugacy equation,
  including 132 rejected nonconjugacies.
- 78,519 original-coordinate power queries and 44,868 ordered-label queries
  match independent dense traversal, including empty/multibyte labels, negative
  powers, zero steps, periods and wrapped marks.
- 3,043 nonunit coprime rotations through n=101 have two p bands and exactly n
  constructed q bands. Thirty-seven invalid-input/resource cases reject.
- A 1,000,000,000,001-row single cycle uses six input bands, three chain endpoint
  queries, three q bands and three transported label pieces. Queries with
  magnitude 10^30 remain exact, and a 500-billion-step empty-labelled chain is
  skipped before emitting three bytes. A same-sized +2 rotation predicts n
  required chains and is refused under cap three without enumerating them.
  An additional empty-labelled 10^30-step fixture and a redundant-input-band
  fixture pass without sequence-repeat overflow or artificial rank cuts.

All checks pass. Execution resource records accompany the raw results; these
measure validation cost, not consumer throughput. No novelty claim is made for
chain compression or orbit-rank conjugacy themselves. The reusable contribution
is the exact minimum and early refusal criterion, its band-only constructor and
certifier, and the explicit labelled original-coordinate consumer contract.
Existing constructor/composition research can use this when +1 chains are long,
or reject the translation-to-unit-rotation representation before attempting an
expensive orbit layout. Whether useful decoder inputs meet that condition is
unmeasured; this receipt creates no mandatory follow-on claim or hardware run.
