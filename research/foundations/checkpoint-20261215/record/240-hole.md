# One exceptional gap instead of two changing lists

11:49–11:57 UTC. The ordinary Rauzy step is a permutation update of one of two lists, together with a comparison, subtractions and an ordered concatenation. A major part of this action is **identically constant**, in different coordinates. This is close to the classical permutation of singularities with one boundary suppressed. I have not found this decoder representation in the project. Prior comparisons to make: Zorich streaks in the 10 December T118 study, the curried endpoint, T19 and the 20 November origami lift. Streaks can only benefit from runs of the same winner. The invariant here holds for **every** string of strict choices, even if winners alternate with probability one. No prior word or special prefix is required.

## The dual matching

Call the left-to-right lists A,B of a common set of labels, tails x,y. Label zero is a dummy before both starts. Pair each gap on A **just before** some label with the gap on B with the same predecessor. If x≠y two gaps are unpaired, the one after y on A (call it h) and the one after x on B. Pair these also, marking the pair as a hole. If x=y there is no hole, h=0. The A-address of a gap is the label following it. Let S be the resulting permutation A-address to B-address and T its inverse. Store **one** predecessor J[g] shared by the two views, to be ignored at h. Thus

* A predecessor of i is J[i] unless i=h, then y.
* B predecessor of i is J[T[i]] unless T[i]=h, then x.

No next links. Each of J,S,T has just one label per live object, independent of width and payload. A gap can come to stand for an arbitrarily deep shift of the two lists at once.

## One substitution law

At a step, a,b are the respective widths. Put u=x and v=T[y]. Write c=x for a<b and c=y otherwise. **Close the former hole with J[h]=c, then** let x' be J[u] for a≤b or x otherwise, and y' be J[v] for b≤a or y otherwise. Cell zero is a disposable scratch entry. Ordered concatenation in all cases except x=y is word(x) followed by word(y), assigned to c. Subtract min(a,b) from remaining length.

1. When a<b shorten y, make h'=u. When b<a shorten x, make h'=v. **S,T are exactly unchanged.** For a<b the A tail x moves immediately after y. The gap after y now leads to x, and corresponds to the gap after the new A tail in B. The old exceptional gap in A follows x, matching the unchanged predecessor in B. Every other predecessor is unchanged. More explicitly the old gap u leading to x had predecessor x' in both orders, so reusing this pair as the new hole gives precisely the exceptional predecessors y and x'. If u=h the cut and insertion occur in place. Reading after the write makes x'=x as required. The other orientation is the same argument with inverse coordinates. These are ordinary right-end Rauzy moves, including a one-step spiral. The two lists do not change in lockstep, but their gap pairing does not change at all.
2. At equality retain y, delete x. At x=y just delete this common tail. For x≠y, A drops its last x, B drops its last y and renames its other x to y. In the gap matching the A-address u and B-address y disappear. Pair their former partners with one another, and rename B-address x to y. Thus swap the images at u and v, drop u→y, rename remaining image x to y. If u=v no new hole (both tails have become the same predecessor). Otherwise the new hole is v. Closing the old hole first handles overlap with either consumed gap. The rule works when the old hole is absent too. In that case the two discarded endpoints of a single band are just omitted. If their predecessors differ they define the new hole. For the physical map the swap and renaming are these assignments, in this order:
~~~
a = S[x]
S[v] = a
T[a] = v
T[y] = x
b = T[x]
S[b] = y
T[y] = b
~~~
The middle T[y]=x is redundant if x≠y. The first version omitted it even on a self move. A=(1,2,3), B=(2,1,3) with unit widths then left a dead 3 in S[2] instead of 1. The executable corrected version tests all incidences after every step. No inverse updates are required for dead labels.

Equivalently a strict step writes a single predecessor, reads a single predecessor and moves one distinguished gap. The whole changing permutation is in the coincidences. Other data such as fresh spellings do not obey this invariant. Even if the successive exposed addresses were known in advance, the effect on J is a product of overwriting transformations with a last-write law. Two candidate J's synchronize on each written component immediately. This is a local property conditional on addresses. There is no claim that two timelines will make the same requests. I was led here by asking where the large permutation part acts trivially, then looking for a small noninvertible action on the remaining coordinates.

## Proof check

python3 -B src/gaps.py. All permutations through 5 labels and widths 1..3 plus all 6 labels and widths 1..2, WLOG A initially in identity order. After each single step rebuild from the literal pair of lists, including all words of original labels, all widths and all pairing/placement facts. 610,339 steps. results/gaps.txt. This also covers holding the process at any intermediate cut after an integer number of steps. Large-block Open stops when the interior is gone, before the terminal lists are reduced.

## Physical plan

The mathematical signal survives changes of list numbering. Number A-intervals consecutively so predecessor slots are implicit at acquisition, and write the paired gaps at the moment B order is generated. At the end, following B for its bottom destinations can itself install the forward A map. A B step over gap g gives predecessor p, thus the next A label at p is g, with the exceptional pair corrected. Store this as part of the same traversal. Dangerous costs: a dependent T then J at B, additional tie coherence, serial rather than two-ended bottom numbering, initialization and hard-to-predict width selections. Changing one link is no guarantee. Need measure actual final output. No i9 request has yet been filed.
