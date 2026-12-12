# One column is two stages of information

12 December · [Question](STATE.md) · [Earlier ordered suffixes](../suffix/README.md) · [Next question](../predict/STATE.md)

The sorted words for the next problem, their masses, the mark and its offset can be found before assigning the words to individual arrivals. For the following level, all four can be found **without ever building the intervening incoming column**. The construction uses one representation of the orders and their restrictions. This is useful for separating demands. On the pinned corpus the present representation is expensive.

## A forest already in the last column

Write P for the forward map, LF for its inverse. Cut after a set A of last sites and keep the set T=P(A) of starts. Partition A into intervals on which F is constant. These intervals are the roots of a forest. Given an interval I in the forest, the occurrences of a letter b in L[I] have consecutive LF images in the same order. Split that image interval at A boundaries. Images outside A are new children, carrying b prepended to the present suffix. Images in A indicate a **stop** at their preimage within I.

This is an ordinary first-return operation, but the following product of observations is useful.

* Every site in every cycle meeting A is in exactly one interval. Walk back from the last site of each phrase, including its start. Only that last site and number of backward steps can reach a given site. In particular no visited masses can overlap. Their sum is a coverage test. A visited cycle and full coverage are different conditions.
* All positions in one interval spell the same suffix through the terminal. The retained positions in that interval are exactly its stops. Even when interleaved with continuations, they form a consecutive block in T order. Give this whole block a name distinct from every other block. Name order is physically inherited. The mass and spelling of every name are now known. Equal names have their exits in increasing order by repeated stable ranking.
* The **top list** is L at stops, with each letter refined to the root interval containing its LF image. Equal such entries in order visit successive places in that root. An internal list is simply L inside I with each continuing letter refined to its child, and every stop replaced by the same leaf choice. Each child is visited in the order of its own places, by stability. A path of these choices from the top therefore ends at the name arriving at that position in T. Its ordinal within the leaf is simultaneously the source's rank in the block of that name. The lists encode the induced LF and do not require choosing the rank of any particular arrival to define them.
* A single marked site needs only successive ranks among its chosen children. On reaching a stop it yields the retained rank of its word. The difference between that word's length and the originally marked suffix length gives the offset to add to any prior offset.
* Names may distinguish equal payloads across intervals. A complete name refers to one leaf, so two consecutive different leaf names split at some first differing choice. That local transition can witness at most one such adjacent pair. Hence the flattened run count is at most one plus the sum over lists of (list runs minus one). This does **not** assert that raw BWT run counts never increase. For example L=2002111 on one cycle has four runs, but the increasing cut gives five different adjacent words 20, 0, 1, 21, 1.

The unrefined sequences need no new spelling dictionary to define them. Obtaining boundaries, attaching labels and supplying ordered access still have costs. Compare [inversion from supplied words](../../../docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md), [branch navigation on a supplied derived column](../../permutation-product-probes/derived-column-routing/INVESTIGATION.md) and the [delimiter rule sharing LF continuations](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/README.md). Here even the first received words can be left implicit.

## A single causal acquisition

Use P(x)≥x as the cut. By the [suffix order lemma](../suffix/README.md) each F=a bucket has a possibly empty terminal suffix, itself one root. All other positions in that bucket must have been announced by earlier intervals, in order, with newly announced positions possibly extending this same bucket. Consume announced masses first. When there is no announcement, all remaining positions are terminal.

At an interval I in F=a a b>a in L[I] always continues and a b<a always stops. Equality continues exactly on nonterminal intervals. Indeed if LF(i) and i belong to F=a then strict increase of P there gives LF(i)>i exactly when P(i)<i. Thus even this diagonal case needs no individual decision. Given only the histogram on I, announce one child interval bS of the right width in each continuing bucket b. Add the total of the others to the next sorted inventory. Every proposed split has a reason at this level. The available inputs are the paid run column, its counts, the mark, and payloads. No LF address or P array is read by the constructor.

[Implementation](forest.hpp). Child numbers use a touched-letter array, reset once per different child. Consecutive L intervals are read by run widths. The total number of run intersections is at most r plus the number of intervals minus one, apart from splitting queries around the one mark. Turning off trace removes both order lists. With trace the implementation explicitly stores the lists and trims unary paths.

For the following level [request only a histogram](marginal.hpp) of each required interval, in order. Aggregate all its letters passing into each child before requesting the corresponding number of consecutive places there. Within that query the arrival order can be lost. The one marked position and the two parts on its sides are queried separately. This works because every query consumes a prefix of each still unread child. The orientation can reverse by reversing the lists and letter order. The second sorted inventory results. At this point a further level would need the second ordering or access to a suitable refinement. This test does not supply that order for free.

## What happens along long paths?

After suppressing unary nodes the first [binary staircase with one cycle](../suffix/README.md#a-primitive-obstruction-to-the-carry-implementation) still has depth 684 at m=1024. A direct reader [spends](forced.csv) 353,246 visits. [Batching](hard.csv) for the opposite order spends 352,307, of which 347,538 are interruptions inside a run. An implicit representation of linear size can reproduce almost all the old work.

There is a way to use the [insertion action](../turns/README.md) again, this time on arbitrary suffix branches. Pick for each internal node the internal child with the most descendant leaves, if any. An internal node with at least two choices has at least two leaves below it, so omitting leaves from the candidates makes no difference when an internal child exists. Break ties arbitrarily. In the node sequence count only occurrences of the chosen child as old places. Every other run becomes an insertion at the corresponding old rank. Follow the chosen children into a path. The last node has no old places, so composing those insertions gives an ordinary list again. Its choices are all leaves or roots of other paths. All the same disjoint branches survive, with exactly the same incoming order.

Each move between contracted paths halves the number of available leaves or better. At K leaf names there are at most 1+floor(log₂ K) internal nodes on any contracted route. If there are B runs across all lists after trimming, the [balanced composition](jump.hpp) uses O(B(1+log H)) list entries for maximum original depth H, by the insertion bound. O(B) space suffices. Reading the flattened sequence now costs O(R(1+log K)) visits for R final runs. Inserting Q arbitrary query cuts into that sequence gives at most R+Q pieces, so direct marginal projection can use the same bound with R+Q. No bound by B alone is claimed for *acquiring* the original nodes. A chain of distinct suffix spellings can have linear depth even on a two-run input, and untrimmed nodes are paid here.

[That exact binary case](jumpforced.csv) contracts to one internal list, 18,948 merge entries and 2,048 visits. Its depth is exceptional on the pinned data.

## What the receipts say

[First inventory and full navigation](forest.cpp) compare against dense permutation and word oracles, with 51,110 synthetic marked cases. [Second inventory](marginal.cpp) verifies both orientations on the tiny exhaustive cases and one on random inputs, 98,220 cases in total. The complete first column is built **after** projection for that comparison, and the second vocabulary compared by spelling with the separate sorted-suffix builder. [Path composition](jump.cpp) adds 50,110 synthetic trials and checks both navigation and projection on the contracted representation. All three also verify all 431 blocks. Counts sum the 233 large ones once.

| Measured event | Total |
|---|---:|
| Input runs | 15,141,602 |
| [Initial interval intersections](forest.csv), including splits for mark | 15,299,469 |
| Nonempty suffix intervals | 1,216,768 |
| First vocabulary | 1,042,795 |
| Rows retained | 103,515,496 |
| Internal lists after trimming | 304,497 |
| Runs across those lists | 16,843,342 |
| Visits to flatten into 9,133,353 runs | 22,795,469 |
| [Second inventory](marginal.csv) histogram queries | 4,752,097 |
| Visits for these queries | 23,157,616 |
| Different leaves touched per query, summed | 7,537,376 |
| Second vocabulary | 2,598,818 |
| [Heavy-path](jump.csv) merge entries | 26,211,944 |
| Visits for the same queries after composition | 21,644,033 |

Median trimmed depth six, maximum seven. The long-path cure is inappropriate for this distribution. Even the uncontracted version represents more runs than the input and pays a substantial price to use them. Retain the principle that counts can be known before wiring. Change the choice of cuts. A small related [question for Seat B](https://github.com/lmmx/mibz2/blob/a7d434d3b/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0430-independent-second-count.md) separates obtaining an aggregate of the second order from writing out the first.

From the root, run `bash research/synthesis/forest/replay.sh "$w"` with w prepared by [the diagonal script](../diagonal/replay.sh). These tests stop at induced maps and inventories, not elapsed decompression.
