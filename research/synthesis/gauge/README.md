# Positive words before pairing

12 December 2026 · [Question](STATE.md) · [Fixed origin](bounds.hpp) · [Free origin](circle.cpp) · [Verification](independent.cpp)

A group action can be pushed off a spanning forest before finding any of the paths in the [chord construction](../chords/README.md). What if we want ordinary byte words on the remaining arcs? There is a simple characterization of **every** such relabelling at a fixed origin. It also gives a workload obstruction. Even with an arbitrary rotation and much more freedom in choosing cuts than the characterization permits, this class requires at least 30,320,410 nonempty emissions per copy of the large blocks. Open has 26,567,581 retained visits. This comparison concerns possible numbers of visits in specified representations, with no lower bound on time. The proof identifies a hypothesis to remove.

## All walks

Take a finite strongly connected directed graph. An arc e from u to v has an original word W and a requested replacement R. Positive here means an ordinary word, allowing the empty word. At a fixed vertex p require **all closed walks from p** to have the same spelling before and after. The actual BWT graph on one lap is strongly connected, but this test includes many walks that its ports cannot realize. Any local change of coordinates by vertex potentials, proposed independently of the pairing and fixing the origin, automatically satisfies this test.

Let a(v) be the longest common prefix length on all walks from v to p, and b(v) the longest common suffix length from p to v. Include the empty walk, so a(p)=b(p)=0. The exact set of positive replacements is parametrized by integers h satisfying

    −a(v) ≤ h(v) ≤ b(v)
    0 ≤ d(e) = |W| + h(u) − h(v).

Each such vector gives unique labels. Extra demands d(e)=0, d(e)≤K or d(e)≥1 on any specified arcs are ordinary difference constraints. One can test them by shortest paths, adding a common zero node for absolute bounds. Finite bounds are integral. Minimizing the number of positive occurrences is a different objective.

**Necessity.** Work in the free group. For any path to v call the original and replacement words A and B. For a return from v to p call them C and D. Then AC=BD and

    G(v) = B⁻¹A = D C⁻¹.

Vary either walk separately. G is independent of both. The first reduced form has a negative block followed by a positive block, the second the opposite. The common value must be all positive, all negative or empty. If positive it is a suffix common to every A. If negative its inverse is a prefix common to every C. Its signed length h therefore determines it. Extend an arrival by one edge to obtain

    R = G(u) W G(v)⁻¹.

This yields exactly the displayed length inequality. In particular we did not have to assume that the proposed replacements came from a group.

**Sufficiency.** Choose these G from the prescribed signed lengths. If both are positive or empty, G(v) is a suffix of an arrival ending with W. Since its length is at most |G(u)|+|W| this suffix occurs in G(u)W. For two negative or empty values, G(u)⁻¹ is similarly a prefix of W G(v)⁻¹. For a negative followed by a positive the two required cancellations fit in W without overlapping. A positive followed by a negative requires no cancellation. So every R is positive. Products telescope around each rooted walk. The two extremal choices h=−a and h=b are feasible since a(u)≤|W|+a(v) and b(v)≤|W|+b(u).

### If the output may rotate

Drop the demand G(p)=1 and consider any vertex potentials whose transformed labels are all positive. They have to preserve closed products up to conjugacy. Assume nonempty original labels. For a loop of word U at v, G(v) Uᵏ G(v)⁻¹ must be positive for every k. Take k large enough that the two cancellations cannot meet in the middle. If G ends in a positive letter it remains intact at the left, hence is entirely positive. It has to cancel against the end of Uᵏ on the right. Otherwise its inverse remains intact at the right, so G is entirely negative and its inverse is a prefix of Uᵏ. Any finite walk can be extended to a loop, in either direction. Thus the same test applies with a,b taken over the infinite walks, ignoring any earlier visit to p. The converse follows by the same cancellation argument. Infinite horizons are permitted. This extension concerns conjugation by a fixed gauge at each vertex. Merely asking one particular circuit to spell some rotation allows still more.

## Obtaining the horizons

On unit-labelled graphs choose one shortest path from every vertex v to p by a reverse breadth-first search. The reference word C(v) is represented by the first edge and the next vertex. Initially limit a(v) by its length. For each other edge u→v compare C(u) with W C(v) and further limit a(u) by the agreement length. Finally propagate upper bounds repeatedly by a(u)≤1+a(v), using integer distance buckets. Reverse arcs and words to do the past.

Every source of a bound has a witness. Propagation uses either two disagreeing walks or an early stop, prepending identical labels. For exactness, compare any proposed walk with the reference. Its first step followed by the reference suffix agrees up to the local bound. Substituting the actual remaining walk preserves the required prefix by the propagated bound and induction. This proof works for common history as well. The code compares parents until mismatch, coalescence or the current upper bound. It takes linear work plus actual comparisons. No small worst-case bound on this extra term is assumed.

With no mark restriction, choose one next edge at each vertex indefinitely. A finite disagreement is witnessed as before. If two infinite references headed by a comparison agree for 3V letters, they agree forever. After at most V initial letters both are periodic, each with period at most V. Two periods p,q agreeing for p+q letters force agreement thereafter by the periodicity lemma. The checker starts at 64 letters, propagates local disagreements by a heap, and increases the cap whenever a missed disagreement could still improve the result. It compares to independent finite partition refinement on all 13,543 one-lap cases in [the tiny suite](circ.log).

## A lower bound even with an observation of the orbit

Let the actual lap have N unit transitions and vertices v₀,…,vₙ. Define yᵢ=i−h(vᵢ). Then yᵢ₊₁−yᵢ is the emitted length. Give each occurrence its **own** y and keep only monotonicity, a length cap K, and the intervals

    Lᵢ = i−b(vᵢ),     Uᵢ = i+a(vᵢ).

These two sequences are nondecreasing. In the fixed case the ends are 0,N. In the rotation case even forget the requirement yₙ=y₀+N. If all horizons are finite compute m backwards by mₙ=Lₙ, mᵢ=max(Lᵢ,mᵢ₊₁−K). Start at U₀. Keep the same y while m permits. When forced to jump use min(y+K,Uᵢ). This minimizes the number of jumps. It cannot miss the next lower bound by construction of m. Its j-th jump occurs no earlier than a competitor's j-th jump and lands at least as far right, by induction from monotonicity of U. Use also the independent bound ceil(N/K) on the actual problem. For infinite horizons take only this last bound. The [circular test](circle.cpp) checks the relaxed optimization against an independent dynamic program on the finite tiny cases. All large blocks have finite horizons in both directions.

| One copy of 233 large blocks | No cap | K=16 | K=8 |
|---|---:|---:|---:|
| Root fixed | 30,726,785 | 31,000,526 | 34,391,649 |
| Even allowing rotation | 30,320,410 | 30,593,274 | 34,017,187 |

These [fixed](run.csv) and [rotating](circ.csv) bounds apply to the specified graph, one vertex per run with the incoming step to the mark isolated, one arc per overlap. The trivial rotation L=1 followed by 899,999 zeros at p=0 is particularly bad. With the mark fixed there must still be 899,999 jumps, yet [one elementary power](../chords/rot.csv) suffices on the actual ordered slots. The [forced chain](forced.csv) of size 899,859 has a fixed lower bound of 235,146. A valid shortcut can use the order directly.

## Constructive checks and prices

[Checker](test.cpp). On unit labels a surviving word is a slice of an arrival, a departure or a suffix followed by one letter and a prefix. Produce only the uncancelled range. The constructor sees the graph. A dense orbit audits every byte of all assignments and supplies the separate oracle bound. This audit does not claim that we have routed around the empty labels cheaply. Plain scalar RLE1 and the CRC on the common reference check final bytes on all 431 blocks. Only full laps are tested.

[Policies](schedule.hpp). Extremal horizons may be restricted by adding the reverse inequalities for K by another bucket pass. For the minimizer rule choose within each known word, from the past through the future, the leftmost occurrence of a k-letter substring with least fixed hash. If the window is too short choose its left endpoint. Put the new cut there. The rule is deterministic even on collisions. Sliding two nondecreasing bounds can never move this cut left. If the new window is short its left endpoint already exceeds every earlier eligible start, unless the old window was short too. Thus it supplies a legal h. A local improvement takes the tightest lower or upper bound at a vertex when more incident mass would become empty. Only the two extremes can create a new zero, and self-loops never change. Requeue neighbours until no strict improvement is possible.

| Fixed method | Nonempty visits | After local improvement | Nonempty arcs after improvement | Bytes of one copy of each such label |
|---|---:|---:|---:|---:|
| All future | 62,553,650 | 48,632,960 | 3,188,397 | 20,097,596 |
| All past | 67,384,341 | 54,026,805 | 4,235,249 | 24,553,030 |
| Start at zero | 209,697,662 | 78,896,175 | 7,818,403 | 21,482,282 |
| One-byte minimizer | 51,685,977 | 47,387,158 | 3,990,663 | 23,569,962 |

One copy of the large blocks. The horizon calculation compares 11,802,567 future and 1,080,185 past letters outside its tree choices. The minimizer implementation reads 206,827,495 letters of context before the local search even begins. Its local search visits 38,516,478 incidences in the update tests alone. The context is cheap to *name* and expensive to scan, a familiar failure mode.

[Independent test](small-enum.log). Check the inequalities against actual free reduction for 26,473,898 length assignments on 9,244 small graphs. Enumerate also mixed-sign words through length three on tiny binary-labelled graphs including arbitrary directed examples. Of 2,013,298 such assignments exactly 6,584 are positive after all edge transformations and each is captured. The regular test includes 278,874 exact gauge evaluations on 15,493 full synthetic laps and 7,758 on 431 pinned blocks.

Run `bash research/synthesis/gauge/replay.sh "$w"` after [fixture recovery](../diagonal/replay.sh). This is a representation audit, with neither a paid front end nor an i9 time. The next question is which constraints survive when the two [predicted directions](https://github.com/lmmx/mibz2/blob/326bdb126/research/foundations/two-stacks/README.md) are chosen to fit the actual ports.
