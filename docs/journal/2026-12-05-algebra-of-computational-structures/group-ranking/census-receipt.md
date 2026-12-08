# Counted implementation and reproduction

**Checked.** The all-block census follows the registration frozen at SHA-256
`39445d472eb7fd9dfd2c2c4b21cc6abd4b0e68fc436fe9e32f562dd7ff0b3329`.
Its final source is `group_census.cpp`, SHA-256
`3d8bee7b8b3548c2213f08f3609bf31ac222595678ac1b688f9f3ad7d6bebe08`.
Both hashes were recorded before the corresponding full corpus run. Compiler:
Debian GCC 14.2.0, `-O2 -std=c++17 -Wall -Wextra -Werror`.

**Checked.** `groups.tsv` contains 699 rows: all 233 admitted Open blocks for
capacity 32, followed on each block by the predeclared capacities 16 and 64.
The run exited successfully with empty stderr. Every row reconstructed the
exact pre-RLE1 bytes, decoded bytes and stored block CRC. Its token, byte,
long-word and CRC columns separately matched the existing native-slot ledger.
No elapsed time was recorded as a performance observation.

| Checked artifact | SHA-256 |
|---|---|
| `groups.tsv` | `e99f847527d200ab2771cd0052c56e5bac4a02d20db22e612a91032566b5ff16` |
| `group-summary.tsv` | `7b71d96e4c74815c7a2026ffa6944e62b224e78fb26a2b1c50fb39d9eaf1acec` |
| `summarize_groups.py` | `da8fb5e0b44b17f3c4abd370076f5d323835533b7957ce91d3ce830fc4cefd23` |

## Inputs and separation of the reference

**Checked.** The source/input basis is master
`9148c8b1b9ce599bcec40fca8c689ec037de35da`, with the twelve input windows at
`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`.
The pinned `assembly-checks/assembly_open_prepare.py` recovered 431 blocks;
the pinned `return-word-routing/open-word-counts.tsv` names the 233 admitted
Open blocks. These paths are under
`docs/journal/2026-12-05-algebra-of-computational-structures/`.

**Checked in source.** `record()` reconstructs stable dense FL and walks the
marked lap only to obtain the reference events and expected output. It records
each word on the edge from its retained source rank to retained destination,
then enumerates events by ascending final byte and increasing destination rank.
The returned event has only three u32 fields: source, destination, spelling ID.
`Assembly::insert()` sees one event and its real spelling length. It receives
neither a text ordinal nor a byte offset, dense FL, the reference text, a
successor vector, nor any recorder-created component labels.

**Checked in source.** The source and destination endpoints identify the two
components meeting at that edge. Each endpoint has two u32 fields: opposite
endpoint and first/last chunk. Interior entries may be stale; the permutation
degree invariant means they are never queried again. Outer mate fields are
written on every arrival. Outer chunk fields are written only when the first
or last chunk actually changes. No component object or per-event component
byte total is retained.

**Checked in source.** The native cuts are at
`(mark + floor(k*m/16)) mod m`. To recognize a destination cut without an
unpriced bitmap or gather, the census sets
`d = (destination - mark) mod m`, obtains
`k = floor((16*(d+1)-1)/m)`, and tests `floor(k*m/16) == d`.
The relative displacement uses a conditional subtraction, and division by
16 is a fixed shift. One variable integer division per arrival is reported
in `anchor_divisions`. This arithmetic is work, not free steering.

## What is counted

**Checked (specified scalar schedule).** The logical counters describe an
indexed-RAM schedule, not the traffic of the instrumented C++ checker.
The following access widths are explicit in its helper methods:

| Checked operation | Logical bytes charged |
|---|---:|
| Initialize endpoint records | `8*(m+16)` writes |
| Read the two event endpoints | 16 per arrival |
| Write two new opposite-endpoint fields | 8 per arrival |
| Change one actual endpoint chunk ID | 4 |
| Read or store an entire chunk header | 20 |
| Change a neighboring chunk's link | 4 |
| Read or write an intrusive free-list link | 4 |
| Store the event's code initially | 4 |
| Copy a member during coalescing | 4 read + 4 write |
| Acquire the event's actual word length | 1, plus 8 for a word longer than 16 |
| Read a slab-directory pointer | 8 per counted address acquisition |
| Add a newly allocated slab pointer | 8 |

**Checked (allocation).** Each arena page contains 256 chunks. Each chunk has
five u32 header fields (`prev,next,lo,count,weight`) and C u32 code slots,
occupying `20+4C` bytes. Payload slots and future headers are not initialized
before use. Freed chunks use their `next` field as an intrusive free-list link.
The next allocation reuses that slot. `highwater_chunks` equals the maximum
simultaneously live count; `reserved_chunks` additionally rounds up to complete
pages. The pointer directory reserves enough entries for the all-singleton
case and its actual reserved bytes are reported. Its accesses are separated
so cache residency can be examined without silently erasing the operations.

**Checked (allocator boundary).** Each block uses one endpoint-array allocation
and one pointer-directory reserve. The number of arena page allocations is
exactly `builder_directory_write_B / 8`, equivalently
`reserved_chunks / 256`; it can be derived without running the checker again.
`chunk_allocations` counts logical allocation requests inside that arena;
`chunk_reuses` are satisfied by the intrusive free list and `chunk_merges`
equals the number of retired chunks. Retiring a chunk does not release its
page. Pages, the endpoint array and the directory are released at block
destruction. These counts do not price allocator metadata, allocator-internal
memory accesses, zero pages supplied by the operating system, or physical
page faults. Those implementation bytes are unmeasured.

**Checked (derived allocation calls).** For C32, there are 23,709 page
allocations over the distinct blocks and 94,836 over x4. There are 233
endpoint-array allocations and 233 directory allocations on x1, or 932 each
on x4. The logical arena handles 8,701,500 chunk allocation requests on x1,
of which 2,661,892 reuse a retired slot; 7,598,655 chunks retire by coalescing.
C16 makes 23,711 page calls on x1 and C64 makes 23,709. These are counts of
calls in the specified allocator, not measurements of their machine cost.

**Checked (delivery).** The 192-byte root image consists of sixteen u32 anchor
ranks and sixteen eight-byte root endpoint records. Those records determine
the next anchor and the first chunk. Following sixteen records orders the
paths. A first chunk
pass reads its 20-byte header and adds the real byte weight; this computes
segment lengths and their byte prefixes without visiting member codes.
A second pass reads each header, then every live code once, and spells directly
into the corresponding segment's pre-RLE1 range. Each pass counts an additional
eight-byte directory-pointer read per group. The root inputs, schedule writes,
offset writes and final schedule reads total 576 logical bytes per block.
The ordinary spelling-length lookup during emission is recorded separately
as common work; dictionary payload, output staging, RLE1, CRC and caller
delivery are not claimed as removed.

**Checked (independent arithmetic).** A separate CSV audit checked all 699 rows:
endpoint initialization/read/mate-write bytes are `8*(m+16),16m,8m`;
initial and final payload accesses are each `4m`; consolidation is `8*moves`;
producer and common-emitter length fields are each `m+8*long_words`;
delivery is `576+56g+4m`; and every total equals the sum of its reported
subfields. It also checked allocation/reuse/retirement identities, page
rounding, full and sparse capacity formulas, and `wire_intervals=m-adjacencies`.
The separately reported `ordinary_edge_write_B=4m` is not included in the
new representation's acquisition total, and its removal is not credited.

**Checked (diagnostic separation).** The checker additionally retains occurrence
IDs, move counts and visited sets outside the counted representation. It uses
them to verify that every occurrence appears once; each adjacent pair follows
the actual edges; weights equal the sum of the actual member lengths; every
byte-offset prefix is exact; neighboring chunks have total occupancy greater
than C; the final group count satisfies `C*(g-16) < 2m`; and no occurrence moves
more than `floor(log2(C))` times. Its per-member weight recomputation inside
the rank validation is explicitly diagnostic. The proposed prefix pass uses
the maintained header weight, not that recomputation.

## Primary C32 counts

**Checked.** The first 117 and remaining 116 filenames were summarized without
fitting. The complete per-block rows and all fields are retained in the TSVs.
Sums of per-block live peaks are visits, not a simultaneous allocation.

| Checked quantity | First 117 | Last 116 | Distinct x1 | x4 |
|---|---:|---:|---:|---:|
| Native word occurrences | 13,042,101 | 13,525,480 | 26,567,581 | 106,270,324 |
| Maximal consecutive-wire intervals | 13,041,936 | 13,525,325 | 26,567,261 | 106,269,044 |
| Final packed groups | 541,749 | 561,096 | 1,102,845 | 4,411,380 |
| Members copied during coalescing | 11,783,656 | 12,219,462 | 24,003,118 | 96,012,472 |
| Endpoint logical bytes | 483,919,056 | 501,874,020 | 985,793,076 | 3,943,172,304 |
| Header/link/free-list logical bytes | 621,013,168 | 644,177,456 | 1,265,190,624 | 5,060,762,496 |
| Builder directory logical bytes | 452,164,928 | 469,162,272 | 921,327,200 | 3,685,308,800 |
| All acquisition logical bytes | 1,723,262,417 | 1,787,576,396 | 3,510,838,813 | 14,043,355,252 |
| Supplied delivery logical bytes | 82,573,740 | 85,590,112 | 168,163,852 | 672,655,408 |

**Checked.** The final group count is 4.1511% of the native occurrences. It
ranges from 2,697 to 9,670 per block, median 4,239. The live peak is much larger:
15,071 to 51,773 chunks, median 23,162. The largest full producer working
allocation, including endpoint records and allocated pages, is 9,539,112 bytes
on block 056. Source word acquisition adds 160,930,580 logical length-field
bytes on x4. Initial payload writes add 425,081,296 bytes and coalescing adds
768,099,776 read/write bytes. Final code reads add another 425,081,296 bytes.
The payload alone therefore retains the delayed-slot scheme's `8m` access
floor and adds consolidation.

**Checked (supplied footprint).** The primary oracle representation retains the
producer's entire sparse arena, unchanged chunk IDs and pointer-directory
capacity, plus a 192-byte root image. It does not compact the live groups.
Its distinct-block resident footprint is 899,162,480 bytes. With the computed
root schedule, its largest per-block consumer allocation is 7,698,840 bytes.
The endpoint map can be discarded after extracting the root image. These
figures exclude the existing word tables and common output buffers.

**Checked, diagnostic only.** Repacking the final live groups and rewriting their
IDs outside the clock would shrink the distinct image to 163,265,796 bytes.
That is `offline_compact_live_image_B`, not the producer's deliverable. The
census has no such compactor, and no compaction acquisition cost or saving is
credited. The primary supplied comparison must use the sparse arena.

**Checked (sensitivities).** The predeclared C16 and C64 results remain separate:

| Checked quantity, distinct x1 unless marked | C16 | C32 primary | C64 |
|---|---:|---:|---:|
| Final groups | 2,159,375 | 1,102,845 | 545,221 |
| Sparse supplied resident bytes | 510,757,232 | 899,162,480 | 1,676,058,992 |
| Largest producer allocation, bytes | 6,213,160 | 9,539,112 | 16,191,016 |
| Acquisition logical bytes on x4 | 13,686,074,644 | 14,043,355,252 | 14,358,762,884 |
| Delivery logical bytes on x4 | 909,318,128 | 672,655,408 | 547,747,632 |

**Checked (restricted interval screen).** Only 320 pairs of consecutive native
wiring events are adjacent in the text in either direction without crossing
an anchor. Therefore the maximal implicit wire intervals need 26,567,261
descriptors on distinct inputs. Three u32 fields per interval cost
1,275,228,528 bytes on x4, against the 425,081,296 supplied per-word position
bytes they would replace. Every block fails the frozen `12g < 4m` storage
screen. This exact lower bound concerns only consecutive wire-ID intervals;
the endpoint-chunk construction uses a different rule.

**Checked measurement boundary.** Both the supplied sparse delivery and the
real constructor have unmeasured DRAM bytes and wall time. Their logical
accesses can hit caches, and page/directory/endpoint accesses have different
reuse. The logical totals cannot be substituted into the 42.7 GB/s peak
bandwidth arithmetic or subtracted from the measured 1.10 GB crossing. The
counts do not establish that this representation keeps the crossing or earns
an acquisition budget.

## Reproduce

**Checked commands.** Set J to the pinned journal directory and W to the
directory containing recovered `blocks/` and the compiled `column.o` from
`assembly_open_census.cpp`. The new checker and aggregation script are assumed
in D. Both census capacities and filenames are fixed by the source.

```sh
sha256sum "$D/group_census.cpp"
c++ -O2 -std=c++17 -Wall -Wextra -Werror "$D/group_census.cpp" "$W/column.o" -o "$W/group_census"
"$W/group_census" "$J/return-word-routing/open-word-counts.tsv" "$W/blocks" > "$W/groups.tsv" 2> "$W/groups.stderr"
python3 "$D/summarize_groups.py" "$W/groups.tsv" > "$W/group-summary.tsv"
cmp "$W/groups.tsv" "$D/groups.tsv"
cmp "$W/group-summary.tsv" "$D/group-summary.tsv"
```

**Checked chronology.** The first successful all-block run used source SHA-256
`1f0ecfff3143504ff1bf81187040e62a64bb7e364ba974ecb8ef34afa3f3c9ac`, producing
`groups-v1.tsv` with hash
`e8213e509511450fc5012940969bcf594282fb7807c02a711165a8076e8dfd11`.
A presentation correction then added the actual sparse resident fields and
renamed the compact-live diagnostic; it changed no construction operation.
The final run reproduced every old field byte for byte and supplied the new
footprint fields. Both successful raw ledgers and their empty diagnostic files
were retained. No failed count or alternative capacity was hidden or selected.
The original source was not separately retained: its reported pre-run hash
and raw ledger are retained, and no reconstructed source is presented as that
original file. The final source reproduces all the original counter fields.
