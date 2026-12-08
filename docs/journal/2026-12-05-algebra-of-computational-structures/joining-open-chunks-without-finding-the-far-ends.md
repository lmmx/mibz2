# Joining Open’s chunks without finding the far ends

**Proved.** Open’s forward wire knows the arriving edge and its code. An eager join that returns both opposite endpoints requires information outside that observation. Yet the capacity-32 chunk builder can dispense with **both opposite endpoints**. Give each exposed vertex the ID of the chunk touching it. In each outer chunk, let the missing neighbor link identify the vertex touching that boundary. If a merge retires a boundary chunk, its own link tells the builder exactly whose chunk ID to change. The final link of a segment identifies its incoming anchor during the header scan that already sums byte extents. [Construction and invariant][proof]

**Checked.** On all 233 Wikidata Open blocks, in both actual forward-wire orders, this produces the same physical chunk partitions, code and occurrence order, pre-RLE1 bytes, decoded bytes and stored CRCs as the mate-based C32 builder. It removes **2,125,466,128 logical access bytes per x4 decode** from that schedule. Queued acquisition still adds **11,917,889,124 logical bytes over the native wire**. Retained-row order adds **11,927,085,124**. The experiment settles which information a splice needs. The remaining cost is locating and modifying the adjacent chunks and arranging their codes. [Two-order ledger][boundary] · [Checker][impl] · [Frozen follow-up][f2]

**Cited pins.** M is entry master `4bc2911318a28685447596a3821b20ef052fb8af`. E is evidence `3db35a96a002bfcc72d4802789a185fe43048e0d`. B is corpus `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`. D is the checker and data commit `539227f282cf6ee902c9ad752b16347d0f9dfe9d`. J denotes `docs/journal/2026-12-05-algebra-of-computational-structures`. Paths below qualified with M, E or D refer to those commits. The first census was frozen before its data. The tagged rewrite was frozen separately, after the first result. [First registration][f1] · [Follow-up registration][f2] · [Recovery and commands][readme]

## What is in hand at the store

**Checked against M:src/open.rs and M:src/open/outq.rs.** Write the event as `u → v`, with `u` the index into the packed forward array F. In queued wiring, the band supplies its source interval and code. OutQ16 supplies the low destination rank, with the reader restoring its epoch. The ordinary store is `F[u] = packed(v,code)`. The wire streams **within** each band. In 26,567,348 successive-event comparisons across distinct blocks, the next source slot was consecutive 25,983,214 times and went backwards 239,962 times. Destinations increase within each final-byte queue. In unqueued wiring `v=j` increases globally, while `u` is consecutive within each band/run intersection. It was consecutive 12,214,391 times across the same comparisons. Neither lemma imports stable-merge geometry into the contracted map. [Forward and unqueued wires][wire] · [Queue reader][outq] · [Address counts][ends]

**Checked baseline, Wikidata x4.** Each wire writes 425,081,296 B of packed forward payload. The queued path writes and reads 212,540,648 B each of logical rank payload; it visits 3,311,432 eight-byte bands. The row wire rescans 130,567,472 B of run records, evaluates 57,754,552 current-band references and 57,744,920 preceding-band-end references. These are payload or source-expression counts. The overlapping SIMD tail may write an edge address twice. A stateful join must process the logical event once. The OutQ buffer contains future ranks and supplies no freely addressable inverse. The alternate XOR wire clears slots and scatters updates with a predecessor seed. The faithful run’s 932 Open block uses took forward lanes. [Native comparison and corpus bridge][basis] · [Source counts][wirecost] · [Faithful receipt][faithrec]

**Proved slot lifetimes.** Just before an edge arrives, `u` lacks an outgoing edge and `v` lacks an incoming edge. Therefore F[u] can temporarily hold data. If the right fragment is nonempty, F[v] already contains its **first forward edge**. Its vacant *incoming* slot would belong to an inverse array. If its right path has two or more edges, the first successor is interior. At an anchor, incoming and outgoing copies must be distinguished before applying this argument. Prewire F contains stale scratch, so identity initialization or a proof that a value was already defined belongs in the bill. [Kernel scratch lifecycle][wire] · [Finite check][finite]

**Checked obstruction.** On the distinct inputs the right operand already had at least two edges on 8,999,646 queued and 8,954,989 row arrivals. The minimum on any block was respectively **22,819** and **23,522**. These counts refute reading F[v] as the far tail in both orders. A stronger local indistinguishability check uses pairs of actual 32-symbol BWTs with all singleton runs and sixteen even anchors. In queued order the event `9 → 3` sees the same previous packed word, current packed word, first word F[3], left head and weights. Its right path is `3 → 5 → 11` in one input and `3 → 5 → 13` in the other. In row order the corresponding paths at `15 → 9` are `9 → 3 → 5` and `9 → 3 → 7`. The examples certify the native map and observation. The small inputs have no production-admission claim. More retained information can distinguish these pairs. [Witnesses and bzip2 round trips][witness] · [Per-block counts][ends]

## If the consumer asks for weighted anchor links

**Proved schedule.** Split each incoming anchor into a terminal vertex m+k. For each nonempty path with head h, ordinary tail t and weight w, store h in the still-unwritten F[t], store t+1 in T[h] and w in W[h]. T and W are separate u32 arrays. Zero T; W needs no initialization. In arbitrary order initialize unwritten F[i]=i. In increasing destination order the left path exists exactly when `u<v` and u is not a start anchor. That condition eliminates all F initialization and skips the F[u] load on every isolated left endpoint. For a terminal tail store its name at the head and omit the F[t] store. All 16 links and lengths follow at completion. [Schedule and independent successor comparison][endcode] · [Frozen specification][f1]

**Checked event ledger.** This table gives additional logical bytes per x4 decode for that concrete weighted-root schedule, with the native store retained. A read of F[u] followed by a write of F[u] is two accesses even at the same address. Both new arrays have m entries; in particular W[v] is separate from the rank read that produced v. The source-indexed access is contiguous within a native span; “indexed” below allows nearby addresses. The ledger also records actual consecutive, backward and same-64-byte-line transitions for the source, destination and two far-address write streams. [Every block and field][ends] · [First 117 and last 116][summary]

| Action | Address pattern | Queued B | Row B |
|---|---|---:|---:|
| Initialize F identities | sequential | 425,081,296 | 0 |
| Clear T | sequential | 425,081,296 | 425,081,296 |
| Read F[u] for left head | native source, conditional in row order | 425,081,296 | 213,573,792 |
| Read T[v] for an ordinary right operand | rising per byte / consecutive row, with 16 skips | 425,021,648 | 425,021,648 |
| Read W[v] if right exists | subset of that destination stream | 210,642,352 | 211,447,856 |
| Read W[h] if left exists | opposite head, indexed | 214,379,296 | 213,573,792 |
| Write T[h] and W[h] | two distinct indexed addresses | 850,162,592 | 850,162,592 |
| Write F[t]=h if t is ordinary | indexed, still-vacant future edge | 424,518,368 | 424,557,120 |
| Acquire arriving word length | one lens byte, two u32 fields when long | 160,930,580 | 160,930,580 |
| Read 16 anchor links and extents | 16 selected T,W pairs per block | 119,296 | 119,296 |
| **Total added** | | **3,561,018,020** | **2,924,467,972** |
| Existing F[u] packed store, excluded above | same value and address as wire | 425,081,296 | 425,081,296 |

**Checked and proved scope.** Maximum extra array capacity is 1,852,800 B per worker, or at most 14,822,400 B for eight independently reused maximum-size pairs. F+T+W peak at 2,779,200 B per worker, apart from scalars and existing decoder storage. The checker validates the entire final successor image with opaque high-bit payloads and all sixteen ordered extents against a reference walk. It uses reciprocal multiplication plus a correction for the exact anchor membership test, checked at every rank. The row schedule makes 13,350,182 additional conditional source-anchor tests on distinct blocks. Materializing a separate sixteen-entry (start,base) array for a later consumer costs another 128 B to write and 128 B to read per block. A pair of actual BWTs gives identical roots, extents, per-source literal codes and per-segment multisets, yet spells the first segment as `00 01 03` or `00 03 01`. Root order and weights alone do not deliver the ordered code stream. [Endpoint checker][endcode] · [Consumer counterexample][witness]

## What the chunk splice actually consumes

**Proved.** Maintain a chain of occupied chunks per nonempty path. An interior link contains a chunk ID. A missing outer link contains a tagged vertex ID. A singleton chunk has both outer links available. Cid[x] holds the touching chunk for an exposed vertex and NONE for an isolate. Once both incident edges have arrived an ordinary vertex will never be queried again; its stale Cid needs no clear. This proof applies to any arrival order on cut paths. [Invariant and cases][proof]

| Arriving edge | Work after reading Cid[u] and Cid[split(v)] |
|---|---|
| Both sides empty | Create one chunk with both owner tags. Set both near IDs. |
| Only left exists | Append the new code and length, or create a singleton beside a full chunk. Set the local right tag and the new tail’s near ID. |
| Only right exists | Prepend the code and length, or create a singleton before a full chunk. Set the local left tag and the new head’s near ID. |
| Both exist | Append the new code on the left. Link the two touching chunks or coalesce under the original C32 occupancy rule. If a chunk is retired, its outer link identifies an owner to repair or an interior neighbor to relink. |

**Proved consequence.** Each update changes only the boundary chunks, an immediate neighbor or the vertex whose local chunk changed. The outer tag survives a merge in the header that already has to be written. Weights are the actual **chunk** weights. A combined weight for the whole fragment is unnecessary until the final extent scan. A segment’s last tag identifies the next segment exactly when the scanner needs its name. The original adjacent-occupancy and smaller-side copy proofs carry over unchanged; the operations they bound are identical. The opposite endpoint was necessary for answering an eager mate query, but the chunk consumer never asks that question. [Tagged proof][proof] · [Original occupancy and move proof][oldproof]

**Checked increment over the existing wire.** The baseline supplies u, v, code and the final F[u] store. No header, Cid, allocator or moved-code transaction coincides with a native rank read or forward store. Relative to the *former chunk builder*, a u32 ID replaces the eight-byte mate+ID initialization and each of the two endpoint reads, and the two opposite-mate stores disappear. The saving is exactly `4(m+16) + 8m + 8m = 20m+64` bytes per block. Local tag changes fit in the header or neighbor stores the C32 builder already paid. Per-block equality checks cover each remaining transaction category. [Implementation][impl] · [Transaction ledger][boundary]

| Added C32 acquisition on x4 | Queued B | Row B |
|---|---:|---:|
| Initialize Cid | 425,140,944 | 425,140,944 |
| Read both adjacent chunk IDs | 850,162,592 | 850,162,592 |
| Write new near head / tail IDs | 425,140,944 | 425,140,944 |
| Repair head / tail IDs when an outer chunk moves | 117,261,696 | 117,662,496 |
| Read / write chunk headers, neighbors and free list | 5,060,762,496 | 5,067,996,672 |
| Read / write page directory | 3,685,308,800 | 3,696,761,216 |
| First code writes | 425,081,296 | 425,081,296 |
| Moved-code reads and writes | 768,099,776 | 758,208,384 |
| Acquire word lengths in the counted schedule | 160,930,580 | 160,930,580 |
| **Total added** | **11,917,889,124** | **11,927,085,124** |

**Checked access shape.** Initialization proceeds sequentially. The first Cid read follows the source-slot stream, the second follows the destination stream with the sixteen anchor substitutions. New near-ID writes follow subsets of these streams. Owner repairs and link patches use IDs revealed by headers. The allocator and directory remain indexed; a member move copies locally ordered slots and may wrap at a chunk boundary. Each event in this explicit C32 implementation still performs one variable division for the incoming-anchor split. The reciprocal version in the weighted-root checker gives the same result. This count credits neither scalar work nor lost SIMD throughput as a time saving. [Tagged constructor][impl] · [Address streams][ends]

**Checked delivery and footprint.** Both orders passed the complete physical partition, occurrence, byte and CRC comparison on all 233 blocks. The paired replays use the recorder’s code IDs and compare occurrence ordinals even for identical spellings. Preservation of a native alias follows because insertion and copying treat each code as an opaque payload. The tagged delivery incurs 672,595,760 B queued or 669,462,224 B row in special transactions, including root/schedule writes, two header/directory passes and 425,081,296 B of member code reads. Common dictionary length/spelling work, pre-RLE1 output, RLE1, CRC and caller delivery still follow. Peak additional producer capacity is 8,618,912 B queued or 8,435,784 B row per worker, counting endpoint, root, directory and page storage. Adding the live 4m-byte native F image gives 9,539,048 B and 9,362,184 B. Production can retain spare F capacity from earlier construction or blocks. These image-plus-capacity figures exclude that spare allocation and allocator overhead; process RSS was not measured. The sparse supplied forms retain 899,147,568 B and 877,399,856 B across distinct blocks. Their payload slots and holes are the same as the original images; each root bundle saves 64 B per block. [Paired ledgers][boundary] · [Original C32 replication][chunks]

**Proved and checked separate sharing opportunity.** The weight of the *new word* can travel in the actual band write and read. The induced constructor already encounters the height before emitting a band. With `b=bit_length(m−1)`, use b bits each for end−1 and source start, 31−b bits for the actual native code, and 33−b bits for height. Those widths fit in 64 bits on all 827,858 observed bands, including code aliases and both blocks with words longer than 4,096 bytes. Per-band range checks and prefix conversion on an oversized field protect the general case. This alternative would remove the 160,930,580 B of dictionary length reads during acquisition. If the compiler otherwise discards the statistics calculation, materializing saturated heights can require up to two extra u32 rule reads per affected band (at most 26,491,456 B x4 even charging every band). It changes no band addresses in the all-fit case. Changes in instructions and total DRAM remain unmeasured. [Coding proof, widths, prior attempt and fallback][band]

## Why the two native orders peak so high

**Proved.** A nonempty cut path has exactly one head. A vertex is such a head from the arrival of its outgoing edge until the arrival of its incoming edge, provided outgoing arrived first. A start anchor’s incoming event belongs to its separate sink, so its upper endpoint is infinity. Count these half-open time intervals across a prefix cut to obtain the *exact* number of live paths, including completed ones. In retained-row order, event time is the destination v. Each ordinary edge u→v with v<u contributes [v,u); each anchor source contributes [v,m). This calculation needs no mate table, no chunk IDs, and in row order no table of event times. It recovers the old odd-before-even example as the case where many intervals overlap. A candidate wire order can now be screened for transient fragmentation before building any chunks. [Independent prefix checker][peak] · [Earlier peak example][oldproof]

**Checked.** The interval calculation reproduced both the exact peak and the first prefix attaining it, and all four join cases, for every block/order pair. At their peaks the retained-row streams had 14,974–50,587 nonempty paths, median **22.24% of m**. Queued streams had 15,071–51,773, median **22.83%**. All 233 blocks in both orders exceeded the frozen m/32 screen. The excess of peak chunks over peak paths was at most two queued and three row. This compares maxima on the same block; their peaks need not occur on the same event. The sparse peak is largely the number of disjoint paths that already exist at a cut. For comparison, after j arrivals each nonempty path accounts for at least one edge and belongs to a forest with m+16−j total components. Thus the general peak is at most floor((m+16)/2). The native orders reach about 0.21m–0.24m, well below that extreme and still far above the screen. [Prefix results][peakout] · [C32 groups and peaks][chunks]

| Checked distinct-block census | Queued | Row |
|---|---:|---:|
| Birth / only-left / only-right / both | 8,620,131 / 4,782,303 / 4,548,744 / 8,616,403 | 8,649,455 / 4,702,635 / 4,569,764 / 8,645,727 |
| Final groups | 1,102,845 | 1,088,856 |
| First 117 / last 116, tagged acquisition scaled to x4 (B) | 5,849,651,636 / 6,068,237,488 | 5,853,093,220 / 6,073,991,904 |

**Checked scope.** Those populations are the frozen descriptive split. Both orders and every capacity-32 block were reported. No threshold or time model was fit on the second population. [Complete summaries][summary]

## Physical price and decision

**Cited budget.** At 10 decimal GB/s, 838,800,784 decoded bytes have 83.8800784 ms. The 174.9 ms reference used pinned 10T/8W; the faithful oracle used unpinned 10T/8W. [Decoder contract][contract] · [Faithful measurement procedure][readme]

**Checked on the i9 receipts.** The production-faithful real-MTF lending cell was 78.394625 ms, 12/12 under 83.88 ms, at 1.283689 GB of measured IMC traffic. Its supplied-MTF counterpart was 62.189931 ms. The familiar 1.096831 GB is from the earlier copy-free, supplied-MTF sink arm. The real-MTF scanning-and-construction controls in the mreal and per-pass runs were 107.493055 and 108.650217 ms. The 5.49 ms observed margin in the faithful session must cover more than just the code handoff. Those comparisons grant neither representation here a constructor budget. [Faithful raw bundle][faithrec] · [Other exact bundle paths and contracts][readme] · [Composition brief][brief]

**Checked post-pin receipt.** While this census was running, a separate workstation run restored real scanning and its handoff with construction, code order and segment order still supplied. Its own control was 78.519929 ms (11/12 crossings); real scanning was 149.868487 ms (0/12). We checked the bundle SHA-256, all 24 process exits, output hashes and lengths, and recomputed the medians. The published validity condition voids the run if Test or Miri fails at its source pin. This comparison prices the scanner in that cell and leaves the incremental time of this chunk builder open. All source/corpus counts above remain at the entry pins. [Post-pin findings][realscan] · [Raw receipt at its own evidence pin][realscanrec]

**Conjectured physical estimates, with checked model counts.** The following are **added** line transfers over the native F store, per x4 decode. Arrays begin on independent 64-byte boundaries. Each block starts cold, uses write allocation, and drains dirty lines. The full-residency calculation charges one fill and one writeback for each touched dirty line. For C32, the checker marks actual header and code-write locations including copies and wraps. It counts Cid, touched page pointers and the arena. For weighted links it counts F,T,W under each scheme and differences the identical native F addresses. Small 16-root records and dictionary/common pipeline traffic are outside these isolated estimates. [Tagged line counter and per-block rows][linecode] · [Weighted line models][cache] · [Summaries][summary]

| Conditional increment over native wire | Queued GB | Row GB | Earned time saving |
|---|---:|---:|---|
| Weighted roots, cold and resident | 1.590 | 1.301 | Unmeasured |
| Weighted roots, 256 KiB direct-mapped sensitivity | 11.838 | 4.696 | Unmeasured |
| Tagged C32, cold and resident | 5.919 | 5.799 | Unmeasured |
| Word height carried in the existing band, band array alone | 0 | 0 | Unmeasured |

**Checked model comparison with the old C32 builder.** In the full-residency scenario, changing the initialized endpoint array from eight to four bytes per vertex removes 850,280,448 modeled transfer bytes on x4 in either order. The arena touches the same dirty lines. This comparison is between the two chunk builders; the table compares each tagged builder to its ordinary wire. [Endpoint footprints][boundary] · [Line policy][linecode]

**Proved conditional obstruction.** Every ever-live 148-byte C32 slot writes at least its 20-byte header and first four-byte code. Even that prefix alone touches enough distinct arena lines to cost 4.059 GB queued or 3.959 GB row under the cold-fill-and-drain assumptions. This exceeds the arithmetic 3.58 GB whole-machine transfer ceiling at 42.7 GB/s for 83.88 ms. Real workers reuse scratch; cache persistence between blocks, write policy, interference and allocation can change those transfers. This is an obstruction to that **specific allocation and cache lifecycle**. The measured whole-decoder delta and wall saving for these builders remain unknown. [Per-block compulsory and actual lines][lines] · [Hardware capacity context][bandwidth]

**Checked decision.** The explicit tagged schedule retains about 84.9% of the old acquisition traffic and effectively the same sparse payload. Neither native order passed the path-peak screen. Both frozen rules therefore defer the sparse i9 delivery test. A successor can reuse the tags and the band encoding independently. A different arrival order can first be judged by the interval peak; a denser boundary-chunk allocation can first be judged by how many different lines its births touch. If either yields a materially different supplied image, its first physical test is that image with both header passes, actual spelling, RLE1, CRC, the all-byte lending consumer and its footprint charged. Only a surviving crossing can price real acquisition. [Decision rules][f1] · [Tagged rule][f2] · [Original delivery protocol][oldnote]

**Checked correctness boundary.** These are journal checkers. The native code and public decoder are untouched. In the finite tagged check, all 91,531 single-lap cases at each of capacities 1, 2 and 3 pass; all 6,654 multicycle cases at each capacity return to the retained ordinary forward image. An unanchored three-chunk cycle demonstrates why local alias checking alone is insufficient. Integration must finish F, bound IDs, counts and extents, verify one tour of all anchors and complete coverage **before publishing output**, and use the ordinary walk/fallback and error ordering on failure. Valid-corpus block CRCs do not establish public malformed-input parity. [Finite fallback tests][bad] · [Shipped lane guards][lanes] · [Measurement and correctness contract][contract]

**Cited prior operations.** This revisits list splicing, weighted path summaries and the explicit proposal to fuse contraction into wiring. The October ranking synthesis describes sublist traversal, ranking and scatter. Switch elimination already splices known boundaries. The November contraction rescue asks to move contraction into the wire; the dead-end ledger prices a separate post-Open chase. Run-network union-find and pointer jumping change the route to remote representatives. Here the C32 splice eliminates the request for a remote representative altogether, while retaining and counting the two local chunk lookups. Weighted orbit slicing needs a compact interval pairing and still owes spelling; this result uses neither a supplied pairing nor a raw-LF ordering assumption. [Original operation search][oldproof] · [Contraction rescue][rescue] · [Switch elimination][switch] · [Union-find][union] · [Pointer jumping][jump] · [Dead ends][stops] · [Weighted orbit slicing][orbit]

[proof]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary-proof.md
[impl]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary.cpp
[boundary]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary.tsv
[readme]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/README.md
[basis]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/extract-basis.md
[ends]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/endpoints.tsv
[endcode]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/endpoints.cpp
[finite]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/finite.py
[witness]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/native_witness.py
[summary]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/summary.tsv
[chunks]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/chunks.tsv
[band]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/band-weight.md
[peak]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/peak.py
[peakout]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/peak.txt
[linecode]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/chunk_lines.py
[cache]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/cache.hpp
[lines]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/chunk-lines.tsv
[bad]: https://github.com/lmmx/mibz2/blob/539227f282cf6ee902c9ad752b16347d0f9dfe9d/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary-finite.md
[wire]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/src/open.rs
[outq]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/src/open/outq.rs
[lanes]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/src/open/lanes.rs
[wirecost]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/cost/README.md
[oldproof]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-12-05-algebra-of-computational-structures/group-ranking/proofs.md
[oldnote]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-12-05-algebra-of-computational-structures/ranking-chunks-without-ranking-their-words.md
[contract]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/frontier/DECODER.md
[brief]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/frontier/claims/decoder-composition.toml
[rescue]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-11-27-contraction-rescue.md
[switch]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-11-18-switch-elimination/network.rs
[union]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-11-20-run-network.md
[jump]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/docs/journal/2026-11-18-deep-research-gap-chains.md
[stops]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/frontier/dead-ends.tsv
[orbit]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/frontier/atlas/products/2026-12-02-weighted-orbit-slicing.md
[bandwidth]: https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/research/composition-probes/i9-bandwidth-budget/README.md
[f1]: https://github.com/lmmx/mibz2/blob/6a737c0eb4f0d7b0c92ec892d980c84aa74c1c78/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/registration.md
[f2]: https://github.com/lmmx/mibz2/blob/eac2de8ed47b4793beeb3e576508d9d1e0c1f7d1/docs/journal/2026-12-05-algebra-of-computational-structures/wire-endpoints/boundary-registration.md
[faithrec]: https://github.com/lmmx/mibz2/blob/3db35a96a002bfcc72d4802789a185fe43048e0d/oracle-crossing-faithful/run-20261207T063427Z.tar.gz
[realscan]: https://github.com/lmmx/mibz2/blob/20770f2d9d420b20a127bb0be8f1ef4a13a84d89/research/composition-probes/oracle-crossing-composition/realscan/findings.tsv
[realscanrec]: https://github.com/lmmx/mibz2/blob/9c2e3e27b7b75f6dc76699d6b07dda72ce79012e/oracle-crossing-realscan/run-20261207T082411Z.tar.gz
