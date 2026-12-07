# Which vertex names does chunk assembly need?

**Cited provenance.** In this note J denotes
`docs/journal/2026-12-05-algebra-of-computational-structures`.
The original C32 schedule is `J/group-ranking/group_census.cpp` at
`4bc2911318a28685447596a3821b20ef052fb8af` (M). Its arena and counters are reused.
The follow-up rule is `J/wire-endpoints/boundary-registration.md` at
`eac2de8ed47b4793beeb3e576508d9d1e0c1f7d1`.
The files `boundary.cpp`, `boundary.py` and `boundary.tsv` beside this note
are the implementation, driver and all-block receipt in this result.
The corpus commit is `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`,
path `windows/wikidata-20261019/`. Trace derivation and the two native
orders are documented in the adjacent `extract-basis.md`.

**Proved for cut paths, arbitrary arrival order.** A live head needs its first
chunk, and a live tail needs its last. Store that chunk ID in Cid at each exposed
vertex. The unused previous link on the first chunk stores the head vertex
with bit 31 set. The unused next link on the last chunk similarly stores its
tail. Chunk IDs and endpoint IDs, including the sixteen lifted sinks, fit below
bit 31. Both links are tagged in a single-chunk path. An isolated vertex has
Cid = NONE. These are two reciprocal *local* incidences between a boundary
chunk and its adjacent vertex. Obtaining the opposite endpoint of a multi-chunk
path would still require another operation. [Implementation](boundary.cpp)

| Event | Construction performed after the two Cid reads |
|---|---|
| Both empty | Create the singleton, with head u and lifted tail v. Set the two adjacent Cid entries. |
| Left only | Append to its tail chunk, or allocate after a full chunk. The resulting last chunk gets the tag v. Write Cid[v]. |
| Right only | Prepend to its head chunk, or allocate before a full chunk. The resulting first chunk gets the tag u. Write Cid[u]. |
| Both nonempty, no coalescence | Append to the left as usual. Replace the two touching boundary tags by reciprocal chunk links. No outer Cid changes. |
| Both nonempty, coalescence | Copy the smaller operand into the larger, with the old left-to-right tie rule. Inherit the deleted chunk's outside link. For an internal link, repair that neighbor's reciprocal link. For an endpoint tag, repair Cid at the vertex named by that tag. Recycle the deleted chunk. |

**Proved.** These cases preserve the incidence invariant. For example, moving
the left chunk into the right makes the survivor's previous link the deleted
chunk's previous link. Only if that link was a head tag has the whole left
fragment lost its first chunk. The tag supplies precisely the address of the
Cid cell that changed. The other direction follows by exchanging previous and
next. Remaining Cid entries at newly internal vertices can be stale because no
later edge can consume those vertices in the same role. The proof does not need
ranks of chunk members or an inverse permutation. It is about joining *distinct*
paths. Unanchored cycle closure is a separate case. [Implementation](boundary.cpp)

**Proved for the specified scalar schedule.** C32's original append or prepend
already stores a complete 20-byte header. Creating a chunk stores both link
words too. Coalescence already reads both outside links, stores the surviving
header and repairs a neighboring link or endpoint Cid. A unary insertion changes
the tag in the link field that this full header store already writes. A consumed
tag on a binary join is overwritten by the ordinary links, coalesced header or
free-list store. Thus there are zero *additional header transactions relative
to that specific C32 schedule* for storing the tags. Checking a tag and masking
its vertex bits is real scalar work. A field-granular version of the old schedule
might need extra tag-only stores. For the increment over ordinary Open wiring,
all these header and directory accesses are additions. [Implementation](boundary.cpp)

**Proved ledger identities.** The candidate adds 4(m+16) bytes of sequential
Cid initialization, 8m bytes of two near-Cid reads, and four bytes per changed
Cid. In births it writes two near entries, in either unary event one, and in
a binary event at most one outer repair. For K nonempty paths at completion,
births minus binary joins is K, so the total number of near-entry writes is
m+K. A repair may still address a remote vertex. Its address comes from the
header that coalescence reads anyway. The original mate builder additionally
paid 4(m+16) initialization bytes, 8m mate-read bytes and 8m mate-write bytes.
The difference is exactly 20m+64 per primary block. Header sizes, member copies,
free-list accesses, slab-directory operations and spelling-length reads are
identical on the two schedules. The ordinary packed forward write at F[u] stays
separate and supplies no Cid or arena access. Both schedules receive native
edge operands by the argument in `extract-basis.md`.
[Checker](boundary.cpp) · [Identities checked on all rows](boundary.py)

**Proved delivery.** Read the rank of the current start anchor and its first
chunk ID (4+4 bytes). Follow chunks and accumulate their weights. The first
tagged next link terminates the extent pass and names the next anchor. The
old builder read both fields of its endpoint here, even though the last header
is visited in either case. Read/write of root schedules gives 32K logical bytes
in total. Two header-and-directory reads per chunk and one code read per word
give 512+56G+4m representation-specific delivery bytes per primary block.
Common dictionary, output and RLE1/CRC work remains. The sparse supplied image
keeps its arena, slab directory and two u32 fields per root. [Checker](boundary.cpp)

**Specified acquisition boundary.** In the paid construction the extent pass
loads each first chunk directly from Cid at the corresponding anchor. The
separately quoted supplied image stores sixteen (anchor rank, first chunk ID)
pairs. If an implementation materializes that archive between construction and
the extent pass, ordinary copying adds 128 bytes of source reads and 128 bytes
of writes per block. The direct paid schedule and its counts have no such copy.
The 128-byte root input is still read on delivery in either layout.

**Checked on the finite workload.** In each order the candidate and original
inserted the same event triples. At completion the checker compared all live
chunk IDs, allocation high-water, previous and next links modulo the tags,
circular starts, counts, weights, every occupied physical code slot and its
original event ordinal. It checked every arena operation class against the
original counters. The candidate's own root traversal and expansion then
recovered the original pre-RLE1 bytes, the libbz2-decoded bytes and stored block
CRC for each of 466 pairs. These are final-partition comparisons with independent
expansion, not comparisons of the whole state at every prefix. The diagnostic
also writes and checks the ordinary forward image with the recorder's opaque
code IDs. It neither assigns production dictionary IDs nor changes decoder
source. [All rows](boundary.tsv) · [Checker](boundary.cpp)

| Checked C32 figure | Queued | Retained-row order |
|---|---:|---:|
| Original acquisition, logical B/x4 | 14,043,355,252 | 14,052,551,252 |
| Tagged acquisition, logical B/x4 | 11,917,889,124 | 11,927,085,124 |
| Tagged delivery, logical B/x4 | 672,595,760 | 669,462,224 |
| Head repair writes to Cid, logical B/x4 | 49,863,888 | 47,651,920 |
| Tail repair writes to Cid, logical B/x4 | 67,397,808 | 70,010,576 |
| Peak construction capacity above F, B in one block | 8,618,912 | 8,435,784 |
| Peak including retained F, B in one block | 9,539,048 | 9,362,184 |
| Sparse supplied capacity, B across distinct blocks | 899,147,568 | 877,399,856 |
| Tagged acquisition B, distinct first 117 | 1,462,412,909 | 1,463,273,305 |
| Tagged acquisition B, distinct remaining 116 | 1,517,059,372 | 1,518,497,976 |

**Checked decision.** Identical packing and a remaining acquisition of 84.865%
and 84.875% of the respective original schedule meet the follow-up's deferral
rule. This rule controls whether to run the sparse-image timing experiment.
These are logical bytes and retained capacities. No i9 time or measured DRAM
saving follows from them. [Frozen rule](boundary-registration.md) · [Ledger](boundary.tsv)

**Checked validation boundary.** The candidate's extent scan verifies chunk-ID
bounds, positive weights, 1–32 occupied cells, previous-link consistency, unique
starting roots in a scalar bit mask, total groups bounded by the builder's live
count, and bounded word and byte totals. Following next links from a tagged
start with reciprocal previous links cannot enter a previously visited suffix:
its first repeated vertex would require a second predecessor or an ordinary
predecessor in place of its start tag. The final check requires all live
groups, all m words and exactly the expected byte extent before expansion into
a private buffer. Each segment enforces its own byte limit. Reading the shadow
live flag, rereading Cid at the terminal sink, and consulting old mates are
verifier-only crosschecks. They are absent from the counted delivery schedule.
[Checker](boundary.cpp)

**Cited scope.** Unanchored cycles, incomplete or periodic marked laps, invalid
primary indices, malformed RLE1, resource limits and observable error/output
ordering belong to an integrated decoder. The checker takes only the corpus
full marked laps. On an unanchored multi-chunk closure, merely comparing the two
touching chunk IDs may fail to detect the cycle. Dropping the mates does not
give an early closure test. A future implementation needs bounded, safe
construction on those cases and the existing exact fallback before exposing any
output. The retained F has its original role. See M:`src/open/lanes.rs` and
M:`frontier/DECODER.md`, and the adjacent `boundary_finite.py` for the
independent finite cut/closure tests.

**Checked reproduction.** With blocks recovered according to `extract-basis.md`,
run `python3 boundary.py BLOCKS > observed.tsv` from this directory and
compare it with `boundary.tsv`. The generator uses GCC 14.2.0, the original
arena implementation verified by SHA-256 and C++17. The ledger SHA-256 is
`8552cb50b7f7711e0fda7ea40aaf7a03a8a7876909f2d40e285e1de9eb02bda2`.
[Driver](boundary.py) · [Receipt](boundary.tsv)
