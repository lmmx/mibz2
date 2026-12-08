# Cold check of the endpoint-chunk census

**Checked review scope.** The review read `group_census.cpp` in full at SHA-256
`3d8bee7b8b3548c2213f08f3609bf31ac222595678ac1b688f9f3ad7d6bebe08`, the frozen
`registration.md`, all fields of `groups.tsv`, and `summarize_groups.py`. It did
not rerun the whole corpus. The independent finite reference is
`check_endpoints.py`, SHA-256
`d582213ddf44cf34aa5865d02aab2ebbbddcc0d2ca7736c0776a9471651d4bef`, with
111,535 passing cases and no failures.

**Checked verdict.** No construction error or missing access was found within
the explicitly counted indexed-RAM schedule. This is a scoped review of that
schedule and the full-marked-lap corpus representation, not a measurement of
machine traffic, an integrated decoder review, or a claim that this schedule
is optimal.

**Checked endpoint implementation.** A two-u32 record is sufficient. In each
append/prepend, full-boundary allocation, binary merge direction and no-merge
case, the only changed component boundary chunk pointers are exactly those
written by `chunk()`. Other endpoint chunk fields either remain the first/last
chunk, or belong to newly internal vertices that cannot be queried again. Both
mate fields are updated on every event. The wrapper's assertion read in
`chunk()` is a diagnostic, not an omitted necessary lookup: callers know from
the branch and boundary header whether the boundary actually changes.

**Checked allocator.** New `Storage[256]` pages default-initialise trivial
integer aggregates without zeroing their payload. The complete new header and
one initial code are written before use. The next field of a retired header
stores the free-list link; every pop/push is charged. Reuse-first allocation
makes high-water equal peak live count. Page-rounded capacity includes holes,
and the oracle footprint retains those pages. `pages.reserve` has no initialized
entries beyond vector size; the reserved directory capacity is reported, while
actual page-pointer writes are charged as pages are allocated. Runtime allocator
and container implementation overhead is outside this indexed-RAM schedule and
cannot be inferred to be free on hardware.

**Checked byte prefixes.** Chunk weights add actual pre-RLE1 word lengths.
The paid prefix schedule reads only headers, while separate diagnostic loops
read members and compare native source/destination continuity and the stored
weight. Segment roots are ordered by their terminal duplicated anchor, and
segment output bases are prefix sums of these extents. Expansion validates each
chunk's consumed byte count and the whole segment extent. The per-member
diagnostic walk is not secretly included in the proposed producer.

**Checked all 699 ledger rows.** Independent arithmetic checked each row's m and
n against the pinned `return-word-routing/open-word-counts.tsv` at
`9148c8b1b9ce599bcec40fca8c689ec037de35da`, and checked endpoint/header/producer
sums, the equation `delivery = 576 + 56g + 4m`, code writes/moves, component
birth/join identities, allocation/reuse identities, high-water, page rounding,
total capacity, sparse supplied footprint, native interval count and the group
bound. There were zero discrepancies. The summary was regenerated and compared
byte-for-byte with `group-summary.tsv`; `cmp` succeeded.

**Checked recorder separation.** The offline recorder follows dense FL and
canonicalises spellings to recover independent native events. Neither text
positions nor that traversal enter `Assembly::insert`. Canonical spellings do
not give the constructor an advantage: the same code placement and length sums
work with opaque production IDs. Event fields are assumed to be available at
the wire interface, as registered; this review does not grant a free producer
for the already-recorded event array.

**Proved scope, checked in source.** The consecutive-wire-ID interval bound fixes
native occurrences and cuts. The two direct endpoint comparisons exactly count
its keepable adjacencies. The C++ code checks a full marked lap and explicitly
rejects uncut closure; the arbitrary-cycle Python extension is a separate
mathematical operation. Neither checker certifies future malformed-input error
ordering, bounded fallback, allocation limits or production validation.

**Required interpretation.** `delivery_logical_B` is the representation-specific
logical delivery traffic. Common spelling, expansion-length reads, RLE1, CRC
and output traffic are separately reported or excluded as common. It is not
the whole decoder's delivery traffic. The 12-byte wire-interval descriptor is
a registered layout hypothesis, not a lower bound on all descriptor formats.
The 20-byte header schedule is explicit; a compiler or improved layout may
perform differently. No logical-byte total may be called DRAM traffic or used
as a wall-time bound.

**Checked source hashes.**

```
3d8bee7b8b3548c2213f08f3609bf31ac222595678ac1b688f9f3ad7d6bebe08  group_census.cpp
e99f847527d200ab2771cd0052c56e5bac4a02d20db22e612a91032566b5ff16  groups.tsv
da8fb5e0b44b17f3c4abd370076f5d323835533b7957ce91d3ce830fc4cefd23  summarize_groups.py
d582213ddf44cf34aa5865d02aab2ebbbddcc0d2ca7736c0776a9471651d4bef  check_endpoints.py
```
