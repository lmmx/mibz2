# At a disagreement, keep the two orders

[Question](PLAN.md) · [Construction](canopies.hpp) · [Tests](probe.cpp) · [Totals](summary.txt) · [Relation to earlier work](comparison.txt)

The [last experiment](../eliminate/README.md) drove the number of positions almost to zero. But it still matched 32.02M pairs of ordered intervals and left 209.71 MB of spelling. There is a different interpretation of a disagreement in a pair of lists. Adopt the local ordinal as a coordinate in its own right. A returning interval has two positions in these coordinates, one in each of two ordered trees. They specify exactly the action on **arbitrary material**. It is unnecessary to align one tree with the other to produce the action. Hold both orders. Among other things one can compile [the two-step reader](https://github.com/lmmx/mibz2/blob/b0fc85755/research/composition-probes/closure-addresses/README.md) directly from them.

## A pair of trees per junction

Use [ordered flow](../feedback/README.md). Each arc has positive width and the slots run straight through it in order. Incoming and outgoing lists at a vertex have equal total width and match by local offset. The forward walk is the reverse of LF. In the computation below concatenate all labels in LF order. On traversing an arc first emit the label at its source, then its own label. Empty labels are allowed.

At each vertex cut the two lists together only where **both** end a member. Each resulting section gets the vertex label. The marked section of width one remains a root. Classify every other section by the sizes of its lists.

1. Two or more on both sides is a root.
2. A single outgoing arc is a merge, including a mere relay with one input.
3. A single incoming arc and multiple outgoing arcs is a fork.

For every arc directly from a merge to a fork, add one root **in place of that arc**, carrying its label. Its width is the arc width. The other roots retain their widths and labels. Construct the two new local lists at every root by the two independent ordered traversals below.

* Descend through forks on the outgoing side, starting with the fork if the root was an arc. Stop each branch with an arc to a merge or to an original root.
* Work backwards through merges on the incoming side, starting with the merge if the root was an arc. Stop each branch with an arc from a fork or from an original root.

These are exactly the same leaf arcs with their original identities, once per side. Forks have unique parents because they have one input. Merges have one output. The only cycles they can hide are pure relays, since widths strictly increase on passing a branching merge and strictly decrease at a fork. A cycle of relays has no other incident arc, excludes primary and can be isolated. The code confirms the entire shape of each such component before dropping it. Otherwise every slot passes a root. Travel forwards in LF order out of a root. There can only be a sequence of forks, one leaf arc and a sequence of merges to the next root. A further transition from a merge to a fork would already have met another root. This proves the two-list rule, including local order and the identity of every returned slot.

An accumulated prefix descends with each fork, a suffix with each merge. The new arc label is prefix, its old label, suffix. Ordered incident paths ending at two siblings can use the very same prefix without copying it. The construction stores references by concatenating at most twice per internal tree edge and twice per leaf. The root label stays at the root. This costs linear work on the two lists and the labels already available as names. Retiring all coverage of the marked orbit is impossible. The raw marked period and the marked spelling are preserved. No cost bound for the number of passes follows from a single linear pass.

For E arcs, G sections, T relays, M proper merges, F forks, B two-sided disagreements plus mark and P new roots made from arcs, the new counts are

    V' = B + P
    E' = E − (T + M + F) + P
    E' − V' = E − G

since the only duplicate charge for a selected arc is when both ends select it. Relay cycles obey the same count. The remaining **slot** mass is exactly the sum of root widths. This has no reference to copying or ticket work.

## Which observations matter?

In one version start with L and F as the two lists of the whole space, giving arcs the L letters. Split out primary in both lists, splitting the corresponding arc on its other side as well. In the other start with L runs as vertices, after isolating the mark. Give their letters to the vertices. The arcs of the [common refinement](../feedback/graph.hpp) have empty labels. The two representations express the same raw marked string. Turning the runs into vertices has already introduced extra seams before either reduction begins.

[First look at the port version](see.txt). Keeping every disagreeing section gives 92,210,230 slots. In **1,098,882 of 1,131,818** disagreements one side is a single interval. These account for 82,702,699 slots. The two trees reduce this last bill to 24,785,911 at the inserted roots. No processed slot has to transmit its value to establish that answer.

[All stages](all.csv). Across one pinned copy, including small blocks. For the rows after a block stops keep its last result. Spelling is once per *arc and vertex*, including duplicate labels across distinct records. Joins are cumulative binary expression nodes. The implementations start from run data and perform the histogram, sort and all geometry explicitly.

| Initial orders | Passes | Slots | Arcs | Spelling bytes | Joins |
|---|---:|---:|---:|---:|---:|
| Whole | 1 | 66,948,780 | 4,189,454 | 20,719,950 | 13,156,934 |
| Whole | 2 | 29,101,045 | 2,117,174 | 30,047,876 | 18,961,199 |
| Whole | Fixed point | 1,307,101 | 173,605 | 187,490,582 | 28,167,579 |
| Ports | 1 | 34,293,873 | 2,600,005 | 27,430,789 | 17,834,998 |
| Ports | 2 | 11,503,838 | 1,698,058 | 44,672,629 | 20,689,095 |
| Ports | 3 | 4,797,670 | 1,198,236 | 73,201,866 | 23,257,712 |
| Ports | Fixed point | 143,115 | 28,410 | 205,462,129 | 27,597,311 |

Independent dense checking of every intermediate raw marked period and spelling on 48,110 small cases in each starting representation, 69,134 with a short period, then on all 431 blocks. For each full lap also check that all remaining slots are used. ASan and UBSan on both synthetic sets and the first four blocks. No RLE1, CRC or real reader charged to this experiment. The control object has wide descriptors and an explicit expression store, with more than 20M binary nodes at pass two. Each node in this reference is three ints. These numbers alone argue against the physical route of fully contracting the network.

## Is this really a different reduction?

Compare [the solitary-side geometry](../junctions/README.md). Suppressing a whole merge or fork can be carried out by substituting singly at its unique continuation. A chain of such substitutions until the adjacent junction with branching on both sides leaves the same lists as one tree, before taking further simultaneous common cuts. The solitary-side reduction can take those cuts earlier. The earlier confluence argument applies to the end result on a single lap. The difference between having an order of returns and having to copy the current word to every displaced arc is substantial in the [worst case](../obstruction/README.md). How large is it here?

[Third control](canonical.cpp) keeps exactly the old initial mark convention. Insert a protected vertex into the unit arc instead of splitting a second arc. At a nonsingle fixed point there is then one extra vertex, arc and slot for the inserted mark. At one slot the two representations coincide. These three numerical equalities hold on all 431 blocks. The expression implementation builds **28,003,215** joins compared with the earlier **29,582,413** moves, a small saving. The starting seam choice in the two primary studies changes the size of the irreducible remainder far more than the new scheduling does. The next test is to stop after two or three passes and exploit the two **independent** orders physically.

Run `bash research/synthesis/untied/replay.sh "$scratch" "$data" 3` with absolute paths and the [fixtures](../diagonal/replay.sh).
