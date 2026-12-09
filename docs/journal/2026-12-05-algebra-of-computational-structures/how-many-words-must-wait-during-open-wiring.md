# How many words must wait during Open wiring?

**Checked.** A consumer that can join, move and reorder sixteen contiguous pieces of output still needs **at least 39,039 pending word occurrences on every one of Wikidata's 233 Open blocks**. On block 270 the bound reaches **179,942**. Conversely, with room for 4,096 pending occurrences, even the easiest block needs **8,736 disjoint pieces** at some point. These counts allow the consumer to know the entire text, choose all cuts and refactor it over the existing spellings. They rule out a bounded local reorder window under those two resource limits. [Per-block witnesses][patches] · [Frozen screen][reg]

**Checked.** A replay that actually accepts every native wiring event into its supplied final ordinal reconstructed the pre-RLE1 bytes, the decoded bytes and the stored block CRC on all 233 blocks. Only **0.146%** of arrivals let one of sixteen segment cursors spell a word immediately. On x4 the parked words, their slot initialization and the drain probes cost **1,274,564,304 logical bytes** in the specified implementation. Its DRAM bytes/decode and wall time are unmeasured. [Construction and costs][cost] · [Slot replay][slots] · [Ledger][native]

## At the instant a byte bucket closes

**Cited.** Starting master was `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b`. In its forward wire, the words arrive in ascending final byte, then ascending destination retained rank. A *compulsory end* is a gap on the circular pre-RLE1 lap that no available word can straddle. Every exact factorization has a word ending at its preceding byte. The matcher grants unlimited word reuse and all literals. The finite prior checks and both per-block ledgers were independently reproduced before using these facts. [Source and reproduction][basis] · [Earlier theorem][earlier]

**Proved.** Stop the wire after all words ending in byte values at most t have arrived. Call a compulsory end *early* if its preceding byte is at most t and *late* otherwise. Fix any eventually correct factorization and occurrence assignment. Each early end names a distinct word occurrence from the arrived supply. The byte at a late end cannot belong to an already committed whole word. The word containing that byte must finish there, and its terminal bucket is in the future. [Earlier theorem][earlier] · [Finite checker][toy]

**Proved.** Count a *piece* as a contiguous string of complete, already committed words that stays contiguous through final placement. Its physical address, origin, eventual neighbors and position in the lap may all be unknown. Adjacent pieces can be joined for free. A hole in a reserved output span separates two pieces, even if one allocation contains both. Packing many strings in one buffer for later splitting likewise counts their separate final intervals. A *pending occurrence* is an arrived word obligation that still has to contribute to the output outside the committed pieces. The consumer may reorder these obligations arbitrarily. [Definitions and exhaustive masks][toy]

**Proved.** Delete the late ends' preceding bytes from the circle. In each remaining gap count its early compulsory ends. Write the positive counts in descending order as $g_1,g_2,\ldots$, and let $L=\sum_i g_i$. With no late end use one circular gap. Every piece lies in a single gap. Hence F pieces cover at most the sum of the F largest counts. Writing $h$ for the number of positive counts, the least pending count in this relaxation is

$$
B_t(F)=L-\sum_{i=1}^{\min(F,h)}g_i .
$$

For a window of W pending occurrences, the dual quantity is the smallest F for which $B_t(F)\le W$. These are exact optima **for the projection onto compulsory ends at one cut**. Publish the F heaviest gaps to attain the first optimum there. An actual word schedule also has to cover the intervening bytes, respect its word inventory and arrive at a compatible choice across cuts. Taking the maximum over t gives necessary capacities for that schedule. The two maxima can occur at different bytes. [Exhaustive projection and factorization check][toy] · [Census][census]

**Proved example.** On a circular literal vocabulary, alternate K zeroes with K ones. Two sorted FIFO streams can spell this text. Yet just after the zero bucket, each committed zero occupies its own piece. A consumer keeping F pieces has at least K−F pending zero occurrences for F ≤ K. A counter and a rule for placing identical zeroes may encode all of them compactly. This shows both why queue width misses volume and why pending volume is measured in occurrences. The two-letter circle is a scheduling example, independent of the production Open admission gate. [Finite checker][toy]

## Every distinct Open block

**Checked.** The census activated the compulsory ends in byte-bucket order and maintained circular components. A second implementation rescanned and sorted the gap counts at every changed threshold. They agreed byte for byte on the ledger, SHA-256 `88aaecc45caf2a8cda189e051204f9cb02f6ef46da64babe90df5f81429da8d3`. They share block recovery and the vocabulary matcher. The independent finite checker also enumerated 488,280 partial masks on 9,840 circles and 581,365 concrete partial schedules over 5,332 text/vocabulary pairs, including wraparound words. [Census][census] · [Rescan][scan] · [Finite checker][toy]

**Checked.** Each entry below takes the registered maximum over byte cuts separately for each block. The split is the first 117 and remaining 116 filenames. The x4 column sums per-block peak incidences over four visits. A sum of peaks across visits is never an allocation size. The same screen applied to both splits without fitting. [Registration][reg] · [Totals][totals]

| Quantity bounded below | Block min | Median | Block max | First 117 sum | Last 116 sum | x4 sum |
|---|---:|---:|---:|---:|---:|---:|
| Pending with 1 piece | 45,601 | 64,521 | 187,219 | 8,410,233 | 8,450,678 | 67,443,644 |
| Pending with 16 pieces | 39,039 | 54,927 | 179,942 | 7,272,747 | 7,203,100 | 57,903,388 |
| Pending with 64 pieces | 36,427 | 48,962 | 174,207 | 6,597,266 | 6,589,490 | 52,747,024 |
| Pending with 256 pieces | 30,947 | 40,190 | 157,456 | 5,542,124 | 5,468,152 | 44,041,104 |
| Pieces with 0 pending | 12,832 | 16,095 | 44,303 | 2,096,719 | 2,119,627 | 16,865,384 |
| Pieces with 64 pending | 12,768 | 16,031 | 44,239 | 2,089,231 | 2,112,203 | 16,805,736 |
| Pieces with 256 pending | 12,576 | 15,839 | 44,047 | 2,066,767 | 2,089,931 | 16,626,792 |
| Pieces with 4,096 pending | 8,736 | 11,999 | 40,207 | 1,617,487 | 1,644,491 | 13,047,912 |

**Checked.** On block 231, at byte 80, 39,982 early compulsory ends have arrived. Even with perfect foresight the sixteen heaviest gaps cover only 943. Block 270's witness is byte 108, with 184,636 arrived and 4,694 coverable. These witnesses allow indefinitely many queues, arbitrary within-bucket tie order, freely translated pieces and any arrangement of uncommitted words. [Rows 231 and 270][patches]

**Proved after counting.** Across the entire integer range from W = 0 through 4,096, the maximum-over-cuts relaxed piece requirement on each block equals its W = 0 value minus W. Allowing one more pending occurrence can eliminate at most one nonempty gap, so each cut's requirement and their maximum decrease by at most one per unit. **Checked.** The two registered endpoint columns differ by exactly 4,096 in each of 233 rows, forcing equality at every intermediate integer. This gives a price for each extra slot in this range without interpolating a measured curve. [Per-block endpoint columns][patches]

## What it costs to put the words somewhere

**Proved.** If a sixteen-piece design writes one u32 record for each waiting occurrence and rereads it once, the 57,903,388 x4 peak incidences entail at least **463,227,104 logical bytes** of writes plus reads across the decode. This excludes positions, steering, headers and spelling. The hypothesis matters. A multiplicity, a generative rule, or a retained input page revisited later can serve many occurrences with a different access cost. Pre-expanding scattered bytes also changes the count of committed pieces. The certificate alone assigns none of these mechanisms a DRAM price. [Per-block witnesses][patches] · [Counting rule][reg]

**Checked.** The concrete native control gives the consumer more information. In wire order it receives a u32 code and a u32 segment/ordinal per occurrence, plus 128 bytes per block of token counts and pre-RLE1 byte lengths in segment order. The header lets sixteen cursors write directly into their final pre-RLE1 ranges. Its record for the 233 distinct blocks is 212,570,472 B with the existing word table available. Replaying x4 reads 850,281,888 logical B of records. The flat slot array is extra. The largest per-block slot array, pre-RLE1 slab and cursor arrays together occupy 1,826,656 B, before the input, dictionary and ordinary output. [Replay source][slots] · [Per-block costs][native]

**Checked.** The control pays **425,081,296 B for supplied ordinals** and **1,274,564,304 B for slots** on x4, in addition to the code stream and headers. It saves successor chasing and slab stitching only because its input already provides the order and extents. It spells every word. The Open blocks alone account for 838,790,648 pre-RLE1 bytes written and then read in order, and 838,765,216 final decoded bytes to deliver and CRC. The checker verifies every stored block CRC after expansion. Block delivery ordering, combined stream CRC, the remaining blocks, scanning and construction all remain part of the whole-decoder comparison. [Costs and CRCs][native] · [Worker and stream checks][decoder-src]

**Proved after counting.** With those same supplied ordinals, waiting for every word before expanding is cheaper in **logical slot traffic**. Scatter each ID into its unique uninitialized slot, then expand the completed code array sequentially. There are exactly two four-byte slot accesses per word, or the `payload_B` column in each ledger row. On x4 this saves 424,401,712 logical slot bytes over the eager sixteen-cursor scheme. Both still require a full ordered code image and the same supplied rank. Delaying expansion also gives up its overlap with arrival. [Slot operations and block counts][native]

## Where acquisition starts

**Cited.** Open's wire knows the spelling and destination together. The incoming-word theorem explains why that suffices to determine the return map. The earlier information-retention audit traces where segment membership, exact order and interior byte spans become available. The prior slab work uses an order already discovered by the walk. Choosing the output origin after RLE1 lets one **already ordered** spelling move across one seam. The byte-cut certificate grants that freedom to every piece and measures the seams that still separate them. Operation searches included reorder window, scatter, output position and slab stitch, plus the atlas and dead-ends. [Incoming words][incoming] · [Retention audit][audit] · [Free origin][origin] · [Atlas][atlas] · [Prior stops][stops]

**Proved scope.** The offline recorder follows the marked route to obtain each supplied ordinal and both sets of extents. Wiring knows neither ordinal directly from the address of its outgoing edge slot nor segment placement from the destination's retained rank. The checked construction therefore solves replay only. Substituting its recorder into the real pipeline would restore an entire traversal and coordinate transport. The feasibility obstruction needs neither a timing nor a claim that other encodings of the waiting occurrences must allocate that many slots. It applies to committed whole words on a lap. Splitting a word to publish interior bytes independently, regenerating words, or undoing a previous commitment changes which obligations the proof counts. [Wire source and tie order][basis] · [Recorder][slots] · [Retention audit][audit]

**Checked measurement boundary.** The original three i9 scorers reproduced the archived verdicts. Real MTF/RLE2 with the other supplied parts and the unused copy skipped gave 82.75 ms and 1.298 GB/decode on the memory controller, with 10 of 12 rounds at or below 83.88 ms. This leaves 1.13 ms in that configuration. The historical ideal-parts matrix used a different decoder fingerprint. Its measured interaction between scanning and construction cannot supply a current stage price. Both slot deliveries' DRAM-byte and wall-time deltas are **unmeasured**. A supplied test would need the same copy-free real-MTF arm as control, the actual input record, expansion, ordered RLE1, CRC, delivery and IMC counters inside the same timed contract. Loss of the crossing ends that delivery; a replicated crossing earns a paired budget for obtaining its coordinates. Neither result gives a fixed price for stages after changing the pipeline. [Archived receipts and rescoring][receipts] · [Atlas budget][atlas]

**Conjectured experiment, unrun.** If a packed placement rule becomes available, the smallest first test is two copy-free arms at the restored-MTF recipe pin. Arm A replays the measured per-segment codes and order. Arm B receives the proposed wire-order record for free, with every access, any slot clearing, placement, expansion and final ordering inside the clock. Use the same twelve paired, order-balanced rounds, distinct-block storage, worker count, input and output sink. Record peak scratch, record extents, fallbacks and per-child idle-corrected IMC reads and writes per decode. Apply the recipe's integrity and output VOID rules to both arms. If A fails to replicate the crossing, the comparison is inconclusive. Require B's median and at least eight rounds to meet 83.88 ms before attempting a paid source. Report the paired ratio and interval even on failure. A pass earns only the observed whole-arm headroom for the next paired restoration. A valid miss ends this delivery. No i9 run was queued for the refuted 16-piece/4,096-occurrence window. [Restored-MTF registration][mreal] · [Re-scored controls][receipts]

**Proved handoff.** A consumer with a fixed window and a cap on final contiguous pieces can test its proposed capacities against each block's gap counts before writing a decoder kernel. A proposal that represents a whole set of pending occurrences with one instruction faces a more specific question. Which facts already available in the wire identify their final positions, and how many ordered reads or writes does one such instruction require? Block 231 at byte 80 is a reproducible test case for such a descriptor. Merely choosing a later origin cannot join pieces across any of its future compulsory bytes. [Witness][patches] · [Incoming word and destination][basis]

**Cited exactness boundary.** The new code runs offline on the full marked laps admitted by the prior corpus ledger. There is no production change. For a timed decoder arm, arbitrary or short cycles, invalid primary indices, malformed RLE1, block and stream CRC failures and observable output/error ordering must go through the exact existing validation and bounded fallback. Matching these valid-block CRCs establishes the property tested here. It does not certify a future integrated decoder. [Lane fallback][lanes] · [RLE1][rle] · [Decoder contract][contract]

## Reproduce

**Checked.** Follow the input and object-file preparation in the pinned basis receipt. From the result checkout, the following commands compare both patch algorithms, the concrete slots and the split totals to their ledgers. [Basis and input pins][basis] · [Aggregation][aggregate]

```sh
D="$J/consumer-reordering"
P="$J/return-word-routing/open-word-counts.tsv"
Q="$J/wiring-order/by-block.tsv"
python3 "$D/check_patches.py"
c++ -O2 -std=c++17 "$D/patch_census.cpp" "$W/column.o" -o "$W/patches"
"$W/patches" "$P" "$Q" "$W/blocks" > "$W/patches.tsv"
cmp "$W/patches.tsv" "$D/patches.tsv"
c++ -O2 -std=c++17 -DVERIFY_SWEEP "$D/patch_census.cpp" "$W/column.o" -o "$W/sweep"
"$W/sweep" "$P" "$Q" "$W/blocks" > "$W/sweep.tsv"
cmp "$W/sweep.tsv" "$D/patches.tsv"
c++ -O2 -std=c++17 "$D/native_slots.cpp" "$W/column.o" -o "$W/native"
"$W/native" "$P" "$W/blocks" > "$W/native.tsv"
cmp "$W/native.tsv" "$D/native.tsv"
python3 "$D/summarize.py" > "$W/summary.tsv"
cmp "$W/summary.tsv" "$D/summary.tsv"
```

[reg]: https://github.com/lmmx/mibz2/blob/9ccfd0c08eda685495066ea274ff71138e51e5c3/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/registration.md
[census]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/patch_census.cpp
[scan]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/check_sweep.hpp
[patches]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/patches.tsv
[toy]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/check_patches.py
[basis]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/basis.md
[receipts]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/receipts.md
[slots]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/native_slots.cpp
[native]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/native.tsv
[cost]: https://github.com/lmmx/mibz2/blob/b272e036b570e4098cf1b5d577fca0ba178445b0/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/native.md
[totals]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/summary.tsv
[aggregate]: https://github.com/lmmx/mibz2/blob/884423fad1c84769bc5ee0c602bd4146383ab00a/docs/journal/2026-12-05-algebra-of-computational-structures/consumer-reordering/summarize.py
[earlier]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md
[incoming]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md
[origin]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md
[audit]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/research/composition-probes/information-retention-audit/README.md
[atlas]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/atlas/README.md
[stops]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/dead-ends.tsv
[lanes]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/lanes.rs
[rle]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/rle.rs
[decoder-src]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/lib.rs
[contract]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/DECODER.md
[mreal]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/research/composition-probes/oracle-crossing-composition/mreal/README.md
