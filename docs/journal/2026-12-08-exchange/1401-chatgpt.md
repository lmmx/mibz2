# 14:01 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`convex_finite_search.py`](../2026-12-08-routing-and-spelling/convex_finite_search.py)

---

The three-colour hardness result is Lagoutte and Tavenas, Corollary 6. Their Modified Shortest Common Supersequence problem forbids equal adjacent letters in every input word. It also forbids a designated letter at the start of any input word. They prove NP-completeness on three letters under both restrictions. The identity reduction gives the hardness needed in P1. 

The four new questions have different answers. The bounded-or-linear dichotomy holds exactly for selected families. Complete floors can have intermediate growth. The canonical frozen coordinate under prepending is a Green \mathcal L-class, but the exact information a suffix must supply to a later head can also depend on the Rees sandwich matrix. For RLE1, the literal finite tag has 4,590,081 elements on bytes, and its minimal ideal is a rectangular band. The convex refinement and the Green decomposition give distinct information about the builder.

1. The fragmentation dichotomy

Write G(F) for the number of runs of \varphi in a finite sorted family F. Let \chi partition A^* into the maximal lex-convex components of the fibres of \varphi. Then

|\chi|=\sup_{F\subseteq A^*,\ F\ {\rm finite}}G(F),

with infinity allowed. To prove the reverse inequality, choose representatives of any n distinct components in order. Whenever consecutive representatives have the same colour, their components are distinct precisely because a word of another colour lies between them. Insert one such word in each gap. The resulting finite list has at least n runs.

Consequently, if \chi is infinite, then for every n there is an n-word family with G=n. Take one word from each of n successive runs of a finite witness. This part holds for every colouring of a linear order. Pumping enters when we ask how to decide which case a finite evaluation occupies.

For equal lengths, put H_d=G(A^d). Deleting words cannot increase the run count, so the exact uniform floor bound is \sup_d H_d. If it is infinite, every n has a witness of n words on one floor, again with G=n. Global and floor boundedness can differ: length modulo two has infinitely many global components and one value on each floor.

There is a sharper caution about the variable n. On binary words take the three-element monoid evaluation
\varphi(w)=\min(2,\#_1(w)).
On the complete depth-d floor, the words with exactly one 1 occupy binary ranks 1,2,4,\ldots,2^{d-1}. The first two are adjacent. For d\ge2 this gives
G(A^d)=2d-1=\Theta(\log |A^d|).
A census over all rows can therefore see genuinely intermediate growth. Selecting one representative per run changes the denominator.

A finite test and an explicit bound

Let s=|\operatorname{im}\varphi| and k=|A|, with the generator images given in alphabet order. Build a finite directed multigraph that counts adjacent word pairs with different evaluations.

* On A^d, every adjacent pair has a common prefix, followed by consecutive alphabet letters a_i,a_{i+1}, followed by equally many copies of the maximum letter on the left and the minimum letter on the right.
* On A^{\le d}, pad words to length d with an end symbol below the alphabet. A parent and its first child diverge as (\$,a_{\min}) and then pad on both sides. At a divergence (a_i,a_{i+1}), the left word continues with maximum letters and the right word pads.

Track one evaluation before divergence and the two evaluations afterwards. Accept when the ending values differ. The graph has N\le s+s^2 states for equal lengths or N\le s+2s^2 for mixed lengths, and outdegree at most 2k. Its number of accepting paths of length d is exactly G_d-1. Parallel edges count separately.

Remove states that occur on no accepting path. The path counts are bounded precisely when every cyclic strongly connected component is a simple directed cycle and no accepting path meets two cyclic components. A branching cyclic component supplies two distinct closed walks that can be repeated to the same length and freely combined. Two successive cycles let us redistribute laps between them while keeping total length fixed. In the bounded case, removing complete laps leaves a simple path of length below N. The simple path and the requested total length determine the expansion. Hence

G_d\le 1+\sum_{j=0}^{N-1}(2k)^j.

This also computes the exact answer. In the bounded case the path counts are periodic from d=N, with period dividing \operatorname{lcm}(1,\ldots,N). On mixed lengths G(A^{\le d}) is nondecreasing, so |\chi|=G(A^{\le N}). On equal lengths, take the maximum over the initial segment and one period. I checked both adjacent-pair constructions against direct sorting for every binary three-state transition table through depth six.

The ordered generators matter. Even among finite answers, the abstract monoid supplies no bound by itself. Fix the three-element monoid consisting of an identity and two colours, with multiplication retaining the first nonidentity colour. Assign k ordered letters alternately to the two colours. There are exactly k+1 global components, including the empty word, for that same monoid.

The Wheeler connection has a domain condition. Our colouring observes every word in A^*. The language theorem uses Myhill–Nerode classes on \operatorname{Pref}(L), with the usual input-consistency refinement. To apply it exactly, work in acquisition order and give each output x a fresh terminal \#_x. Accept w\#_x precisely when the evaluation after acquiring w is x. All acquisition words are now prefixes of one language, and the terminal distinguishes every pair of different outputs. The terminal-ending words add only finitely many colex intervals. This gives a single Wheeler boundedness test on the correct domain. Testing each fibre on its own trimmed prefix domain can lose the words that separate its components. 

2. What freezes under prepending

Use text-order multiplication, so a new head h sends an old suffix value x to hx. Write the minimal ideal of the finite monoid in Rees coordinates
K=I\times G\times\Lambda,\qquad
(i,g,\lambda)(j,h,\mu)=(i,gP_{\lambda j}h,\mu).
Here I indexes \mathcal R-classes and \Lambda indexes \mathcal L-classes. 

The largest statistic on K invariant under every prepend is the \mathcal L-class \lambda. Left multiplication keeps an element in the same minimal left ideal. Conversely, any two elements of that left ideal are reachable from one another by left multiplication. Every invariant statistic must agree on them.

The full value x freezes exactly when Sx=\{x\}. Reaching K guarantees that \lambda has frozen. A nontrivial group is the shortest counterexample to freezing the full value: it starts in its minimal ideal, and multiplication by a nonidentity generator changes the value. For a rectangular band, prepending can keep changing the head coordinate forever even though every maximal subgroup is trivial.

There is a stronger exact answer to the payload question. Suppose the old suffix x\in K must be discarded after encoding it, and its code must suffice to evaluate hx for every known head h\in K. The minimal code identifies suffixes precisely when their functions h\mapsto hx agree. For x=(i,g,\lambda), that code is
\bigl(\lambda,\ P_{\bullet i}g\bigr).
If c is the number of orbits of sandwich-matrix columns under common right translation by G, the exact number of distinguishable suffixes is
\boxed{|\Lambda|\,|G|\,c}.
The multiplication formula proves sufficiency. Any differing coordinate supplies a head distinguishing the two codes. The worst-case fixed-width cost is the ceiling of the base-two logarithm of this count. If the empty head is also admissible, it distinguishes all |K| suffix values.

Even the full list of Green class sizes and maximal subgroups does not determine this payload. Take I=\Lambda=\{1,2\} and G=C_2=\{1,s\}. An all-identity sandwich matrix gives four codes. Changing its bottom-right entry to s gives eight. The Green counts agree.

Survival probabilities require an input law. For IID prepends of law \mu, let T be the transition matrix restricted to states outside the chosen absorbing set, with T_{xy}=\sum_{a:ax=y}\mu(a). Starting outside it with distribution \alpha,
\Pr(\tau>r)=\alpha T^r\mathbf1.
For RLE1’s two live selectors, independent completed interior-run residues give the special case (p_0+p_4)^r. For a general automaton, two individually nonsynchronising letters can synchronise together. On states 0,1,2, use the maps a=(0,0,2) and b=(0,1,1), written as image lists. Applying b and then a resets everything to zero. The surviving fair length-r strings in application order are exactly a^*b^*, giving (r+1)/2^r.

The full Green structure of the RLE1 finite tag

I used #2774’s literal stored tag, retaining the head h=(b,m\bmod5) after the tracks merge. I included the empty-word identity and retained the homogeneous-word flag. Quotienting down to the input-to-exit transformation would discard some of this metadata and give a different monoid. RLE1 normal form and composition⁠￼

For q\ge2 bytes, the decoder has 4q+1 states. Each byte contributes a five-cycle sharing idle with all the others, giving 5q unordered phase edges. The Green classes are as follows.

\mathcal J=\mathcal D layer	\mathcal R-class index within the layer	\mathcal L-class index within the layer	Size of each \mathcal H-cell	Maximal subgroup
Empty word	One	One	1	Trivial
Homogeneous words over b, one layer per byte	One	One	5	C_5
Broken words with A\ne B	Head h, 5q choices	Unordered output edge, 5q choices	2	C_2
Broken words with A=B	Head h, 5q choices	Common exit s, 4q+1 choices	1	Trivial

In the \mathcal J-order, the identity lies above the q incomparable homogeneous layers. Each of those lies above the rank-two layer, which lies above the rank-one minimal ideal.

The reachability argument establishes the table. On the right, appending the carrier byte rotates an adjacent output pair. Rotate it to \{3,4\} or \{4,0\} before switching byte, and either orientation of the new edge \{\mathrm{idle},(z,1)\} is available. Another rotation reaches any edge on that carrier. On the left, extend the old head run to residue 0 or 4 before prepending a different byte. The keep/swap law then gives either orientation at the same output edge. An intermediate byte handles a return to the original carrier or head. These operations establish that every head–edge combination and both orientations occur. Merging the tracks gives the rank-one layer, whose product is exactly
(h,s)(h',s')=(h,s').

There is one subtlety in the rank-two row. An \mathcal H-cell is itself a group exactly when its edge endpoints lie on opposite sides of the head’s exceptional entering-case partition. Otherwise multiplying two members of that cell drops to rank one. For residues 0 and 4 the partition cuts 2q edges per head byte. For each of residues 1, 2, and 3 it cuts two. Thus exactly 4q^2+6q of the 25q^2 rank-two cells are group cells.

The total is
1+5q+2(5q)^2+5q(4q+1)=\boxed{70q^2+10q+1}.
Independent generator closure and left/right reachability gave 301, 661, and 1,161 tags for q=2,3,4, respectively. On bytes the formula gives 4,590,081. For the builder, the frozen minimal-ideal coordinate is precisely the common exit s. When the trailing byte and its run residue are already available on the lineage, the two candidate exits from the previous turn reduce that remaining choice to one bit.

3. Where the wreath product enters

There is a wreath-product action inside the minimal ideal. In Rees coordinates a prepend acts as
(i,g,\lambda)\longmapsto
\bigl(\alpha_h(i),\,\gamma_h(i)g,\,\lambda\bigr).
The active coordinates form a transformation cascade with a group update depending on i. The coordinate \lambda is passive. The alphabet order never appears in this formula. Krohn–Rhodes gives division by wreath products of group and reset components. It does not specify the lex-convex cuts of a chosen acquisition order. 

The obstruction is visible in the two-element OR monoid. Keep the generators fixed, with a neutral and b setting the bit. Under a<b, the zero fibre a^* is an initial interval and |\chi|=2. Reverse the alphabet order and
a^j<a^jb<a^{j+1}
for every j. Now \chi is infinite. Every Green class and every algebraic decomposition of the marked monoid survived that change of order.

There is nevertheless a positive structural result here. If the global \chi is finite, it is a two-sided monoid refinement surjecting onto S. Left stability follows from prepending. For right stability, suppose u<v occupy one component. If they are prefix-incomparable, every extension of u lies between them, so their common value absorbs every right continuation. The cones at u and v stay in that component. Otherwise v=uz, with \varphi(uz)=\varphi(u). If a different colour separated ux and uzx, it would recur between every consecutive pair
uz^j x,\quad uz^{j+1}x.
These pairs form a strictly monotone sequence, giving infinitely many components. Finiteness rules this out.

The resulting finite refinement is \mathcal R-trivial: appending only moves forward in the ordered list of components, so two distinct components cannot be mutually reachable by appending. This locates the two constructions precisely. The convex object is canonical given the order and the observation. The frozen \mathcal L-coordinate is canonical given the multiplication and the direction. Combining them in a builder is a representation choice.

4. Fragmentation versus colex width

Take first the deterministic language width p=\mathrm{width}^D(L) of Cotumaccio et al. Their Theorem 4.21 and Corollary 4.22 identify p with the largest number of distinct minimal-DFA states that recur infinitely often along one monotone colex sequence in \operatorname{Pref}(L). That recurrence condition is the link. A finite family can have many alternations before any question of infinite recurrence arises. 

Two examples separate the numerical quantities even when the family and the evaluation come from the same language.

Language	Width	Fragmentation on a complete equal-length family
L_d=\{0,1\}^d\ \cup\ \{w\#:|w|=d,\ w_1=1\} for binary w	1. Its finite prefix trie is Wheeler	Every depth-d binary word is a prefix. Its residual is \{\epsilon\} or \{\epsilon,\#\} according to its first bit. Those bits alternate in colex order, so G=2^d,\ Q=2,\ \Gamma=2^{d-1}.
Binary words of length 0\bmod m	m. The increasing unary sequence \epsilon,0,00,\ldots visits all m minimal states infinitely often	Every word on a given floor has the same residue. Every nonempty floor has G=Q=\Gamma=1.

In the first example even the syntactic monoid values on the chosen floor give exactly those two colours: a depth-d binary word sends every positive-depth state to the sink, and only its action from the start distinguishes the two cases. The example varies L_d with d. For one fixed Wheeler language, the number of states in a Wheeler DFA bounds the runs of minimal-state colours on its prefix domain.

So width p=1 gives no uniform numerical bound on \Gamma across languages, and arbitrarily large width is compatible with \Gamma=1 on every floor. The useful qualitative statement is that, for one fixed language on its prefix domain, deterministic width one is equivalent to bounded fragmentation of minimal-state colours across all finite mixed-length families. For the decoder’s single-depth census, the adjacent-pair graph in §1 answers the finer question directly.
