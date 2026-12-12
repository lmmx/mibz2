# Heights before order

12 December 2026 · [Question](STATE.md) · [Carry obstruction](../suffix/README.md#a-primitive-obstruction-to-the-carry-implementation)

A single rising or falling run of **equal letters in text order** will be called a plateau. Contract every plateau. The result retains exactly the rows where F and L disagree. We want the next BWT and the physical primary inside its new letter. The [two queues](../../../docs/journal/2026-11-18-astra-b-collective/proofs.md) and [rank deletion](../recency/README.md) supply two different ways of looking at the same construction.

## First observation

Given run input L and the paid histogram, in the F=a bucket start a balance d at the number of earlier L=a. Decrease d by one for each mismatch, leaving it unchanged on matches. At a match LF(i)−i=d. An equality at d=0 is a fixed point. The construction declines such inputs. A singleton block is the identity.

Read the portion up to d=0 from the left. Exactly E initial tokens are supplied by earlier L=a slots, in their order, with E the initial balance. Each stands for one last occurrence of a lying before a smaller letter. A match takes the front and moves it to the back with one more copy of a. A mismatch removes that front and completes the plateau. This is just stable ranking in F=a. Read the other portion from the right, reversing ranks and inequalities. This covers every plateau and never switches side inside one. The unequal subsequence of L can be retained separately.

[Replace the queue](height.hpp) by three integers q, p, h. The q surviving tokens stay in original order, with front at zero-based rank p, viewed cyclically. Tokens strictly before p have been rotated h+1 times. All others have been rotated h times. Add w to p on an equality span of width w. Add the quotient by q to h and retain the remainder in p. A mismatch of width w≤q−p outputs one deletion digit (p,w,h+1). Those w tokens all have plateau length h+1, counting their original last letter. Reduce q by w and, if p=q, reset p and increase h. Split at most once across a wrap. These updates preserve the invariant even after all tokens have been removed.

Thus before identifying a single token we know the plateau lengths in retained order. Within a side they increase weakly in processing order. The mark needs only one extra rank. On encountering it in an equal span, mark the current front and its age before rotation. At deletion its retained rank follows from deletion order, and the offset in the plateau is the difference of ages. A mark at a mismatch has offset zero. Reflect the retained rank on the right, leaving the offset in forward text direction.

## A composable inverse

A new letter is (a, side, height), naming as many copies of a as the height. Take the left letters in increasing height followed by the right ones in decreasing height, in F bucket order. Equal names have exits in increasing physical order. Indeed deletions of one age visit surviving tokens in increasing original order without wrap, and reflection reverses both orders. Therefore an incoming column of these names, standardized by this order, recovers every first return exactly. No comparison of words or tie convention is needed.

A digit in reverse is the insertion of w equal labels before surviving rank p. **A whole height can be inverted as a sorted edit list**, since its digit ranks never decrease, and they count only survivors after the earlier deletions. Multiple inserts at a common rank use forward deletion order. Compose any two lists by merging the earlier list into the result of the later, counting old places as the latter exposes them. Stepping within an inserted run consumes zero old places. The [code](invert.hpp) splits that run only when an earlier insert lands inside. This is an associative action on an ordered string of unspecified survivors. Internal boundaries of same-labelled pieces may be forgotten.

With D digits and H distinct heights on a side this costs O(D(1+log H)) by balanced merges, O(D) live space. For any subproblem of d digits the result has at most 2d−1 inserted pieces. Sequential reverse insertion adds one piece and splits at most one earlier piece per digit. The merge preserves exactly these boundaries, since a surviving old place stays an old place in that composite. Sum the bound at each depth. Reflect the result on the right and zip the two lists for each letter with the unequal subsequence of L. No cost here depends linearly on the maximum height. From original runs the initial scan and final zip are linear in runs, alphabet and D. On a primitive input D itself is O(r) by splitting at bucket boundaries, signs and wraps.

## What the distinction buys

On [one binary orbit](../suffix/forced.hpp), 4,096 runs force 350,167 carries after exact bypass and power folding. Here the [same input](forced.csv) needs 2,048 digits, 12,918 merge entries and 2,048 zip intersections. These are different work units. The proved separation is in growth with m, with no claim about the relative instruction price of one operation. The final 2,048-row column still requires evaluation. On that family the number of distinct exponents grows. One need not pay separately for each copy of the letter to discover the exponents or their positions.

[First test](height.cpp) verifies all heights, sides, the primary and coverage, with 51,110 synthetic marked trials. [Second test](invert.cpp) recovers the entire next column and compares its map, all factors, root and offset against dense P with 50,110 synthetic trials. Fixed points are detected, with a direct identity for the one-byte block 74 in the full test. There are 430 other nontrivial pinned blocks. Across the 233 large blocks, starting from run-labelled L, the [first](height.csv) and [second](invert.csv) bills are

| Item | Total |
|---|---:|
| Encoded letters | 209,697,662 |
| Input runs | 15,141,602 |
| Equal spans | 663,795 |
| Deletion digits | 718,291 |
| Sorted groups | 61,562 |
| Plateau occurrences | 205,961,105 |
| Height at least four | 12,026 |
| Of those, rising | 0 |
| Merge entries | 1,603,636 |
| Groups in external arrival order | 1,296,366 |
| Unequal input runs | 14,400,773 |
| Final zip intersections and runs | 14,502,440 |

The maximum observed height here is four. The 12,026 here agree with the [large-block edit count](../diagonal/DIAGONAL.md). In general a count of cyclic long plateaux need not equal the number of actual finite RLE1 edits. In particular a long plateau can precede a count of a different value, and finite boundaries and incoming states matter. This calculation supports the [exclusion of rising quartets](../sew/README.md) and supplies far more than that exclusion needs.

**Decision.** This resolves the carry obstruction for one degeneracy, but barely shrinks the real input. The larger question is whether original intervals can carry *both* the inventory of longer spellings and the unresolved choices of their occurrence order. A useful transformation should avoid zipping almost the whole input to obtain almost the same problem.

Run `bash research/synthesis/turns/replay.sh "$w"` from the root with w prepared by [diagonal](../diagonal/replay.sh). Research-only trusted fixture readers. No speed inference from these counts.
