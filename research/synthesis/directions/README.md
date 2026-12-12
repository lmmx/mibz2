# Choosing both directions before the paths exist

Independent synthesis, 12 December. [Question](STATE.md) · [Direction selection](sat.hpp) · [One tree at a time](pivot.hpp) · [Projection](route.hpp)

The [two-stack construction](https://github.com/lmmx/mibz2/blob/326bdb126/research/foundations/two-stacks/README.md) chooses predictions by the earlier of the two right ends. What matters more generally is a **capacity of one at each end**. The predictions can even be interior intervals. Splitting states by direction and using [projection onto chords](../chords/README.md) makes every such assignment executable. The spectrum charge survives. One linear sweep changing the roots in the split graph reduces the first residual to 25,511,262 on the large blocks, below the [30,320,410 bound on local positive relabelling](../gauge/README.md). It does use the ordering of the ports. The implementation expense still rules out a physical claim.

## What can be chosen

Use an ordered wiring. Each of V states is a wire, with a width and word, from one ordered junction to another. Wire i's arrival and wire j's departure share an interval of slots at their junction. Its flow i→j is called a contact. A wire's incoming and outgoing lists of contacts both partition its own slots. The initial wires are the forward translation strips on the original BWT, with one singleton cut out of the L run containing p. Let that singleton s be the first wire. We will rotate the final lap by **one byte** to take its letter last. Require a single orbit here. If it has just one slot, stop.

Orient each contact F or B. At most one outgoing contact at i may be F. At most one incoming contact at i may be B. These restrictions give one forward and one backward continuation as partial functions. A slot at wire i sees one incoming and one outgoing contact. BF is an origin and FB a meeting. Require the unit s to be an origin, by forcing its two directions. The directions exist. The bipartite graph on the two port copies of each wire is a forest by interval overlap at each junction. Orient by right ends. Forcing the two contacts of s cannot overload another port since each new owner is a leaf. On a nontrivial single lap these contacts are distinct.

**Origin intervals are known before any pairing.** Each is an intersection of just two predicted contacts, hence at most one per state. Meeting sets are complements of the union of the same two intervals. They may have several pieces. The implementation cuts them at every contact boundary. An origin starts a positive run of F steps, which arrives at a meeting. A positive run of B steps then arrives at the next origin.

## Solve before routing

Decide whether any specified set of origin intervals can be avoided. Put one Boolean x per contact, true for F. Forbid BF on an overlap of incoming a and outgoing b by x_b ⇒ x_a. There are fewer than twice as many candidate turns as contacts by an ordered merge. The capacity-one conditions on the lists use linear space. Carry a Boolean indicating that at least one earlier literal is set, with the implications from each literal and the previous carry to the next carry. A carried truth precludes the next literal. Apply to positive literals in outgoing lists and negative literals in incoming lists. With the two units for s this is a linear size **2-SAT** problem. Use strongly connected components on implications. The transpose is available by negating both literals. This answers arbitrary forbiddances, including for meetings by reversing the implication.

Binary search on forbidden widths gives the minimum possible largest origin before any continuations are executed. The proof code starts with the fixed F tie rule, uses width one as the lower possible bound and retains the best feasible solution. No optimum for the *sum* is implied.

## Moving the unused port

There is a different, linear-work local optimizer for the sum of the origin widths or this sum plus a nonnegative price per nonempty origin. Give each contact to the port providing the prediction. Each tree of the split graph now has precisely one unclaimed port, its root. Every other port claims the edge to its parent. Conversely every root produces such an assignment.

Moving the root by one edge flips **only that contact**. Subtract the cost of the origin at the port losing its choice. Add the cost at the port gaining one, looking up just the assigned end on the opposite side of that wire. Both widths are elementary interval intersections. This also handles two ports from the same wire in a tree. A depth-first walk and its return steps try all root positions in linear time. Do not cross forced edges. The feasible positions are the intersection of the corresponding tree sides and form a connected subtree. Move to a least-cost position, with no change on a tie with the starting cost. A complete sweep optimizes each tree once with the others fixed at the time. Later moves can change this optimum. The repeated version stops on a full sweep with no decrease or after 256 sweeps. The largest measured number was six for the mass-only experiment. This is a local optimum when converged. There is no claim of a constant bound for convergence.

## Routing any of these choices

Make two vertices i_F, i_B per state, removing unused ones. Put every original contact i→j on the corresponding pair of copies in its direction. Its label is the word of i. Insert a zero-letter connector i_B→i_F at each origin and i_F→i_B at each piece of a meeting. Arrange the two local lists by scanning the actual slots in contact ranges. At a slot of unchanged direction there is one occurrence of a vertex. At a turn there are two joined by the connector. Compact away absent slots. Every old contact remains a whole interval, with identical offset order on both sides. Thus the expanded permutation is just the old lap with empty steps inserted.

Select all old contacts, making two disjoint pseudoforests. In one, outdegree is at most one. In the other, indegree is at most one. Use the ordinary chord projection, opening one edge per cycle and resolving the temporary vertex by a rotation. The projected vertices are the connectors, with legs alternating from origins to meetings to origins. Zip the two incident lists at each meeting, composing their two positive leg words, and substitute the pieces into both origin orders. The result consists of new wires between the origins, with the initial origin still a unit. Rebuild contacts locally at these origins. The first new wire leaving s is again a distinguished singleton.

### Bound

Write E for the number of contacts, D=E−V, and N for slot mass. Gaps *within* wires form paths with N−V vertices and N−E arrows, thus D paths, since the unit mark precludes cycles. Let I count origin intervals, S their mass. Each uses two different predictions. Each slot of the orbit has a unique successor and no two origin slots can be successive. Thus

    2I ≤ E,      2S ≤ N.

A common origin is a gap whose two adjacent slots are origins in that wire. It has both gap arrows since the two contacts are fixed, incoming B and outgoing F. Common origins are nonadjacent on every path and avoid both ends. A gap within a new wire corresponds exactly to a segment between consecutive common origins. Indeed each intervening step takes a common contact on both flanks, so they change directions together and remain paired in each zip. A meeting cut at a contact boundary separates different itineraries only. Conversely a new wire transports both flanks along an identical list of contacts between common origins. At a shared common origin successive segments join. Thus each old path with k common origins produces max(0,k−1) gap vertices, in at most one path. A path of m gaps contracts to at most floor(m/2). This is independent of the assignment.

If d paths have at least one common origin, then S−I common origins produce S−I−d internal gaps of the new wires. Hence

    V' = I + d ≤ V/2 + 3D/2.

Summing the geometric recurrence and charging each initial gap path m at most 1+floor(log₂ m) stages gives the deterministic connection spectrum bound in total for construction with any **linear** selection per layer. Extra sweeps and repeated feasibility tests have to be counted separately. Each projected path is a positive spelling of at least two prior wires when the two legs are joined. Grammar expansion can be linear in the spelled length.

## Evidence and price

[Tests](test.cpp). On the three base policies, 147,330 marked inputs including 43,539 full laps. Check every slot and gap of all 82,413 stages of these full laps. Check the bottleneck optimum by enumerating all choices on 25,883 small stages. Another [suite](psmall.log) of the same size tests the root changes, including enumeration of every single-component deviation on 24,472 small stages. Run ASan and UBSan also on the base suite and first three pinned blocks. The [long rotation](forced.csv) of 900,000 slots finishes in a single stage using one rotation. The previous [forced chain](../obstruction/README.md) of 899,859 takes two. The checker operates on trusted runs, skipping short orbits. All eight policies give exact bytes and CRCs on 431 pinned blocks after rotation and scalar RLE1.

[Base results](run.csv), [root choices](pivot.csv). One copy of the 233 large blocks, starting at V=15,141,618 and N=209,697,662.

| Direction rule | First origins | First mass | First new wires | Second mass | States processed over all layers |
|---|---:|---:|---:|---:|---:|
| End first, tie F | 3,336,250 | 43,844,163 | 5,161,650 | 7,594,379 | 24,060,312 |
| End first, tie B | 3,336,114 | 41,099,193 | 5,005,943 | 5,664,712 | 23,345,268 |
| Exact minimum peak | 3,335,809 | 34,893,023 | 4,978,637 | 3,666,038 | 22,646,153 |
| From tie B, one sweep | 3,118,005 | 25,511,262 | 4,650,953 | 2,660,799 | 21,842,689 |
| Two sweeps | 3,107,827 | 25,312,523 | 4,638,715 | 2,620,957 | 21,809,532 |
| Until stable | 3,107,606 | 25,275,052 | 4,638,271 | 2,613,735 | 21,806,641 |

The median first peak for the minimum-peak policy is 2,508, compared with 3,386 and 3,958 under the first two rules. Across stages its 6,548 feasibility tests build 529,960,094 implication edges. The single sweep makes 54,075,674 root moves, counting the traversal and undo. The version until stable needs 197,812,491. Even after that saving of mass, its first output has over five times as many wires as Open's 827,858 bands, though those are different objects. Across all stages the reference allocates 27,518,172 tree vertices and 17,618,804 labels beyond the original letters. This is too much for an i9 proposal. It establishes that conditional placement and positive spelling are compatible with a range of controllable reductions. It also gives a reason to change the *input* to the reduction.

From the root run `bash research/synthesis/directions/replay.sh "$w"` with w from [fixture recovery](../diagonal/replay.sh). Policies 4 and 5 in the pivot file add one and sixteen to the cost per nonempty origin respectively. The logs count all test invocations including short inputs, with full-lap checks separately. No front-end or end-to-end elapsed gain claimed.
