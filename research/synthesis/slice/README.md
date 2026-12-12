# Partial order-preserving maps with a word and two lists of lengths

12 December 2026 · [Question](STATE.md) · [Operations](tile.hpp) · [Section and reader](consume.hpp) · [Checks](tile.cpp)

Keep the benefit of [completing interrupted words](../dilate/README.md) without introducing virtual positions. The two intervals of a tile may have **different widths**. A through position on the first corresponds in order to one on the second and spells W. Other positions on the first are exits labelled by an ordinal and a prefix length of W. Others on the second are entrances labelled by an ordinal and a suffix length of W. Empty lengths matter.

When U meets V, zip the two lists at their entire common interval in order.

| Incoming side | Outgoing side | Result |
|---|---|---|
| Through | Through | Matched through UV |
| Through | Exit of length b | Exit of length ∣U∣+b |
| Entrance of length a | Through | Entrance of length a+∣V∣ |
| Entrance of length a | Exit of length b | Completed path UV[∣U∣−a,∣U∣+b) between the two ordinals |

All holes of the outside lists keep their old lengths. The first list of U has the same unmatched prefixes in UV, and the last list of V has the same unmatched suffixes. This is closed under composition. Associativity up to enumeration of completed paths follows by following the line of each position across three layers. It can start or end in a layer and never branches. Every resulting string is the slice of the three-word product between those events. At an outside cut the opposite cut must divide the throughs at the corresponding rank. Neighbouring holes on that side may go either way.

In the executable, take the overlap at the final boundary of the two orders, isolate it by cuts and compose. When the same tile ends both orders a trailing hole on either side can be detached for the next iteration. If neither side ends in a hole, the last position is matched to itself by order and is on a closed component. Otherwise each composition removes the whole common length from the remaining axis. A list without throughs can be retained on its own. Decode by indexing the completed paths by entrance ordinal, spelling only each indicated grammar slice, then paying the terminal letter and exterior queue. The tested implementation explicitly constructs this index.

153,330 synthetic cases, 57,796 internal cycles refused, 56,195 other refusals, 39,339 completed, all in agreement with the dense full-lap and parse criterion. All 431 blocks through ten policies agree in every byte and CRC. [Results](tile.csv) below are for 233 large blocks at the original cutoff once. Grouping combines consecutive acquired pieces of the same letter. Absorbing gives gaps between groups to the following group, or the final group for a trailing gap.

| Groups | Absorb | Initial tiles | Compositions | Middle pairs | Copied outside holes | Result spans at compositions | Completed paths |
|---|---|---:|---:|---:|---:|---:|---:|
| None | No | 1,802,974 | 2,668,970 | 2,668,970 | 0 | 2,873,465 | 816,102 |
| Yes | No | 1,464,947 | 2,131,605 | 2,573,972 | 300,298 | 3,061,656 | 816,101 |
| Yes | Yes | 612,044 | 1,331,444 | 2,573,971 | 1,284,351 | 4,045,708 | 816,100 |

Grouping and absorption halve endpoint iterations, but most of the middle work survives. In the last row every completed path requests a proper slice. At price 32 of [the other selection](../predict/README.md), 924,290 compositions entail 7,288,552 middle pairs and 3,457,882 completed paths. Counting the shared templates alone is particularly misleading. This led to asking [which cuts can stay fixed in their original coordinates](../frozen/FROZEN.md) when changing the order of evaluation.

Run `bash research/synthesis/slice/replay.sh "$w"` from the root with w from [fixture preparation](../diagonal/replay.sh). These are trusted-input probes.
