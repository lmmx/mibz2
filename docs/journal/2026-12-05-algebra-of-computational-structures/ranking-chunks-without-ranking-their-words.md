# Ranking chunks without ranking their words

**Proved; checked.** Open's wiring can acquire text-contiguous groups without
receiving word positions and without first following the word routes. Treat the
arriving edges as joins of exposed path endpoints, keep their words in small
circular code chunks, and rank the resulting chunks by their actual byte
weights. On all 233 distinct Open blocks, a fixed capacity of 32 codes gives
**1,102,845 groups for 26,567,581 words**, with exact pre-RLE1 bytes, decoded bytes
and stored block CRCs. This is an exact construction of the missing order, not a
fast decoder result. [Proof and finite checker][proofs] · [Every block][ledger]

**Checked.** The construction changes the price of obtaining that order. Its
specified scalar schedule performs **14,043,355,252 logical acquisition bytes
per x4 decode**, followed by **672,655,408 representation-specific delivery
bytes**. Its largest producer allocation is **9,539,112 B**. Neither its DRAM
traffic nor its wall time has been measured. A few final ranks do not make the
arrival process cheap. [Counted schedule][census] · [Accounting and exclusions][receipt]

**Checked (pins).** Entry master is
`9148c8b1b9ce599bcec40fca8c689ec037de35da` (M). The checkers, ledgers, registration,
proof and audits cited here are at
`14936aef69e2aa4baee5125c7a0eab3b71cfa5a6` (D), under
`docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/`.
Corpus windows are `windows/wikidata-20261019/` at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. The evidence snapshot is
`d8c7f04348e0d35242db79fb7d371456d060fd04` (E). The separately read row-wiring
result is at `1f9dcf78d9369c949d54a4c40f018f08009578cb`, rather than M.
[Input and prior-result reproduction][basis] · [Timing receipt audit][timing]

## The object is an ordered fragment with exposed ends

**Cited; checked.** The consumer bound allows a compact rule to represent many
pending occurrences. Its 39,039 minimum with sixteen final pieces is not a
descriptor lower bound. The concrete delayed-slot consumer receives one u32
position per word, then writes and reads one u32 slot per word. On x4 that is
425,081,296 position bytes and 850,162,592 slot bytes, in addition to code input
and headers. Its recorder obtains the positions by following the full marked
lap. Both slot ledgers and both compulsory-end census implementations were
reproduced before using this boundary. [Consumer result at M][consumer] · [Audit][basis]

**Proved, for an insertion that does not close a cycle.** A wiring event supplies a directed edge u to v and a positive-length
word. Before that edge arrives, u has no supplied outgoing edge and v has no
supplied incoming edge. Consequently u is the exposed tail of one current path
and v the exposed head of another. If their other ends are a and b, the new path
is the left path, the new word, then the right path. Only a and b become its
exposed ends. This is a constant number of endpoint lookups and updates; it
requires no search through either path. [Endpoint invariant][proofs]

**Proved.** Split each of the existing sixteen retained-rank anchors into its
incoming and outgoing copy. The word on the edge ending at an anchor stays on
that edge. A full marked lap becomes sixteen paths even though their text order
is not known. At completion, each starting anchor's opposite endpoint identifies
the next anchor. Sixteen endpoint records suffice to order these paths. A dense
record with two u32 fields, the opposite endpoint and the boundary chunk, is
enough during construction. The field at a newly internal endpoint can remain
stale because that endpoint will never again be queried in the consumed role.
[Proof][proofs] · [Compressed implementation and independent review][review]

**Proved scope.** This operation uses only the permutation's incidence and the
word lengths. It does not assume that raw LF's increasing byte sequences survive
Open contraction. The finite checker covers arbitrary permutations, arrival
orders, cuts and unequal lengths. A closure without an anchor is recognizable;
discarding its payload still requires charged reclamation or retaining storage
until block retirement. The corpus constructor deliberately handles full marked
laps and rejects uncut closure. These statements do not certify the decoder's
short-cycle or malformed-stream integration. [Finite checker][finite] · [Scope][proofs]

## Make the fragments physically ordered, in bounded chunks

**Checked (frozen construction).** The primary capacity C is 32; 16 and 64 were frozen
as sensitivities before the census, with no capacity selected from the results.
Each chunk has C uninitialized u32 code cells and five u32 header fields:
previous chunk, next chunk, circular start, occupied count and byte weight.
Chunks of a fragment form a doubly linked list. The arrival rule is fixed:

1. If the left fragment exists, append the word to its last chunk; allocate a
   singleton chunk if that chunk is full.
2. Otherwise prepend it to the right fragment, or create a singleton if neither
   fragment exists.
3. When both fragments exist, concatenate them. If the two touching chunks fit
   together, copy the smaller into the larger, using circular prepend or append.
   On equal sizes, copy left into right. Recycle the vacated chunk.

[Frozen rule][registration] · [Exact implementation][census]

**Proved.** Every neighboring pair of chunks contains more than C words. Adding
to a boundary chunk only increases its occupancy; a new singleton touches a full
chunk; merging a pair only enlarges the survivor relative to its remaining
neighbors. If path i ends with g_i chunks and there are K nonempty paths, pairing
disjoint neighboring chunks gives

\[
(C+1)\sum_i\lfloor g_i/2\rfloor\le m,
\qquad
G=\sum_i g_i\le {2m\over C+1}+K.
\]

The simpler strict bound C(G-K) < 2m is also checked by both implementations.
The theorem gives few final descriptors independently of any text pattern.
[Proof][proofs] · [Finite and corpus checks][finite] [census]

**Proved.** A copied member leaves a chunk of size x for a chunk of size at least
x. Its containing chunk then has size at least 2x. Chunks never split or exceed
C, so each member is copied at most floor(log2 C) times. Circular insertion
avoids shifting the larger payload. The census charges the actual copies, not
the upper bound. At C=32 there are 24,003,118 copies on distinct blocks, or
0.90347 per native word; on x4 their u32 reads and writes cost 768,099,776 logical
bytes. [Proof][proofs] · [Copy ledger][ledger]

**Proved; checked.** A chunk's weight is the sum of the actual pre-RLE1 spelling
lengths of its members. Insertion adds the new word's length; merging adds the
two weights without rereading those members' lengths. After construction, a
pass over G headers computes the sixteen segment byte extents and their bases.
Expansion follows the chunks and accumulates each member's length locally.
There is no per-word rank array, per-word position gather, or materialized array
of absolute chunk offsets. The checker compares every chunk's consumed byte
count, each segment extent, the full pre-RLE1 string and the decoded CRC.
[Weighted operation][proofs] · [Prefix and expansion schedule][census]

**Checked in source.** The proposed input exists at native forward wiring:
`wire_fwd_edges` has the code and source span, while `ReaderOf::wire` obtains the
destination ranks from OutQ. The census's separate offline recorder recovers
these events using dense FL and sorts them by final byte and destination rank;
that recorder gets no acquisition credit. `Assembly::insert` receives only an
edge, its code and its real length, plus the fixed anchors. Canonical spelling
IDs in the recorder do not affect the construction: the same operations work
with opaque production IDs. A timed replay of the recorder's 12-byte event array
would have to pay for that array; no such transcript is proposed as free native
input. [Native wire at M][wire] · [Queue at M][outq] · [Source separation][review]

## Counts on every Open block

**Checked.** The recovered twelve windows reproduced the frozen compressed
corpus hash and 431 CRC-checked blocks. The census used all 233 Open admissions
and performed all three capacity checks: 699 complete block/capacity results,
with no byte, CRC, occurrence, endpoint, weight or allocation discrepancy. The
independent finite checker passed 111,535 cases. The following first/last split
was frozen; no model was fitted and no wall prediction was made. [Reproduction][receipt]
[Finite result][finite-result] · [All rows][ledger] · [Split summary][summary]

| Checked C32 quantity | First 117 | Last 116 | Distinct total | x4 total |
|---|---:|---:|---:|---:|
| Native word occurrences | 13,042,101 | 13,525,480 | 26,567,581 | 106,270,324 |
| Final chunk descriptors | 541,749 | 561,096 | **1,102,845** | **4,411,380** |
| Member copies | 11,783,656 | 12,219,462 | 24,003,118 | 96,012,472 |
| Fragment births | 4,229,573 | 4,390,558 | 8,620,131 | 34,480,524 |

**Checked.** Final C32 descriptors range from 2,697 to 9,670 per block, with a
median of 4,239. The ratio of summed words to summed descriptors is 24.09.
There remain all 106,270,324 word expansions on x4. Two visits to every chunk
header, first for weights and then for expansion, do not constitute a
24-fold reduction in decoder work. [Summary][summary] · [Schedule][census]

### The cheap implicit rule fails almost completely

**Proved.** Fix native occurrence identities and the sixteen native cuts. For a
group whose rule is a consecutive interval of wire IDs, forwards or backwards,
let A count text-adjacent pairs whose wire IDs differ by one. Every other pair
must be cut, and a run of unit differences cannot change direction without
repeating an ID. Thus the exact minimum is G_interval = m-A. Wiring recognizes
A by comparing only consecutive events' endpoints, with anchor seams excluded;
it needs no endpoint table. This statement does not grant reassignment of equal
spellings and does not cover arbitrary generative rules. [Proof and finite test][proofs] [finite]

**Checked.** Only **320 pairs** qualify over all distinct blocks: 162 forwards
and 158 backwards. The rule therefore needs **26,567,261 intervals**. In the
registered three-u32 layout, their descriptors cost 1,275,228,528 B on x4,
against 425,081,296 supplied position bytes. All 233 blocks fail the frozen
12G < 4m storage screen. The descriptor count is a theorem in this rule; twelve
bytes per descriptor is a layout assumption, not an information lower bound.
[Registration][registration] · [Counts][ledger]

## The acquisition bill and the passes that cause it

**Checked in the specified indexed-RAM model.** The table counts accesses to the
representation's state, including initialization and retirement links. It is
not a count of every access made by the diagnostic C++ binary, or a lower bound
on optimized implementations. Full header accesses and slab-directory lookups
are explicit parts of this scalar schedule. Compiler register reuse, allocator
metadata, cache effects and unchanged decoder work are separate. [Receipt][receipt]
[Independent accounting review][review]

| Checked C32 operation, x4 | Logical bytes |
|---|---:|
| Endpoint initialization, reads and writes | 3,943,172,304 |
| Chunk headers, neighboring links and free list | 5,060,762,496 |
| Builder's slab directory | 3,685,308,800 |
| First code placement | 425,081,296 |
| Code copies while coalescing | 768,099,776 |
| Producer's real spelling-length fields | 160,930,580 |
| **Acquisition** | **14,043,355,252** |
| Root schedule, two header passes and code reads | **672,655,408** |
| **Representation acquisition plus delivery** | **14,716,010,660** |

**Checked.** Even omitting the separately exposed directory term leaves
10,358,046,452 acquisition bytes in this schedule. That subtraction is an
accounting projection, not a tested directory-free implementation. Length
acquisition pays one existing `lens` byte per word and two u32 spelling offsets
for each word longer than sixteen bytes. Emission still needs its ordinary
length and spelling accesses; those common costs are not silently counted as
saved. The arithmetic anchor test performs one variable integer division per
arrival, 106,270,324 on x4. [Length layout at M][lengths] · [Exact counters][ledger]

**Checked.** The passes and work are explicit:

| Phase | Counted visits | Purpose |
|---|---|---|
| Endpoint initialization | m+16 entries | Empty paths |
| Native wiring pass | m events, plus actual payload copies | Acquire fragment order and weights |
| Weighted chunk pass | G headers and sixteen roots | Segment order and real byte extents |
| Expansion pass | G headers and m codes | Place all members and emit their spellings |

The latter two passes traverse chunks; they do not retrace the original
per-word successor map. The wire pass still does indexed work at every event.
For one block the representation-specific delivery equation is
**576 + 56G + 4m bytes**. Existing RLE1, CRC, output delivery, and common spelling
and length reads follow or accompany it. [Schedule and equation checks][review]

**Checked.** The allocator reuses retired chunks before extending its arena.
It makes 94,836 new 256-chunk page allocations per x4 under the fresh-block
schedule, plus 932 endpoint-array allocations and 932 directory reserves;
retirement has the corresponding frees. The ledger prices chunk free-list
accesses, but it does not assign invented byte costs to the runtime allocator's
internal metadata. A real pooled implementation must state its changed lifetime
and charge its actual growth and retirement. [Allocation receipt][receipt]

**Cited; checked accounting boundary.** The old delayed consumer moves
850,162,592 B through its slots, and receives 425,081,296 B each of code IDs and
positions plus 119,296 B of headers: **1,700,444,480 logical B** in that supplied
placement path. Its position producer remains unpriced. The chunk construction
still writes and rereads every code, preserving the same 8m initial-write and expansion-read charge, and
then adds consolidation copies. Its improvement is obtaining internal order
without a per-word position, not eliminating those payload writes and reads.
The 672,655,408-B figure supplies the finished chunk image for free; it must not
be compared with a paid constructor as though both have already acquired order.
[Slot baseline at M][slots] · [Cost boundary][receipt]

## A small final image conceals a large transient one

**Proved counterexample.** Supply the odd-position edges of a path before its
even-position edges. About half the words initially form singleton components.
With a full capacity-32 chunk for each, payload capacity alone approaches 64m B,
although the finished path can use about m/32 chunks. The occupancy bound at a
prefix uses that prefix's number of components, not the final sixteen. This is
why the pending-occurrence obstruction and a small final descriptor count can
both be true. [Prefix argument][proofs]

**Checked.** C32's peak live chunk count ranges from 15,071 to 51,773, with
median 23,162. Reuse makes the allocation high-water equal that peak, but the
pages remain allocated after merging. The primary supplied form retains those
pages, their original IDs and their holes. Its distinct-block resident capacity
is **899,162,480 B**, not the **163,265,796 B** that the compact-live capacity formula would require.
No compaction or ID-remapping pass has been implemented or credited. The largest
complete producer capacity is **9,539,112 B on block 056**; the largest supplied
sparse consumer including its computed schedule is 7,698,840 B. These are
specified storage capacities, excluding allocator overhead and common decoder
buffers, not measured RSS. [Footprint ledger][ledger] · [Review][review]

**Checked sensitivities, without selecting a winner.** Distinct oracle capacities
below sum the 233 resident block images. Per-block maxima are different
statistics. A sum of per-block producer peaks is not concurrent working memory.
[Frozen capacities][registration] · [Summary][summary]

| Capacity | Final groups, distinct | Sparse supplied capacity, distinct B | Largest producer capacity B | Acquisition logical B/x4 | Delivery logical B/x4 |
|---|---:|---:|---:|---:|---:|
| 16 | 2,159,375 | 510,757,232 | 6,213,160 | 13,686,074,644 | 909,318,128 |
| **32** | **1,102,845** | **899,162,480** | **9,539,112** | **14,043,355,252** | **672,655,408** |
| 64 | 545,221 | 1,676,058,992 | 16,191,016 | 14,358,762,884 | 547,747,632 |

## What was removed, moved and handed to the next operation

**Proved; checked in source.** The construction removes the requirement to
obtain each word's absolute rank before placing it. It acquires local order in
the chunk payload itself and later visits only chunk descriptors for byte
extents. It moves ordering into per-arrival endpoint and boundary-header work,
length acquisition, allocation and code copying. The consumer receives linked,
possibly wrapped chunks spread across the retained arena, rather than the
crossing's flat per-segment code stream. [Construction][census] · [Proof][proofs]

**Cited boundary; conjectured integration.** A native implementation could replace
the ordinary 4m packed-edge write, which is 425,081,296 B on x4. This census
reports that possible displacement separately and does not subtract it: an
integrated fallback must either retain or reconstruct the necessary old state.
OutQ still holds future destination ranks while wiring runs, so its storage and
traffic cannot simply be credited to the endpoint table. The current wire uses
bulk span operations; substituting these scalar indexed joins changes the
producer's work, even with no additional input transcript. [Wire and OutQ at M][wire] [outq]
[Producer/consumer rule at M][cost-rule]

## DRAM and time: the result has not earned either claim

**Cited; independently checked from raw receipts.** The copied-code crossing's
correction is decisive precisely because logical bytes do not predict controller
bytes. The following observations use the pinned bundles at E. The first two
recipes use `io::sink`; the lending recipe reads every decoded byte. Its rows
must be paired within that recipe, not against the earlier sink runs. All use
the frozen unpinned 10T/8-worker plan; the historical 174.9-ms reference in
`frontier/DECODER.md` has a different pinned regime. [Raw receipt audit][timing]
[Measurement contract at M][contract]

| Checked receipt arm | Median wall ms | Median measured IMC GB/decode | Rounds at or below 83.88 ms |
|---|---:|---:|---:|
| nocopy, scanning/construction/MTF/codes supplied | 64.743686 | 1.096830572 | 12/12 |
| mreal, real MTF with other supplied parts | 82.750740 | 1.298449051 | 10/12 |
| lend, real MTF with borrowed all-byte delivery | 80.811327 | 1.260586142 | 11/12 |
| New supplied sparse chunks | **Unmeasured** | **Unmeasured** | Unmeasured |
| New real chunk acquisition | **Unmeasured** | **Unmeasured** | Unmeasured |

**Checked measurement boundary.** The nocopy code payload is 106,270,324 B
resident and its complete crossing record 106,320,652 B. C32's proposed sparse
record is 899,162,480 B. Those capacities, the 850,162,592 logical slot bytes,
the new logical ledger, and the 1.096830572 GB measured whole-decode IMC traffic
are different quantities. They cannot be subtracted to manufacture a DRAM delta
or a time saving. The 838,800,784 final output bytes remain part of the primary
workload. There is no new i9 result, VM timing claim, pass lower bound, or
held-out wall prediction here. [Store and counter definitions][timing] · [Scope][receipt]

**Conjectured physical test, unrun.** The smallest next comparison supplies the
actual sparse C32 image for free, with its 899,162,480-B distinct resident
capacity stated, against the copy-free supplied-code lending arm. Use the same
all-byte consumer and real-MTF regime as `bench-oracle-crossing-lend` at
`cf8801d3fc6ea813e633b5e0a0a5542e8371e04b`. Charge root ordering, both header
passes, all code and spelling accesses, buffer growth, placement, RLE1, computed
CRC and caller delivery inside the clock; preserve exact fallback and all
non-Open blocks. Borrow the supplied arena directly, with no handover copy and
no silently compacted image. First complete the existing output/error parity
and build checks. [Lending registration at its source pin][lend-reg]

**Conjectured decision, specified before that test.** Use twelve complete paired,
order-balanced rounds with the parent's frozen hardware, corpus, output and IMC
validity rules. Require the control to replicate its crossing: median at or
below 83.88 ms and at least eight qualifying rounds. Otherwise the comparison
is inconclusive. A valid candidate miss ends this sparse delivery; it does not
refute endpoint assembly. A candidate crossing earns only its observed
whole-arm headroom for a subsequent native acquisition restoration. Report the
paired wall ratio and interval, measured IMC bytes/decode and paired byte delta
even on failure. No constructor budget is assigned from the current count.
[Parent crossing rules][lend-reg] · [Delivery-first rule at M][brief]

## Relation to earlier operations, and the exact handoff

**Cited; checked by operation search.** This revisits list splicing and contraction,
not their invention. The October research synthesis describes per-element list
ranking and scattering; November's switch-elimination network splices known
interval endpoints and defers spellings; the contraction-rescue note explicitly
asks to fuse elimination into wiring. The changed input is the final native
Open event stream. The changed retained object is an emission-only, bounded
code chunk, with no intermediate-row geometry and no per-word rank/sublist
array. The step-split path DAG retains geometry for a stronger consumer; chunk
weights reuse the existing additive length principle. All closest prior paths
and the pinned operation searches are recorded in the proof. [Prior operations][proofs]

**Proved handoff.** A descriptor per word is not forced by exact emission from
native wiring. Endpoint joins plus bounded ordered payload chunks are a
counterconstruction, with weighted group ranking and a checked cost. What is
forced in the specified cheap alternative is almost a descriptor per word:
native consecutive-wire intervals cannot cross its nonconsecutive adjacencies.
The main construction's unresolved cost is now explicit: maintaining exposed
endpoint and boundary-chunk state at every arrival, while transient fragments
inflate storage. A successor can use the operation or challenge that priced
state representation without being handed free text positions. [Proof][proofs]
[Counts][ledger] · [Cost review][review]

**Checked reproducibility.** `group-ranking/census-receipt.md` gives the complete
input recovery, compiler invocation, hashes and comparisons. With the recovered
blocks and `column.o` prepared as in `group-ranking/basis-audit.md`, the core
commands are:

```sh
J=docs/journal/2026-12-05-algebra-of-computational-structures
D="$J/group-ranking"
python3 "$D/check_endpoints.py"
c++ -O2 -std=c++17 -Wall -Wextra -Werror "$D/group_census.cpp" "$W/column.o" -o "$W/group-census"
"$W/group-census" "$J/return-word-routing/open-word-counts.tsv" "$W/blocks" > "$W/groups.tsv"
cmp "$W/groups.tsv" "$D/groups.tsv"
python3 "$D/summarize_groups.py" "$W/groups.tsv" > "$W/summary.tsv"
cmp "$W/summary.tsv" "$D/group-summary.tsv"
```

**Cited exactness boundary.** The production decoder is unchanged. Its arbitrary
or short cycles, invalid primary indices, malformed RLE1, block/stream CRC
failures, resource bounds and observable output/error ordering remain obligations
of any later integration. The existing fallback is not replaced by the finite
or valid-corpus checks in this record. [Lane guards at M][lanes] · [Contract][contract]

[proofs]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/proofs.md
[finite]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/check_endpoints.py
[finite-result]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/finite-results.json
[census]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/group_census.cpp
[ledger]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/groups.tsv
[summary]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/group-summary.tsv
[registration]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/registration.md
[receipt]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/census-receipt.md
[basis]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/basis-audit.md
[timing]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/timing-audit.md
[review]: https://github.com/lmmx/mibz2/blob/14936aef69e2aa4baee5125c7a0eab3b71cfa5a6/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/cold-review.md
[consumer]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/docs/journal/2026-12-05-algebra-of-computational-structures/how-many-words-must-wait-during-open-wiring.md
[slots]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/native.md
[wire]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/src/open.rs
[outq]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/src/open/outq.rs
[lengths]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/src/open.rs
[lanes]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/src/open/lanes.rs
[contract]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/frontier/DECODER.md
[cost-rule]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/docs/journal/2026-11-20-producer-consumer-cost.md
[brief]: https://github.com/lmmx/mibz2/blob/9148c8b1b9ce599bcec40fca8c689ec037de35da/frontier/claims/decoder-composition.toml
[lend-reg]: https://github.com/lmmx/mibz2/blob/cf8801d3fc6ea813e633b5e0a0a5542e8371e04b/research/composition-probes/oracle-crossing-composition/lend/README.md
