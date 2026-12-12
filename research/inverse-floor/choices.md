# When can every assignment of digits be realized?

Follow-up to [the actual obstruction](coupled.md). This is about a particular observation of a routing choice. The result includes an exact constructive capacity criterion. It requires neither probabilities on compressed inputs nor an assumption about a machine. At the end we return to the precise pin and the price that remains.

## Guessing an order is unnecessary on the square

Consider names for sorting within a group of identical spellings.

1. Ordinary immediate target, as before.
2. Distance to exit from this group, then physical exit target. The receiver looks through any internal pointers. It can compute the range of slots from the existing header, without first knowing the spelling.
3. Distance to exit from the same 64-byte line, sequence of intervening group ordinals, then physical exit target.

Orders use the final numerical addresses. The second and third tests assume there is no closed route wholly inside their unit of observation. The pair of distance and target identifies a vertex uniquely by injectivity. The path through the group, or its entire line, never needs a second physical line. For one group with fixed external names, the second convention recovers **every** one of the s! choices just by permuting the vertices in their slots. This also holds on an arbitrarily long one-exit path. There the [old reader](coupled.md) loses an unbounded number of bits. Changing the *observation* suffices to eliminate the loss.

[Tests](pathsense.txt). On the two-step program each exit convention restores all 5,040 messages of the problematic group. Of 74,323 live groups, 54 see an internal step, 88 such steps, maximum two extra dereferences. The full line extends this to 146 groups and depth four. For the full-line convention a comparison looking through a shared shape is a subcomparison of the immediate external comparisons in the last group before exit. Thus the earlier signature test needs only the latter disjoint subsets, even if additional dependencies must be respected. Both conventions reduce the group cycles to four two-group components on four blocks. Both solve the original order with short digits. [Direct constructors](walkpair.txt), [independent safe Rust](walkread1.log), [whole-line check](walkread2.log). Actual byte streams, both starting registers, returns, checks and fold as in the earlier study. These are proof implementations on the VM. They still perform a costly assembly from L and the mask.

In fact ignore whole-group cycles. For each movable vertex x take its target and all the competing targets needed to know its rank. Ignore those already comparable using different fixed labels or disjoint group ranges. When comparisons remain, wait for the individual positions of **every member of that tied subset**, including the vertex's own target. Its rank is now known, so the prescribed digit of its source group determines its exact slot. Repeat. Acyclicity of these individual dependencies suffices for *any* digits. Position inference can go further for a particular digit, for instance by [separating intervals](domains.txt) even before individual positions are known.

With group exits all 539,591 movable vertices on the square are settled in **five rounds** for arbitrary digits. The unresolved counts are 24,344, 2,259, 188, 10, zero. In particular every digit vector has a unique assignment. Six rounds suffice for P. [All powers using lag coincidences](variable.txt). The rule succeeds on every large block at each power one through fourteen. Of 71,775,258 nonzero powers by block only 278 retain cycles, and one more has a closed intra-group route. Ordinary comparisons have 14,682 unresolved cases by this test. These are sufficient tests. A cyclic dependency is still an inconclusive negative.

## The comparison model

Let f be any permutation on a finite collection of vertices. Partition the vertices into **groups** with fixed disjoint intervals of slots. A vertex with fixed position occupies its own singleton. An assignment σ is an arbitrary bijection to the slots of each respective group. At the slot for x lies the target σ(f(x)). For every group the reader observes the permutation of ranks of its targets in slot order. More generally sort by an immutable tag at x and then the target. The tag must follow x under all assignments and be available to the reader. A constant tag gives ordinary comparisons.

There are N = ∏ |G|! assignments and exactly N possible digit vectors on paper. All digits are attainable iff the map from assignments to observed digits is one-to-one. This question is stronger than asking whether one particular required vector has a realization. It concerns the full permutation digits, before dropping high bits or restricting admissible text. The theorem requires injective f. Names ending at a shared exit may violate that condition. Adding an invariant path tag while comparing the **immediate** target retains it.

## Criterion

Within each group start by partitioning into **fibres** B of equal tag and equal target group. Each fibre has a known interval of target ranks. Thus any prescribed digits reveal S(B), the subset of source slots occupied by that fibre. S(B) need not be an interval.

Start with the fibres as cells. Whenever f(B) is a union of current cells, refine the original fibre B by the preimages of those cells. Repeat to stability.

**Theorem.** All digit vectors are attainable if and only if every final cell is a singleton.

**Construction.** At each step we already know S(C) for every current cell C. With f(B) a union of whole cells we know the complete set of target slots of B. Sort them. The prescribed ranks of B now tell which source slots correspond to each of the target cells. This computes S for each new piece. It is a refinement, since earlier unions stay unions. It makes no choices. The sets remain disjoint and of the required sizes, since ranks biject positions within each fibre. At singletons all slots are determined and all comparisons are satisfied, since the final target ordering implements the last splits. This works for arbitrary digits.

**Why individual cycles can mislead.** If f(B) receives a whole cell, its order among other elements can be evaluated as a set even before the identities within are assigned. Treating each comparison as a separate operand misses that invariant.

## Obstruction and a way to exhibit it

Suppose some final cells are nonsingletons. We construct two different assignments with exactly the same observations. Make a graph on those cells.

* If f maps cell A bijectively to cell C, draw A → C.
* Otherwise A is an entire original fibre and f(A) meets some cell C in a **nonempty proper subset of C**. Draw all these partial edges.

Indeed a fibre once split has image a union forever and is split finally into bijective preimages. An unsplit fibre with image a union must be mapped onto one cell. Every nonsingleton therefore has an edge. Choose a shortest directed cycle. Other than the chosen edges, it has no edges between its vertices, including loops on a longer cycle.

If the cycle uses only bijections, their product around it is a permutation q on the first cell. Choose a nonidentity permutation commuting with q, for instance q itself unless q is the identity, when a transposition works. Transport this relabeling around the cycle. It extends by identity to a nontrivial permutation preserving the groups and commuting with f. Exchanging assignments accordingly leaves all observed target addresses in place. The tags agree because we only permute inside each cell.

Otherwise contract each partial step followed by all succeeding bijective steps up to the next partial step. Call the remaining cells stops. We have a nonempty partial injection to the next stop at every step, each image omitting at least one vertex of that next stop. Consider the trajectories of these injections. They form paths and possibly closed orbits.

We need a pair at each stop consisting of one vertex with a predecessor and one vertex without. The predecessor of the first must be in the preceding pair. Here is a selection proof.

* If a closed orbit makes more than one full turn before returning, undo the contractions and rotate that orbit by one full turn. This is a nonidentity relabeling commuting with f as above, so the collision is already exhibited.
* If there is a one-turn orbit, take it for the first vertex at each stop, and any vertex without predecessor as the second.
* Otherwise give each vertex priority by greatest remaining length of its path, breaking ties by a fixed order on path endpoints. Call the winner at each stop primary. The best vertex with a predecessor is the image of the previous primary, since that primary can advance and all advancing lengths decrease by one with endpoints preserved. Take that image. If the local primary lacks a predecessor take it too, otherwise take any vertex without predecessor. Thus each pair contains the primary, proving the assertion.

Lift each pair backwards through the contracted bijections. In every cell on the cycle swap the positions of the two selected vertices. We now specify the order of the original slots so that these swaps are invisible to the rank reader.

For each partial edge, exactly one of the two moved target vertices is reached from the source cell. Call it v and the other w. Write z for the image of the other selected source vertex. Thus the source fibre sees v and z but misses w. All three are in the same target group. The vertex z is stationary. In its own target cell it is distinct from both movers. If it were in a different cell on the cycle, the image of this fibre would meet it. It cannot cover it, since that cell already has incoming images from the preceding cell on the cycle and f is injective. A partial intersection would be a chord, also impossible. This reasoning allows z to be outside all chosen cells.

Put **v, z, w consecutively** in that order in the target group. The triples are disjoint. Movers of different edges are in different cells, the z vertices are stationary and come from disjoint sources. Fill remaining slots arbitrarily. Exchanging v and w now exchanges the ranks seen for v and z in the source fibre. The predecessor of w sees neither v nor z within its own fibre, so its comparison ranks do not change. A bijective edge sees both moved targets, and therefore its two corresponding ranks are also exchanged. Every other comparison needed for a rank is unchanged in total. The two rank exchanges at each source are precisely canceled by exchanging its two selected vertices. All moves are inside fibres, so no change of tags or rank intervals is involved.

We have two distinct assignments giving identical readings. By equal finite cardinality, some digit vector is impossible. This proves necessity.

## Evidence and a reversal

[Independent enumeration](orbitals.py) through nine vertices. For every partition of the size, put the groups in consecutive ranges and enumerate every permutation f. Two permutations are conjugate by within-group relabeling exactly when their multisets of cyclic words of group labels agree. Compute each orbit by this invariant. Count its distinct observations directly and compare with the factorial product. This checks all group sizes up to relabeling. Permuting the order of group ranges only permutes fixed blocks of ranks, so cardinalities are invariant under these changes.

At size nine alone, 10,886,400 permutations over 30 size partitions, 920,624 orbits, 792,952 full and 127,672 deficient. The [test](orbitals.txt) agrees in both directions throughout. [Constructive collision verification](collision.py) builds an actual indistinguishable pair on every failed orbit through eight, plus 30,000 randomized cases through 70 vertices. [Receipts](collision.txt). This complements the proof. It does not test every digit on a large instance.

There is a small surprise about more informative keys. Take the groups and permutation, indexed from zero,

    group = 0 1 1 1 2 2 2 2
    f     = 4 0 5 6 3 1 7 2

This is one cycle. Ordinary comparison permits all 3! × 4! = 144 vectors. In the third group only vertex 7 is reached directly from its own group. Sort first by whether this is true of the source, then by target slot. The bit is already visible from those pointers. Only **136** vectors can be read, with multiplicities one for 128 of them and two for eight. Two orders of vertices by slot, (0,2,1,3,5,6,4,7) and (0,3,1,2,4,6,5,7), both read (0,1,0,2,0,2,1,3). [Executable example](reverse_tag.txt).

The original fibre {4,5,7} saw all of {1,2,3}. In particular it saw both 2 and 3, whose individual positions were unknown. Separating vertex 7 forces {4,5} to compare only 3 against 1. Meanwhile {2,3} sees 5 and 6. This creates a partial intersection in both directions. Through size seven a universally realizable ordinary layout always passed even the individual dependency test. Refining a key by a tag can only remove edges in that weaker graph. Thus eight is minimal for such a reversal, even allowing arbitrary fixed vertex tags before the comparison. There is no loss merely from *having* additional information. It is the decision to make it a primary ordering key that changes the channel.

## How often the obstruction occurs on the pin

Apply it at every nonzero power, one independent observation per (large block, power). Retain the same live groups as [before](coupled.md). A fixed vertex outside a live group is a singleton. Use physical slot number at the **immediate target**. As an optional immutable tag take distance to exit the current group, distance since entering it, or the pair. Here zero distance indicates the vertex immediately adjacent to the boundary. Give closed cycles a sentinel. All of this is observable within a group. There are 71,775,258 cases. A key refinement can only remove individual dependencies, so the 14,682 unresolved by the ordinary individual test are the only ones requiring further investigation.

| Key before target | Individual cycles | Exact failure of universal capacity | Failures with explicit indistinguishable assignments |
|---|---:|---:|---:|
| None | 14,682 | 14,674 | 14,674 |
| Distance to exit | 300 | 288 | 288 |
| Distance from entry | 258 | 243 | 243 |
| Both | 257 | 243 | 243 |

[All cases](refine.tsv), [counts and powers](refine.txt). The last two totals agree. This is evidence about the repaired mask at fixed slot ranges and arbitrary full digits. Some of these failures may be immaterial to the actual text. In particular at p = 2 the ordinary version is deficient on three blocks though actual spelling fails on just one under the original short digits. All first fourteen powers pass for the tagged versions. The minimal reversal above occurs on a different input. One real case passes the exit test and loses that universal capacity when entry is added. Adding an immutable tag is not a monotone operation on this encoding.

[Independent verifier](proofsets.py). Export the marked order and physical positions from the one-step program. For each of the unresolved cases rediscover the ties directly, without the equal-difference index. Keep every source involved in a tie and every destination of such a source. Fill unused incoming and outgoing ends with distinct singleton vertices. The omitted sources have no moving comparisons, while the inserted destinations cannot enter any tie. Thus these are the same nonsingleton cells as in the full problem. Check their total size against the C++ results. After constructing each collision, map both assignments back to actual slot addresses and recalculate every rank in every original group with any tie, including all its untied slots, under each assignment. [Receipts](proofsets.txt) and [sample witnesses](proofsets_sample.txt). Thus actual indistinguishability was directly verified for every reported obstruction. Two per convention used bijections, the others used triples. No assumption of random addresses or random digits.

## Reproduce

After the [square](coupled.md) on the same Linux x86-64 setup, retaining its scratch files. Complete the paired binaries before starting the readers.

```sh
./pathsense.sh && python3 pathsense.py
./walkpair.sh && python3 walkpair.py && ./walkread.sh
./domains.sh && python3 domains.py
./variable.sh && python3 variable.py
python3 orbitals.py 9
python3 collision.py && python3 reverse_tag.py
./refine.sh && python3 refine.py
./routeidx.sh && python3 proofsets.py
```

## Undo the order repairs

The previous CM16 mask added a few observations because resolving whole groups stalled. Go back to the capacity-only choices, omitting those order repairs. The [new test](bare.txt) now sees 17 pending groups of the old one-step kind, but all individual dependencies using the group-exit rule are acyclic. Depths are six and five at powers one and two. We can omit **all** of the order repairs, saving just 62 visits per copy. There remain 71,778,467 visits. This does not remove the much larger mask grant, 26,213,421 B plus scratch framing, or its acquisition.

A constructor need not build any graph. Initialize the positions arbitrarily within each live group. At each pass, assign every group from its current exit comparisons and the required digit, committing the new positions only after reading all groups. Prove by induction on dependency depth that after j passes every position with depth ≤ j is permanently correct. The least elements require no moving comparison. Every tied comparison of a depth-j element is resolved by positions of smaller depth. Within a group the new assignments are always distinct since the names are. This is why a **fixed number** of passes works on the two measured structures. An independently evaluated equality at the end checks that the resulting routing actually carries the requested digits.

[Direct program](waveset.hpp). Using just L, primary and this mask, initialize by slot order, its reverse, or a deterministic mixed permutation chosen per group. All three agree. The square changes 392,778 / 15,390 / 1,164 / 89 / 8 positions over five passes and zero on the check. [VM diagnostic](waveset.txt), one copy, roughly 27.5 ms including the position check pass. Before that, selection used 1.758 s, line formatting and preparing the exit operands 1.087 s. Afterwards, binding the actual targets took another 857 ms. These cost centers overlap logically in another design, but were really paid here. The other initializations are additional tests outside these figures. Bytes, CRC, registers and consumption verified independently in [C++](waveset.log) and [Rust](wavesense2.log). Reproduce after the previous steps with the same scratch files.

```sh
./bare.sh && python3 bare.py
./waveset.sh && python3 waveset.py && ./wavesense.sh
```
