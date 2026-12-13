# Join routes in the order their endpoints become known

The experiment keeps the emitted codes and 16 rank anchors. It builds short chains in final reader order during wiring without a complete edge table, an orbit search, a pairing pass, string concatenation, or a permutation of finished edges. Every old dictionary word is still emitted once per old visit. All figures below come from the 233 large Wikidata blocks in [sweep.csv](sweep.csv).

## Wire in occurrence coordinates

In bottom rank order x, let L[x] be the retained byte, f(x) the next retained rank and h(x) the code emitting the word along that arrow. The last byte of the word is L[f(x)]. Let C count retained occurrences of smaller bytes.

* d(x) = C[L[x]] + the zero-based occurrence index of L[x] along the bottom.
* k(x) is the ordinal of this slot in the top order used by wiring. A top band has first ordinal p, bottom base z, width n, code h. For z ≤ x < z+n, k(x) = p+x−z.

Stable consumption of the byte queues says **k(x) = d(f(x))**. Each ordinal is supplied twice, once at the source of the arrow and once at its target. The following sweep needs just d, k, h and whether x is an anchor.

Use the same surviving nodes as the [endpoint builder](../../../../../src/open/endpoint.rs). In top order give each node its range of bands, splitting at byte boundaries as today. In bottom order visit these ranges, backfill z, and record their indices in order. This replaces assigning bottom coordinates before top traversal. The [instrumentation](joint/prepare.py) gets that order by traversing the two surviving lists. It does no comparison sort. On this corpus an 8-byte descriptor can hold p and z in 18 bits each, n−1 in 15 bits and h in 11 bits. Before backfill the unused z field can carry the terminal byte, transferred to the high byte of a 4-byte bottom index. Store the retained L stream one byte per rank when taking thin runs and the primary. A production arena must keep the lists alive until backfill is complete. The checker uses vectors and models the compact sizes, without proving an in-place overlay.

## Prefix invariant

Process x in increasing rank. Cut the cycle at each strict local minimum in **rank along the cycle**, at each anchor and at bounded overflows. Give anchors IDs 0 through 15. Give other cuts the next available ID when discovered. A cut is immediately before its row's word.

On any arc crossing from the processed prefix to the unprocessed suffix, its one temporary slot at that arc's ordinal holds one of two things.

* The source was earlier. Carry the starting cut and the ordered words from that cut through the source.
* The target was earlier. Carry the ending cut and the ordered words from the target up to but excluding the ending cut. This list is empty if the target was a cut.

These are oriented fragments. No interior needs reversal at read time. At x, an available d supplies the left fragment and an available k supplies the right fragment. For an ordinary row the exhaustive cases are

| Earlier neighbours | Action |
|---|---|
| Neither | Allocate a cut here. Send the cut with h to k and the same cut with no word to d. |
| Predecessor | Append h to the left fragment and send it to k. |
| Successor | Prepend h to the right fragment and send it to d. |
| Both | Write the one final record at the starting ID with left words, h, right words and the ending ID. |

At a forced cut handle each side separately. If d is available, seal the left fragment ending at the cut. Otherwise send an empty right fragment to d. If k is available, seal h followed by the right fragment starting at this cut. Otherwise send the cut with h to k. These rules preserve exactly the prefix invariant. They neither follow a partial pointer nor update an opposite endpoint. A packet can point to a cut whose outgoing record is still pending. No packet is read until the sweep has finished.

Bound the left and right lengths by a and b. On a left extension beyond a, seal the old left list ending at a new cut here and restart with h. On a right extension beyond b, seal h and the right list starting at a new cut here and send its ID alone. At a peak the record holds at most a+b+1 codes. Each temporary slot is written and consumed once. Each cut has exactly one outgoing final record. Induction on x proves these records partition the single cycle in forward order. Cuts never swallow an anchor. A singleton cycle needs a separate case because d=k, and periodic or malformed inputs need the usual checked fallback. These are trusted single-cycle tests.

### Four rows into one load

For text `aabb`, L = `baba`, primary 0, all rows retained. Protect only the primary in this example. In rank order, d = [2,0,3,1], k = [0,1,2,3], h spells `aabb`.

| x | Result with a=2 and b=1 |
|---:|---|
| 0 | Start cut 0. Send a left fragment `a` to slot 0 and an empty right fragment to slot 2. |
| 1 | Receive `a` at 0. Send `aa` to 1. |
| 2 | Receive the empty suffix at 2. Send `b` to 3, ending at cut 0. |
| 3 | Receive both fragments. Seal record 0 with `aa` + `b` + `b`, next 0. |

There were four temporary writes and reads. The reader makes one route load and four dictionary emissions. The four ordinary edges were never written. This is how adjacent *visits* can share a load without placing the whole cycle in text order.

## Two implementations of the same partition

In 21 the pending slots have an empty sentinel. Probe d and k each time. Up to two 11-bit codes plus an 18-bit ID require more than 32 bits, so use cleared 64-bit slots.

In **21i** keep a cursor into top bands per incoming byte. For d in band (p,z,n,h), the predecessor is z+d−p. Thus d is ready exactly if z+d−p < x. If ready, the last left code must equal this band's h. Leave it out when sending and restore it when receiving. For k in terminal byte class t, the successor is earlier exactly if k < next[t], with next measured before increment for x. This tests the other direction. Neither condition inspects a pending value before it was initialized.

One 32-bit temporary now holds the 18-bit endpoint, zero or one explicit 11-bit code and length. No clearing or occupancy bit is needed. Each ordinal costs one 32-bit send and one 32-bit receive. This is still double the payload traffic of ideal u16 queues. The packet itself takes 64 bits for an 18-bit next ID, two count bits (zero means four), and four 11-bit codes. IDs below 16 identify anchors so no tag bit is needed. If any width bound fails, this particular packing does not apply.

## What moved and what disappeared

[Totals](summary.csv). Each row starts with 26,567,581 retained words and has exactly that many word emissions. In 21i the 10,743,414 packets comprise 3,728 anchor starts, 8,646,970 other minima and 2,092,716 overflow starts.

| Carry limits | Packets | Final payload MB | Build fills | Reader through assembly | Total fills | Blocks beating control |
|---|---:|---:|---:|---:|---:|---:|
| 00 ordinary | 26,567,581 | 106.27 | 3,428,524 | 19,714,630 | 23,143,154 | — |
| 11 | 14,406,654 | 115.25 | 7,243,643 | 15,211,534 | 22,455,177 | 147 |
| 12 | 13,607,027 | 108.86 | 11,859,711 | 14,644,695 | 26,504,406 | 1 |
| 21 | 10,743,414 | 85.95 | 11,521,921 | 12,632,537 | 24,154,458 | 36 |
| 33 | 8,944,738 | 143.12 | 12,611,830 | 13,283,124 | 25,894,954 | 2 |
| **21i** | **10,743,414** | **85.95** | **5,279,651** | **12,600,650** | **17,880,301** | **233** |

21i saves 59.56% of dependent route dispatches and 55.31% of modelled reader edge fills (11,305,534 → 5,052,509). It adds 1,851,127 builder fills, leaving 5,262,853 fewer fills overall. Clearing and wider scratch turn essentially the same reader into a loss in 21. Even fewer packets lose in 33. Capacity and payload are different. At most 101,166 partials are live at once, but the array is indexed over m. The candidate reserves m bytes of labels, 4m of pending slots, the band streams and up to 8m packet capacity if allocated without a growth strategy. The active table is 8 times the packet count. The checker also retains full audit arrays. No claim of reduced peak allocation.

## Scope of the comparison

The same 1,024-set, 4-way, 64-byte write-allocate LRU starts cold on each block and continues through the four-lane M2 replay. Arrays have the same set origin. For 00 model ideal contiguous two-byte positions in 256 byte queues, their production and consumption, band writes and reads, and edge stores. For the new arms count the flat label write and read, top descriptors, bottom backfill and index, temporary accesses including sentinel setup where applicable, and final packet stores. 21i additionally touches the incoming descriptor for each x. Producer and consumer metadata treated as small resident state, including cursors and counts, are omitted in both. The candidate does not get free full-table priming.

[The replay patch](valleys.py) charges each issued packet, including control reads, at its stored address. The next address and codes are checked from the packed bits. A scalar shadow reconstructed from those packets drives the common scheduling harness. Every code and boundary is checked independently against dense Ψ. Start and spill handling applies per word, with only the first word at an anchor treated as a start. The existing slab, chunk map, assembly, decoded length and CRC checks run on every arm.

Outside the model are run parsing, induction and its cache interference, live-node accesses, register spills, writebacks, instructions, prefetch, other workers, allocation and the final decoded output stores. The baseline models idealized queue addresses, omitting chunk and epoch handling. This is a logical replay of named streams with M2 assembly. It differs from the narrower [literal test](joint/README.md), the old 19.90M walk-plus-assembly baseline and shipped Rust timing. The first native falsifier must price both endpoint tests, index arithmetic, partial dispatch, unpacking and every dictionary emission. Model credit per input row is only 0.1981 fills. At a hypothetical value of a instructions per *net* fill the added instruction allowance is 0.1981a per row, just 7.92 at a=40. This sensitivity is not an estimate from hardware.
