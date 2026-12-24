# Which coordinates are actually available?

Let the last column be L, zero-based, with length n and valid mark p.
Stable LF maps row i to C[L[i]] plus the number of earlier copies of
L[i]. Write P for its inverse. The reference output before RLE1 is

    x[0] = p
    x[i+1] = P(x[i])
    b[i] = L[x[i+1]]        (0 ≤ i < n).

This definition also covers a column which no single cyclic text could
produce. [Kempa, §5.1](https://arxiv.org/pdf/1712.04886) samples LF from
a unique sentinel and builds SA and ISA support. Here we only need
the rows in *time order*. Use the inverse translation on each image of
an L-run. It emits the run byte. One query at x[jt] supplies x[(j+1)t]
and optionally the whole t-byte word. Stop at n bytes. A truncated
last word needs no special symbol or divisibility. No sorting of samples,
suffix-array inversion, or row-to-text-index dictionary is needed.

The row can repeat. For L = bbbbaaaa and p = 0, the forward rows are
0,4,0,4,0,4,0,4 and the result is abababab. At t = 3 the start rows
are 0,4,0. No row-to-offset function can represent those visits.
Even a return to p after a jump proves nothing about remaining output.
Backward readout from p, reversing bytes, requires LF^n(p) = p or a
separate proof of byte equality. For L = aba and p = 1, P swaps rows
1 and 2. Forward output is aba, while backward from p and reversing
produces bab. We use forward P for general input. A backwards extension
is credited only with closure. A paid reverse implementation would need
a closure test and fallback.

## A. Ordered intervals

D is the set of first rows of the images under LF of maximal L-runs.
On each resulting interval P is a translation and has one label. For t
steps use the partition into maximal intervals carrying both a common
word and a single translation. Its starts are

    D_t = union over 0 ≤ i < t of P^(-i)(D).

Indeed, two adjacent rows within a piece stay adjacent and emit the
same symbol. At the first broken adjacency either their symbols differ
or their images are separated in L. In the latter case with equal
symbol, extension with further equal labels cannot repair adjacency.
To see why, take any consecutive final
rows with the same t reverse labels. Each LF step preserves consecutivity
because their current L symbols agree. They must have stayed consecutive
throughout. The zero boundary is always included. Forgetting the labels
can coalesce further translations. The plain column in the tables
performs exactly that final coalescing.

Squaring overlays the first copy's image with the next copy's domain.
The two are partitions of [0,n), so the number of overlaps is at most
twice the input size minus one. Within each parent the offsets of
overlaps increase on both sides. First count children of each of the
two parents and prefix-sum in source and destination order separately.
A second merge writes the new translations and the destination permutation
in their final slots. No sort. The work is linear in the sum of layer
sizes, auxiliary space linear in the largest layer. A 16-row directory
plus a bounded scan resolves each query. The checker compares the
translation-only and labelled counts against direct run changes on small
columns. The separate materialiser takes the segments in reverse order,
reads only the supplied starting row, and checks the next boundary. Its
n individual steps are paid **after** acquisition.

## B. Only the final cut set

For a fixed horizon t, write K = |D_t|. On each permutation cycle with
cuts, split it into gaps from one D row up to the next one. Count a gap
of g steps as contributing min(t,g) rows, namely the final cut and up
to t−1 positions before it, excluding the previous cut. This partitions
D_t, so K is the sum of those contributions. Cycles with no D need no
special handling. Their translations and words are read from the
intervals which contain them.

For each d in D, follow LF backwards by at most t or to the next D
encounter, whichever comes first. Set each new cut bit at depths
1..t−1. If we meet a D row even at depth t, remove it from the set of
tails. Thus exactly K LF probes discover all cuts, and the remaining
tails precede gaps longer than t. This is a probe count, not total work.
A bitmap directory maps each set bit to its rank. The table stores a
displacement, not an absolute destination for every source row.

Start at every tail. Initialise the next t rows and t-byte word using P.
Step backwards, maintaining a circular buffer. When moving from x to
y = LF(x), the destination P^t(y) is the old P^(t−1)(x), and the new
word prepends L[x] to the first t−1 old letters. Each D encountered
resets the countdown to t. Stop before the first non-cut outside the
horizon, or on a previously filled D. The backwards fills cannot meet
inside a gap, since the only starting points are D rows. Any unfilled D
now belongs to a cycle whose gaps are all at most t. Seed it once and
stop upon returning. This writes exactly K records, with K more LF
lookups in this implementation and t forward lookups per seed. In
particular a cycle shorter than t does not require padding or a special
period. Seed initialisation may dominate for many tiny cycles.

With r runs, s seeds and q = ceil(n/t), bitmap work costs O(n/64 + r),
rank queries and record updates O(K + st + q) in the word model, plus the
cost of moving t bytes per record and writing n bytes. There are no
intermediate powers. The explicit fixed-size words cost Kt bytes,
displacements 4K, token indices 4q, base arrays 12r, and five bit/rank
directories at peak construction (12 ceil(n/64) bytes each, excluding
allocation rounding). At query time only three directories remain. The
pre-RLE destination and the final output, compressed input, scanner,
decoder pools and actual allocation behaviour are additional. A
directory's zero bit always exists. Row differences use wrapping
arithmetic modulo 2^24, valid because the exact result lies in [0,n)
and n ≤ 900,000. The sampled token index is enough for writing its
entire word independently. A single RLE1 plan over the joined prefix
handles quartets, count bytes, and runs crossing several segment seams.
A pre-RLE position is not a final byte offset until settlement.

## C. Charging only what the path touches

For a position i and a length k, the closest cut on the left has
distance equal to the minimum left slack of the k individual steps.
All shifted trajectories inside that slack stay in the same pieces.
Thus (k, x[i] − min left slack) is a canonical key for a maximal
labelled interval. Likewise its width is one plus minimum left slack
plus minimum right slack. These formulas work on cyclic prefixes too.

Balanced construction with perfect reuse needs one root lookup per
segment and two child lookups per distinct non-leaf key. It rounds out
the last root to full length. The stronger relaxation allows the last
root to be clipped. For every subinterval within a segment let f be the
number of same-key occurrences among **all** eligible substrings in
all segments. In any binary parse, the same substring occurrence is
used at most once, so summing 1/f over chosen occurrences never charges
more than one per distinct internal key. Minimise the sum for each
segment by splitting at every possible boundary, giving leaves cost zero.
Round each charge down at scale 2^32, then take the ceiling of the total
because the number of nodes is integral. This lower-bounds distinct
internal keys, even if identical occurrences choose different splits.
It does not bound all decoding algorithms, or prove how long a lookup
takes. The dense trace and frequency arrays in sparse.rs belong to the
oracle, never the proposed decoder.

## D. What the paired call does

The overlay is confined to a disposable copy of the pinned source.
The original direct worker first scans compact Huffman symbols and
performs the actual run-routing check. For blocks entering the run path
with n ≥ 65,536, modes 1 and 2 take those records and use B with t = 8
or 32. All other inputs take the original route. Each token ID fixes
the bytes of one independently writable interval. Write these intervals
in reverse order, truncating the last one if needed. The unchanged
RLE1 planner then computes the expanded extent, the original scheduler
assigns a destination, and the original writer expands the runs and
checks the actual bytes by CRC. Every call validates the stream chain.
A refused attempt defers to the shipped fallback. A fallback would
invalidate a timed direct success. The constant-time per-block witness
counts entries into the new path.

Mode 3 supplies B's t = 32 table but charges the sequential index
queries. Mode 4 additionally supplies the sequence of token IDs. Both
still decode the front end and actually materialise, settle and check
the bytes. The maps are outside the timer, one map per large block of
the original file, looked up by the compressed offset modulo one file
for this oracle only. Consequently they have a very different cache and
memory regime from the paid arms. Neither is a speed limit. The mode 5
oracle builds a new Open table on every call. It supplies both a start
row and an edited output offset every 256 retained visits, validating
the training input's end and closing row during supply. Twelve pages
form a bounded destination segment. The segment kernel recomputes the
actual codes in twelve independent lanes, charges the unused lanes and
uses the shipped spelling and CRC. No whole code tape. Only the oracle
uses offsets from a previous walk. It is deliberately stronger than
supplying pre-RLE anchors alone. Oracles are for identical known inputs,
never invoked for damage or proposed as routing rules.

## E and F. When jump lengths vary

For E start with one record per run. When extending a piece, its image
intersects one or more next runs. Each intersection gives the corresponding
source subinterval by translation. Continue only children of width at
least w. Rejected contiguous siblings can all use the parent action,
including its shorter length, or each use its own one-step extension.
The parent itself is never lost. This partitions all starts, including
the ones unreachable from p. The oracle uses dense arrays to count work
without penalising any particular implementation of rank. Its q counts
the actual probes to traverse n bytes, not n divided by an average stride.

For F, assign the prefix-trie key at depth j one unit divided by
W(i,j), the width derived in C. When the n starting rows are all
distinct this apportions at most one unit per key even if every possible
occurrence is chosen. A length-k tile also incurs a terminal table charge
divided by W(i,k), and one full query. The best fractional charge for
the first h bytes is the minimum over all inbound tiles of the best
charge to their start plus the tile charge. The minimisation knows the
whole path and may omit all unused records. Using integer millionths of
a nanosecond rounded down preserves the lower direction. The reverse
path sees the same per-step slacks in reverse order, since each step maps
its whole interval to an equally long image. The model covers
horizon-limited, labelled, explicit prefix tries with separate terminal
posting. It cannot exclude compressed paths, token inference from
existing metadata or cheaper query primitives.

## G and H. Shared tokens, including variable lengths

Consecutive cut representatives in one chain spell overlapping
substrings of the same trajectory. With fixed length t, a chain of a
starts spells exactly a+t−1 bytes including its last suffix. A closed
component is unrolled once with that suffix as well. Store predecessor
links during discovery. Seed each chain from the first cut with no
following cut, or one base cut in a closed chain. Writing one byte per
start backwards and reversing the pooled tape suffices. For G the exact
tape size is K+(t−1)s and the base probe count is K+ts. This saves both
the second traversal and almost all duplication of token bytes in B.
A denser consumer can post the same shift and tape address to every
row of its interval to eliminate rank at query time. This avoids a
serial tour for posting, but the n writes and larger array are real.

In H let W(x,d) be the size of the equivalence class of the length-d
**run itinerary** at x. A fixed itinerary determines a consecutive
interval, since every prefix acts by translation and each next run is
an interval. Distance from the left and right boundaries is the minimum
of the corresponding slacks on the path. Let k(x) be the first positive
d with W(x,d) < w or H if that happens no earlier. This is exactly E's
extra policy. For d≥1, W(x,d+1) ≤ W(Px,d) since deleting the first step
retains every lane and may admit more. Therefore

    1 ≤ k(x) ≤ H,       k(x) ≤ 1 + k(Px).

The last inequality is what makes the pooled tape possible without
padding each token to the maximum. Only the first window on each chain
is initialised with individual forward steps. If the window beginning
at x has length k, its immediate predecessor needs at most k+1, so one
prepended symbol and a circular buffer of the previous H rows suffice.
For seeds s the exact tape size is K + Σ_s (k(s)−1) and the number of
base probes is K + Σ_s k(s). The implementation also pays for the
postings and the final reversal. The capacity of temporary arrays,
separate sample pairs (two u32 values each), run input, output buffers
and checks are additional to the logical tape bytes.

**Pruning proof.** At generation d we have the terminal leaves and
the length-d partition of starts still active. A cut introduced by the
next step must pull back the *new* split at length d in the shifted
suffix. It is eligible only if its length-d parent is wide. That wide
parent implies its suffix of length d−1 was wide, so the contributing
suffix split could not have been pruned. Conversely a genuine split
inside a wide parent is required. Base cuts persist, and an interior
start cannot be born twice because P is invertible. Induction from
the base cuts gives exactly the unpruned policy's leaves. Testing all
siblings before inserting any is essential. Two adjacent final cuts
bound a narrow leaf from the first time they were both present, hence
its depth is one plus the later zero-based birth index. Put a depth-zero
sentinel at n. A wide leaf lasts to the cap. The directory needs only
distances truncated at w≤64, including across machine words.

## I. Why reversing the greedy rule counts forward arrivals

Use integer **time**, unrolling any cycle in both directions without
identifying equal rows. Write k(i) for the forward rule above, b(e)
for the same rule going backwards from time e, using the images of
the base pieces. Reversing a given itinerary exchanges its domain
and image, preserving width. Set

    G(i) = i + k(i),         B(e) = e − b(e).

Both functions are nondecreasing. The exact inequality is

    G(i) > z   iff   i ≥ B(z)+1.

For i ≤ z, the forward jump passes z precisely when the z−i steps
from i to z are fewer than the cap and still wide. For zero steps
treat the empty prefix as wide even if n < w. Reverse that prefix
and apply the same test at z. For i > z both sides hold immediately.
Thus the number of forward starts landing at e is the difference of
two successive lower thresholds, 1+b(e−1)−b(e). Periodic extension
makes this true for row indegrees as well. A nondecreasing G is also
why taking the longest allowed next jump minimises the number needed
to cover an extent. Iteration gives G^j(i)>z iff B^j(z)<i. Thus a
forward cover of [i,i+n) and a reverse one starting at i+n−1 and
ending at or before i−1 have equal counts. Starting the reverse rule
at the original mark on a closed length-n path shifts this comparison
by one. Equality of the two measured counts is not required.

The image of a function contains all later images under composition.
A table restricted to R_b = image(G^b) is therefore sufficient after
b ordinary samples. The oracle obtains the time a row leaves the image
by repeated indegree-zero peeling. This is dense analysis only. A key
of a square is the pair of its two successive keys, since the shift of
the first translates to the domain of the second. Count maximal
consecutive equal keys. To pay for holes separately, count active rows
minus adjacent pairs active in the same key. That gives exactly the
number of contiguous fragments for range insertion. A bitmap union can
use masked first and last words, plus a difference counter for spans
of completely covered words and a scan of the word indices.

The pricing DP starts at (b,j)=(0,1). Squaring moves to (b,2j).
A restriction by any already-built d=1,2,...,j (powers of two) moves
to (b+d,j). At each state we can instead finish with the b initial
samples, capped by the required length, and ceil of the remaining
sample count divided by j. The transition prices in LOG.md are
optimistic. In particular identifying new keys in the presence of
holes, keeping old tables and reconstructing token payloads are not
free operations in a decoder.

## J. Compose the stopping schedule before constructing the table

Iterate I's adjunction. For any j≥1,

    G^j(i) > z   iff   i > B^j(z).

The length of a composed action is G^j(i)−i. Its interval is the
cylinder for the full itinerary. Indeed two adjacent rows sharing the
entire itinerary see the same widths and reset boundaries. At the
first change of run ID the still active computation separates them.
Every base cut z now contributes exactly the positions at backward
distances 0 ≤ d < z−B^j(z), including z. Their preimage stops on
another base cut as in B. Therefore the **reverse** stopping rule
computes the full final cut set directly. There is no restriction pass
and no construction of powers 1,2,...,j−1. This works for a cycle
shorter than one action since the argument uses unrolled time and we
stop at a base cut. Full steps that meet another base cut exactly at
the stopping distance connect the two paths but do not reinsert it.

For w=4, bit u of an edge's mask says whether the four rows beginning
u positions to the left of the current one fit in the edge's run.
They also fit in its image, so either orientation uses the same mask.
Intersect masks along the path to detect the first failure. When
prepending one edge in a backwards chain, maintain eight prefix masks
packed from short to long in a u32. Shift by four and insert the full
empty mask, then intersect each nibble with the new mask. The index of
the highest surviving nibble gives the longest wide prefix, capped at
eight. The ring stores the first stride at each previous step. Following
these small indices four times supplies the full length and the ring
gives the destination. No external probes occur in that recurrence.

G^j is nondecreasing, so going back one position can extend the length
by at most one. The initial window of each chain is sufficient for
every later prepend. In particular the short prefixes needed in the
ring never extend beyond the available end. Construction costs one LF
probe per final record plus that initial window per chain, and the
bitmap, node, ring, posting and output costs in schedule.rs. The result
is useful for computing time-ordered anchors even though this scalar
implementation is slow.

## K. From timed words to final byte intervals

A position i in the marked pre-RLE stream is a **possible** RLE1 start
if the next four bytes agree. In F row coordinates the positions for
one letter a form one interval. Begin with its F bucket and repeat
three times the inverse image under P *inside that bucket*. P there
is increasing, so just two lower bounds suffice. Find each by binary
search of the P images of the first rows of the bucket's runs, then a
translation and clipping to the end of the preceding run. This uses
the base run table, including the gaps between its L runs, and does
not need a suffix array.

Let the possible rows be U. For every u in U mark the T-step interval
IDs of LF^j(u), 0 ≤ j < T. If a quartet starts at time i inside the
sampled word beginning at time h, then 0 ≤ i−h < T. Its sampled row
is exactly LF^(i−h)(x[i]), so its ID was marked. Supersets are safe.
An ID may include a non-occurrence, and a quartet may extend across a
word boundary or past the end of the block. Check starts in marked
words in increasing time with up to four bytes of lookahead through
the actual IDs. Skip any start before the parser's next available
position. A whole quartet with no count refuses. Thus the surviving
starts are exactly those of the scalar parser, by induction on the
next unconsumed byte. This proof requires neither closure nor a
one-to-one map from visited rows to time. Above the density threshold
the same test covers all words. The bitset is unnecessary when there
are no candidates.

At each surviving quartet store the position u of its **count**,
the repeated byte c and its count h. All other positions are literal,
including the quartet itself. A pre-RLE boundary at i maps to

    final(i) = i + Σ_(u < i) (h−1).

This holds even when the boundary lands inside a quartet, between
quartet and count, or next to a count of zero. Enumerate page starts
every 256 words with this value and the index of the first edit at or
after the boundary. Each page receives only its own disjoint final
slice. Copy the sampled words between edits and replace each count
with h copies of c. An adjacent page never has to restart a parser,
receive a carry, or accept an overstore. Reverse page order in the
executable demonstrates independence. A single CRC over the completed
destination pays for the final order. The original stream CRC and
direct fallback remain in the call.

With Q cyclic quartet rows, q sampled words, K table entries, M flagged
word visits and e edits, the extra sparse work is O(256 log(r+1) +
QT + K/64 + q + MT + e) plus output and CRC. The live bitset needs
8 ceil(K/64) bytes. It is discarded before placement, leaving the
edits and page starts. If QT>n/4 the alternative scan is O(n).
M can greatly exceed Q for repeated visits or shared IDs. The direct
screen keeps base and table live until finish in the paid restoration.
A production decoder would have to budget that storage explicitly.

## L. A bound across monotone clocks

For a nonnegative weight per raw run, advance to a threshold of
cumulative weight or the horizon H, taking the step that crosses.
Cost is additive and a substring of an admissible prefix is admissible.
The strict inverse comparison in I therefore still holds with weights
and the same cap in both orientations. Unlike a marked threshold in
a source-only coordinate system, an edge's width is identical in its
image. The reversed action at each base cut constructs the required
cut set, exactly as in J. The oracle counts this in time coordinates,
independently of any constructor.

**Scope.** One primitive marked lap. A cut-and-seed builder uses one
base probe of price a per final cut, a record charge b per such cut,
an additional forward window of length k(x) for each cut-chain tail
x, and cost c per query. Its transfer function G is nondecreasing on
unrolled time. Every interval has one itinerary and length. In
particular all rows reaching a D in their action must be cuts. Closed
components, extra storage and all other overhead can only raise the
following bill. Prices are scenario assumptions, not machine bounds.

Take the actual disjoint sampled tiles [s,e), with the last clipped.
If one contains a D, write d for its last such time. For every
s ≤ i ≤ d, G(i) ≥ G(s) ≥ e > d. Each such i is therefore a cut.
If the chain extends to e−1, that tile pays (a+b)(e−s). Otherwise
its first tail x ≥ d has k(x) ≥ e−x and that many seed probes. Including
cuts through x it pays at least a(e−s+1)+b(d−s+1). No cut or tail is
charged twice because the tiles are disjoint. Charge the minimum of
these expressions, or zero on an empty tile, plus c in either case.

Minimise this sum over **all** tilings with lengths 1..H, relaxing
even the requirement for a consistent policy. The prefix value V(e)
is nondecreasing since truncating the last tile cannot raise its
charge. Among empty incoming tiles choose the earliest legal start.
Among occupied ones both charges depend on s only via V(s)−(a+b)s.
Maintain its sliding minimum for max(0,e−H) ≤ s ≤ d with a monotone
deque. Each possible start enters and leaves at most once. The oracle
checks against the explicit recurrence on all small cut patterns.

For a regular spacing guarantee k ≥ A before clipping, at least |D_A|
records are compulsory. The backward support and forward seeds cover
all positions from A−1 steps before each D through A−1 after. The
earlier rows are cuts. After a cut either the chain continues or a
tail seeds at least A steps. The union has size |D_(2A−1)| by shifting
along the permutation. Thus another bound is

    a |D_(2A−1)| + b |D_A| + c ceil(n/H).

Both reported bounds also reserve the stated base and store charges.
Neither is a bound on techniques that avoid these cut or seed probes.

### L. Forced extensions on equal prefixes

A stronger check is possible when the predicate k(x)>v depends only
on the first v run IDs. This includes every fixed or weighted clock
in L. Observe that the predicate is about *continuing after v*, not
the length after looking at the next run. Retain the primitive lap,
nondecreasing G, same cut-and-seed costs and a sequential query per
tile. No restriction to nearly regular spacings.

Take the cylinder C of a v-step run itinerary, v≥1. It is a row
interval. Call it active if the rule continues after v steps there.
Every time j such that [j,j+v] is inside a single sampled tile
**forces** its entire cylinder active. In fact G(j) is no earlier
than the end of the tile, so k(j)>v, and the premise transfers that
fact to C. Include these demands at every internal j, not just the
sampled start. This implication survives clipping the final tile.

Use a primitive lap to put the rows in circular time. Let D be the
original cuts in that order. For each u outside D let d+ and d− be
the positive distances to the next and previous D respectively.

* **Split.** Assign a split event for u to the cylinder of length d+
  at u. If active, u's action reaches its first D and necessarily
  introduces a cut. For d+≥H it cannot be active. Distinct u charge
  distinct records. Every D already pays one probe and one record.
* **Coverage.** The paid probes include the union of the time
  positions covered by actions starting at D. To see this, follow
  consecutive cut positions after any D. Each costs a probe. If they
  end at a tail, the tail's forward seed supplies the rest of the
  original action by monotonicity of G. A closed cut chain is covered
  already. Thus every covered position costs at least one probe,
  even if many actions pass through it.
* **Ownership.** Either charge all extra probes solely to the splits,
  or assign each u to a unique prospective source of its probe. For
  d+≤d− choose its split event. Otherwise choose the length-d−
  cylinder at its previous D. Activation forces coverage of u.
  This second allocation can charge a non-cut position. Regardless
  of probe allocation the posting charge always follows the split.

For each cylinder add its associated event prices, then give every
occurrence the same share, rounded down to 0.0001 ns. At a fixed v
each occurrence belongs to at most one tile. Primitivity implies
at most |C| such demands, so the total never exceeds the active
cylinder cost. Inactive cylinders contribute zero. The two ownership
rules are alternatives. Take maxima of valid bounds, never a sum.
Using both split-only and nearer-D allocations is helpful because
the relaxation can assign a small share to an infrequent demand.

Let A(i,k) sum these shares at i for 1≤v<k. The cost of the demands
in one tile starting at i is

    T(i,0) = 0
    T(i,k) = A(i,k) + T(i+1,k−1).

The minimum over arbitrary tilings obeys

    V(n) = 0
    V(i) = query + min( T(i,k) + V(i+k) : 1 ≤ k ≤ min(H,n−i) ).

Add the fixed D charges, run metadata and stores. The oracle in
[forced.rs](forced.rs) enumerates events by walking the gaps from both
ends and maintaining minimum slacks. Group by (v, left edge) and
distribute through the inverse of the known lap. The tile recurrence
costs O(nH) time and O(H) additional space beyond the occurrence
lists and the oracle path. This is a lower bound under a particular
cost model. The full lap, the positions of D in time and the DP
are **not** assumed available to an actual decoder. Explicit tests
check run-ID equality classes, all tilings and all prefix-consistent
nondecreasing clocks of cap four on short primitive examples.

### L. Free selection of regular spacing

Let K(t) = |D_t|. Since K(t) = Σ min(g,t) over the gaps on the lap, it
is nondecreasing and concave. A straight chord joining its values at
adjacent powers of two is a lower bound. Rounding that chord **up**
to the next integer is still a lower bound on integer K(t). After the
last observation use K(256). The check in [envelope.py](envelope.py)
tests all gap contributions through 256, including saturation.

Take any positive H and set A = ceil(H/2). Replacing an odd H by 2A
can only decrease the lower charge, since A stays fixed and the query
count cannot increase. Give away the first query. With k the lower
chord, the remaining bill in ps, in addition to 294r + 100n, is at
least

    a k(2A−1) + 294 k(A) + 4450 floor((n−1)/(2A)).

Here a is 1330 or 4450. For A ≥ 129 even the first two terms alone
are at least a K(256) + 294 K(128). Minimise over this last case and
A = 1..128. No assumption about how a clock chooses a length inside
the range is needed beyond the construction and coverage premises.
For the separate comparison on the six frozen rules, charge their
actual query and forward counts, including their initial lookup.

To transfer the bill to the planner, multiply each Open block's MTF
runs, strips, elimination steps, bands and retained rows by the stock
unit rates for their respective stages. The last count is used for
wiring, chase and spelling separately. The planner uses **all** runs
for pass 1. Its 6,020 non-Open runs contribute 0.05093 core-ms on ×4.
Leave these untouched (even granting them would add only 0.0031
percentage points). Reconcile the sum against the seven aggregate
stage charges in [price.py](price.py). Allocate the complete fresh
touch reserve in proportion to Open output bytes and also report a
sensitivity with no such reserve. In each block keep the positive
part of credit less reserve less bill. Convert four times the sum to
a fraction of baseline wall using the same κ and overlap. This is an
idealised additive selection model. It neither predicts scheduling
interactions nor bounds the performance of a different way to obtain
the positions. The underlying block-level calibration and the split
come from the [stock census](../../cost-map/results/block-costs.tsv).

### L. Giving away every exposed sample

The backward discovery steps lie at most H positions before a base
cut. With the indicated clocks, a maximal chain ending before a gap
ends at a base cut. Indeed, a cut required by reaching a *later* D
forces the next row to reach the same D by monotonicity. The seed
starts at the tail, or at a base cut in a closed component. Therefore
its forward probes stay within H of D too.

Give every sample in either range away. This even waives the cost of
finding its global time. Between two consecutive D at distance g on
the primitive circle there are max(0,g−2H−1) uncovered rows. Every
consecutive H rows contain at least one sample because the time gaps,
including the clipped gap back to the primary, are at most H. Disjoint
windows within these uncovered rows thus require at least

    floor(max(0,g−2H−1) / H) ≥ max(0,g−3H) / H

charged queries, before the separate waiver for the initial lookup.
These windows do not cross between gaps. Summing over gaps gives
(n−K(3H))/H. Here an **upper** bound U on K is needed, so extend the
previous secant to the right and the following one to the left, where
available, taking the smaller value and also bounding by n and the
next observation. This is the same concavity inequality with a
different unknown. Round down to integer U and use

    max(0, ceil((n−U(3H))/H) − 1).

The same minimisation over even H is valid because increasing H by
one also enlarges the free region. For H ≥ 257 waive every query as
before. This relaxation leaves the cost of constructing the required
cuts and seeding their chains intact. It does not give random access
to another lane of a translated interval from a free visit to its
representative. The example verifies the count on every nonempty cut
pattern and every marked sampling subset through n=8. The script also
checks the upper secants on individual gaps and longer combinations.

## Checked laws and their limits

[Anchors.lean](Anchors.lean) uses Lean 4.37.1 with Std alone. Its stable
ordering premise is the forward form of the repository's
[lf_lt_lf_iff](../../lean-bwt/LeanBwt/BWT.lean). It proves the following
laws without assumptions about cycle length.

* `sampled` indexes a time point by a whole jump count and remainder.
  `base_cut` identifies the LF images of the maximal run starts.
  `cut_pullback` proves the exact positive-horizon formula for the
  coarsest labelled translation cuts.
* `paired_stops` handles a common subinterval-closed predicate and
  `weighted_pair` instantiates it with nonnegative additive costs.
  `arrivals`, `inverse_schedule` and `force_prefix` give the inclusive
  preimage thresholds, the reversed iteration law, and L's local
  implication for decisions shared by a prefix class.
* `flag_complete` proves inclusion of any hit in the possible word IDs
  and `disjoint` proves non-overlap for independently weighted positions,
  including zero-width count bytes.
* `support_chord` proves the chord inequality for sums of truncated
  gaps at any two bracketing horizons. `uncovered` proves the integer
  window inequality.

These facts are conditional on the stated maps, tests and widths. They
do not verify Rust, establish the equivalence of the machine parser,
prove the complete cost relaxations or attest a hardware price. The
direct column, parser and numerical checks exercise those other layers
separately. [Axiom readback](data/lean.txt).
