# The least local lookahead that forces a cyclic message

CQ · [Actual compressed alternatives](observations.md) · [Counts](gaporder.txt) · [Independent calculation](unamb.txt)

The grant is the entire multiset of length k raw cyclic windows, with multiplicity. Equivalently one knows k upcoming letters at **every** sorted rotation rank. Supply the numeric primary as well. Which primitive cyclic words are possible? Primitive means a full lap, with distinct rotations. A primitive cycle and the primary specify the raw finite message.

**Two-swap theorem.** For any fixed inventory, all primitive messages with that inventory are connected in the last column by moves of just **two adjacent swaps**. Each swap exchanges unequal letters in an interval of rows with a common prefix of length k−1. The intermediate column has two cycles. A move changes at most four entries. In particular, if the message is at all ambiguous within this model, it has an alternative at distance at most four in L. Four is sharp. The binary cyclic words 001101 and 001011 have the same pairs, with columns 110010 and 101100. These are the only primitive possibilities up to rotation for those counts.

The theorem yields an exact test using run-boundary positions, their order on the lap and short lists of common-prefix lengths. On the pin the shortest determining k has median **3,665** across the large blocks, range **254 to 10,527**. Just below this length in each block an alternative differs at 2, 3 or 4 column positions and a median **183,274** raw message positions. Both the minimum and its opposite witness are checked. This is a result about *raw order*. A separate study finds actual legal alternatives even granting more than 257-letter spelling on 175 blocks. The upper threshold here also suffices with those extra grants. The lower witnesses here need not survive them.

## Why the space of columns is so simple

Set d = k−1. Let F be the sorted column and LF the stable sort of L into F. Its inverse Ψ is the forward successor. A rank has an infinite future given by F then successive F letters along Ψ. In *any* column these periodic futures are in sorted order. Within a letter Ψ increases, so this holds by induction on prefix length. Two identical futures have the same preceding letter too, by periodicity. The equal rows form an interval. The map between successive equal-future intervals is order preserving and onto, since one can also recover the common preceding letter in reverse. Thus every cycle is primitive and multiple copies of a cycle occupy consecutive positions at each rotation in a common copy order. A single cycle is the usual BWT case.

Each d-prefix interval v contains one entry of L for each window av, grouped by v but in some unknown order. Those multisets are exactly the constraints. Shuffling within them leaves every rank's first k letters unchanged. Indeed the multiset of incoming letters of each shorter prefix is unchanged too, by union. Stable sorting these letters refines the next prefixes, proving the statement by induction. Conversely equal inventories determine both the intervals and the multisets. At d = 0 there is one interval.

Consequently *allowing multiple cycles*, any two columns with this inventory can be joined by ordinary adjacent swaps of unequal letters within their intervals. Each such swap just transposes the two corresponding targets of Ψ. It raises or lowers the number of cycles by one, splitting a cycle or joining two. We must keep the height of a path between height-one columns at most two.

## Removing a high point of the path

Consider a peak column of height h at least three. Its neighbors are obtained by descending swaps a and b. If these are identical, delete the detour. Call the pair of cycles joined by a descent its pair. First suppose the pairs are different.

* **Disjoint swaps.** They commute and both orders lower the height twice. Route through the common result.
* **Overlapping, three different letters.** The three ranks belong to three different cycles. Use the two ways of reversing all three letters. Each way has heights h−1, h−2, h−1 after leaving the peak. They meet at the same reversed triple.
* **Overlapping, letters u v u.** The two outer u occurrences map by LF to adjacent ranks in order. They still share a d-prefix, and still belong to the same two outer cycles. Follow the pair by LF as long as the letters agree. They must eventually disagree. Otherwise the original two outer rows have identical infinite pasts, hence identical futures by periodicity. The middle row then has that very future and the same preceding u, impossible. At the first disagreement we have another descending swap. Its ranks belong to the outer cycles **in the original left-to-right order**. It cannot touch the middle rank. It cannot straddle either outside edge of the triple, because that would put the two cycles in the opposite order. Thus it is disjoint from both original swaps and its pair differs from both. Use the first case twice through this descent.

Now suppose a and b have the same pair A,B. If there is a descent with a different pair, apply the preceding argument twice. This leaves one exceptional case.

### When every descent joins the same two cycles

The graph of distinct cyclic types joined by sharing a d-word is connected. Indeed the inventory has a single-lap realization. Its consecutive windows give a connected graph of d-words and every cycle covers a connected subset of that graph. Copies of one cyclic type share the same vertices. Within each d-interval, consecutive ranks suffice to connect the types present. An adjacent pair of distinct types with equal preceding letters can be followed by stable LF until the first disagreement, just as above. Hence descents also connect the types.

If all descents involve A and B, every remaining cycle must therefore be a copy of one of those types. Since h is at least three, at least one of the two types is repeated. This includes the possibility of a single cyclic type. A descent involving a repeated type must touch an extreme copy, since all copies at that rotation are consecutive with identical preceding letters. It always uses the same side of that copy. In the single-type case each descent goes from the last copy to the first. In the two-type case reversing sides would change which copy is involved, contrary to the common pair. It follows that a and b cannot overlap. Overlap would require their shared cycle to stand on opposite sides, or the repeated extreme to change at the two outer ranks.

Commute a and b to the opposite peak. Its height is again h. The first swap merged A and B, the second split their union. Both reverse descents now join the two parts of this union. Look just beyond one of the original extreme copies, on the side of its identical neighbor. That untouched neighbor belongs to a third cycle. It has the old letter, while the extreme rank now has the different letter brought across by the swap. The two still belong to the same d-interval. This is a descent with a different pair at the opposite peak. Bypass that peak by the already proved cases.

These replacements delete one maximum without adding another of its height. Induct on the maximum and the number of times it is reached. The remaining path alternates between heights one and two. This proves connectivity. The construction does not bound the length of that path by a small number.

**Scope check.** Connectivity of the underlying d-word graph matters. At d = 3 the column 010111010 has an isolated constant cycle and two descents joining the other two cycles. There is no comparable lower bypass. The first unrestricted local test caught this. No path between single-lap columns can have this inventory.

## Testing just one message

For the gap i between ranks i and i+1 let hᵢ be their raw cyclic longest common prefix length. A first swap can occur only at a run boundary in L. Join the two positions of its ranks on the original lap by a chord.

* Two swaps on disjoint pairs work exactly when the endpoints strictly alternate. The first swap splits the lap in two and the second must cross the split. Both gaps must be run boundaries. Weight the pair by the smaller h.
* Two swaps sharing a rank use three consecutive ranks with L letters a,b,c. Require a ≠ c. If the triple occurs in ascending cyclic rank order on the original lap, swap the right pair first and require b ≠ c. Otherwise swap the left pair first and require a ≠ b. The product of target transpositions must have the same orientation as the original first-return permutation on the three positions, giving another three-cycle after composition. The other orientation gives three fixed points. Again take the smaller h, including the gap which may initially have equal letters.

If the maximum qualifying weight is D, the shortest determining window has length **D+2**. With no pair it has length one. For every d ≤ D there is a move preserving all d+1 windows. Above D there is no first move, so connectivity gives uniqueness. Removing the overlapping rule can be expensive. On the large blocks the best weight is attained only by overlaps in 85 cases, only by disjoint pairs in 124 and by both in 24.

[Code](gaporder.hpp). With the lap positions and h values supplied, order each chord's endpoints and scan openings in time order. At a tie take the longer first. At a trial depth retain only chords of at least that weight. Pop intervals ending at or before the next opening. Before the first crossing, open ends are nested. An opening extending past the end of the innermost survivor certifies the first crossing. Binary search the weight. The overlap triples need only one scan, and one of their gaps must be a run boundary. The implementation obtains positions and prefix lengths from the full marked lap and a cyclic Kasai pass. This acquisition is expensive. No free constructor from a short compressed input is inferred.

## Independent test via final exits

There is another test when some length k window occurs once. Make this unique edge the **last** traversal. The vertices are d-grams and each exit type is identified by the next letter. All nonterminal vertices choose their last exit toward a directed tree rooted at the tail of the unique terminal edge. Given this tree, take the other exits in any order at each vertex. Starting after the terminal edge and ending with it gives a full circuit, by the usual Euler last-exit argument. An unused set of edges would be balanced and the unused last exits would lead to an already exhausted root. Multiplicities of identical exits do not distinguish messages. The unique edge fixes cyclic phase.

There is a second spelling if two nonfinal exits at one vertex have different types, or if another exit type can replace some nonroot vertex's last exit without creating a cycle. The latter is exactly an edge to a vertex **outside** the old subtree. Any different tree must make at least one such change, by taking a deepest changed vertex. Either certificate gives a second order by one swap in that vertex's exit list.

Equivalently, in addition to equality of nonfinal types, require that between the first and last visits to a vertex with more than one exit type, no visited vertex has its last visit later than that final visit. To see necessity under uniqueness, every departure down the tree into a descendant stays in that subtree until it returns through the parent. Every other departure points directly to the parent. At a branching vertex every nonfinal exit points down, possibly to itself. Thus before its last exit the walk stays within its subtree. Descendants have earlier last visits. For sufficiency, an earlier departure with a different type must lead to a descendant. Following last exits advances time strictly. The interval condition prevents jumping past the close, so that path reaches the original vertex. For the terminal root the interval condition is automatic. A stack of active closing times tests these intervals.

[Independent code](unamb.hpp) · [new BWT and marked-lap check](unamb.cpp). On 233 large blocks the first unique edge needs only one or two letters. The exact test above requires **much longer** inventories. Even when every edge occurs once, the overlapping vertices can admit another order. This corrected an initial search endpoint. The binary cycles 001011 and 001101 have identical length-three inventories with all six windows distinct. The first length with all edges distinct still permits another message on 11 large blocks. All vertices distinct suffices. At the actual shortest determining length there are 209,330,655 distinct vertices on 209,697,662 large-block raw steps. Only 481 vertices have different exit types. A direct reconstruction from the full inventory could use ordinary Euler traversal with arbitrary splicing and then sort the rotations for the requested primary. This would be an enormous supply.

## Checks and qualifications

* [Final-exit enumeration](unambtest.txt) agrees on 1,325,935 window and anchor choices, comparing the two methods, all necklaces with that inventory and constructed second orders. The comparison omits inventories with no unique edge. [Thresholds](unamb.tsv) checked on 431 blocks. At each preceding positive length an explicit second complete word is checked by sorting the rotations and using the actual primary. At the three trivial blocks of threshold one there is no preceding positive length.
* [Hamming connectivity](lchange.tsv) · [two-swap connectivity](adjacent.tsv) · [independent crossing decisions](gaptest.tsv). The latter two cover every primitive binary necklace through length 19, ternary through 11, quaternary through 9. All 61,491 ambiguous classes connected. Of 459,828 ambiguous member and length pairs, 46,814 require overlapping moves for their first step. [Local proof steps](mountain.tsv) checked on 475,396 pairs of descents on connected supports over 62,289 columns, including 117 uses of the opposite peak.
* [Direct witness per block](gaporder.tsv) · [reductions](gaporder.txt). Both mathematical methods agree on all 431 thresholds. Choose an overlap on a tie. Large blocks give 37 witnesses with two changed L positions, 72 with three and 124 with four. The independent final-exit construction changed up to six. Of the two-swap witnesses, **67** preserve every L run boundary and **12** also preserve every MTF-coded width with the real books and selectors. Re-encoding and reparsing checks those widths. These twelve are **not** verified legal compressed alternatives. The finite expansion and CRC obligations remain. See [the legal witnesses](observations.md) for a different experiment.

From this research directory, with the original pin for the second group. Run with assertions. The Python reductions use the committed tables only.

    ./unambtest.sh
    ./lchange.sh
    ./adjacent.sh
    ./mountain.sh
    ./gaptest.sh

    ./unamb.sh
    ./payload.sh gaporder

    python3 -B unamb.py
    python3 -B gaporder.py
