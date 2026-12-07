# Frozen count: endpoint fragments, then packed code chunks

**Checked (entry pin).** The investigation starts at master
`9148c8b1b9ce599bcec40fca8c689ec037de35da`. The evidence snapshot is
`d8c7f04348e0d35242db79fb7d371456d060fd04`; corpus windows are
`windows/wikidata-20261019/` at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. No new grouping census has run when
this file is frozen. Existing Open admission and word counts have been read.

**Conjectured question.** Can a representation assembled from the native wiring
events name groups in text order without first ranking or walking their members?
This is a count and exactness investigation, not a target-machine speed claim.

**Specified candidates.** Preserve the existing native word occurrences, native
wiring order and sixteen retained-rank anchors. Split each anchor's incoming and
outgoing endpoint so that an admitted full marked lap becomes sixteen paths.
The acquisition algorithm receives only source rank, destination rank, word ID
and its actual spelling length. Text ordinals, byte positions and successor
walks are forbidden inputs to acquisition.

1. Consecutive wire-ID intervals, forward or backward. Recognize adjacency by
   comparing the two endpoints of consecutive events, excluding anchor cuts.
   Count the unique maximal intervals and their exact minimum descriptor count
   in this restricted rule. Equal-spelling occurrence reassignment is excluded.
2. Endpoint-spliced circular code chunks, primary capacity **32**. Capacities
   **16 and 64** are predeclared sensitivities, not alternatives selected after
   seeing the counts. On an arrival, append to the left component if present;
   otherwise prepend to the right, or create a singleton. Link two components
   and coalesce their touching chunks when occupancies sum to at most capacity,
   copying the smaller chunk into the larger (left into right on equality).
   Recycle empty chunk storage. Maintain actual byte weights per chunk; do not
   carry a per-word text ordinal or a per-event component byte total.

**Specified cost model.** Count logical accesses of an explicit scalar indexed
RAM schedule, separately from the C++ checker's diagnostics and offline event
extraction. Endpoint records contain two u32 fields (opposite endpoint and
boundary chunk). Chunk headers contain five u32 fields (previous, next, circular
head, occupancy and byte weight). Count initialization, endpoint reads and
writes, header reads and writes, neighbor-link changes, allocation and recycling,
initial code writes, consolidation reads and writes, final descriptor ranking,
and code reads. Count any slab-directory accesses separately. Supply real word
lengths through the production layout: one lens byte and eight offset bytes for
a word longer than sixteen bytes; retain this acquisition charge separately
from normal emission. No zero-initialization of unused payload slots is assumed.
Report live, high-water and reserved capacity, including headers and arena pages.

**Specified comparisons.** The delayed reserved-slot baseline performs 8m logical
slot bytes and receives 4m position bytes, 4m code bytes and 128 header bytes per
block. Its positions still have an unpriced real producer. The ordered-code
crossing reads 4m payload bytes plus its own headers and metadata. Compare the
new representation's supplied delivery separately from its real acquisition.
Credit displacement only of operations named in the source; in particular do
not assume the endpoint map can overwrite still-live OutQ storage. State the
4m ordinary edge write separately, without crediting its removal until fallback
and lifetimes support it.

**Specified checks.** Recover every one of the 233 admitted distinct Open blocks.
For all three capacities reconstruct all pre-RLE1 bytes, decoded bytes and stored
block CRCs. Check the adjacency-occupancy invariant, positive real weights, exact
group-offset prefixes, endpoint correspondence, group count bound and the
doubling bound on copied members. A finite checker also covers arbitrary small
permutations, event orders, cut sets and nonuniform weights. Malformed-input
behavior of the production decoder is unchanged: this contribution changes no
decoder code. A future integrated path owes the existing bounded fallbacks and
output/error contract; valid corpus checks are not that certification.

**Specified split and decision.** Apply the same construction to the first 117
and last 116 filenames; publish each row and both split totals. There is no
fitting and no wall-time prediction. A wrong output, weight, endpoint or bound
invalidates that run; retain any failed run and correct the checker before
counting again. A small final group count establishes only the mathematical
escape from one descriptor per occurrence. Publish peak allocation and the full
producer ledger even when they reverse that attraction. For the restricted
wire-interval rule, 12g >= 4m means its three-u32 descriptors alone cost at least
the supplied per-word positions it aims to replace; this is a storage screen,
not an impossibility or timing verdict. No byte or group threshold earns a speed
claim or a paid production-constructor budget.

**Specified physical boundary.** New DRAM bytes and wall savings are unmeasured.
Do not equate logical traffic with IMC traffic or subtract it from the measured
1.10 GB crossing. If a supplied delivery is taken to hardware, first freeze a
paired copy-free experiment charging its complete footprint, descriptor ranking,
payload reads, expansion, RLE1, CRC and the same caller. Only a replicated crossing
earns a subsequent real-producer comparison. This census cannot substitute for
either test.

**Specified finite budget.** One coherent investigation: the two grouping rules,
the three predeclared capacities, finite checks, one all-block census and fixes
for concrete correctness or accounting errors. No VM timing. Leave the exact
construction, its counted cost and a falsifiable hardware handoff; do not build
a new production decoder or broaden into other stage boundaries.
