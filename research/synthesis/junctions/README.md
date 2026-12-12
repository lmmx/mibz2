# An order-independent reduction of the two lists

12 December 2026 · [Question](STATE.md) · [Reduction](peel.hpp) · [Closing the remainder](finish.hpp)

Give a strip its spelling. Its two occurrences are an interval in F from which one departs and an equal interval in L on which one arrives. Keep **the strips** and allow the two opposite lists to change. At any coincident boundary we may separate the two sides into independent pairs of lists, called junctions below. They still communicate by their strips. No physical order is required *between* junctions. All slots in a junction are matched in the order of the two lists.

**When either list at a junction has just one member, substitute the opposite list at that member's other occurrence.** If the outgoing member is d, append its word to each incoming word in the substituted list. If the incoming member is d, prepend it to all outgoing words there. Remove the junction. Each operation erases one arc without cutting any other arc. Its shape and spelling are thus given by the same event. The number of words to update can be large.

This is a pair of simultaneous containment constructions in a changing system. Compare [one-directional containment](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/README.md), [the two-ended whole match](../frozen/FROZEN.md) and [free corner moves](../../../docs/journal/2026-12-08-exchange/1801-chatgpt.md). A substitution can include many **paid** elementary corner moves. With a fixed common right endpoint, work inwards across the members of the smaller pieces. All but the last are strict losers to the same winner, then the last is a tie. The criterion is that there is also a common endpoint at the *far end of the winner*. The opposite occurrence of that winner need not even touch a common cut. The known [same-winner splice](../../../docs/journal/2026-12-08-exchange/0212-chatgpt.md) can implement the carry. The question here is how much of a marked inverse is *determined* by unrestricted use of these whole substitutions, in either direction.

## Invariant and confluence

Protect the single step entering p as an unsuppressible arc, initially isolating that slot in its original strip. Its spelling starts with the final character of the text, and the mark is just after it. Prepending changes that offset, appending does not. The offset may be at the end. Suppressing a junction just goes from each incoming slot through its corresponding outgoing slot. The carried side has exactly the right order and lengths to replace the opposite occurrence, and width times spelling length still sums to n. In a single lap a suppressed arc cannot have its other end inside this junction. Both occurrences would occupy the entire junction, a closed component. A loop on the protected arc alone is the desired final result.

**Claim.** On one lap the irreducible paired lists are unique up to renaming, reordering whole junctions and transferring a common word across a junction. The protected position is retained in the expanded cyclic word. In particular the number and widths of remaining arcs and total remaining slots are independent of the order of moves.

Always split a junction into its maximal separate pairs at every equal interior partial sum. The reduction on the resulting *unlabelled* geometry terminates since the arc count decreases. Check two simultaneously available moves.

* Same junction. If both sides are single there, either permissible choice yields the same combined arc between the two other ends. If only one side is single the operation is forced.
* Same arc at opposite junctions. Deleting either end leaves the two outside lists paired, with exactly the same equal partial sums to split. Only the placement of the entire arc word differs. Every path through this new junction reads it once in the same place. It can be kept on the junction itself, copied to its subdivisions or given to all incoming or all outgoing arcs. Equivalently one can track the original slot path containing the mark.
* Distinct junctions and arcs. If a replacement is inside the other suppressed junction it is in the list *opposite* the other solitary arc. That arc stays solitary. Replacing first there or later inside its substituted list gives the same ordered list by associativity. Mutual containment here would imply equal widths and a closed component with neither chosen arc protected. Otherwise the two replacements are independent. Even if their targets are the two sides of a single junction, the first set of common cuts cannot sever the other slot to be replaced. Both orders leave the same two refined lists and the same common cuts.

This local diamond proves the claim by induction on arc count. For spelled geometry one may keep a word at each junction. Suppression transfers an entering or leaving arc and the junction word, in path order. Across a changed junction every traversal reads the same intervening spelling. Equivalently, the expanded cyclic sequence from the mark is invariant even if the division into words changes. The tests compare geometry and that sequence, not arbitrary temporary grammar names.

An implementation need only test the two ends of an arc for **membership** in the opposite boundary set. Retired junctions leave holes. A formerly live boundary remains a valid witness wherever queried on a live interval. An erased occurrence has been replaced by a list with the same two ends. The removed junction itself is never re-entered by a live interval. New boundary matches arise only inside the replaced occurrence. Test the carried members and wake the neighbours on the other side at new matches. The reference uses two dense directories of pairs of indices. This costs 14.4 MB for n=900,000 before the actual arcs, grammar or work queue.

## Why inspecting each member need not be necessary

Here is an alternation bound specific to this reduction, inspired by [the projected search bound](https://github.com/lmmx/mibz2/blob/de3b61ac1/research/foundations/connection-cores/README.md). Colour each boundary of one list red and the other blue. Read the merged boundary sequence of each junction in order with red first on equalities. Count changes of colour. The total is nonnegative and O(R) for R arcs.

A deletion introduces a list of red cuts into a single red occurrence whose interior currently contains blue cuts only, or vice versa. The transferred list itself came from a junction with just that colour in its interior. Before the replacement both regions contain O(1) changes including at their ends. After it the interior contributes its entire new alternation. Splitting at a coincidence retains the two corresponding colours as the last and first boundaries of the two new junctions. This cannot lower the count when both copies of the pair are kept. Nothing else changes. Hence **the sum of alternations over all such intersections is O(R)**, even if the same long list is transferred repeatedly. When an external split operation is also used, each split adds two boundary occurrences and at most a constant correction. Replace R by R plus the number of splits.

For example, represent the two lists with balanced concatenation trees storing widths, sizes, parent handles and lazy prefix or suffix words. Find all equal interior cuts by repeatedly advancing the lagging boundary list to the first boundary at least as large as the other, advancing both after a tie. Each jump can be charged to a switch, including one per tie. Thus there are O(R) lower bounds, splits, splices and newly exposed junctions before outside splitting. O(R log(2+R)) tree operations and ordinary binary spelling products suffice with lazy updates on subtree exposure. Junctions with one member are reported by tree size. A linear number of *searches* does not imply a linear number of instructions or carried words. The proof implementation below expands the list instead. Recovering the same consequences with cheaper primitive operations is the unanswered question.

## Observation on the actual column

[Checker](peel.cpp) on 51,110 synthetic column/mark pairs. The 16,497 full laps include 1,819 completing without any subdivision beyond isolation of p. Compare a FIFO, LIFO and random order on the residual cycle, slot by slot, including arc widths, local offsets and endpoint coincidence flags. Check expanded words by a dense inverse. Repeat for all 431 blocks. [Counts](peel.csv) for the 233 large blocks, x1.

* 15,141,618 initial arcs including mark splits. **14,919,315 removed without subdivision**, leaving 222,303 arcs, 7,354 junctions and 1,925,947 slots out of 209,697,662. Every order agrees. On 40 blocks just the protected arc remains. Median residual 46 arcs, 145 slots. Maximum 8,236 arcs, 103,164 slots.
* FIFO makes 29,574,842 actual products, up to 4,045 on one suppression. Of the removals 10,679,144 have width one. 21,661,311 work items go stale. LIFO needs 29,699,314 products, random 29,257,894. No throughput saving follows from the small core.

## One extra decision breaks a stalemate

If no substitution is available but there is more than one arc, take the start of any junction. Split the longer first member at the shorter width. The shorter is now solitary on the resulting first junction. Suppress there or elsewhere, to exhaustion. If the two widths were equal one would already have been available, except at the protected terminal loop. A split adds a single arc without changing live mass. The subsequent suppressions strictly reduce mass. Thus this is a complete algorithm on a single lap. A short marked cycle is refused by this checker. It does not implement the production repetition or refusal path.

[Construction](finish.cpp). The final marked grammar alone determines encoded placement. Rotate by its accumulated phase and apply the finite RLE1 parse. Check every byte and CRC on 431 blocks through all four policies. 204,440 synthetic comparisons to a dense control include 52,648 finished, 7,752 invalid parses and 144,040 shorter orbits. [Large-block results](finish.csv).

| First-member pair chosen | Splits | Splits with no net arc reduction | Additional products | Live candidate inspections |
|---|---:|---:|---:|---:|
| First encountered in F enumeration | 79,961 | 49,690 | 895,826 | 154,890,746 |
| First encountered in L enumeration | 72,406 | 45,267 | 947,223 | 128,474,681 |
| Greatest smaller width | 46,167 | 17,546 | 884,154 | 188,791,017 |
| Least absolute width difference | 47,392 | 19,052 | 914,445 | 190,566,113 |

One split in the second policy releases 8,163 net removals. Even choosing few splits can be costly. These are deliberately naive full rescans of remaining candidates when a priority queue or held junctions could be used. Only counts of inspections of still-live entries are shown. The main cost of the first stage exists regardless. The construction motivates [looking for a different representation of the carries](STATE.md).

From the repository root run `bash research/synthesis/junctions/replay.sh "$w"` after [preparing the data](../diagonal/replay.sh).
