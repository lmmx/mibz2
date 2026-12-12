# Interruptions need no extra internal neighbours

Independent, 12 December. [Question](STATE.md) · [Calculation](forecast.hpp) · [Checks](check.cpp) · [Alternative selection](forest.cpp)

Use LF here, spelling backwards. Pick groups of a common letter in L by the [segmentation recurrence](../predict/README.md), then split around the primary step to exclude it. Each group has two orders. In L the source set S may be an arbitrary subsequence of an interval. The intervals for different groups do not overlap. In F the image J is a single interval, since every occurrence of the letter within its span was taken. Local offsets are the ranks in these sets, starting at zero.

Lay the J lists over the S lists. There is one contact i→j for each nonempty intersection Jᵢ∩Sⱼ. It maps a subset of i into a consecutive interval of j. Both projections of the contacts in each list are ordered without interleaving, **even after arbitrary interruption of a group**. Indeed both can be read in the common physical order. Two distinct contacts in that order increase at least one of the two group indices, and neither decreases. The graph separating the two ports of each group is therefore a forest. Just before processing each last incidence in the merge at least one port will never be used again. No frequency order statistic outside of a group is needed. A streaming merge over the selected run pieces and the histogram-ordered J intervals obtains all the contacts, their widths and their holes.

What if the successive groups occupied during a path on the selected sites could be predicted by a function? Use the largest contact leaving every i. If we cut on every exceptional transition the spelling from one cut to the next is then determined by one starting group and a length. The mass missed among nonempty contacts is optimal for that requirement on these groups even allowing cycles. A different restriction is to require the retained contacts to form an undirected forest. The spelling is now determined by the two endpoint groups, by uniqueness of the undirected path. Maximize the mass by descending Kruskal. Either restriction leaves a lot of additional visits if every missing transition is paid as a visit.

[Per block](measure.csv) · [Forest results](forest.csv). Totals for a copy of the 233 large blocks with 209,697,662 sites. Negative prices take each run strictly wider than the absolute value as a separate group, positive ones use the segmentation. Each count of extra cuts is in addition to the unselected sites. Paths that simply reach an unselected site need no extra cut. The steps column in the first file includes also the number of paths entering the groups from unselected sites. The residual column of the second excludes that double counting. No cost in instructions is implied here.

| Price | Groups | Contacts | Unselected | Paths in | Function extra | Forest extra |
|---:|---:|---:|---:|---:|---:|---:|
| −16 | 755,021 | 914,266 | 26,567,581 | 4,894,668 | 23,425,207 | 19,739,496 |
| 4 | 1,506,098 | 1,855,603 | 14,385,936 | 4,307,687 | 27,161,842 | 23,140,700 |
| 8 | 976,027 | 1,213,890 | 17,582,332 | 5,258,290 | 27,154,463 | 22,995,575 |
| 16 | 567,286 | 716,820 | 22,266,077 | 6,626,874 | 27,128,622 | 22,842,116 |
| 32 | 331,923 | 424,041 | 27,575,958 | 8,098,366 | 26,834,355 | 22,537,139 |

At price 16 the original 15,141,602 runs include 2,605,680 selected pieces after any primary split. The 716,820 contacts have only 1,403,616 pieces. Of the 551,617 edges of a maximum forest, 102,928 have holes. Their masks would take 485,346 64-bit words at one bitmap per interrupted edge from its first to its last selected slot. If we insist on a single whole run piece per edge, the extra cut mass rises to 28,032,862. Restricting each contact to a contiguous subsequence of whole pieces spanning at most 64 positions, or one piece of any width, gives 27,573,183. The latter procedure allows any individual piece wider than 64 on its own, with no other piece.

The [small checks](check.log) compare dense LF and every incidence of the graph on 159,330 marked examples. [All 431 blocks](cases.log) pass at three prices. The mask counts here use the geometry only. Acquiring the groups includes a run pass, a table and traceback, a histogram and a second pass. No claim about arbitrary columns without an external cut or the cost of ending a traversal on one. Reproduce after [fixture preparation](../diagonal/replay.sh) with `bash research/synthesis/groups/replay.sh "$w"`.

A way to escape charging every extra cut separately is to **ask first which of them have another cut ahead of them within the selected region**. Carry that one bit in both directions on a forest. Keep just the paths with a cut at both ends. The two orders restricted to this smaller system have ordinary, contiguous contacts after compaction. Then the [old projection](../chords/README.md) can use only counts. The discarded outer paths still have to be paired and spelled.
