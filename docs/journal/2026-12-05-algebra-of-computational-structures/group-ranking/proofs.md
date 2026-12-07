# Ranking the components that wiring has already joined

**Cited source pin.** All pre-existing repository references in this note are to
`9148c8b1b9ce599bcec40fca8c689ec037de35da`. The frozen experiment specification
is `registration.md` beside this note. New sources are `group_census.cpp` and
`check_endpoints.py`; `groups.tsv` is the all-block integer ledger. No theorem
below asserts a wall time or a DRAM count.

## The input and the observation to preserve

**Specified model.** There are m retained vertices, one incoming and one outgoing
edge at each vertex, and a nonempty word on each directed edge. Its weight is
the word's actual **pre-RLE1 byte length**. A wiring event supplies its source,
destination, code and weight. The algorithm receives events in the native wire
order, but does not receive any text ordinal, segment ordinal, byte position or
successor-derived ordering. A fixed set of K retained vertices provides cuts.
The corpus constructor uses the existing sixteen native anchors. Word IDs are
opaque: equality or canonicalisation of spellings is unnecessary.

**Cited.** Open's forward wire already meets each source, target and spelling;
the incoming-word note identifies this observation without a successor walk.
See `src/open.rs` and
`docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md`
at `9148c8b1b9ce599bcec40fca8c689ec037de35da`. These are the information sources
for the proposed handoff; its endpoint and chunk accesses are additional work.

**Specified observation.** The consumer needs the same ordered words and their
pre-RLE1 byte extents on each marked path. It does not need an original retained
row for every interior byte, arbitrary-row access, or a text position for every
word. RLE1 remains an ordered downstream operation; pre-RLE1 word lengths are
not assumed to be independently additive final decoded lengths.

## Endpoint invariant

**Proved.** Replace each cut vertex by an outgoing copy and a distinct incoming
copy. Initially all resulting vertices are isolated empty paths. At any prefix
of wiring events, the received edges form vertex-disjoint directed paths, and
possibly already closed cycles. Before a not-yet-received edge u -> v arrives,
u has no outgoing edge and v has no incoming edge in that prefix. Hence u is
an exposed tail and v an exposed head, including empty isolated paths.

Store a reciprocal mate at exposed endpoints. On a path from a to b, the mate
at a is b and the mate at b is a. At an isolated vertex the mate is itself.
An incoming event reads a = mate[u] and b = mate[v], joins the left path, the
new edge word, and the right path, then writes mate[a] = b and mate[b] = a.
All newly internal vertices have used their previously missing incident edge;
their stale endpoint entries cannot subsequently be queried in that role.
Induction proves the invariant. There is no search along the route, no
path-compression walk, and no need for a general union-find lookup.

**Proved implementation refinement.** Each exposed head needs the first chunk
of its path, and each exposed tail needs the last chunk. Thus the C++ record
`Endpoint { mate, chunk }` suffices. The chunk field at the new head is unchanged
unless a singleton is created/prepended or the entire left boundary chunk is
merged into the right; the symmetric condition holds at the new tail. Updating
only those fields is equivalent to copying a full component descriptor to both
ends. The source checks each supposedly changed field actually changes.

**Proved cycle case, scoped separately.** If an insertion joins the two ends
of the same component, it closes a cycle. An isolated self-loop is the empty
case. A cycle containing any split cut cannot close in this way. Therefore an
uncut closed cycle cannot contain the marked cut and may be retired. No future
event can touch it, because all its incoming and outgoing edges have arrived.
The Python finite reference implements this extension. The C++ corpus census
explicitly requires a full marked lap and rejects uncut closure; it does not
implement a production short-cycle or malformed-stream adapter.

**Specified accounting scope.** The Python checker keeps closed components only
to compare their members with independent cycle walks. Retiring their payload
in a real implementation requires either a charged traversal of their chunk
links to recycle slots, or keeping that storage until block retirement. The
general-cycle extension does not grant free reclamation or a production budget.

## Packing the ordered payloads

**Specified construction.** A component's ordered codes occupy a doubly linked
list of circular chunks, each with capacity C. On an incoming event:

1. Append its code to the left component's last chunk when one exists and has
   room; otherwise append a singleton chunk.
2. If only a right component exists, prepend the code there when possible;
   otherwise prepend a singleton chunk. If neither exists, make a singleton.
3. Join left and right lists. If their touching chunks together have at most
   C members, merge them, moving the smaller chunk into the larger. On equality,
   move left into right. Circular-buffer append/prepend preserves text order.
4. Retire the empty chunk and make its slot available for reuse.

**Proved order preservation.** The endpoint invariant identifies the operands
as exactly the two paths adjacent to the new edge. Their required order is
left, new word, right. Each append, prepend, link and consolidation preserves
that concatenation. Induction therefore gives every component's ordered words
without an intermediate per-word position array.

**Proved occupancy invariant.** Neighboring nonempty chunks have occupancies
whose sum is greater than C. An insertion into an existing chunk only increases
occupancy. A new singleton is attached only beside a full boundary chunk.
At a join the newly adjacent pair is merged exactly when it violates the
invariant. A merge increases the surviving chunk's occupancy, so its remaining
neighbor relationships still satisfy the invariant.

**Proved final descriptor bound.** For G chunks in K nonempty linear components,
sum the adjacent-pair inequalities. There are G-K adjacent pairs, and each word
is counted at most twice. Consequently

```
C * (G - K) < 2m, hence G < 2m/C + K.
```

This bounds the number of chunk descriptors, not their acquisition cost or
their peak population. In the Python extension that retains an uncut cycle as
a linearised closed component for checking, add one to K for each such component.

**Proved member-copy bound.** When a member moves from a chunk of occupancy a,
the destination has occupancy at least a, and the merged occupancy is at least
2a. Chunks only grow or merge; they never split. Therefore a member moves at
most floor(log2 C) times. The integer ledger counts actual moves M, rather than
charging every member the worst case. For u32 payloads the move traffic is 8M
logical bytes: four read and four written per moved member.

## Weighted offsets and passes

**Proved.** Maintain each chunk's weight as the sum of its actual member word
lengths. Insertion adds the supplied word length; consolidation adds the two
chunk weights. No component-level length is necessary during acquisition.
After all events, following a segment's G_s chunk links and taking prefix sums
of these weights locates each chunk's pre-RLE1 interval. Within a chunk, the
prefix sums of its ordered members' actual lengths locate every word. The two
prefix sums compose to the same byte offsets as a complete marked walk.

The implementation first follows the K anchor endpoints to discover segment
order and traverses each chunk header to obtain segment byte extents. It then
expands each segment's chunk chain into that segment's final pre-RLE1 range.
It need not store an absolute position even for each chunk: a running output
cursor suffices. Chunk metadata supplies the length prefix without retraversing
the member edges. Every member still has to be read and spelled at expansion.

**Specified pass account.** The construction has a linear endpoint-initialisation
pass and one pass over wiring events, containing indexed endpoint/header accesses
and the counted chunk moves. Delivery has one linked chunk-header pass for
weighted extents and one chunk/code pass for expansion. The latter passes also
perform indexed dictionary accesses. This is not a theorem about two fully
streamed memory passes. The event pass performs per-word indexed work, and the
chunk passes follow links. Its work bound is O(m log C + G + emitted bytes),
with fixed C in the registered instances, not sublinear work in the word count.

## The prefix peak is a different quantity

**Proved.** Any nonempty received-edge path needs at least one live chunk in this
representation. Future words may separate many such paths even when final G is
small. The final occupancy inequality therefore cannot bound the largest number
of chunks simultaneously alive during wiring. With fixed-capacity chunks and
recycling, payload capacity can reach 4C times that peak live count, plus headers
and page rounding. A bump allocator would instead pay the total allocation count.

**Proved.** A free-list allocator that uses a retired slot whenever one is
available has high-water slots equal to its maximum live slots: it extends the
arena only when every existing slot is live. The C++ checker asserts this
identity and reports separately the 256-chunk-page rounded capacity. Its supplied
form preserves the producer's chunk IDs and pages, including high-water holes.
The smaller compact-live image is only an offline diagnostic; there is no free
compaction or pointer-remapping pass in this construction.

**Cited connection.** The pending-occurrence obstruction in
`docs/journal/2026-12-05-algebra-of-computational-structures/how-many-words-must-wait-during-open-wiring.md`
at `9148c8b1b9ce599bcec40fca8c689ec037de35da` counts waiting occurrences, not
descriptors. This construction makes that distinction explicit: future joins
reduce final descriptors, while prefix fragmentation still contributes real
acquisition storage and traffic. It grants no early-emission escape.

## Consecutive wire intervals: a tight, narrower result

**Specified restricted rule.** Preserve native occurrence identities and fixed
cuts. A group is a contiguous interval of wire-event IDs consumed forward or
backward. Equal-spelling reassignment is not allowed in this rule.

**Proved.** Let A count within-segment text adjacencies whose wire IDs differ by
one. The minimum number of such groups is exactly m-A. Every other adjacency
must be a group boundary. Conversely, each maximal run of unit differences has
a constant direction: a +1/-1 direction switch would repeat an event ID. Thus
every unit adjacency can be kept, proving attainability and minimality.

**Proved recognition.** Only consecutive wire events can contribute to A. The
later event can check their endpoints directly. A previous destination equal to
the current source gives forward adjacency; a current destination equal to the
previous source gives reverse adjacency. Split cut endpoints suppress segment
seams. No endpoint table or route is needed for this count. The census's twelve
bytes per interval is the registered descriptor layout hypothesis, not an
information-theoretic lower bound on all descriptor encodings.

**Proved scope.** Reassigning equal spellings, giving a group an explicit list
of skipped event IDs, or permitting a more powerful generative rule changes
the model. The native interval count does not bound those representations.

## No inherited stable-merge premise

**Proved.** Endpoint splicing and packed chunks use only the degree-one
permutation property. No step assumes that Open's return map preserves the raw
column's same-byte stable order or can be merged from 256 monotone lists.

**Checked counterexample to inheriting the original byte partition.** On the
incoming-word note's toy L = 1010^17, retained rows (0,1,2,4), the first-return
LF map on retained ranks is (3,0,1,2). The retained sources of byte 1 at ranks
0 and 2 return to ranks 3 and 1, reversing that byte's original stability.
This does not assert a lower bound on the number of arbitrary increasing
subsequences. The source toy is in
`docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md`
at `9148c8b1b9ce599bcec40fca8c689ec037de35da`.

## Exactness and validation scope

**Checked.** `check_endpoints.py` passes 111,535 cases: every permutation, event
order and nonempty cut set through n=4; all n=5 permutations/event orders with
canonical cycle cuts; and 6,000 seeded larger cases through n=200. Capacities
include 16, 32 and 64. Unequal positive lengths include values through 4,096.
The check compares all ordered member IDs and their weighted byte offsets with
independent walks, and checks endpoint, occupancy and copy invariants.
It includes uncut cycles and fixed points, but does not parse compressed input.

**Checked in source and ledger.** `group_census.cpp` records events outside the
candidate by independently recovering and walking dense FL. The acquisition
class receives only the native events and actual lengths. Its post-build
per-member loops that compare source/destination order and weights are explicitly
diagnostic, and are excluded from the counted group-prefix schedule. Code names
are canonicalised by the recorder for checking, but acquisition does not need
or exploit this canonicalisation. Native opaque production code IDs suffice.

**Proved conditional preservation, not an integrated certification.** Equal
pre-RLE1 words in equal order give the same input to the existing RLE1 and CRC
operations. The corpus checker verifies those resulting bytes and stored block
CRCs. It does not certify truncated compressed streams, invalid primary indices,
malformed RLE1, stream CRC failures, emitted-prefix/error ordering, fallback
memory lifetimes or B5 obligations of a future production adapter. In particular,
the C++ full-lap premise cannot be assumed cheaply before construction on general
inputs. A real adapter must retain bounded detection and pay for exact fallback
or separately prove and test the general-cycle integration. No production source
is changed by these checkers.

## Closest prior operations

**Cited; all at `9148c8b1b9ce599bcec40fca8c689ec037de35da`.** The operation searches
were rerun with an explicit pinned `--ref` for list ranking, splice, fragment,
ruling and weighted-orbit. These are the closest relevant records, not a novelty
claim for endpoint splicing, packed deques or weighted prefix sums.

| Prior path | Operation and distinction |
|---|---|
| `docs/journal/2026-10-27-research-synthesis.md`, section 5 | Helman-Jaja ranking walks sublists and writes rank/sublist arrays before scatter. Here exposed endpoints assemble ordered payload groups; per-word endpoint work is still charged. |
| `docs/journal/2026-11-27-contraction-rescue.md` | Explicitly proposes fusing elimination into A6c and replacing full chases with available-rank joins. The present construction is a precise instance, with counted packing and weighted expansion. |
| `docs/journal/2026-11-18-astra-investigation-3.md` and `docs/journal/2026-11-18-switch-elimination/network.rs` | Known-position interval splices, forest boundaries and two-list chains. Those constructors derive/eliminate raw LF interval networks and retain grammar recipes. Here native Open wire events feed bounded ordered code chunks directly. |
| `docs/journal/monodromy/2026-11-15-compaction-rounds.md` | Piece compaction repeatedly sorts/sweeps and memoises removed chains. This construction processes each supplied wire event once with indexed splices and counted payload copies. |
| `frontier/atlas/products/2026-12-02-step-split-path-dag.md` | Retains path geometry for interior-row recovery. Emission-only chunks deliberately retain less: code order and byte weights, not each interior original row. |
| `frontier/atlas/products/2026-12-02-weighted-orbit-slicing.md` | Uses the length homomorphism for weighted navigation. Chunk sums use the same elementary addition without composed bands or binary-lifting tables. |
| `docs/journal/2026-11-20-carbon-depth-audit.md` | Warns that old list-ranking byte/time constants were asserted, not proved lower bounds. None is imported into this ledger or turned into a wall claim. |
| `docs/journal/2026-11-20-producer-consumer-cost.md` | Requires the cost of acquiring, arranging and consuming the object together. Chunk packing moves substantial work into an indexed builder and is not valued by final size alone. |

## Cost interpretation

**Specified.** Logical traffic is the reference indexed-RAM schedule, not the
Python/C++ diagnostics' actual hardware traffic and not memory-controller bytes.
For the supplied full-lap C++ layout the representation-specific delivery count
is exactly 576 + 56G + 4m bytes per block: root setup/readback, two 20-byte header
and eight-byte directory reads per chunk, and one four-byte code read per member.
Common spelling, expansion-length, RLE1, CRC and output work is reported separately
or remains common; the formula is not the entire decoder's memory traffic.

**Specified.** Acquisition charges endpoint initialisation and access, all
scheduled header loads/stores, neighbor links, free-list operations, directory
accesses, code insertion/copies and one actual production-layout length lookup
per event. Event fields are encountered by the real wire and are assumed in
registers at that interface; the offline recorder's array reads are not a claimed
free constructor. No removal of ordinary edge writes or reuse of still-live
OutQ storage is credited without an integrated lifetime/fallback argument.

**Conjectured physical question, unrun.** The reduced final descriptor count may
help a supplied consumer, but its large sparse resident image and its real
acquisition accesses can erase that attraction. Only a frozen copy-free paired
i9 test, charging delivery and all downstream work, can determine whether the
supplied representation preserves the crossing. Only that result can earn a
budget for restoring the real producer. No logical-byte count establishes a
DRAM delta or a wall-time bound.
