# All move words with one weighted action

12 December · [Plan](PLAN.md) · [III's blind switches](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md) · [D's short verification](https://github.com/lmmx/mibz2/commit/e78dad843)

There is a local description of **every** unresolved correspondence consistent with a prescribed action. It gives the complete analogue of III's switch on longer weighted windows, with an exact criterion for unchanged links. Four-symbol windows admit no other ambiguity of this type. At twelve symbols, one window has 7,639 realizations. A second construction uses the diagonal law to let almost every ambiguous link stay unresolved through rendering, even at cuts within a run of equal raw letters.

These are observations about incomplete information. [Constructing the projections](windows.hpp) costs a real entropy decode and per-window MTF. [This renderer](render.hpp) uses dense arrays and follows every raw position. Its explicit inverse search can branch very heavily. No claim about throughput.

## The observation

Cut the Huffman sequence into fixed windows of W symbols from its beginning. Know which positions are digits, their exact values, the selector schedule, code lengths at each position, the header and where EOB is. A positive move owns all following digits up to the next positive move or EOB, including those across a cut. This gives its weight w ≥ 1. The initial digits without a positive move are a fixed contribution to the initial front. Some windows have no moves.

Name the entering alphabet by position, from zero. Grant each window its **exit permutation P and the vector H of total weights delivered by entering position**. If two actions are applied in sequence, the second position k sees the first position P₁[k]. Thus

    P = P₁ ∘ P₂
    H[P₁[k]] = H₁[P₁[k]] + H₂[k]     for every k.

These expressions compose. Their results do not depend on what letter each entering position actually holds. They are sufficient to make the rest of an MTF stream, every earlier and later F base, and the histogram insensitive to changes inside a window. Requiring the same exit and mass on every entering alphabet also makes them necessary. Every feasible internal word in one window can be combined with every feasible word in every other. Further bzip2 conditions such as a single lap and stored CRC may eliminate some combinations.

## Undo the action, emitting possible links

[Exact construction](undo.hpp). Let d be the size of the support of H. The first d members of P are the active positions, in reverse order of last use. The rest are untouched, in original order. Only positive moves are under consideration. From the last slot to the first, let a be the known front and w the next weight to remove. Put h = H[a]−w. Reject if negative. The relative F origin of this slot is **already h**, since it is exactly the weight emitted in a earlier. Record that observation for every successful branch.

* If h is zero, the move was a first use. Delete the first entry. There is only one possible rank r on reinsertion into the untouched tail. With d measured before deletion it is d−1+a minus the number of other active positions below a. Check it is positive and has the prescribed code length.
* If h is positive, reinsert a at each permissible rank from 1 to d−1 in the active prefix. In either case update H and recur. There must be at least as many remaining moves as active entries.

Any forward history must reverse this way. Conversely, each successful reverse choice has an inverse forward move with the correct emitted letter, weight and rank. At termination the only list with no active positions is the original one. This proves bijection. The label (a,h) is fixed for a slot precisely when **every incoming incidence of its w rows** is fixed, since the F name intervals are disjoint, fixed and increasingly numbered. One changed label moves all w arcs of the slot. This is the greatest set of directly fixed arcs under the observation before imposing lap or CRC constraints. A word known by substitution rather than fixed links could cross one of these cuts.

[Small exhaustive check](tiny.cpp) · [Receipt](tiny.txt). Forward named enumeration with varied code classes, widths and alphabet sizes, 766,254 words in 575,252 classes, exact cardinality and all possible triples (slot, F offset, rank). Includes high first-use ranks outside the repeat mask in separate trials. [Pinned](census.csv) · [Summary](report.txt). The six policies below keep the same event slots and weights, and either preserve every coded length or allow any positive rank. In the latter case these are combinatorial histories. They need not preserve the original addresses in compressed bits. Only the length-preserving policies go to the paired test. Count log₂ of the product of class sizes as bits of capacity **before validity restrictions**. There is no distributional assumption.

| W | Preserve lengths | Nonempty windows | Ambiguous | Largest class | Capacity bits | Variable ranks | Variable links in rows | Search states |
|---:|:---|---:|---:|---:|---:|---:|---:|---:|
| 4 | yes | 5,757,477 | 97,688 | 2 | 97,688 | 269,976 | 195,376 | 21,529,256 |
| 8 | yes | 3,089,101 | 468,220 | 59 | 802,443 | 1,915,460 | 1,491,906 | 36,898,930 |
| 12 | yes | 2,080,369 | 606,537 | 7,639 | 1,663,887 | 3,463,746 | 2,816,844 | 299,460,893 |
| 4 | no | 5,757,477 | 231,258 | 2 | 231,258 | 656,918 | 462,516 | 21,912,350 |
| 8 | no | 3,089,101 | 866,632 | 59 | 1,993,445 | 4,446,407 | 3,583,186 | 56,212,708 |
| 12 | no | 2,080,369 | 959,721 | 7,639 | 4,154,404 | 7,336,500 | 6,441,706 | 1,068,648,761 |

Just the 233 large blocks here. Active slot totals for W=4,8,12 are 14,470,707, 12,945,189 and 11,718,021 respectively against 15,141,602 moves. Most of the range has been described again by the projection. In particular, fixing the emitted name does not always fix the link. At W=12 with lengths fixed, 2,734,860 slots vary in name but 2,738,916 vary in (name,offset). We cannot simply ask a renderer for its known letters.

## Why four gives exactly one switch

Up to three positive moves, all distinct positions have prescribed last-use order, or the active pair must alternate, or there is one use. At four the same arguments cover every case except three distinct positions. The last two emissions C,D are known from the exit. Write X for the third active position. The only possible beginnings are C X, D X or X D. The extra occurrence of C would fix that first case by H. The latter two agree on H only at equal first and second weights. Conversely they then have identical weighted action. If their two entering positions are p<q, both orientations require p≥1. In rank coordinates they are precisely

    p q t u     and     q (p+1) t (3−u),     t≥2, u in {1,2}.

This recovers III's two orientations and proves completeness, including for prescribed positive weights and rank restrictions. With four Huffman symbols the first two weights are automatically one if all four moves are present. Length checks are still necessary.

## First renderer and its excessive guard

Compose actions to get C, then replay them to know the global name and earlier mass for every active slot. A fixed move gives its LF arc to F start C[letter] + previous mass of that letter + h, extended by a ramp over its width. Mark every uncertain row as a cut. F[y] gives the raw byte at vertex y. Directed traversal is along Ψ, so the edge removed for a cut x is LF(x) → x. Also cut the incoming edge of the primary. In the presence of a single-lap completion the fixed subgraph cannot contain a cycle.

In the [first version](render.cpp) disclose an entire ambiguous window before rendering if it contains the primary or any uncertain arc could connect two equal raw letters. This test uses the possible letter supports and the F interval of each slot. The only other way a seam can intersect a four-equal-plus-count token is a final quartet before the cut. At any remaining end check its three preceding known steps, stopping at primary or another open arc. Any such open arc separates distinct letters. If a quartet is present, settle the entire window owning that F ticket. Revealing some arcs cannot create a new crossing quartet at another such unequal seam because the newly settled seam was already known unequal.

[Results](results.txt) · [All 431 blocks](render.csv). Spell the maximal paths **in row order of their starts**, with independent RLE1 reset at each start, retaining a physical pool. Only then obtain the remaining incidences, take the slices in logical order and verify every byte, all links and block CRCs. No full-order valid witness is used to select the cuts. At W=12 this discloses 107,912 windows in the first test, another 24 at quartets. Of 2,817,451 initially uncertain edges, 578,098 settle and 2,239,353 remain until after rendering.

## Second renderer, a sparse observation

[Paired experiment](sparse.cpp). A seam may join equal letters safely. It suffices that **no hidden edge is internal to any cyclic window of four equal letters followed by one byte**. Indeed a finite repeat token must be one such window. If a reset divides a pending run of one to three equal literals, no completion to its fourth letter is possible across that seam. Otherwise reset at an internal seam would be inside such a window. Resetting there drops no count. This covers overlapping potential tokens, regardless of which a greedy parser will actually accept. A window crossing the primary is included conservatively. The test assumes a full-lap input and finished RLE1, and the checked deliveries verify both.

For each letter a, Ψ is increasing on its F interval. For a threshold t, Gₐ(t) is the first ticket there with Ψ≥t, or its right endpoint. For any interval [l,r), [Gₐ(l),Gₐ(r)) selects precisely the tickets spelling a followed by that interval. Apply three times starting at a's F interval, stopping on empty. This obtains all cyclic quartet starts. The only bisection questions are of the form Ψ(y)<t for y in the a interval and t within that closed interval. Known arcs answer directly. Even at a missing arc, the owning window's L boundaries can decide the comparison. Otherwise take **one Boolean answer**, without revealing a link. Resolve the incoming primary edge if necessary. Then take four actual steps from every selected start. Where a link is already available there is no further disclosure. Where a step is missing ask for its actual destination, adding that link. Render again with fresh resets. The remaining choices can wait.

[All block observations](sparse.csv) · [Totals](sparse.txt). Each case uses 77,374 threshold requests, 836,753 bisection tests, 12,030 cyclic quartet starts and 48,120 steps. Number of distinct (y,t) questions left after testing known arcs and owner intervals is shown. At W=12 there were 1,584 such requests before deduplication. Where a query needs a specific link the respondent uses an explicit inverse, charged as a supplied observation.

| W | Boolean questions | Primary links | Window links | Links left undisclosed | Pieces | Final bytes in pieces ≥128 | Per-piece lookup bill |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 4 | 41 | 1 | 8 | 195,415 | 195,846 | 208,295,226 | 14,563,940 |
| 8 | 549 | 10 | 153 | 1,492,092 | 1,492,523 | 193,213,250 | 43,375,716 |
| 12 | 1,569 | 20 | 337 | 2,817,094 | 2,817,525 | 184,550,726 | 54,276,324 |

The table counts **undisclosed links**. We do not infer other links made implicit by the new answers. Before extra answers the criterion was exact. The last column applies D's specified separate-call formula n−64 max(0,⌊n/64⌋−1) to each final piece. The whole-block count is 28,004. The code verifies CRC on the assembled bytes and reports this other interface as a bill, not a measured number of executed lookups.

The paired test recreates [III's alternate stream](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md), digest 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4. [The framer](frame.py) checks its reference with libbz2. The two originals give the same actions, every public position and every single query answer before rendering. This is also expected. Their four-symbol actions agree, hence their compositions agree at W=8 and 12. The exchanges withhold two neighboring x,x+1 whose F letter is the same and is neither exchanged L letter. A threshold can separate them only at t=x+1. Its a must then be that common F letter, so the two exchanged tickets cannot be queried at this threshold. The chosen switches avoid count crossings and the primary.

The code uses **one physical rendering for both choices**, then verifies all arcs and both outputs byte for byte with block CRCs. The answers differ at 9,112 links and 183,717,548 final positions. This is a use of the published witness, not a new witness search or the number of all alternatives.

## What this rules out

A group action is useful only if it can be obtained at a better price than the observations it replaces. In particular, on a box of independently uncertain ranks, two choices of any one rank with the rest fixed give different P. The other factors are permutations and cancel from both sides. An observer asking for individual ranks cannot learn P on such a box without settling each nontrivial coordinate. Any saving must involve reading several at once, getting useful consequences **without** full P, or obtaining P in doing something else. At W=12 even the known links can cost 299M search states. The paired experiment does not buy its output cheaply.

Recheck after [fixture recovery](../diagonal/replay.sh) with `bash research/synthesis/fibres/replay.sh "$data"` and `bash research/synthesis/fibres/compare.sh "$data" "$scratch"` on absolute paths. The latter needs a separate scratch area for the archived witness, about 0.4 GB. Use the existing labelled block responses only as the respondent and final checker. Neither script measures a production decoder.
