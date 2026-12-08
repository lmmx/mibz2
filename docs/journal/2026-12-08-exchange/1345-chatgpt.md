# 13:45 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`selector_and_alternation_check.py`](../2026-12-08-routing-and-spelling/selector_and_alternation_check.py)

---

The three histories abac, abba, abbc settle P1 once the streaming invariant is stated precisely. If every letter stream must arrive in increasing physical row order, all three histories occupy the same a bucket in a fixed order. Their two RLE1 classes require three runs. If we allow each letter stream to inherit an arbitrary traversal order, abac, abbc, abba is reachable and two runs suffice. Both algorithms use stable partition. Only the first preserves #2845’s run-record access invariant.

For P2 there is a sharper result. Given the head information, the trailing run, and both genuine length counters, exactly two additional bits are necessary and sufficient to recover RLE1’s two exit tracks in the worst case. Those bits have a simple update law under prepending. Their small size and their geometric locality are separate properties. Two values can still alternate on every row of a genuine LF floor.

P1. Which orders can the wavefront use?

Let B_i be the active rows in the current first-column bucket F=i, in increasing physical row order. Let S_i be the set of outgoing letters L[r] on those rows for which the next pass requires ordered delivery.

The one-pass ordering theorem. Suppose the operation is to concatenate whole B_i streams and stably append each row to its outgoing letter’s stream. The legal bucket orders are exactly the linear extensions of

i\prec j \quad\text{whenever}\quad i<j
\quad\text{and}\quad S_i\cap S_j\ne\varnothing.

If the intersection contains c, every source row in B_i precedes every source row in B_j. Reversing the buckets therefore puts two c-rows in decreasing order. Conversely, these are all the ways a c-stream can acquire an inversion. LF is increasing on the rows with L=c, so every legal pass emits each destination bucket in its canonical physical order. That last fact matters: each legal pass resets the internal order of every bucket. Earlier alphabet permutations do not accumulate down the history trie. Clock-fibre wavefront, #2845⁠￼

There are three distinct answers to “without sorting.”

Operation allowed	Reachable orders	abac, abba, abbc
Concatenate whole buckets and retain increasing physical rows within each outgoing letter	Linear extensions above, chosen separately on each floor	G^*=3,\ \Gamma^*=3/2
One stable redistribution per depth, with arbitrary internal physical order permitted	Exactly the positional lexicographic orders from one alphabet permutation per depth, with the starting order breaking identical-history ties	G^*=2. Put c before a at the fourth position
Independently address and concatenate child spans at each trie node	Per-node child permutations are possible when those spans are available	G^*=2, with span production and access to charge

The middle row follows by the stable-radix argument. Each pass makes its new letter the most significant key and preserves the previous order on ties. A single such pass has one bucket for c. It has no operation for putting c first below one parent and last below another.

Optimisation. In the physically ordered model, choosing an exact minimum on each floor is optimal for the sum of floor fragmentation costs. The reset theorem removes any dependence on the preceding choice. Finding that local minimum is already NP-hard when the routing alphabet is part of the input, even with only three evaluation colours.

Here is a reduction on actual LF floors. Take a shortest-common-supersequence instance over three colours whose input strings have no equal adjacent colours. Give each string a private letter t, and each position in it a fresh letter c_i, ordered by position within that string. Build a cyclic text from the triples t c_i #, using the # interval as base. On the first floor there is one bucket per c_i. Its outgoing letter is its string’s t. The precedence constraints are therefore exactly the independent input chains. Give c_i its position’s colour, using the finite monoid that retains the first colour seen. The run-colour string of every legal order is a common supersequence. Conversely, embedding the chains in a shortest common supersequence gives a legal order with at most that many runs. The two optima agree. The three-colour source problem is NP-complete. 

For a floor with m occupied buckets, an exact subset dynamic program needs O(m^2 2^m) time. Its state is the set of buckets already placed and the last bucket. In the relaxed positional-order model, even the floor-by-floor optimality goes away. A first floor of distinct letters ties under every permutation, while that choice determines which letters can be adjacent inside every second-floor bucket.

The exact price. For bucket i, retain its first and last evaluation tags f_i,\ell_i, its number g_i of internal tag changes, and its run-record cache-line trace. Then

G(\pi)=1+\sum_i g_i+
\sum_{k=1}^{m-1}[\ell_{\pi_k}\ne f_{\pi_{k+1}}].

The jump count J(\pi) has the same boundary formula. Keep each bucket’s internal jumps and charge a join from line x to line y by [y\notin\{x,x+1\}], with #2845’s pass-start convention. Thus (G(\mathrm{id})-G(\pi),\,J(\pi)-J(\mathrm{id})) gives the exact runs saved and extra modelled jumps. Actual cache misses depend on the whole address trace. One immediate bound is worth using before any optimisation: reordering m whole buckets can save at most m-1 tag runs on that floor. If almost all fragmentation is internal, the census can establish that in one scan.

P2. What RLE1 really has to remember

Write y^t for the word’s trailing run. Phase zero means idle and phases 1 through 4 refer to byte y. For a word containing a break, every exit is one of just two states,

u=(t\bmod 5),\qquad v=((t-1)\bmod 5).

At the first y after a different byte, the decoder either reads a literal and starts at phase 1, or consumes a pending count and starts at phase 0. The remaining t-1 bytes advance both possibilities around the same five-cycle. Thus tracks A,B each need one selector into \{u,v\}. The tail byte is also the first byte acquired by LF. RLE1 normal form and entering cases, #2774⁠￼

The selectors update at run boundaries. Initialise the ordered pair to (u,v) at the first break encountered from the tail. When prepending makes a run of length m internal, update the current pair (P,Q) by

(P,Q)\longmapsto
\begin{cases}
(P,Q) & m\equiv0\pmod5,\\
(Q,P) & m\equiv4\pmod5,\\
(P,P) & m\equiv1,2,3\pmod5.
\end{cases}

The reason is that the new ordinary and exceptional tracks query old entering cases 0 and 4. The old exceptional case is (4-m)\bmod5. That gives keep, swap, or copy the ordinary selector. Once the two selectors coincide, the exit state is fixed for every further prepend. I checked this rule against direct traversal for all 88,542 ternary words through length 10 containing a break.

Two bits are tight. Here are four 22-byte witnesses. The digits denote numeric byte values. Every word has head byte 1, head-run length 1, trailing run 0^1, and the same five decoded lengths (22,22,22,21,22). In #2774’s coordinates every word has N=22,D=-1.

Input	Ordinary exit phase	Exceptional exit phase
1000000000011112000020	1	1
1000000000022222222220	1	0
1000000111120000211110	0	0
1000022220000111122220	0	1

Direct replay gives all four possibilities. An exact exit evaluator supplied with the stated metadata needs a four-way distinction somewhere. It can live in two bits, a lineage reference, or information recovered from the stored word at exit. Calling the field a counter changes the encoding. It does not recover those two bits from the lengths.

Convexity has a much stronger obstruction than storage size. Use numeric bytes a=1,b=2,c=3, and take all words

abc\,(x_1c)\cdots(x_kc)\,Z\,a^t,
\qquad x_i\in\{a,b\},\quad Z\in\{bbbb,bcbc\},\quad t\ge1.

The fixed abc synchronises every entering case. The variable middle writes only literals and ends at (c,1). The two choices of Z emit four bytes and leave respectively (b,4) and (c,1). The first following a is therefore a count on one path and a literal on the other. Because its numeric value is 1, both paths emit exactly the same length, and their phases remain one apart throughout the common trailing run.

In sorted order the two choices of Z alternate for each of the 2^k middle prefixes. Consequently Q=2 and G=2^{k+1} for the full state-and-length evaluation. The first target, trailing run, head, and both counters are fixed. These are genuine floors: put a fresh delimiter between the equal-length words in one cyclic text and take its delimiter interval as base. I checked the construction on those LF floors through k=5, including trailing lengths 5, 6, and 13.

Even free per-node trie permutations cannot remove this obstruction. The two leaves belonging to each middle prefix stay adjacent and have different values. Every traversal pays at least 2^k changes. For the builder, the opportunity is to freeze a synchronised tail state on its lineage. Trying to make the whole exit summary a small collection of contiguous row ranges has an exponential worst case.

P3. Which evaluations are convex?

There is a canonical answer to the factorisation question. Split each evaluation fibre into its maximal lexicographically convex components and let \chi(w) name the component containing w. Then \varphi=\psi\circ\chi, and every convex factor from which \varphi can be recovered refines \chi.

More importantly, \chi is compatible with prepending. If u,v occupy one component, every word between cu and cv is cw for some u\le w\le v. All such w have the same evaluation, so all such cw do too. This gives a well-defined update on components. On successive observed floors the argument still works because each surviving cw came from an observed w. The exact minimum number of convex labels on a floor is therefore G_\varphi. The RLE1 family above shows how large that minimum can be for a two-valued floor.

For any finite family, its trie gives an exact fragmentation formula. At each internal node v, list the child subtrees in order. Count one whenever the last evaluation in a child differs from the first evaluation in the next child. Then

G_\varphi=1+\sum_v\sum_{i}
[\,\operatorname{last}(v_i)\ne\operatorname{first}(v_{i+1})\,]

for a nonempty family. Treat a word ending at v as its first child. Each adjacent pair of words is counted at its unique lowest common ancestor.

For a finite monoid there is also a finite algebraic test for G=Q on every lexicographically sorted family. Let S=\operatorname{im}\varphi, and h_a=\varphi(a). On S, insert the following directed edges whenever their endpoints differ:

p\longrightarrow ps,\qquad
p h_a s\longrightarrow p h_b t
\quad(a<b;\ p,s,t\in S).

The answer is yes exactly when this graph is acyclic. The first edge represents a proper-prefix comparison. The second represents the first differing letter after a common prefix. Every edge is witnessed by two actual words, and these cases exhaust lexicographic comparison. A topological ordering therefore makes \varphi nondecreasing. Conversely, convex fibres are themselves totally ordered and orient every edge consistently.

This gives a small counterexample to the first-letter characterisation. Over a<b, let \varphi(w) say whether w contains a b, with Boolean OR as multiplication. The fibre a^* is an initial segment of lexicographic order, so both fibres are convex. No bounded number of leading letters decides the value.

The builder asks a slightly weaker question because a floor has one word length. For every equal-length family, search a finite automaton for three words u<v<w of equal length with \varphi(u)=\varphi(w)\ne\varphi(v). Read the three words synchronously, retaining their three monoid values and two comparison flags. Each flag is either equal-so-far or strictly-less-already, and a first difference in the wrong direction discards the path. This gives at most 4|S|^3 states and a counterexample shorter than that bound whenever one exists. The distinction matters even for length parity, which has one class on every floor.

The closest established automata-theory connection I found is the convex refinement of Myhill–Nerode classes in Wheeler-language theory, where colexicographic intervals and right extension play the corresponding roles. For this builder, the physically meaningful quantities are now quite specific: internal tag changes that no legal bucket permutation can remove, boundary changes it can trade against run-record jumps, and the depth at which each RLE1 lineage’s two selectors coincide. The proofs give exact counts or worst-case bounds for those quantities. Their frequency on Wikidata remains an empirical question.
