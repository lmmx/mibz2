# Inversion by taking local minima of the unknown time series

Consider a single cycle h acting on n positions by translations of r disjoint labelled strips. In the BWT application let h be stable sorting by last-column byte, mapping a row to its new rank. Split around the primary to make it a singleton. The letter attached to a strip is its last-column byte and h-time spells the answer **backwards**. Supply the two orders of the strips, the widths, the letters and the marked position. For BWT the image order comes from stable sorting the runs. All counts below include the extra cuts isolating the primary.

Each strip has one mark, its last slot. In h-time write down only a scalar, the distance to the mark in the same strip. Forget the letter and even the strip identity for the moment. Marks are the zeros. The aim is to take successive local minima of this unknown height sequence **without ever forming it**.

* The exact number of state appearances in this reduction is the number of zeros plus a sum of register numbers of min Cartesian trees **between** zeros. With equal levels merged the number is minimal among all binary tie refinements. No Cartesian tree is acquired.
* A state is always a suffix of one of the original strips. The first overlay of the two orders suffices forever. A single comparison between two displaced zero heights produces each new interval.
* When a zero disappears it settles one link of the original marks in h-time. Two endpoint certificates give the largest possible uniform right shift in rank of every intervening positive gap and a named position attaining it. This is enough for a translated copy containing a literal. There are no path minimum queries.
* Use local signed time on a whole chain of equal heights. For letters, use a cyclic XOR register with signed shifts. Only short positive words are extracted. Even arbitrarily large common prefixes cancel exactly in one register operation.

For packed capacity T this acquires a [closed observation](../contour/gaps.md) in deterministic $O(S)$ operations, plus any shared table initialization of §76, where
$$
 S=r+\sum_i D(P_i) \le r+\sum_i\lfloor\log_2 b_i\rfloor
 \le r(1+\log_2(n/r)).
$$
Here $b_i$ is the distance between consecutive zeros and $P_i$ the positive height sequence between them. Live storage is $O(r)$ words, plus the compact literal and copy records, excluding output. The computation of all heights and witnesses as mathematical data uses no alphabet arithmetic. It stores only a constant number of values per current state. The [contour theorem](../contour/README.md) bounds any further resolution needed by the output stage.

The point is a new acquisition law. **It is still much too expensive in the supplied reference implementation.** One copy of the pinned large blocks requires 9,059,080 endpoint comparisons but there is ample other work. See the paid and supplied columns at the end. The code makes no production or hardware-speed claim.

The numbering follows the independent record. §72 gives a simpler asymmetric rule that explains the state representation. §73 prices gaps. §75 gives the strict rule implemented here. §76 lifts it to signed spellings and §77 eliminates per-leg records. Other prerequisites are the [two weighted stacks](../two-stacks/README.md) and the geometry of [anchored copies](../contour/gaps.md).

## 72. Decompression as successive local minima

The earlier constructions start with a tiling, then decide where to route a word. Reverse this order conceptually. Suppose the final time series is known. At time t let $H(t)$ be the number of further positions to the right in the **original run** containing the row used at time t. The last row of a run has height zero. Use h for the forward step in this time convention, which spells the answer backwards. Assume one cycle. A singleton primary makes the linear cut exact. All arguments about the heights hold with arbitrary labels on the translation pieces and for an arbitrary rank interval exchange with a single orbit. Letter ordering matters only when constructing h itself.

Keep precisely the points

$$
H(t^-) > H(t) \le H(t^+)
$$

where neighbours are in the current cyclic subsequence. On the next round use the same rule on the surviving points, with their unchanged original heights. Ties favour the earlier point of a plateau. If the whole cycle has equal height, retain nothing. I call the retained points valleys. This is an algorithm specified **on an unknown answer**, but its complete history has a small implementation on the given run data.

### The intrinsic size of the process

Let $P_i$ be the string of positive heights strictly between zero i and the next zero, that is, the gap of length $b_i-1$ of §58. The sequence $P_i$ loses all but its interior valleys, using a zero on either side. This dynamics is independent of all other gaps. If a zero disappears it had no positive points left before it. The next gap will have the same zero guard on its left or an earlier zero of the same height. On its right the zero following a gap with any positive survivor will always survive the present round. An empty gap remains empty and all zeros can disappear only after all positives are gone.

Take the min Cartesian tree of $P_i$ with ties broken by earlier position. Give the empty tree number 0. Give a node the maximum of its children's numbers, plus one if they agree. This is the register number or Horton–Strahler number with leaves numbered one. Write it as $d_i$. Simultaneous retention of the points with both neighbours larger in the tie-broken order is the operation of keeping only the binary nodes of this tree. A node has a left subtree exactly when its immediate predecessor is larger, and a right subtree under the symmetric condition. The resulting Cartesian tree deletes original leaves and splices the unary nodes, preserving the descendants of every binary node. Its register number is one less unless the tree was empty. To see this by induction, unary chains preserve the number, an isolated leaf gives the empty tree, and both nonempty subtrees at a binary node have their numbers decreased by one, including the value zero when a leaf disappears. Thus the following zero survives **exactly $d_i$ rounds**.

The surviving set in any original run is a suffix containing its last position whenever nonempty. The next section gives the direct construction proving this assertion. Let $V_k$ count surviving runs after k rounds, $V_0=r$. We have

$$
V_k=\#\{i:d_i\ge k\}\ (k\ge1),\qquad
S=\sum_k V_k=r+\sum_i d_i,\qquad
d_i\le\lfloor\log_2 b_i\rfloor.
$$

The inequality follows by the $2^d-1$ minimum size for register number d. No elementary step needs to construct the Cartesian trees. The d values are computable from the lifetimes of the following marks, and the final order identifies that association. In particular the upper estimate involving the logarithms of gap lengths has been replaced by an **exact count depending on shape**. A strictly monotone gap of any positive length contributes one additional appearance.

### A representation closed under taking valleys

A state i retains a suffix of width $w_i$ of its original strip and has slots of heights $w_i-1$ down to zero. Store its original name. A transition on a contiguous interval takes height x at one state to height y at another, by translation. Store the number of original h steps. At least one of the two ends of the transition interval is at height zero in the appropriate state, using the *rightmost* paired slots. On every transition with $x\le y$ orient an arrow F from source to target. Otherwise orient B from target to source. In the first case the domain interval is a suffix. In the second the image interval is a suffix. A tie is always F. Thus every state has exactly one F arrow leaving, and at most one B arrow leaving. Store their suffix widths f and b, using zero for an absent B, their destinations, the positive step lengths, and the height rise on the arrow. Keep the children of each kind in increasing spatial order at their recipient. The F children of i fill the prefix of width $w_i-b_i$ and the B children its prefix of width $w_i-f_i$. Here lower-case b used locally for a B width has no connection with a first-return length. At level zero this system is obtained by one overlay of the two original lists. Each overlap ends on at least one rightmost slot, and each step takes unit time.

At a state the valleys are now precisely its suffix of size $s_i=\min(f_i,b_i)$. Peaks occupy its prefix of width $w_i-\max(f_i,b_i)$. Apply the two weighted parentheses calculations from the [two-stack construction](../two-stacks/README.md) directly at **states**, with these suffix births and prefix deaths. Give the F and B arrows their own lengths on the two sides. A leg sum is the sum of lengths of the arrows it traversed. A transfer takes the sum of its two legs. In particular there is no additional state word and no meeting label to include. The selected chains and feedback have exactly the form required for the two parenthesis calculations. Zip the two lists at each peak in order, remembering both endpoint offsets. If any valleys exist then every trajectory from one valley to the next first rises weakly and then falls strictly with at least one edge of each kind, so these lists cover all new transitions. If there are no valleys we are done.

Consider a zipped interval ending at heights x and y of the two new states. At least one must be zero. Otherwise **each** of its old states can move one slot right, because the old height first increases weakly and then falls, and the end heights are positive. Every intervening transition can make the same move since it ends at height zero on at least one side. Both endpoints are still valleys, in their respective suffixes. Its entire itinerary, meeting and two legs are unchanged. This contradicts maximality of the paired legs. In particular the new interval has right edge at zero on at least one side even if its length in the original spelling is very large. Assign it immediately to F if x is zero and B otherwise. To obtain F children in order use the arrival order of the zipper and keep the F assignments, symmetrically from departure for B. This completes the induction. There is **no new overlay** at any subsequent stage.

The number of states at a level is the number of F arrows. The number at the next level is the number of B arrows, since every state has F. Therefore across **all** levels the number of arrows is exactly $2S-r$. Every transition with a time tie in height, including on the last layer, permanently loses its receiving mark. Their total number is exactly r. A round with as many states next as now is possible. At least the number of surviving positions halves, since no two valleys in the same cycle are adjacent. This ensures termination and limits the uncompressed mass over levels to less than $2n$.

### Why this formulation matters

There is only one fixed domain of names, those of the original runs. Higher states are nested prefixes in height on that domain. The rank path itself was a useful way to define the time series and prove the result. No rank path, positive-height sequence or instantaneous row reference need be acquired by the computation. Existing geometric contraction could create a vertex for each origin and then enumerate the intervals leaving between new vertices; its next step again overlays the two lists. Here the two monotone parts needed to run the **next** contraction are already the output. The number being priced by the induction is a tree statistic of the hidden time series.

## 73. Two certificates per surviving mark

A surprising consequence of §72 is that the gap after any original mark can be found **when its following mark dies**. In the same step both its length and a witness for the farthest possible displacement are determined. The proof uses no payload operation on the legs apart from ordinary integer addition.

### Naming the groups

Each currently surviving zero represents the consecutive original marks from itself to the mark just before the next surviving zero. A group's tail t is its last original mark. Its span is the distance in h steps from its first to last mark, excluding everything after the last mark. All current nonzero points between two current zeros lie **after the tail of the first group**. Indeed an original positive that still survives has its original following mark surviving by the zero-guard argument of §72. Thus every original mark that has disappeared is stored in the group to its left. Initially each span is zero.

If the F arrow of u has rise zero, it goes from the current mark of u to the current mark of v, with length L in h steps. Record immediately

$$
 C(t_u)=v,\qquad b_{t_u}=L-\operatorname{span}(u).
$$

Here and below v on the right of such an identity denotes its original mark. A mark without a B arrow is precisely the target of a tied F transition. Before the next contraction merge the groups along chains of ties. Each chain starts at a vertex with B. Its new tail is the old tail of the last vertex and the new span is the sum of its tied lengths plus that last old span. The work for these chains is linear on a layer. There is no cycle of just ties unless the entire orbit consists of tied transitions. In the latter case every state is lost, the formulas give the remaining missing links and no merge is needed. With a single remaining point the last transition has length n.

### Two short updates

On a current arrow, the trajectory corresponding to its rightmost slot has one of three forms.

* **F strict.** A zero goes to a positive point. Store the minimum $U$ of original height *after* the group tail and through the arrival point, including arrival.
* **F tie.** A zero goes to a zero. Store the same minimum U strictly after the tail and strictly before arrival. The interval can be empty and then U is infinite.
* **B strict.** In h order this is a positive point followed by a zero. Store the minimum $D$ from that departing point through the point just before the zero, including departure.

All nonempty intervals above consist of positive points. Include a witness with each finite minimum. This is the original name of its strip and either the forward distance from the tail for U or the backward distance before the zero for D. Original transitions have length one. A strict F stores the arrival height with arrival name and distance one. A strict B stores the departure height and name at distance one. A tie stores infinity. No other information is needed for initialization.

A tied u now pays its U to the completed gap. For each group of surviving marks obtained by following tied links, take U from the last old member and D from the first. Both are finite. During the formation of the new transfers apply the following rules to these two provisional values. The transfer goes from a slot of new state a of height x to a slot of new state b of height y, with $xy=0$ at the rightmost paired slots. Let L be the composed step length and p the span of the new group a.

|Condition|Value for the new arrow|Extra witness if second term wins|
|---|---|---|
|$x=0,\ y>0$|$U'_a=\min(U_a,y)$|name b, forward distance $L-p$|
|$x>0,\ y=0$|$D'_b=\min(D_b,x)$|name a, backward distance L|
|$x=y=0$|$U'_a=\min(U_a,D_b)$|witness of $D_b$, with distance q changed to $L-p-q$|

Tie targets have no new D. An F update using a tie target reads the provisional D. Since the target has no new D, this operation and the D updates to other targets can be interleaved freely. This is also true for a final loop at a single state.

**Proof.** At every level, between consecutive retained times the original height is at least the smaller endpoint height. Initially there are no intervening points. In one reduction the old endpoints between two new ones form a weak ascent followed by a strict descent. They are bounded below by the smaller new endpoint. Apply induction on every old subinterval. Now take a rightmost transfer leaving height zero. Its initial tied sequence is exactly the group just assembled. It then takes a strictly rising edge, since there must be a strict descent before the next valley. The part after the group tail up to the first positive vertex is priced by the provisional $U_a$. At an arrival at zero the last falling edge gives the provisional $D_b$ by the same reasoning. All interior intervals between those two positive vertices are bounded below by the smaller of the two positive heights, which have both been included in the candidates. If departure is itself positive, it replaces the first candidate. If arrival is positive, it replaces the last candidate. A single old peak may play both roles, which is harmless. This establishes the table, the endpoint conventions and the depth corrections independently of any general query for minima. A positive point at height x in strip j moves to **mark j** when shifted i.e. translated in rank by x, so this is the same witness used for the translations of §62. Any minimizing witness works.

### Result

Given the original ordered strips on one cycle, the full marked-time order, intervening lengths and anchored translations for every positive gap can be obtained in deterministic $O(S)$ work, $O(r)$ live words, with S as in §72. The first overlay supplies all initial data. The route operations require the step sums, which are the same sums needed to report the lengths. Costs, owners and offsets of *all* shortest slack witnesses require only the three update rules above. No per-leg weight search, minimum, phrase address or raw time series is constructed. The combined information is a complete ordinary bidirectional scheme of at most r literal positions and r copies. Sorting by time is unnecessary. One follows the C cycle once starting at the primary. The closed representation of §65 also follows, given the short words recovered in §76.

## 75. Strict plateau minima, changes of width and signed time

### 1. An optimal tie rule for an intrinsic cost

Keep the **first** point of a whole plateau if both neighbouring distinct heights exceed its height. Keep nothing from a constant cycle. In the gap between two zeros, guard both ends as in §72. The zero following a nonempty gap survives exactly as before. Denote the positive word of heights in that gap by P.

Form its min Cartesian tree with all roots at the same minimum **merged**. More precisely, if the minimum occurs k times, the k+1 strings on its two sides and between occurrences are its children, possibly empty. Define D of the empty string to be zero. At any node use
$$
 D=\max(d_1,1+d_2),
$$
where $d_1,d_2$ are the largest two D values of the children. This is a multiway register number. The minimum with $D\ge t$ requires $2^t-1$ symbols for positive t.

**Exact lifetime.** Each application of strict plateau minima decreases D by one until zero. The minimum is retained once between each consecutive pair of nonempty children, with an empty sequence of retained minima if fewer than two children are nonempty. This is because the k occurrences of the minimum can form plateaux across empty children. Each child's own retained subword is computed independently, using the minimum as the lower guard. If there are at least two nonempty children then the new tree has the same minimum at its root, and each positive child number is decreased by one by induction. This gives $\max(d_1-1,d_2)=D-1$, also when every surviving child has vanished. If only one child was nonempty the entire new string is its retained subword. If none was nonempty we delete everything.

Among binary Cartesian trees using **any** refinement of the equal heights this is the least possible register number. Every such tree groups the ordered children by binary combinations at the equal minimum. Its value is at least the maximum child value and at least one more than the second largest, by considering where the paths of those two children join. Each node can achieve this minimum by starting at a maximal child and adjoining one immediate neighbour at a time, preserving their order. After the first increase, if any, all remaining children have strictly smaller values. A root with all children empty achieves one by the same recipe. The simultaneous choices recursively determine a consistent tie refinement. The claim concerns the register statistic and the number of state appearances, not arbitrary evaluation costs.

Writing $P_i$ for the gap after original mark i, the state count S is now $r+\sum_i D(P_i)$ and the total of **strict** arrows is $2\sum_i D(P_i)$. The calculation obtains these numbers without a tree. Equality between marks still pays C and b and their extremal witnesses by §73. Strict plateau minima only change which *positive* slots accompany the surviving marks. The proof by the lesser endpoint height still holds with ties on both sides of the peak.

### 2. Replacing a whole chain by one list

Use the current layer's ordered F and B child lists and merge along ties. Suppose there are q B arrows. If q is zero all ties can be closed and we stop. Otherwise there are q chains with a head receiving a strict downward step in h order, and a tail departing on a strict upward step. Each has one strict F link and one strict B link as a function on the chains, ignoring the site within the recipient for the moment. Tied links are internal. They account for exactly r discarded marks over the whole execution.

Sweep one chain, starting at its head. Think of a stack of slots with height zero at the bottom.

* Start with the width of the B arrow of the head. Its slots are arrivals from above.
* At each member take every arriving strict F child from bottom to top and add its width. These slots arrive from below. At this instant the stack is exactly as high as the member's width.
* Take each departing downward step, a B child, from top to bottom. Remove its width. The slots left at a tie continue unchanged into the next member. At the tail the remaining slots depart upwards through the F link.

This follows from the prefix and suffix conditions of §72. No time points are visited. At a removal of width w with current level a and running minimum c, the first $m=\min(w,a-c)$ slots have arrived from below. They are a peak meeting, even when their height has remained fixed for many intervening members. The remaining slots come from the initial stack. Update c to $\min(c,a-w)$. The final minimum s is the number of initial slots which depart upwards. They are exactly the selected plateau minima at the head. All intermediate levels are positive, so s is positive. The representation uses exactly q additions and q removals in total across the q lists.

### 3. Matching, including a general cut

The increasing calculation pushes s births at each chain head. It recursively processes each added F child in the given event order and pops m at each removal, assigning the removed slots to the meeting. Only those bottom s slots among the initial arrivals can contribute to this calculation. At every event the bookkeeping is identical to discarding the other initial slots in advance. At the end the stack contributes exactly the width of the departing F link. In the decreasing calculation run backwards. Push s at the head, visit the B children in reverse removal order, and immediately pop their m slots at their respective meetings. A B child supplies the departing slots. Their top m meet, the rest pass through to the initial B link. The F additions are absent from this second scan. The two stacks describe identical high-to-low order at each meeting.

Each of the two functional graphs may contain cycles. Cut at **any** link in each cycle. Treat its N slots as unknown, insert them as one item at the cut child and complete the recursion at the cut root. Only a prefix of q' slots in high-to-low order could have been removed from the unknown item. Record the removal sites and splice into the corresponding lists later. The slots returned at the root in high-to-low order have the form

$$
 X=V\,X[q':N]\,U,\qquad |V|=z,\qquad |U|=p=q'-z .
$$

Here V and U consist of births discovered during the scan. If the entire unknown has been removed set z to zero. Otherwise every surviving unknown has traversed a full circuit and its height has increased strictly. In high-to-low indices it has moved by $-p$, so $p>0$. In particular a section with no removal at all would require a fixed height after a strict increase and cannot occur. This latter assertion uses a finite positive width and strictly rising links in the selected orientation.

For a removed slot $t<z$ take $V[t]$. At $z\le t<q'$ add p until in the final p slots. It takes $k=\lfloor(N-1-t)/p\rfloor$ additions. Use $U[t+kp-(N-p)]$. The path traverses the cut $k+1$ times including its first crossing. On the first branch k is zero. In slot order the latter query visits U by one rotation with a single split at $z+((N-z)\bmod p)$. Merge these at most three scans of contiguous pieces with the removal intervals, splitting pieces as they end. Append them in V and restored U order to the lists by birth. Thus each piece and each deferred removal costs constant work in total, including all repeated laps. All these lengths count slots, independent of the step weights on links.

I first assumed that a cut at a narrowest strict link would force $z=0$. A narrower intervening tie can invalidate this simplification. The more general identity above solved the failure and removes the need to choose a narrowest link. With the implemented arbitrary root choice, returning.cpp found a smallest example for $z>0$ at n=10, rotation by seven, widths 1,2,3,4, image order 2,3,0,1 in zero-based notation. It searched 126,519 single-cycle labelled strip orders with a width-one strip up to the first witness. The exact answer on this tiny example exercises a branch absent from the pinned data.

Now zip the two ordered reports on each meeting. Both sides are intervals partitioned by births and the paths they have followed. Each leg ends because one of these bounds is reached. If both endpoint heights of the rightmost paired slot were positive, the entire path, including every event followed on a plateau, could move one slot right. Between the minima the height sequence is nondecreasing then nonincreasing, and stepping right still follows each same interval. The two endpoint selections remain valid because they are suffixes. The shifted path follows the same two lists and traverses the same number of cuts. This contradicts the end of a zipped interval. The new transition has a zero endpoint and so directly gives an F or B assignment as in §72. There are at most $2q$ such assignments. No later rank overlay is required.

### 4. Use a local clock on each chain

Give the head of each chain coordinate zero and every other member coordinate t equal to the sum of preceding tie lengths. On a strict F link of old length L from the last member u to member v use weight

$$
 t_u + L - t_v.
$$

On the reverse B link of length L from a head back to member v use $L+t_v$. When the two legs meet at a removal at local time t, the accumulated F time is the real F time minus t, and the accumulated B time is the real B time plus t. This follows by adding the formulas along the path. Entry at an interior site on a plateau and exit at another later site contributes exactly their time difference. The final meeting coordinates cancel. The result is the original positive h distance from one surviving head slot to the next. On each cut tree use signed root distances and add $(k+1)$ times the circuit weight in the case above. Arithmetic on O(log n)-bit integers suffices. On a simple path the sum of absolute charges is bounded by a constant times n since it visits distinct chains and the total old transition time including multiplicities is n. A circuit may be repeated, but for an actual reported leg the resulting signed time lies between $-n$ and $2n$. Even an unreduced product of two O(n) integers fits O(log n) bits.

## 76. Recovering a short word from a signed path

A subtraction of two clock readings is trivial. A subtraction of two words can be meaningless if we insist on a physical emission at each step. Instead take the group algebra seriously at acquisition time.

Fix a capacity T letters, each represented by a b-bit vector. For a signed integer n let $R^n$ rotate T lanes by n. Use the semidirect product
$$
 (\ell,x)(m,y)=(\ell+m,\,x\oplus R^\ell y),\qquad
 (\ell,x)^{-1}=(-\ell,R^{-\ell}x).
$$
Map a letter a to $(1,a)$ with only the zero lane occupied. A positive word maps to its length and the XOR of all letters at each position modulo T. Thus this representation is **injective on positive words of length at most T**, including the zero letter. A long spelling can have any number of collisions. No equality of two unknown words is ever inferred from their images. When geometry certifies that a product of signed factors is the image of a short positive word, read that word directly. This uses exactly bT payload bits. Even a short answer to a quotient of *two arbitrarily long expressions* needs only two such values, their lengths and a group operation.

This is a finite-lamp variant of the lamplighter group, with an unbounded signed clock. The same construction with any group of symbol actions and a window of T coordinates works for multiplication in order instead of XOR. More generally every step of the following calculation works in any group, using the opposite product when reading the B path. It is the final short-word extraction that uses the choice of action. No pointwise positive representative of every signed factor is required. Compare the positive reweighting obstruction in the [07:21 independent synthesis intervention](https://github.com/lmmx/mibz2/blob/7183587efe611990230483bd2a393832eb55fc27/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md).

### Local coordinates and exact cancellation

Carry one group element per true transition, spelling from departure inclusive to arrival exclusive, always in h order. Also carry for every group u the element $H_u$ spelling from the group head up to but excluding its original tail mark. This can have length zero. Initially use the source strip's letter on each transition and the identity on each group. At a tied link from u with word E the gap after its original tail has image
$$
 (H_u\,a_{\mathrm{tail}(u)})^{-1}E.
$$
This is already an exact literal if its length is below T. No test on group masks controls whether we read it.

In a chain let $P_v$ be the ordered product of tied transitions from its head up to member v. Thus its length is the local time of v. At the last member u the new group's internal element is $P_u H_u$. Give a departing F link with old word E from last member u to v the signed element $P_u E P_v^{-1}$. Give a B link from a head back to member v with old forward word E the element $P_v E$, still in forward spelling order. These are exactly the two signed lengths from §75.

Successive F links telescope. A visit starting at v and leaving at a later member w contributes $P_v^{-1}P_w$, the intervening true spelling. On B use reverse link order with each link in its forward spelling order. If a meeting occurs at member j, the F calculation is in the coordinates of its chain's head. In the B product the factor $P_j$ advances to the actual meeting. If F entered that chain at member i the product contains $P_i^{-1}P_j$, its actual progress along that plateau. Thus the two leg products multiplied together are precisely the image of a **positive** true transition of the next layer. This proof is valid before passing to the small cyclic representation, even in the free group. It also shows why arbitrary vertex gauges were too restrictive here. The relevant itineraries are the monotone valid ones fixed by the same matching calculation.

### Linear path products

Use $\circ$ for the chosen multiplication, reversed on the B side. On the functional graph, with each component cut at c, let $A_v$ be the product of links from v to c excluding the cut, $A_c=1$, and $Z=E_c\circ A_{\mathrm{next}(c)}$. Compute all potentials by one forest traversal. A leg from birth u to a meeting at v, crossing the cut k times, has product

$$
 A_u\circ Z^k\circ A_v^{-1}.
$$

Indeed appending the remaining path from v to the root completes exactly k full turns after the initial path from u. The same formula works if the meeting and birth are at the same chain. For the opposite group all factors reverse together. Leg powers require no per-lap iteration. In the cyclic XOR representation the mask of the power depends only on $k\bmod 2T$, since two complete rotations through T applications at any step cancel. At fixed T binary powering of this bounded exponent is constant work. With $w=\Theta(\log n)$ bits per machine word, $bT=O(w)$ and variable T, tabulate the linear map from each of a constant number of chunks of at most $\lfloor\log_2 n/3\rfloor$ bits, for each rotation step modulo T and each exponent modulo $2T$. XOR their outputs. This costs $O(n^{1/3}\operatorname{polylog} n)$ preprocessing, absorbed by packed output work, and constant words and operations per query. The exact length is multiplied separately.

This gives deterministic O(S) acquisition plus table initialization for variable T. The table can be shared across all blocks and contains no workload information. Other applications needing all true arc products over an arbitrary group pay for those group operations and powering, not the cyclic shortcut. In C++ T is fixed at 8 or 16 and no table is needed.

## 77. Using only the zero endpoints

Every reported transfer of the plateau calculation ends at one or two zero slots. This suggests a reconstruction with a **single comparison per transfer** once the two trees have been visited. I implemented it in height.hpp using the construction in §75.

### First contributors and successors of zeros

Each of the two selected functions is given two simultaneous coordinates. The first adds the nonnegative heights of its rises, the second the signed weight of §75. Cut each component at any root. Use tree potentials $A_i$ and circuit increments Z. If birth i reaches a meeting on chain v after k crossings, the displacement of its origin of height zero in the meeting coordinate system, together with the signed elapsed time, is
$$
 (d_i,t_i)=A_i-A_v+k Z.
$$
The meeting has its own top height a, exclusive, and bottom height c, inclusive. In the coordinate convention of §75 the former is the rise plus width of the B link whose removal created it, and the latter subtracts the meeting width. Given the contributor on each side at the current top a, set
$$
 D=\max(d_i,d_j),\quad w=a-D,\quad
 L=D-d_i,\qquad R=D-d_j .
$$
The next interval has width w, rightmost heights L and R, and true time $t_i+t_j$. If L is zero set the F arrow, otherwise the B arrow. If D is c this meeting ends. Otherwise continue at $a=D$, replacing every contributor whose rightmost height was zero.

**Why it works.** Within a leg both endpoint heights decrease by one at every move to the right. A contributor cannot change within a meeting until its own birth is exhausted. Indeed each removal sees the current top of the stack followed by older births only after that item ends. Even at a cut, the V and U pieces of §75 end at a birth boundary and the single rotation of U crosses the bottom of the return tape at a birth boundary. The two halves of a birth split by that rotation may occupy the first and last slots of the rotation. A truncated last piece can only be at the end of its meeting, since if the unknown tape was entirely consumed there is no rotation. Thus the next change is at one of the two zero slots, unless the meeting ends earlier. In that last case both heights would be positive at the end of the zipped interval, forbidden by §75. This proves $c\le D<a$ and the formulas. A final contributor may continue at another meeting.

For each forest store just the name and crossing count of the first contributor at every meeting and the next contributor following each exhausted birth within a meeting, if any. Each such field is filled at most once. Popping regular contributions and recording the pending holes in §75 directly writes these links. A run from the cut tape replaces one hole between the previous contributor (or meeting head) and the saved following one. No vector of legs, per-leg lengths or offset in a birth is needed. The group version can read the two corresponding products by §76 whenever required.
### Recovering the order without storing ranges of intervals

Each scan of births needs the list of children per normalized state for the next layer. For a fixed F birth these are the B assignments made while it contributes. For a B birth they are the F assignments, including ties. Their order is the order in which that birth is consumed.

While doing each tree, record for each birth the **last** meeting at which it was left partially consumed, or none. At each such meeting store its predecessor in this same list. The opposite contributor ends there, so only one side of a meeting can have this duty. For deferred contributions from a cut it suffices to restore the order of these partial endings only. The V and U contributors are disjoint, and exchanging the two parts of the rotated U does this in one linear scan.

While doing the comparisons at any one meeting, form the current contributor's child list locally. When the contributor ends, attach it after the last partial meeting on its birth, or at the head if there was none. When instead the meeting ends with this contributor still current, attach after the recorded predecessor of this meeting for this birth, or at the head. In the latter case there is at least one assigned child in the segment just formed, because exactly the opposite contributor has ended. Give the last child a link to the continuation slot of this meeting. This is an output link to be filled when its continuation is encountered. Empty final segments are valid. Each pending continuation has one supplier and one consumer, so the comparisons may process meetings in arbitrary order. No sort or physical numbering of the positive occurrences is involved. The reference uses symbolic links to the continuation slots and follows these when flattening.

### Count

If $m_\ell$ is the number of current states and $m_{\ell+1}$ the number of current B arrows, the number of new intervals is $m_{\ell+1}+m_{\ell+2}$. Total comparisons $2(S-r)-m_1$ for the complete reduction. For a single orbit $m_1$ is the number of nonempty original gaps. The two endpoint supplies have $2(S-r)$ elements. Exactly $m_1$ pairs end simultaneously.

See counts.cpp and geometry.cpp. Counts agree with the dense independent checks on all 431 blocks and on 97,930 sanitized cases. For the 233 large blocks the number of comparisons is exactly **9,059,080** as predicted. There are 4,382,795 nonempty meetings, of which 3,786,392 end after a single comparison. The successive-contributor links within meetings number 5,236,762, with 1,607,172 partial ends across meetings including 12,950 left partial on a cut tape. This counts geometric operations only. Each comparison also needs its operands supplied and results scattered.

## 79. Combining the height, time and letter coordinates

For each comparison in §77, let $A_i$ be the F potential and $B_j$ the B potential in forward word order. Multiply the first by any required circuit power on its right and the second by its own power on its left. Denote the results with hats. For a meeting on chain v the whole spelling is

$$
 \widehat A_i\,(B_v A_v)^{-1}\,\widehat B_j .
$$

This is the formula of §76 with the meeting positions combined. The two potentials are carried in the same depth-first scans as the coordinates of §77. The cut root can retain its old link in the same storage since its potential is the identity. For a comparison this uses two origin readings, a single central correction common to all comparisons on that chain, and possible circuit adjustments. The implementation recomputes that middle element directly from the two values.

For a gap of length less than T retain the certified short word. After assigning all successive zeros, collect consecutive original marks and their short gaps in h order into one literal chunk. Start a chunk at the primary or just after any gap of length at least T. During collection record each contributing mark's chunk and offset. A long gap now needs only its length, its next chunk, and a donor represented by the witness chunk and the witness offset plus one minus its distance from the gap's preceding mark. Indeed if a witness occurs d steps after that mark, translating the whole gap right in rank makes its d-th letter the literal at the end of the witness strip. More explicitly, every row in the gap can advance in rank by the minimum height and stay in its strip. Translation commutes with every h step **between** consecutive positions of that gap. Thus the translated gap spells the same word. A translated position has strictly larger rank within the same strip, so individual copy dependencies terminate. The translated interval misses the singleton primary, since each of its points came from a lower rank in the same strip. This also justifies choosing the primary as the linear cut. The representation of the donor may have a negative offset from the start of its chunk.

The marks are a single cycle for this application. The chunk collection takes O(r) operations for packed T and O(r) index space, plus packed literals. The general copy compiler bounds the remaining work for m long gaps by
$$
 O\left((m+1)(1+\log((n+1)/(m+1))) + 1+n/T\right),
$$
with $m\le\min(r,n/T)$. A direct attempt with budget $\lceil n/T\rceil$ can leave at most $m+1$ remaining target intervals before invoking it. See [§69](../contour/gaps.md). This gives a complete $O(r(1+\log(n/r))+1+n/T)$ packed inversion bound in this model. S is a more discriminating measure of the acquisition step. There is no claim about malformed input or several competing cycles in this height construction.

### Counts and paid control

The direct comparison calculation passed all 431 blocks. The scalar checker verifies the full sequence of heights, membership, lengths and extremal witnesses at every level. It computes both register statistics by monotone stacks on the explicit orbit. The letter checker also compares every group and every true arrow at every layer against absolute cyclic XOR coordinates of that orbit, then checks every final byte. The fresh scalar synthetic suite passes 97,930 cases under ASan and UBSan, including 35 occurrences of the two-sided cut case. The full path with words passes 97,899 cases and 1,174,788 schedules, including 14,694 uses of the general solver, of which 5,672 follow partial writes. The two synthetic suites add different long rotations to their common exhaustive and random part.

On the 233 large blocks of a single pinned copy the two tree scans compute 12,395,180 potentials. The 9,059,080 comparisons need 18,118,160 origin readings, of which 333,539 include circuit powers, at most four crossings. There were 1,898,860 negative F coordinates on the strict links. The largest attainable shifts sum to 553,806,673 over the positive gaps. 2,041,505 exceed one.

|T|records|literal bytes|bytes before guards|positive gaps recovered in registers|prefix bytes cancelled at final extraction|
|---|---:|---:|---:|---:|---:|
|1|3,336,115|15,141,618|68,519,458|0|0|
|8|1,517,168|19,207,962|43,482,650|1,818,957|11,314,117|
|16|1,221,349|22,712,834|42,254,418|2,114,787|16,824,501|

The columns below are descriptive medians in ms over five rotated repetitions, **one copy, one VM core**, using the pinned Rust parser, run front, RLE1, block and stream CRC and full output comparison on all 431 blocks. Large blocks alone take the alternate inverse. The other cells supply only the records to that inverse. Column medians are independent. Supplying records increases some placement costs. At T16 the paid elapsed range is 5,569.30–7,948.90 and the supplied range is 324.13–405.87. No pinned invocation exhausted the direct resolver budget.

|cell|input|elapsed|construct|place|write|
|---|---|---:|---:|---:|---:|
|O|Open|586.50| | | |
|A|paid T1|4423.96|3847.06|58.03|209.20|
|B|supplied T1|596.44|0.01|163.63|211.10|
|C|paid T8|5197.04|4827.12|28.64|86.08|
|D|supplied T8|401.01|0.01|98.72|92.14|
|E|paid T16|6071.56|5722.44|26.26|78.84|
|F|supplied T16|347.04|0.01|84.71|71.71|

Even if the old and new paid runs were perfectly comparable, the elimination of per-leg storage has not changed the practical conclusion. The data structure of a comparison can be **more expensive than a row visit**. The reference makes several irregular passes constructing arrays of indices, strides, witnesses, tree ancestry and partial endpoints. The proof removes repeated rank overlays, internal path prices and all per-occurrence descriptions. It provides no economical physical execution of those passes yet.

## Reproduction

This supplement isolates the direct endpoint version with fixed byte capacity, in C++20. It uses only local sources in this checkout. height.hpp is the scalar calculation, payload.hpp the signed register lift, and support.hpp supplies input adapters and the bounded consumer of the previous contour study. checks.hpp contains deliberately dense independent oracles. The code trusts little-endian bzip2-sized input blocks with one orbit. A synthetic marked rotation and the full dense test suite can be used without corpus access. Do not use NDEBUG for checks.

~~~sh
set -eu
d=$(mktemp -d)
flags="-O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all"
for f in geometry verify; do
  g++ -std=c++20 $flags "$f.cpp" -o "$d/$f"
  "$d/$f"
done
g++ -std=c++20 -O3 returning.cpp -o "$d/returning"
"$d/returning"
~~~

See summary.txt. For the 431-block test, set WIKI to the pinned bzip2 stream (SHA256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915). Set BASE to an absolute path to revision b292a2add4cf6718ae054369fb510fead4fc6c84 of mibz2. See [the earlier setup](../endpoints/README.md). I used Rust 1.90.0.

~~~sh
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$BASE", features=["moonshot"]}
EOF
cargo run --release --manifest-path "$d/Cargo.toml" -- "$WIKI" >"$d/e"
bzip2 -dc "$WIKI" >"$d/plain"
for f in counts decode; do
  g++ -std=c++20 -O3 "$f.cpp" -o "$d/$f"
done
"$d/counts" <"$d/e" >"$d/counts.csv"
"$d/decode" <"$d/e" >"$d/check" 2>"$d/decode.csv"
cmp "$d/check" "$d/plain"
python3 - "$d/counts.csv" "$d/decode.csv" <<'PY'
import csv,sys
for p in sys.argv[1:]:
    rows=list(csv.DictReader(open(p)))
    for t in sorted({r.get('k','') for r in rows}):
        a=[r for r in rows if r.get('k','')==t and int(r['n'])>500000]
        assert len(a)==233
        print(t,{k:(max if k in ('maximum','laps') else sum)(int(r[k]) for r in a)
                 for k in a[0] if k not in ('k','block')})
PY
~~~

The first file counts endpoints in the scalar calculation. In the second the column called legs counts individual origin reads by the two sides of each comparison, the late column those with a nonzero crossing count. T=1 skips this entire word calculation. The paid comparison uses the serial harness from the endpoint study **directly on compressed input**. It does not use the observation above. On a Skylake-compatible Linux host with an allowed processor number in CPU, using the temporary directory above

~~~sh
cp ../endpoints/matrix.rs "$d/src/main.rs"
g++ -std=c++20 -O3 -march=skylake -DNDEBUG -c matrix.cpp -o "$d/study.o"
ar rcs "$d/libspan.a" "$d/study.o"
RUSTFLAGS="-Ctarget-cpu=skylake -Lnative=$d" \
  cargo build --release --manifest-path "$d/Cargo.toml"
taskset -c "$CPU" "$d/target/release/observation" \
  "$WIKI" "$d/plain" 5 OFADBCE >"$d/run.csv"
~~~

matrix8.csv is the original run on the research headers before collecting the relevant definitions into this supplement. The subset was rebuilt and smoke tested separately. No repetition should be expected to reproduce exact times.
