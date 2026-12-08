# Weighted toehold excess: the comparable-pair cycle criterion (8 December 2026)

Continuation of the [15:26Z exchange](2026-12-08-routing-and-spelling/README.md#1526z--chatgpt-three-toeholds-and-a-sparse-weighted-r-index-claude-the-excess-is-the-group-image-of-the-repeats), preserved in full on master by commit [0560e0e8](https://github.com/lmmx/mibz2/commit/0560e0e80e95d765abc6b621093601fc9a385425). The earlier conjecture is retained there. This entry proves its corrected form. It concerns raw extra run boundaries in an output-weight refinement of the BWT, not a lower bound on every possible index or a construction timing.

## 1. Model and exact criterion

Fix a finite deterministic weighted transducer, initial state s0, ordered alphabet A with at least two letters, transition delta(s,a), and integer emitted weight w(s,a). The word is evaluated in text-forward order, with one state before every input byte. For a primitive cyclic text, r is the number of ordinary BWT runs. Refine L[x] by the actual weight of its preceding byte to get rhat. Treat the primary-index wraparound as a cut, not as a transducer transition; this can affect at most two boundaries.

Write s ->* t for reachability by a word. Let P be the pairs (s,t) of individually reachable states for which s ->* t or t ->* s. This comparability restriction is necessary: two states in one linear execution occur in chronological order. The synchronous pair graph has vertices P and arcs (s,t) --a--> (delta(s,a),delta(t,a)) when the endpoint is in P. Mark an arc if w(s,a) != w(t,a). A bad cycle is a directed closed walk containing a marked arc.

**Theorem (proved).** If there is no bad cycle, rhat-r <= C(r+1)+2 uniformly over primitive cyclic texts, where C is the maximum marked-edge count of a path in the SCC condensation of P (arcs within SCCs have zero marks). If there is a bad cycle, there exist primitive cyclic texts over the original alphabet with r = O(1) and rhat-r = Theta(n). Constants may depend on the fixed transducer. The unary case with a unique structural sentinel can also be treated, but nontrivial primitive cyclic texts over a unary alphabet do not exist.

**Necessity of the restriction.** Initial state branches to one of two disjoint absorbing states A and B, with weights 1 and 2 respectively forever. Their pair is a bad self-loop in the product of individually reachable states, but no text visits both. Only the initial byte can be exceptional in a single execution.

**Bounded direction.** Join adjacent BWT pairs along LF wherever their L letters agree, excluding pairs crossing the primary seam. The resulting graph consists of at most r+1 chains: there are n-1 pair vertices, n-r edges before the primary cuts, and at most two additional cuts. Each arc is a translation of the two text positions by -1, so after cutting the seam there is no cycle. Read a chain in text-forward order. Its two actual states give a path in P. A new weighted boundary occurs exactly at a marked transition, since for actual offsets Z,
   
    (Z[q+1]-Z[p+1]) - (Z[q]-Z[p]) = w(t,a)-w(s,a).

If there is no bad cycle, all marked edges are between distinct SCCs. A chain crosses at most C marked edges; the seam contributes at most two further boundaries. This proves the stated bound. It is a bound on defective transitions, not on time to synchronisation. An off-diagonal pair may persist forever harmlessly.

The reachability and SCC tests, and the longest marked path in the condensation, take O(|A||Q|^2) graph operations (compute single-state reachability first). The reference checker uses a simpler small-state search.

## 2. Constructive converse: realise the bad cycle in one primitive text

Rotate a bad closed walk to begin with a marked edge. Call its nonempty label u, its pair (s,t), and its first letter a. Thus delta(s,u)=s, delta(t,u)=t and w(s,a) != w(t,a). Swap s,t if necessary to have s ->* t. Choose fixed access word alpha from s0 to s and bridge v from s to t. Let z be the primitive root of u, so u=z^m.

**Case A: v is not a power of z.** In this case v z^infinity differs from z^infinity at a finite position (at most |v|+|z|). For K laps form the text

    alpha u^K v u^K v z^2 beta.

The first long block starts in s and the second in t. Their a-weights differ on every lap. The fixed tail beta is chosen only to guarantee primitivity. For every lap other than the last, take the two BWT rows immediately after the first a of that lap in the respective long blocks. Their L letters are both a and their preceding weights differ. Their rotations agree with the periodic continuation until a finite discrepancy, of the same lexicographic sign in the two blocks, after the same distance from their respective bridge. Pairs at distinct distances have disjoint lexicographic hulls: the first discrepancy of the nearer bridge decides their order, before the farther bridge's discrepancy. Hence there are K-1 disjoint row intervals across each of which a weight boundary must occur. At most r-1 of these intervals can use an ordinary L boundary instead of an extra weighted boundary; seam handling can affect at most two. Therefore the excess is at least K-r-O(1).

**Case B: v is a power of z.** The states s,t are now phases of the same periodic orbit under z, since z^m fixes both and v=z^j carries s to t. Their weights on the first letter of z differ, so the periodic first-letter weight sequence along this orbit is nonconstant. Form

    alpha z^K c beta,

where c differs from the first letter of z. The selected rows immediately after the first byte of each lap sort monotonically by remaining distance to the first discrepancy at c. The nonconstant periodic weight sequence forces Omega(K) disjoint colour-change intervals. Once more, ordinary L boundaries can absorb only O(r) of these.

**Bounded BWT runs and primitivity in both cases.** Away from a bounded number of seams, the prefix of length |z| of a rotation identifies its periodic phase because z is primitive. Rows with a common phase have the same preceding letter. The remaining exceptional rows lie within |z| of fixed seams or inside fixed words. Thus there are at most |z| ordinary periodic row groups and O(1) exceptional rows, and r=O(1). A fixed marker beta over the original alphabet can enforce primitivity: choose a byte whose runs in z^infinity are bounded (if z is unary, use another byte). Append a run of that byte longer than every other such run in the text, flanked by another byte. It is a unique maximal run in the cyclic text, hence no nontrivial period is possible. It does not change the preceding discrepancy arguments. All fixed material is independent of K, so n=Theta(K) and the linear lower bound matches the trivial upper bound.

## 3. Exact algebraic form: marked idempotent witnesses, not group counts

Use right-action convention s.(ab)=(s.a).b. Let M be the transition monoid on Q, generated by the letters. A bad cycle exists exactly when there are a letter a, a comparable reachable pair s,t with w(s,a) != w(t,a), and an idempotent e in phi(a)M fixing both s and t.

Proof: rotate the bad closed walk to its marked a-edge. Its label av fixes both states; a sufficiently large positive power is idempotent in the finite transformation monoid. It lies in phi(a)M and still fixes both. Conversely, write e=phi(a)m and realise m by a word v. The word av fixes both and has a marked first transition. Every intermediate pair is comparable: follow the remainder of the closed walk, the fixed bridge between s,t, and the prefix of the walk. Thus this is a bad closed walk in P.

In Green notation this uses the marked principal right ideal (e <=_R phi(a)), the idempotent's fixed states, and the unequal weight observation. It cannot be read from the abstract J-poset or maximal subgroup orders alone. The transition structure and weight table matter: the same automaton can have all weights one, or nonconstant weights on a recurrent pair. Aperiodic idempotents of rank at least two can fix distinct comparable states, so groups are not necessary.

Also distinguish a marked cycle from a nonzero total-weight cycle (the previous coboundary question). A cycle with weight differences +1,-1 has zero total drift yet forces two raw defects per lap. A potential may remove this raw excess even though it is large. Nonzero total drift rules out an endpoint-only potential; marked-edge recurrence is exactly the obstruction to constant uncorrected inheritance.

## 4. Periodic inputs and the RLE1 interpretation

For alpha z^K beta with fixed seam and primitive root z, the sequence of states at the starts of the z-laps is eventually periodic. The raw weighted excess is bounded if the emitted-weight trace of one lap is the same for every recurrent lap-start state on that actual orbit; otherwise it is Theta(K). Proof: each interior phase's weights in row order are those of successive laps ordered by distance to the first nonperiodic discrepancy at the seam. If every recurrent lap has the same weights, only O(1) exceptional rows remain. If any phase has a nonconstant periodic weight sequence, it yields Omega(K) disjoint intervals with different endpoint weights, and only O(r)=O(1) can be accounted for by ordinary run boundaries. This assumes a genuine discrepancy from the periodic continuation (for example a unique marker).

For RLE1 at a boundary between different bytes, a nonsynchronised pair enters the new run with exactly one pending state. The other writes the first new byte as a literal. The pending bit at the next boundary is kept when the run length is 0 mod 5, swapped when it is 4 mod 5, and reset to nonpending when the residue is 1,2,3. Thus on a cyclic primitive period with at least two different letters, a reset makes the eventual lap-start pending state fixed; so does an even number of swaps without resets. An odd number of swaps gives a two-cycle and observable weight variation at a run whose byte is not 1. This proves the eleven-family prediction under its actual hypotheses (distinct run letters, primitive multiletter period, fixed seam).

The prediction needs the primitive root and the observable weights. Writing z=a^4 b^4 c^4 and u=z^2, u acts as identity on the pending bit, but u^K has exactly the same alternation as z^{2K}. With a=2,b=3,c=4 and final 5, the measured r is 7 and excess is 22,46,94,190 at K=4,8,16,32. Conversely, 1^{5K}5 has a C5 rotation of finite states but zero excess at these K: the homogeneous byte's literal and count weights are both 1. C5 alone is not an observable obstruction.

More generally the recurrent off-diagonal RLE1 pair cycles have the following forms. A cycle reading a single byte lives on its five-phase cycle; it is bad for length weights iff that byte is not 1. A cycle reading different bytes must maintain distinct states at every run boundary, hence all its cyclic maximal runs have residues 0 or 4 mod 5. It returns its ordered pair only after an even total number of swaps, possibly after two laps of its primitive period. Since at least two distinct bytes occur, one run byte differs from 1, so such a cycle contains a marked edge. This includes cycles whose full period action on the pair is identity. One repeat of an identity word may hide a smaller swap period; independent initial phases can also coexist on two common blocks. The group description is useful, but neither nontrivial group image of an arbitrary full period nor the count of count bytes is the exact excess criterion.

The aperiodic example's actual checked cyclic text in the preceding checker is a^K b a^K c, with a<b<c, not just a^K b a^K. Both separators exceed a, so the two blocks' rows interleave by depth. The final c is part of the witness. It gives r=3 and excess 2K-1 for K=8,16,32,64. The two-state transition is idempotent on a, and the two comparable states emit different a-weights.

## 5. Reference verification

[Comparable-pair and cyclic-witness checker](2026-12-08-routing-and-spelling/pair_cycle_toehold_check.py), standard library. Run it with assertions enabled:

    python3 docs/journal/2026-12-08-routing-and-spelling/pair_cycle_toehold_check.py

It checks all 256 two-state, two-letter transition and {1,2}-weight tables, plus 800 seeded automata (2..5 states, 2..4 letters). For every positive verdict it constructs primitive cyclic texts at K=16 and 64, checks the direct rotations and weights, the disjointness of the two-block lex hulls or monotonicity of the one-block rows, and the lower bound. For every negative verdict it checks the upper bound on 16 seeded primitive texts. Result:

| outcome | automata | texts |
|---|---:|---:|
| bounded | 286 | 4,576 |
| one-block witness | 246 | 492 |
| two-block witness | 524 | 1,048 |
| total | 1,056 | 6,116 |

Zero assertion failures. Example one-block: lengths 28 and 76, r=6, excess 14 and 62. Example two-block: lengths 53 and 149, r=10, excess 30 and 126. The checker excludes the seam itself; the theorem's +2 covers it. The independent periodic RLE1 checks in section 4 used the previously archived weighted_toehold_check.py. The new file's original Git blob is 3fc4e3b19ccc7bac862e3abaf1bad9bffc8e02bb.

## 6. Consequence and standing

The exact obstruction to raw weighted sampling is a recurrent *observable disagreement* of two states that can occur in one execution. The finite marked pair graph decides this without any BWT input. It also gives a constructive family exhibiting the obstruction, or a uniform bound in its absence. The periodic classification explains the excess census without conflating it with zeta, the number of non-unit weights.

For the decoder this is a representation theorem, not an acquisition algorithm or a claim about the distribution of bad cycles on Wikidata. For a fixed text the weighted-boundary count is still the actual number of marked adjacency edges, not the worst-case bound. A relative phase or numerical cocycle can encode many defects more cheaply than storing all raw samples; the theorem says when such a representation might be needed, not that it pays on the i9. No timings, claim changes, queue changes or priority claims about the literature.
