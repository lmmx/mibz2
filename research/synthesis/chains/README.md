# A path of strips gives its slices in linear time

12 December 2026 · [Question](STATE.md) · [Implementation](paths.hpp) · [Independent checks](verify.hpp)

Start with ordered lists of strips, each from an F interval to an L interval of the same width carrying a word. Protect the rank p by initially isolating the step into it. A nonempty overlap of the arrival of i and departure of j is a possible instruction to remove the whole overlap. For now permit at most one selected overlap out of i and one into j, giving paths after breaking cycles. Do not remove p.

On a path write the old strip names in order exactly once. The two intervals at one name have the same local coordinates. Translate the next interval to agree on shared positions. Now **all lanes advance or stop according to the two ends of a single interval**. A maximal sequence for any lane spells a slice of the common word. Maintain a deque of lanes labelled by entrance location and first name. On moving from one interval to the next, close whatever retreats on the left and right, then add the new ranges that extend on the left and right. The residual is never inspected. At the end close the deque. Every closure gives an entrance interval in the old F order, an exit interval in L and a pair of slice bounds. The cumulative length at these bounds gives the height. Keep a placeholder in the F list at each entrance, splitting off its left or right part when necessary. Exits are produced in order from their respective ends. Compress the two orders by summing their widths, with the new p given by the retained L incidence. No per-row traversal, original suffix positions or sorting of these slices.

Each change of an end adds at most one entrance group or cuts at most one old group. A path of s vertices therefore produces at most 1 plus the number of changed ends, at most 2s−1. With R input strips, let δ for each selected overlap be its number of noncoincident ends minus one. Over all paths the bound is R+Σδ. Work is linear including the number of old names stored.

## Choosing paths

The overlap graph between L and F is ordered. Sweeping the two lists visits fewer than 2R nonempty pairs. Offer value overlap width minus λδ, excluding self overlap and the mark, and take only positive offers. An optional minimum overlap is used on the synthetic family. An increasing list of offers is a matching exactly when neither coordinate repeats. The best prefix through an offer either ignores it, or adds its value to the optimum ending strictly before **both** of its current incidence ranges began. This gives a linear dynamic program and trace. It optimizes the bound, with cycles allowed. Open each directed cycle by dropping its least valuable edge. Acyclic optimality is not claimed.

## What it removes and what survives

[The obstruction](../obstruction/README.md) costs n−1 elementary products regardless of solitary-side order. On its 899,859-byte bzip2 instance, accepting only overlaps of size at least two, this construction selects 729 overlaps and keeps 3,918 ranks in 3,418 bands. There are just 2,689 old letter references. The distinct column of length 1,052,674 with k=m=1,025 needs 3,074 references and retains 4,098 ranks by the same rule. Offering singletons too gives 3,916 and 4,096 retained ranks respectively. [Results](chain.csv). In both cases summing a copy of every band word would already be expensive. References to slices matter. The checker spells the grammar through single letters, so no physical speed follows.

[Tests](check.cpp). 149,130 synthetic marked cases over 587,795 stages, with 686,611 tiny independent optimum checks. Compare every surviving link and spelled substring to direct induction, then marked coverage and finite RLE1 against a dense control. Also check all 431 pinned outputs and CRCs after up to sixteen stages under each of four prices. [Full results](paths.csv) and [aggregation](summary.py). The column called distinct is the sum of one spelling per resulting strip including possible duplicates. The cumulative references include a name per input strip per executed stage. The word count is the cumulative number of nonsingleton slice descriptors.

| λ | Stages | Retained | Result strips | One copy per strip | Descriptors | References |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 1 | 63,786,038 | 4,907,098 | 18,424,760 | 2,469,636 | 15,141,618 |
| 0 | 3 | 21,649,529 | 2,538,393 | 23,888,347 | 4,264,493 | 22,950,629 |
| 0 | 6 | 8,071,822 | 2,155,754 | 52,310,409 | 5,729,728 | 30,176,648 |
| 0 | 16 | 670,577 | 301,624 | 194,690,021 | 8,031,942 | 41,291,844 |
| 32 | 6 | 10,886,330 | 2,129,214 | 34,691,422 | 5,001,684 | 29,828,713 |

One copy of the 233 large blocks. The price of reducing the dependent walk is high. Even the first level stores a 24-byte offer on most overlaps plus a DP table, orders, and placeholders, in addition to the grammar. This implementation expects a run column with mark and pays for its histogram, strips, orders, each stage and a lookup table at the final retained size. It checks bytes and CRC after assembly. It excludes acquisition from Huffman codes in the algorithm. Reproduce with `bash research/synthesis/chains/replay.sh "$w"` after [preparing the data](../diagonal/replay.sh).

The path constraint is too tight. It was imposed to get the spelling from endpoints. **A tree has the same property.** At a node with one unknown neighbour the other neighbours export ordered lists of completed half paths. Join from both ends until the remaining middle belongs to the missing neighbour. Send the whole remaining list, without visiting its members.
