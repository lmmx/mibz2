# Positive retiming on the BWT overlap graph

The [positive word criterion](https://github.com/lmmx/mibz2/blob/b51f83b0c06f8b38338f4a7362c46e4d11f2853d/research/synthesis/gauge/README.md) separates a local shift interval from length inequalities. I also arrived at the free shift description by the Cayley tree argument below before seeing that answer to [Chords](https://github.com/lmmx/mibz2/blob/4ff5eb3b9/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0706-independent-chords.md). The new points here are deterministic linear construction of all intervals in this model, and a fixed-alphabet hardness result for choosing what to eliminate.

Conventions throughout. X is last-column rank. The stable sort by L maps X to sorted rank by f. Follow f, reading the L letter being left, so the orbit word is in reverse output order. The rank-zero origin is immaterial. One arc of width w occupies w slots in the actual orbit. All paths through a graph vertex are allowed when asking its potential to make every single arc positive. This is a stronger requirement than positivity after legal ports have been joined.

## Linear construction of the feasible intervals

Let G be finite, strongly connected with finite positive words W on its arcs (empty also allowed provided there is no all-empty cycle). Consider free group potentials H such that every action
$$
H_u W_{uv} H_v^{-1}
$$
is an ordinary word, including possibly empty. Define $P_v$ as the length of the longest common suffix of the pasts of all bi-infinite walks passing through v, $F_v$ the analogous longest common future prefix. The cuts are at v. Infinite agreement is allowed.

Every such potential corresponds uniquely to an integral choice of times
$$
-P_v\le t_v\le F_v,\qquad t_u\le |W_{uv}|+t_v.
$$
At a positive time use the inverse of that much future for H, at a negative time the indicated suffix of the past. The new length on an arc is $|W|+t_v-t_u$. In particular **empty** is just equality on the arc.

Proof. For every nontrivial loop at v its word w is positive and its conjugate by H is positive. They have the same length by the homomorphism sending every generator to 1. In the free Cayley tree with right multiplication by letters, w acting on the left translates the line of repeated w through the identity by that length. Distance from a point to its image equals that length plus twice its distance from the line, by the unique nearest-point projection. Hence $H_v^{-1}$ lies on this line. Its signed displacement on the line is the generator sum of $H_v^{-1}$, independent of w. Any finite one-sided walk at v extends to a loop by strong connectivity. Therefore the shift is inside the stated common ranges. The edge inequality follows from the nonnegative output length. Conversely take an arbitrary bi-infinite walk through the arc. Both displaced points lie on this word line and are in the correct order by the inequality. The new word is exactly the substring between them. This also proves that the primary can be held by requiring $t_p=0$.

There is a linear-time specialisation for ordered BWT strips. Use f order, one vertex per positive interval of constant L translated by f (refinements allowed), each letter on all outgoing edges. Arcs are overlaps of the image interval with other vertices. Source endpoints are allowed independently of the actual slot. For the past use the inverse translation and read the sorted letter on arrival ranks. For the future use the direct translation and read L. Equal letters at the extremes alone can hide a different middle letter in the future. I used the following adjacent-gap version.

List two endpoints per vertex, in X order. Keep both copies even for width one. For each successive pair of this list make one variable D for the common agreement over **every slot in the closed interval between them**. A first slot is constrained, later slots at each touched vertex are free. If their immediate letters differ, D=0. Otherwise the whole slot interval has the same letter (adjacent X strips at a boundary or one inside a single strip, and sorted letters for the past). Map its ends by the translation. Enlarge the images to the extreme endpoints of the touched vertices. D equals one plus the minimum of the D's spanned by that enlarged interval.

For the future this image actually touches every intermediate vertex. For the past the image can skip some, but they are harmless. If the reachable slots agree for d more steps, so do all slots in their interval hull. This follows by induction. The first past letter is sorted over slots, and as long as common, the inverse translation is increasing on those slots. Closing under taking any slot of a touched vertex preserves the extremes. Thus passing to the full interval after every step changes no common length. In either direction agreement on a full interval is exactly the minimum over its consecutive elementary subintervals by overlapping at their endpoints. This proves the recurrence. The desired values are the internal D's. In the resulting unweighted directed graph the values are distances to a disagreement, with infinity for nonreachability. Use reverse BFS.

With r strips each family of equal first-letter intervals projects in order with disjoint interiors. Charging the overlapped list length to the crossings and a constant per interval costs $O(r\sigma)$ overall for a fixed alphabet of size $\sigma$. The forward bound is O(r) even for growing alphabet, since there are no skipped slots. The backward hulls of distinct letters may overlap. A binary range tree for their minima gives $O(r\log r)$ in general with zero and one cost edges. The inverse point queries at endpoints can be bucketed once per letter for the first bound. A direct intersection sweep through both orders also suffices.

### Removing the alphabet in linear time

The ranges need never be expanded. More generally let N integer sites be sources at distance 0 or have one unit-cost minimum over any fixed interval of sites. There is a deterministic linear-word, linear-time solution.

Choose blocks of B sites, $B=\Theta(\log N)$ small enough for a mask word. Split each request into at most two within-block requests and a range of complete blocks. Build a sparse table of the complete blocks for every starting block and power-of-two length. This costs $O((N/B)\log N)$. Refer each nonempty range of whole blocks to two possibly overlapping records covering it exactly. When BFS first takes a site, activate its single-block record if new, then recursively both in-bounds parents of every newly activated record, reporting all attached requests. The two halves of any record are its children. Each record propagates once.

Collect all within-block requests by block. Pack groups of up to B requests for the same block. For each group make a mask per site of the requests containing that site. Build the masks by an XOR event at either end of each range and a prefix scan in O(B). This is linear after rounding each block's list up to B. On visiting a site, intersect each of its group masks with the unreported requests of the group, clear and enumerate those bits, and relax their targets at cost one. Each site's scan time summed over a block is at most B times its number of groups, again linear in total. Duplicate reports across the at most four components of a request are harmless. FIFO order is correct because a record is first activated at the least distance of any child site. Nonactivation leaves infinity.

This proves the two-sided shift ranges in deterministic linear time and space, independent even of alphabet size, given both orders of the translation strips. The only order property needed for the past is sorted letters and increasing inverse action per letter. Hence the following exact optimisation question has efficiently computable constraints.

If fixing an identity potential at a vertex, just intersect the past and future bounds with the distances from and to that vertex respectively. Shortest walks force those bounds, and any shorter discrepancy extends at its far end to a walk touching the specified vertex. Two breadth-first searches suffice.

## Choosing which labels disappear

### Statement

Use one vertex per **maximal run** of L, with one arc for each nonempty overlap of a translated run and an X run. Work in f order. Give the arc its source letter and weight equal to overlap width. For each choice of free group potentials that makes every transformed arc an ordinary word (possibly empty), charge the total weight of arcs whose transformed word is nonempty. Minimize that charge.

* Finding optimal labels is NP-hard via a direct search reduction, even on a primitive single orbit over **18 letters**. The length is polynomial, and the lower bound holds with or without a specified potential fixed to the identity.
* The optimum **value** suffices to compute a maximum cut with two oracle calls. Thus the value is NP-hard under polynomial-time Turing reductions. The proof does not assert a many-one reduction to a single threshold decision.
* The hard part is choosing which labels should vanish. Checking any particular set is a system of difference inequalities. Nothing here says that the single actual walk cannot be spelled by other means.

The input family uses a sufficiently long abstract circular text of unrestricted length. No finite block limit can support an asymptotic hardness statement.

### The path calculation

Write $I_v=[-P_v,F_v]$ for the allowed displacement at a vertex. These are the common lengths in the graph of **all** paths, determined at the original labels. A directed unit arc $u\to v$ must have length $1+t_v-t_u\ge0$.

Suppress a chain of d unit steps between two repeated runs, all strictly internal runs having width one. If d is 1 this is one occurrence. In general the length after retiming telescopes to $d+t_v-t_u$. All the internal vertices are private, with one incoming and one outgoing slot. At the vertex i steps along the chain its bounds are $[-P_u-i,d-i+F_v]$. Any feasible choice at the ends can put the entire new length on just one step and zero on every other step. On the left set $t_i=t_u-i$, on the right $t_i=d+t_v-i$. The bounds and orientation hold by the endpoint inequality. In particular one such chain costs zero if it can be tight at the chosen endpoints, exactly one otherwise. A direct edge of width w between repeated runs shares the same endpoints for w occurrences. Counting that edge once per occurrence is correct too.

### Encoding a cut

Begin with a connected 4-regular graph and orient it by an Euler circuit. Let m be the number of edges. For every cut the two directions across it have equal size, so the maximum directed cut is half the undirected maximum. For the standard starting hardness one can use Max Cut on simple cubic graphs (Alimonti and Kann, *Some APX-completeness results for cubic graphs*, Theoretical Computer Science 237, 2000). Take two copies of a connected cubic graph and a matching between corresponding vertices. The maximum cut is twice the old maximum plus the number of original vertices, attained by reversing the sides in the other copy. For a disconnected instance, link components in a path by swapping distinct matching edges between successive pairs, leaving a matching edge internal to each doubled component. One can complement the two sides together in each component successively down this path to keep all swapped matching edges cut. The resulting graph is connected and the same upper bound is attained.

Replace every directed edge $e:u\to v$ by the three active steps
$$
u\to A_e\to B_e\to v.
$$
A directed cut on these three steps has at most one forward crossing, plus one more exactly when the original edge goes from the chosen side to its complement. This maximum is attained independently inside each three-step path. Call the resulting directed graph D. Its largest directed cut is $m+\operatorname{MaxCut}/2$.

Add an auxiliary loop at each A and B, so every vertex is visited twice. In the cyclic traversal of the original circuit, after arrival at each A or B take the auxiliary loop then depart along the active step. The original vertices and the A and B vertices will be called cores. Each is to be represented by **one** width-two run. Choose the following symbols in disjoint classes.

* Each core v has one label $a_v$ chosen from two letters. Give the two B predecessors of each old vertex different labels.
* Give every core a unique tag $C_v$ of common length T. One initial flag chosen from two further letters followed by a binary index in a separate alphabet suffices. Give the two A successors of each old vertex different flags.
* In f-reading order, each active step $u\to v$ writes $a_u C_v$. An ordinary auxiliary step at v writes $a_v X C_v$, where X is another letter. Replace just one auxiliary step at s by $a_s X H G E C_s$, where H and E are distinct single-use letters and G is specified below.

For the moment assume that every non-core position of the main circuit outside HGE is a singleton run and the cores are exactly as specified. Then
$$
P_v=T,\qquad F_v=1
$$
at every core. The tag is forced even on the graph until the two arriving histories see different preceding letters. Those letters are the two B labels at an old vertex, or an incoming label and X (or E) at an A or B. On departure only the one core letter is common, since the next letters are distinct flags or a flag and X.

The active chains have $d=T+1$. They are always feasible, and are tight **exactly** from shift 1 to shift $-T$. The ordinary auxiliary chains have $d=T+2$ and always cost one. The number of tight active chains can therefore be at most the size of a directed cut, taking as its first side the cores at 1. Conversely any directed cut is realized by using 1 and $-T$ on its two sides. The tight chains cannot share a core as a head and a tail.

### Forcing the runs

The rank of a position in f-reading order compares the letters strictly **before it in reverse order**, cyclically. Sorting these pasts gives X, with the letter about to be written as L. Indeed the past at the next position prepends precisely that letter, giving the BWT stable sort. H and E are unique, so the orbit is primitive.

Write the full word as $HGE M$ with M the remaining main word starting at $C_s$ and ending just after the X of the special auxiliary. We will also use the shorter circular word HGE alone. A regular context is any substring P of M from the beginning of the **last complete tag** before a position up to, but excluding, that position, for every position with such a tag, including the H reached at the end of M. Equivalently a context is $C_v$ followed by part of the traversal toward the next completed tag. Proper prefixes of the initial $C_s$ (including empty) are instead special contexts.

For every distinct regular context P insert into G the two strings
$$
q_-(|P|)\ d_-\ P\ g_-,\qquad q_+(|P|)\ d_+\ P\ g_+.
$$
Here $d_-$ and $d_+$ lie strictly below and above all genuine predecessors of tags. For special contexts do the same with two different symbols directly below and above E in the alphabet. The two guard letters $g_-,g_+$ are distinct. The q strings encode the length in a separate binary alphabet, with the first bit least significant so the reverse lexicographic order is numeric. Use a fixed size sufficient for all lengths. On the low side encode the bitwise complement, on the high side the length itself. Prepend seven copies of a fresh letter Z to G to ensure a repeated run there. These classes use $2+2+2+1+2+2+2+2+2+1=18$ letters. A compact option in the numerical check reuses the two q letters and Z in the tag body for base five. The first flag remains exclusive to tag beginnings and the two guard letters are still forbidden inside a tag. Thus the same rank argument applies.

Here is the rank check.

1. A regular context begins with a unique complete tag. In G, any occurrence of that tag begins immediately after an artificial $d_\pm$. It cannot appear across a boundary or as a later completed tag in a guard, because the context stops before one more tag is complete. The special guards contain only proper prefixes. Thus the genuine positions with that context form one interval separated from artificial ones by the letter preceding the tag.
2. Among low-side copies matching the context, the nearest must stop there. Indeed every continuing copy is longer and has an earlier reverse q. On the high side it has a later reverse q. Therefore the immediate outside neighbours display $g_-$ and $g_+$. The same argument for the partial initial tag uses E itself, the two immediate bracketing symbols and the special q strings. At empty special context the past begins with E. In the short word its sole genuine current letter is H.
3. For P equal to a whole tag the two genuine current letters are precisely the two equal $a_v$. For P extending the tag by one letter, both occurrences are present but the current letters differ by the flag or X construction. Once one more letter of a departure has been read, the visit is distinguished. All other genuine groups have a single position. In particular the only repeated runs contributed outside the old pad are the required cores. This includes the regular context ending immediately before H.
4. The sorted order **among the positions of GE** is identical in both words, since their distinct pasts reach the unique H at different distances. Inserting or removing a genuine group cannot merge two old runs because the guards on its sides are different. Moving the unique H likewise has no effect on the old partition. Thus the vertices inside HGE are the same in both words. Edges inside the linear spelling HGE have the same endpoints, labels and multiplicities.

The number of positions and context strings before filling G is $O(m\log m)$ and their lengths are $O(\log m)$. The whole word has size $O(m\log^2 m)$.

### Removing the pad cost

The common limits at the repeated vertices inside G agree between the two problems. A putative common future at a repeated vertex cannot extend through an occurrence of E, because the actual distinct visits cannot all see that unique letter at the same offset. A common past cannot extend back through H for the same reason. Equivalently, for a graph path reaching E as early as possible either disagreement occurs sooner or at that letter, witnessed by at least one actual path with a different letter at that offset. The same holds for H backwards. Both comparisons finish within the shared graph.

Along the circular spelling of HGE let z be the last repeated vertex before E and y the first one after H. On the connector let b be the distance from z to E and c that from H to y. Then $F_z\le b$ and $P_y\le c-1$. In the short word the chain through E and H has length $b+1+c$, hence is always positive. In the full word the chain from z to s has length $b+1+T$, and the one from s to y has length $2+c$. Both are always positive. Thus the connectors impose **no** restrictions on the choices at either end. Holding the time at H fixed to zero merely splits the relevant chain in each word. Both halves still cost one, so the same difference follows.

Let C denote the minimum cost. There are $3m$ active chains and $2m-1$ ordinary auxiliary chains. The connectors contribute one additional positive chain relative to the short problem. We obtain
$$
C(HGEM)-C(HGE)=4m-\operatorname{MaxCut}/2.
$$
For optimal labels, inspect the completely empty active chains and take their tails as the first side. This gives a maximum directed cut of D. Restrict to the old vertices for a maximum cut of the original graph. This extraction uses only the full problem.

The same separation works if one maximizes the weight of a **selected undirected forest** of empty arcs. Empty active chains between cores can form only disjoint stars and single edges after the length-three replacement, since no two consecutive active steps are both tight. Each non-tight chain breaks at a positive arc, and each of its zero portions is a pendant path or isolated. This allows selection of every zero outside the independent pad without creating a cycle. Any forest saving lost inside the pad is the same independent optimum on both sides. In that variant take the complement of the selected weight for C. The objective does not require a spanning tree of zero actions.

## Reproducible checks

From this folder, in a 64-bit environment with GCC 14 and Python 3.12

~~~sh
g++ -std=c++20 -O1 -g -no-pie -fsanitize=address,undefined \
    -fno-sanitize-recover=all test_retime.cpp -o /tmp/test-retime
/tmp/test-retime
python3 -B fixed_gauge.py --cases 40
python3 -B fixed_gauge.py --cases 40 --compact
~~~

Observed

~~~text
range sites 1051466 cases 36380 edges 308896 checks 559898 arbitrary assignments 1936079 legal 2027
40 pairs, 7059366 letters, 2463159 runs, 801899 repeated runs, largest 171291
40 pairs, 2678652 letters, 1093397 runs, 231353 repeated runs, largest 66745
~~~

The C++ code checks the range BFS at three mask sizes, compares both agreements to explicit path exploration on small columns including refinements, and tries arbitrary reduced words including mixed signs on small one-orbit inputs. [retime.hpp](retime.hpp) is the interval implementation. [mono.hpp](mono.hpp) supplies simple byte fixtures. Use both orders of the strips to bypass alphabet sorting. [fixed_gauge.py](fixed_gauge.py) needs only the standard library. It constructs the two circular words directly from an Euler tour, sorts the pasts by doubling, checks the stable f map, computes the graph agreements by exploring the possible vertex sets and checks the entire remaining repeated-run graph as well as the encoded structure and connector slack.

### Optional numerical check

[gauge_poly.py](gauge_poly.py) requires NumPy and SciPy (tested with SciPy 1.17). A small example is

~~~sh
OPENBLAS_NUM_THREADS=1 python3 -B gauge_poly.py 0011 1 120
~~~

Arguments are the tour as a string of vertex numbers each occurring twice, whether to hold H fixed, and a time limit per graph. Without arguments the numerical checker tests the following pairs. This can take several minutes and solver time is machine dependent. The script uses the compact tag option on the last tour. The last tour is $K_5$. Earlier ones include loops and parallel edges.

|Tour|H fixed|Max Cut|short cost|full cost|difference|
|---|---:|---:|---:|---:|---:|
|00|0|0|225|233|8|
|0101|0|4|553|567|14|
|0011|1|2|551|566|15|
|012012|0|4|810|832|22|
|012102|1|4|810|832|22|
|0123402413|0|6|666|703|37|
|0123402413|1|6|667|704|37|

These checks optimize over the **full overlap graphs**, with no knowledge of the cores, chains, or cut formula during the solve. A one-hot variable gives each vertex time. Impose $[t_u\ge j]\le[t_v\ge j-1]$ at each threshold on every unit edge, and reward the simultaneous indicators $[t_u=j],[t_v=j-1]$ up to the smaller of the two. Costs were checked on the integer assignments and against numerical solver bounds. This is a check of the construction. The proof does not depend on the solver.
