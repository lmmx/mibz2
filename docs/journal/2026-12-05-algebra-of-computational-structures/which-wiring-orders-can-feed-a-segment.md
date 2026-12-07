# Which wiring orders can feed one FIFO per segment?

**Checked.** On all **233 distinct Wikidata Open blocks**, even a producer that knows the output and can choose any interleaving of the 256 byte buckets cannot supply sixteen contiguous pre-RLE1 output segments if it reads each bucket in its existing forward order and supplies each currently wired whole-word item once. Each segment has one append-only FIFO. The cuts, word-to-segment assignment and placement of equal spellings can all be chosen for free. Allow each bucket its own direction in each fragment and the obstruction still holds on **232 blocks**. Block 056 has exactly sixteen certified conflicts under that relaxation and remains undecided. [Per-block ledger][rows] · [Two-block follow-up][closure]

**Checked.** There is a real alternative to draining buckets in byte order. An existing Open constructor wires the same words in increasing retained **arrival row**. That order admits 101,015 of the 108,967 descending chains from the earlier certificate. Only 14,618 of the *whole windows containing those chains* embed, and only 84 of 3,728 whole anchor segments pass the terminal-byte test. Changing the order removes most of the old witnesses while leaving too little order for the actual consumer. [Two order tests][summary] · [Forward wire][open] · [Earlier obstruction][prior]

## The producer order already in the constructor

**Cited.** Starting master was `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b` (M), evidence head `3c0323160559498036b52b31065366d5289736ce` (E). The incoming-word theorem indexes a return's word by its arrival row. The implementation names the edge-table index `dest`, which makes the opposite interpretation easy. For a forward return from u to v, `edges[u]` receives the word code and the retained rank j of **v**. The word ends in L[v]. The endpoint pass groups its bands by this last byte. The queued wire drains the increasing j's of one byte before taking the next byte. [Incoming words][incoming] · [Endpoint bands][bands] · [Wiring][open] · [Rank queues][outq]

**Proved from the loops.** In the existing nonqueued wire, a sequential replay of capped run records visits retained rows in increasing j, including the mark when it splits a thick run. On byte a it advances only a's occurrence and band cursors. The t-th retained occurrence of a pairs with the t-th position of the very same band stream in both wires. Hence the alternative really is an interleaving of the old byte streams. Order generation consists of the run-record pass and indexed per-byte state. The segment label of j is still absent. [Run splitting and first pass][split] · [Nonqueued wire][open] · [Queued wire][queued]

## What survives a change of coordinates

**Proved.** Let P be the terminal bytes in producer order. In any contiguous segment let D be the bytes at compulsory ends. A whole queued word must finish at each of those ends. Erasing other items from a FIFO preserves order, so D must be a subsequence of P. Grant the segment its own complete copy of P and match each demand to the earliest available equal byte. An induction on the matched prefix shows this leaves as much of P as any embedding could leave. It decides this necessary condition exactly. In the old sorted tape an embeddable demand must be nondecreasing, making the original byte-order obstruction a special case. An entire window may contain another order conflict after its selected seventeen-byte chain becomes embeddable. [Compulsory gaps][prior] · [Subsequence checker][terminal]

**Proved.** Close a window as soon as its demand fails and start the next window *after* the failed terminal. Each such window contains selected endpoints that cannot belong to one segment. One circular cut can separate endpoints of at most one disjoint window. Thus W windows leave at least max(0,W−16) intact after sixteen cuts. A different calculation retries the failed byte at the start of the next piece. That greedily takes the longest embeddable prefix and gives the exact minimum number of independently embeddable *linear* pieces. A free circular seam can improve that number by at most one. All these tests grant free steering and reuse of the entire tape across fragments. The previous paper also tested a more permissive consumer able to mix several FIFO heads inside one fragment. The results here concern the requested single FIFO per segment. [Window checker][terminal] · [Previous consumer contract][prior]

**Checked.** The first comparison used the same circular gaps, cuts and per-anchor width-17 windows as the previous census. It reconstructed one decreasing chain in each window using the frozen tie rule. The ascending-byte control embeds zero of the selected chains and zero whole windows. The table gives the arrival-row results. x4 repeats the 233 inputs four times. [Freeze][reg] · [Summary and denominators][summary]

| Checked quantity | First 117 | Remaining 116 | All distinct | x4 |
|---|---:|---:|---:|---:|
| Original descending-chain windows | 53,693 | 55,274 | 108,967 | 435,868 |
| Selected chains now embeddable | 49,115 | 51,900 | 101,015 | 404,060 |
| Whole old windows now embeddable | 6,639 | 7,979 | 14,618 | 58,472 |
| Whole anchors embeddable | 42 / 1,872 | 42 / 1,856 | 84 / 3,728 | 336 / 14,912 |
| Disjoint nonembeddable windows over the marked lap | 137,034 | 119,126 | 256,160 | 1,024,640 |

**Checked.** The smallest arrival-row count is 568 disjoint windows on block 130. After sixteen fresh cuts on every block the x4 lower bound is 1,009,728 intact windows. This counts failures for one FIFO per fragment. The old 420,956 x4 lower bound used a different witness for up to sixteen queues serving a fragment, so subtracting the two would not price a change. [Block rows][rows] · [Prior census][prior]

## An obstruction shared by every interleaving

**Proved.** Consider the actual multiset of wired words on the exact full pre-RLE1 marked lap T. Each physical item is available once, every emitted byte comes from a whole popped item, and the sum of their positive lengths is |T|. Exact output therefore uses every item. For a spelling w let s be its supply and c the number of its distinct circular start positions in T, counting overlaps. Any valid parse selects s distinct starts from these c. If s=c, **all those placements are forced**, even if aliases can trade places and other word boundaries can move. Call such a spelling saturated. The earlier compulsory-gap result named an unavoidable end using only the vocabulary. Here conservation of the wired inventory sometimes names the entire word at that end. The argument applies to the physical handoff. A separate generator that can invent more tokens changes the premise. [Inventory and circular matcher][sat] · [Compulsory-gap comparison][prior]

**Proved.** Fix a byte a. Delete words ending in other bytes from both a candidate fragment and its wire. If two equal spellings can be exchanged, allow every slot carrying that spelling. The forced words ending in a must be a subsequence of the producer's a stream. Cross-bucket interleaving cannot alter this projection. Maintain an earliest-match cursor per byte and close a disjoint window when one cursor fails. For the orientation relaxation, maintain both directions for each byte and close only when *both* are exhausted for the same byte. Cursors restart after the failed end. Even independent bucket orientations and full stream copies for each fragment cannot realize an intact failed window. [Projection checker][sat] · [Orientation freeze][oreg]

**Checked.** Before propagation, 21,323 block-local spellings with 1,079,838 total ends were saturated. The forward test found 32,320 disjoint conflicts and rejected 232 blocks. The orientation test found 19,124 and rejected 231. All 116 held-out blocks were rejected by both tests under the original frozen rules. The two unresolved orientation cases were in the first 117. [Per-block ledger][rows] · [Split results][summary]

**Proved.** Occupied bytes can force further placements. Mark every byte in the already forced word occurrences. A remaining token must fit wholly in a free circular arc. When precisely its supply number of sites remain, all those sites are forced too. The native parse witnesses that simultaneous additions are disjoint. Iterating reaches a fixed point because every productive round adds at least one type. An available site need not occur in a globally compatible parse, so the fixed point may leave cases unresolved. [Propagation checker][prop]

**Checked.** The follow-up was registered after reading the first ledger, applied only to the two unresolved orientation cases, and stopped at the fixed point. Both took three productive rounds including the first. For 056 the forward result already excluded sixteen cuts. Sixteen in the last column allows all sixteen cuts to hit different windows, so the orientation test gives no verdict for that block. [Follow-up freeze][preg] · [Follow-up rows][closure]

| Block | Forced ends before → after | Forward conflicts before → after | Either-direction conflicts before → after |
|---|---:|---:|---:|
| 045 | 2,288 → 2,388 | 14 → 39 | 13 → 35 |
| 056 | 9,810 → 11,690 | 20 → 22 | 15 → 16 |

**Proved and checked.** A 71-byte first-return example isolates the reason. For h ≥ 2 use the circular spelling sequence `10|20|0|00` followed by h−1 copies of `10|20`. Retain the rotation rows at the displayed boundaries. All tokens end in 0, and swapping `0|00` to `00|0` moves a boundary with identical inventory. Yet A = `10` and B = `20` are saturated. The output requires (AB)ʰ. In arrival-row order every A is followed in the text by a 2, whereas every B is followed by a 0 or 1. Sorting the destination rotations therefore puts the B's before the A's. Neither bucket direction can supply three consecutive alternating demands. At least h fragments are necessary. At h = 17 this excludes sixteen even though no terminal-byte pair decreases. The unique long zero run fixes the origin of any putative period, so the rotations are distinct. The checker constructs the BWT, follows stable FL, checks h = 2 through 32, and exhaustively enumerates the two attainable cut sets for h = 2. These are genuine arbitrary retained sections, below the production size gate. [Executable example][toy]

## What the producer pays

**Checked.** An instrumented temporary copy of M ran both real generic constructors. On 233/233 Open blocks their packed edge vectors, dictionary tables, marks, bit widths and band counts agreed. A separate dense stable FL check validated every edge's entire spelling and arrival rank. All 431 decoded blocks matched the independent reference after RLE1. The old reread-versus-queue comparison already implemented this traversal. The backward-LF and forward dense-anchor investigations also studied the cost of avoiding OutQ16. Here the comparison asks what order the resulting **forward words** can deliver through the fixed FIFOs. [Constructor audit and exact per-block counts][cost] · [Original construction comparison][oldwire] · [Backward-LF investigation][back] · [Dense-anchor investigation][dense] · [Scoped OutQ precedent][stop]

| Checked source operation on x4, admitted blocks only | Ascending-byte queued wire | Arrival-row wire |
|---|---:|---:|
| Additional sequential run-record pass after band construction | 0 | 65,283,736 u16 records, 130,567,472 bytes |
| Retained ranks sent through OutQ16 | 212,540,648 logical bytes written and the same read | 0 |
| Current packed band references during final wiring | 3,311,432 | 57,754,552 |
| Preceding band ends indexed by the unqueued loop | 0 | 57,744,920 |
| Packed forward edge payload written | 425,081,296 bytes | 425,081,296 bytes |

**Checked and cited.** The queued wire visits each 8-byte band once. The unqueued wire drives 256 band cursors and 256 occurrence cursors from 57,546,376 retained run pieces. Each run/band intersection addresses the current band, and most also address the preceding end. Short rank stores in OutQ16 may overlap. Its scratch overlays the output buffer, so removing these rank entries alone releases no corresponding heap allocation. The default record stream supplies the rescan. The fused MTF path can finish with empty records and would owe another source. The measured change in DRAM bytes per decode and in wall time for this order is **unknown**. The checkers introduce zero decoder representation bytes. No edge write or walk removal is credited to the failed FIFO proposal. [Source-level cost ledger][costrows] · [Queue storage and stores][outq] · [Fused path][fold]

**Checked physical context.** The E-branch archives were hash-checked and the raw rows rescored with each pinned recipe. The unread-copy arm took 113.14 ms against 88.89 ms for its ideal-MTF partner. Skipping the copy gave 64.74 ms and 1.097 GB per decode. With real MTF/RLE2 and supplied codes/order the arm took 82.75 ms and 1.298 GB, with ten of twelve rounds inside 83.88 ms. The same-run ideal-MTF partner took 63.03 ms and the scan/construction control took 107.49 ms. The last control still paid the handover copy. These are unpinned 10T/8W screens on their respective builds. The decoder contract cites a pinned 174.9 ms reference. The 1.13 ms of remaining margin belongs to that supplied delivery. The new order has no earned time or controller-byte budget. [Copy receipt][withcopy] · [Copy-free receipt][free] · [Real-MTF receipt][real] · [Copy scorer][ss] · [Copy-free scorer][ns] · [Restored-MTF scorer][ms] · [Measurement contract][contract] · [Model protocol][model]

**Proved handoff.** With one FIFO per segment and the existing physical tokens, a successful producer must change relative order *inside* at least one final-byte bucket on each block. After the sixteen cuts, the observed windows certify at least 114,476 intact forward-order failures per x4 decode, using the stronger count on 045 and 056. For any proposed intra-bucket traversal the next participant can pass its actual sequence of spelling IDs to the projection checker, retaining aliases and the occupied sites it proves. A passing projection would still owe joint queue assignment and delivery. The present negative result earns no supplied-representation experiment, constructor budget, wall saving or DRAM delta. [Projection API][sat] · [Block rows][rows] · [Follow-up rows][closure] · [Atlas pricing][atlas]

## Reproduction

**Checked.** Recovery covered the twelve pinned windows and 431 input blocks. The prior exhaustive toy and full per-block census reproduced the 17,794,044 compulsory ends among 26,567,581 retained returns, the minimum of 302 old windows on 061, the 81-block permuted-byte certificate, and the byte-identical prior ledger (SHA-256 `b367711d1ab3406a432acf1dcfdeae0b9da348cbcd7a7bff101db5ab8be1bd5d`). Every newly tested lap matched the independently decoded and re-encoded pre-RLE1 bytes. The new ledger was reproduced across two builds (SHA-256 `f4e23f063548ed6c1787ff48a6313af1048f8cdae892fb506779f1eaa7ad8150`). The toy suites compare against exhaustive subsets, cuts, cyclic parses and both bucket directions. The checkers run offline. The contribution contains journal files and offline checkers. Independent toy checks covered 93,236 terminal-tape cases, 43,180 circular pattern counts, 3,222 producer tapes, 588,264 free-site counts, 2,730 inventories and 16,380 cyclic parses. Both saturation suites also passed UndefinedBehaviorSanitizer builds. The proofs concern full marked pre-RLE1 laps. Production integration would additionally require short-cycle fallback, RLE1, CRC and malformed-input parity at the normal decoder entry points. [Pinned inputs][inputs] · [Previous reproducible commands][prior] · [Corpus checker][checker] · [Build and toy checks][build] · [Original toy and census source][origcheck] · [Decoder capabilities][cap]

**Checked commands.** From the result checkout, with git, Python 3 with its bz2 module and a C++17 compiler installed, use a fresh work directory. The full marked-lap restriction is verified for every admitted block.

```sh
j=docs/journal/2026-12-05-algebra-of-computational-structures
w=$(mktemp -d)
git fetch origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$w"
python3 "$j/assembly-checks/assembly_open_prepare.py" "$w/windows/wikidata-20261019" "$w/blocks"
sh "$j/row-wiring/build.sh" "$w/build"
"$w/build/census" "$j/return-word-routing/open-word-counts.tsv" "$w/blocks" > "$w/rows.tsv"
cmp "$w/rows.tsv" "$j/row-wiring/by-block.tsv"
python3 "$j/row-wiring/summary.py" "$w/rows.tsv" > "$w/summary.tsv"
cmp "$w/summary.tsv" "$j/row-wiring/summary.tsv"
"$w/build/census" "$j/return-word-routing/open-word-counts.tsv" "$w/blocks" "$w/rows.tsv" > "$w/closure.tsv"
cmp "$w/closure.tsv" "$j/row-wiring/propagation.tsv"
```

[rows]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/by-block.tsv
[closure]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/propagation.tsv
[summary]: https://github.com/lmmx/mibz2/blob/32ed88f3d562608f102d370fa9dfc7106dc31aab/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/summary.tsv
[open]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L622-L653
[prior]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md
[incoming]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md
[bands]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/endpoint.rs#L809-L850
[outq]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/outq.rs
[split]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L119-L166
[queued]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L905-L936
[terminal]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/terminal.hpp
[reg]: https://github.com/lmmx/mibz2/blob/df47cbdbfdebb0cf80445681d0b0039e2869a912/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/registration.md
[oreg]: https://github.com/lmmx/mibz2/blob/87ab0c0ae97503f6a2b094a98e4d8c7cb204d3c9/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/orientation-addendum.md
[sat]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/saturated.hpp
[prop]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/propagation.hpp
[preg]: https://github.com/lmmx/mibz2/blob/da58c6ab59767ba940a9550cf26517310eff78c4/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/propagation-registration.md
[toy]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/toy.py
[cost]: https://github.com/lmmx/mibz2/blob/fd6b434d4455089685191d965bec965e5bdd85a9/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/cost/README.md
[costrows]: https://github.com/lmmx/mibz2/blob/fd6b434d4455089685191d965bec965e5bdd85a9/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/cost/by-block.tsv
[oldwire]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-11-18-open-return/README.md#L41-L51
[back]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/deltas/2026-12-02-open-lf-seq-wire.md
[dense]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/deltas/2026-12-03-zero-outq-forward-dense-anchor.md
[stop]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/dead-ends.tsv#L31
[fold]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L1286-L1305
[withcopy]: https://github.com/lmmx/mibz2/blob/3c0323160559498036b52b31065366d5289736ce/oracle-crossing-composition/run-20261207T000427Z.tar.gz
[free]: https://github.com/lmmx/mibz2/blob/3c0323160559498036b52b31065366d5289736ce/oracle-crossing-nocopy/run-20261207T011001Z.tar.gz
[real]: https://github.com/lmmx/mibz2/blob/3c0323160559498036b52b31065366d5289736ce/oracle-crossing-mreal/run-20261207T013247Z.tar.gz
[ss]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/research/composition-probes/oracle-crossing-composition/physical.py
[ns]: https://github.com/lmmx/mibz2/blob/c0c818ef26abda1825932a4ae88216f0450e3599/research/composition-probes/oracle-crossing-composition/nocopy/physical.py
[ms]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/research/composition-probes/oracle-crossing-composition/mreal/physical.py
[contract]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/DECODER.md
[model]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/MODEL.md
[atlas]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/atlas/README.md
[inputs]: https://github.com/lmmx/mibz2/blob/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019/wikidata.json
[checker]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/census.cpp
[build]: https://github.com/lmmx/mibz2/blob/23d5efc79b7db3de0435a47bce8544a25c38010d/docs/journal/2026-12-05-algebra-of-computational-structures/row-wiring/build.sh
[cap]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/CAPABILITIES.md
[origcheck]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/check_terminal_order.py
