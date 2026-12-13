# What is the price of issuing every path?

## §126. The schedule model

A binary tree of splits, reading a position of a list and passing it to its chosen child in stable order as in the [timer machine](../timers/README.md). Give away **the entire answer and the entire execution**, including the individual paths of the m positions. Consider a schedule described by an integer t in $[0,T)$ at *each* position in *each* split list. A list is handled by forward, disjoint contiguous queues. Within each queue t must be strictly increasing. In particular a constant-run queue with a nonincrease needs another start. Charge S for all these queue starts. A queue may be required to remain in one constant-choice run, but for the lower bound allow queues to cross changes for free. Charge D for each time two successive visits **of one path** have different t. A lane keeping t through any number of consecutive visits pays nothing for those transitions, no matter how far apart the underlying addresses. No fanout or issue-width charge. No causality demanded at a retiming. Every level can be given a common arbitrary retiming before these charges are measured. This is a lower bound even for labels that merely assign issue priority, subject only to these ordering requirements. There is one individual answer per lane. In the hard cases all path words are distinct, so adjacent identical answers cannot be coalesced. The model does price serving two lanes separately if they eventually diverge but could have travelled for a while as a group.

Let $w=\Theta(\log m)$. Consider instances with height $O(w)$, $R=O(m)$ total nonempty split-list runs, and take $\sqrt w\le T\le w^{O(1)}$. Then
$$
 \max_{\text{instances}}\min_{\text{labels}}(S+D)
   =\Theta(m\sqrt w)
$$
in the worst-case sense, with explicit infinite lower-bound families. It also suffices for the lower bound that $\log T=o(\sqrt w)$. The lower bound families have a decoder from the actual lists using $O(m)$ word work, polylogarithmic span, including recognition, without servicing the two types of events. They embed in primitive binary last columns of length $n=\Theta(mw)$ with $\Theta(m)$ runs, preserving the schedule lower bound for the indicated phases and the linear-work alternative from the binary column. There are at least $2^m$ distinct members at the same size, controlled by m independent bits. This refutes the implication that sufficiently powerful compression of a list of local clocks together with a bounded number of relays per path must be adequate for work-efficient parallelism. It does **not** refute the possibility of a general work-efficient parallel inverse, which remains open here.

### Upper bound

Divide levels into bands of b consecutive levels. At a tree entering a band, number the arrivals in its own order modulo T and keep that time to the end of the band. At the top there are at most $m/T$ nonincreases in total. If the parent list in a band has z such nonincreases and r runs, the child lists together have at most z+r. Each pair inside one run is inherited and each new contact between two runs in filtered order can be charged to the later run. Sum over a band. Charge also for the first position of each run, so this works even in the stricter constant-choice version. For height h, including shorter paths,
$$
 S\le R+hm/T+bR,\qquad D\le m\lfloor h/b\rfloor .
$$
With $b=\lceil\sqrt w\rceil$ this proves the upper bound. This argument counts a schedule. It is separate from producing what is to be scheduled. No advantage for any physical pipeline, no bound on instantaneous storage, and no assumption of equal speeds of two processors is implicit. In particular changing the currency from a number of starts to the size of their *description* can void this entire theorem.


## §127. A bounded-degree ordered graph that demands a long time

### Mixing with instructions that can be encoded

I use the idea of the Margulis expander. For self-containment here is a direct qualitative proof for this variant. On $(\mathbb Z/n)^2$ take the following sixteen maps, with multiplicities. Eight identities, the four unit translations and their directions (positive and negative along either axis, four in total), and the four shears
$$
 (x,y)\mapsto(x\pm4y,y),\qquad (x,y)\mapsto(x,y\pm4x).
$$
The average P on functions is symmetric with nonnegative spectrum because of the lazy half. There is an absolute $\rho<1$ bounding its norm on the mean-zero subspace uniformly in n. A square of side one has no mean-zero component.

Otherwise take a sequence of unit mean-zero functions with Rayleigh quotients tending to 1, using the uniform measure. Each is $o(1)$ away in norm from its transform by **each** of the sixteen maps, since the mean squared distance is twice one minus twice the quotient. On the frequency torus put mass equal to the squared moduli of the unitary Fourier coefficients. It has no mass at $(0,0)$ and total mass one. Approximate invariance by both unit translations forces $1-o(1)$ mass on $|a|,|b|<n/12$, using centred representatives. Indeed each coefficient outside there is multiplied by a phase separated from one by at least a fixed constant by at least one translation. Approximate invariance under shears implies that the masses of any set and its sheared image differ by $o(1)$ uniformly, by Cauchy–Schwarz on the squared moduli. The frequency permutations are again the four shears by transposition and inversion.

Partition nonzero frequencies into A, $|a|\ge |b|$, and B, $|a|<|b|$. The low-frequency part of A has disjoint images in B under $b\mapsto b\pm4a$. There is no wrapping as $5n/12<n/2$, and their two cones are disjoint. The analogous images of the low part of B lie disjointly in A. Thus $1\ge2-o(1)$, a contradiction. One explicit bound follows. If the quotient exceeds $1-10^{-5}$, each norm difference is at most $\delta=\sqrt{32\cdot10^{-5}}$, the high-frequency mass at most $2\delta^2/(2-2\cos(\pi/6))$, and each image error at most $2\delta$. Twice the remaining mass minus $8\delta$ is still greater than one. One can take $\rho=1-10^{-5}$. A designedly crude constant, not a recommendation for hardware.

For subsets with relative sizes a,b the probability of starting in the first at a uniform point and ending in the second after l steps is at least
$$
 ab-\rho^l\sqrt{a(1-a)b(1-b)}
$$
by applying the norm bound to their centred indicators. Retain the edge multiplicities. The generator number and one of the two endpoints determine an edge of this graph.

### Many scales of comparisons

Take k a growing power of four and $N=4^k$. There is a cell for each integer $0\le i<N$. For each $d=0,\ldots,k-1$ and each fixed prefix of the high $2k-2d-1$ bits, consider the two halves distinguished by bit $2d$ (numbering the low bit zero). Each has $v=4^d$ cells. Use the lower 2d bits as two d-bit coordinates. From the lower half to the upper draw the sixteen matchings above. All these external edges go from smaller to larger cells. A cell is an endpoint of sixteen comparisons at each of k channels, on just one side at that channel.

**Claim.** For integer times $t_i\in[0,T)$ with $\log T=o(k)$, at least $cNk$ of the external comparisons fail to have strict increase, for an absolute $c>0$.

Choose $\alpha$ strictly between $\rho/(1+\rho)$ and $1/2$. In each conditional comparison take the largest $\lceil\alpha v\rceil$ times below and smallest $\lceil\alpha v\rceil$ above. If the smallest selected below is at least the largest selected above, all edges between the sets fail. The mixing estimate gives at least
$$
 \gamma v,\qquad \gamma=16(\alpha^2-\rho\alpha(1-\alpha))>0
$$
such edges. Otherwise a threshold on the time separates the two halves with error at most $\alpha$ under a uniform cell there, by deleting fewer than $\alpha v$ extremes from each side. This also handles ties and singletons.

For a uniform random i, revealing its higher bits, each bit is fair. Conditional on any prefix where this threshold works, the time supplies at least $\eta=1-h_2(\alpha)>0$ bits of mutual information about the next bit. Indeed a one-bit error indicator recovers the true binary answer from the estimate and has entropy at most $h_2(\alpha)$. Sum the mutual informations in descending bit order, including the other bits with their nonnegative contributions. The available entropy is at most $\log_2 T$. Thus the sum over d of the probabilities of a good prefix is at most $\log_2(T)/\eta$. The total number of failures is at least
$$
 \tfrac12\gamma N(k-\log_2(T)/\eta).
$$
This proves the claim with $c=\gamma/4$ for sufficiently large k. This entropy argument is about what the answer to *an order constraint* would have to reveal. The column need not be random at all.


### Local mixing to prevent a single point of failure

The comparison graph so far is insufficient. Splitting the order of just one high-degree cell between its incoming and outgoing edges would let it have two unrelated times, invalidating every comparison there. Replace each cell i with a fixed number g of layers of k vertices. Name a vertex in each layer by channel d. The first layer receives all external edges at their target channels, and the last sends all external edges at their source channels. Unused entry or exit ports stay empty. Between adjacent layers of a cell put a copy of the same sixteen-generator graph on the $\sqrt k$ by $\sqrt k$ square of d's. Orient those edges in increasing layer order. This is an acyclic graph with at most sixteen predecessors and sixteen successors at a vertex. Sorting by cell, then layer, then channel gives a topological order.

Choose $\varepsilon>0$ with $32\varepsilon<c/2$, and a **constant** power of two g with $\rho^{g-1}<\varepsilon^2/2$. For each cell and any given integer vertex labels in $[0,T)$, take the top $\lceil\varepsilon k\rceil$ labels on the first layer and the bottom $\lceil\varepsilon k\rceil$ on the last. If their extrema do not separate strictly in the increasing direction, every path from the first set to the second contains a failed comparison. By the mixing estimate such paths have probability at least $\varepsilon^2/2$ for the uniform random walk through the layers. Each individual internal edge has probability $1/(16k)$, since every intermediate vertex distribution is uniform. Thus that cell has at least $8\varepsilon^2 k$ failed internal comparisons. Call it bad.

In a good cell choose $t_i$ equal to the smallest of the selected first-layer labels. All but at most $\varepsilon k$ first labels are at most $t_i$ and all but at most $\varepsilon k$ last labels exceed it. Choose an arbitrary label for each bad cell. An external comparison strictly increasing between representative vertices then increases at cell level unless an endpoint is bad or belongs to one of the exceptional sets. The former exceptions cost at most $16k$ edges per bad cell, the latter at most $32\varepsilon kN$ in total. By the cell claim, if F counts all failed vertex comparisons, then
$$
 cNk\le F+32\varepsilon kN+\frac2{\varepsilon^2}F .
$$
Consequently $F=\Omega(Nk)$. All constants can be chosen before k, and no characteristic of the labels except their range is used. The construction is asymptotic. Even tests using small g and k cannot demonstrate these constants.


## §128. Encoding the comparison graph as actual disjoint split lists

Keep k, N and g from §127. A digit x consists of a cell i, a layer, a channel d, and a port, all in that order, low bits last. At a vertex the sixteen incoming ports come before the sixteen outgoing ones. A port is identified by the generator number (on either end of each matching that number and the endpoint specify the entire edge). Even a spare incoming or outgoing port gets a position. Thus there are
$$
 X=32gkN=2^Q
$$
digit values. In a **frame** the digits are listed in numerical order. Assign the same binary ID to the two ports of each directed edge, and a fresh singleton ID to each spare port. No other identifications. The next subsection chooses an economical encoding. A frame is processed by having each digit x supply the bits
$$
 0^k,\quad \mathrm{ID}(x),\quad 0^k,\quad
 \operatorname{hi}(x,Q),\quad\operatorname{lo}(x,Q).
$$
Here hi and lo are the Q bits high first and low first respectively. All IDs are of the same length $O(k)$. This defines a tree of stable binary splits. The first protected order is the order of all ports. In the second section there is, in particular, one list for each edge and each of k consecutive uniform layers. Its occurrences, within this frame, are precisely the tail then the head, since the edges point forward. The two copies of the digit are used to obtain short lists at the end of the stage and a particular order of the leaves.

### Stable encodability

We need only O(X) **changes** in all internal split lists of a frame, even though there can be $O(kX)$ nonempty nodes. Use constant-length tags for external edges, internal edges including the smaller layer number, and unused ports. Include the generator number in the tag. The initial price is O(X) since g is constant. Use these bit fields after the tag, then zero pad at the end to the common ID length.

1. For an external edge name d in high-first bits, the common high $2k-2d-1$ bits, and the source coordinates in the order specified below. At fixed external tag and cell, each d has precisely one incident external port at the specified generator. The list of d's in a cell is a concatenation of two increasing subsequences (entries, then exits). At each prefix of d the restriction remains two increasing subsequences, with O(1) bit runs per cell. There are O(k) such prefixes. After d, the high bits common to the comparison halves appear in increasing order. The total number of high-bit prefix nodes at fixed d is at most $N/4^d$.
2. For the internal edge from layer j to j+1 name the cell in high-first bits and the source channel in coordinate order. After the tag the cell numbers are nondecreasing. Inside each cell the sources then the targets are in numerical channel order. The same coordinate pattern applies here and in each external half-pair.
3. For a spare port use d then i. Again d is a concatenation of at most two increasing sequences per cell, and i increases at fixed d.

Here is the count for the coordinates of a square of side $s=2^u$. For a map changing just one coordinate use the **unchanged coordinate first**, then the changed coordinate at the source. Each field is written high first. For identity use the same convention with either coordinate first. Over both endpoints one sees two enumerations of the square in row order, once directly and once with the changed coordinate shifted cyclically by a known amount depending only on the other coordinate. The unchanged-coordinate field is either sorted or s repetitions of a sorted counter on each of the two sides. Its trie has $O(s)$ nodes, so the changes cost $O(s^2)$. Conditional on one unchanged value the next coordinate goes in order on one side and in cyclically shifted order on the other. Each dyadic restriction has O(1) changes at its next split. Over the s values this is $O(s^2)$. This proves the bound independently of the shape of the shear. For every external d the different squares have $O(N)$ total area, and the internal squares have area k each. Summation proves the ID claim. No arbitrary permutation on $X$ letters has been presumed easy to encode.

After the second protected section exactly one or two distinct digit values remain per ID. The hi field can have only one non-unary split per two-element ID. All lo bits are now determined. A single frame template including every header is constructible in polynomial work in X with polylogarithmic span in X, for example by testing every pair of digit prefixes at every depth, prefix-counting equalities and changes and assigning each nonempty node to its first representative. The template is **shared**. The use of polynomial work on X is justified next.


### Repeating inside the filtered orders

Use $s=k$ stages, $G=k$ copies per group, $M=X^s$ groups and $m=GM$ lanes. Thus $w=\Theta(\log m)=\Theta(k^2)$. A lane has index $Gz+c$ with $0\le c<G$ and z an s-digit base-X number. In **one tree A** emit the frame words of z's digits low digit first (one whole frame word at a time). Finally emit a completely arbitrary bit $\lambda_{z,c}$ and the $\log_2G$ bits of c high first. There are m independent choices and the resulting m path words are distinct. A frame word can be looked up from x in O(1) words, and all s such words for one z take $O(sk)=O(w)$ bits.

At stage j, counting from zero, a root of that stage is specified by the j lower digits of z already processed. Every such combination occurs. The arriving sequence consists of $X^{s-j-1}$ repetitions of one frame, each digit repeated G times before moving to the next digit in the frame. This is exactly the order inherited by stable selection, since the previous fields identified the earlier digits and were independent of the higher digits. One list of the stage is the template's corresponding list repeated just as many times with entries expanded G-fold. Every non-unary node has at least one change in the template, so repetition charges at most a constant times the repeated number of changes. Unary lists stay unary. Over the tree all frame stages therefore cost
$$
 O\left(\sum_{j=0}^{s-1} X^j(kX+X^{s-j-1}X)\right)
   =O(kM+sM)=O(m)
$$
headers and runs. After the stages each group has one $\lambda$ list and two possible sorted subsequences of copy numbers. Their binary tries and runs cost $O(G)$ per group. Thus the whole tree has $O(m)$ explicit runs. Any fixed polynomial work and space in X (and k) for the single template is $o(m)$ as k grows.

To recover the outputs of A simply read each group's $\lambda$ list and use the digit table to form the shared part once per group. Cost $O(sM+m)$ including word packing, polylogarithmic span. To certify the class from the lists, iterate the same template per node as charged above and check the final filtered copy tries by ordinary per-group prefix counts of the actual bits. The final path words are unique, so no additional ordinal search. Even the initial unknown bits are **acquired**, not free parameters.

### Service lower bound

Fix one stage, one entering group of lower digits and one individual repetition of its frame. Within each of the two protected sections take the level with fewest queue cuts internal to that frame's first order and edge orders respectively. Write $C_1,C_2$ for these two cut counts. Count a copy as changed if its labels at these two levels differ and let this number be d. For each port take one of its G copies where no such change occurs if possible, otherwise take an arbitrary copy and mark that port. At most $d/G$ ports are marked.

In the first order call a vertex broken if the 32 representatives in its ordered port group do not form a strictly increasing sequence. Such a gap requires a cut between them, costing at least one internal cut for this vertex. Assign each graph vertex the time at its last incoming representative. A graph edge from one unbroken vertex to another has strictly increasing times if both ports are unmarked and its two representatives obey their second-order comparison. Indeed the source time precedes the chosen outgoing port, the incoming port of the other vertex is later still and at most that vertex's time. A failed second-order comparison costs a cut internal to that distinct edge group. Therefore all failures number at most
$$
 32 C_1+C_2+d/G .
$$
By §127 this is $\Omega(Nk)=\Omega(X)$. Multiply by G=k. The first two terms times k are bounded by 32 times **all** the cuts inside the two sections of this frame, by the minimum-level choices. Every changed lane costs at least one D event inside this stage. All charged subintervals and path segments are disjoint across frames and stages. With $M/X$ repetitions in total per stage, we obtain
$$
 32S+D=\Omega(s(M/X)GX)=\Omega(ms)=\Omega(m\sqrt w).
$$
No topology of the charged cuts across levels or causal rule for forming the service times was assumed. A valid escape is to treat **a whole consecutive group** that will eventually disagree as the object passed to the next stage. This is exactly what the direct alternative can do. The bound charges a change on every individual trajectory and does not pretend that a group costs that many moves to relay.


### Sizes between the examples

In §128 the lower bound applies along the exhibited growth sequence. To obtain an order-of-growth bound for the maximum over split trees at **all** sufficiently large m, take the largest example size $m_0\le m$ on this sequence. Its logarithm is $\Theta(\log m)$, since jumping to the next power of four k multiplies $\log m_0$ by a bounded factor. Use $\lfloor m/m_0\rfloor$ independent copies with sorted distinct short prefixes, and a last group of any remainder with sorted unique suffixes. This adds only linear records in total (including a short binary trie of group numbers). Use fixed group-prefix width, followed by distinct locally sorted words in the remainder without padding. All comparisons are still disjoint inside each copy. With independent bits on the copies there are still exponentially many columns **of answers to the tree task**. The primitive binary embedding is needed only on the original sequence, where all component widths agree.

## §129. Preserving the gap on primitive binary columns

Use four components with the following encoding. Take A as in §128, then three components E,F,J. Index lanes initially by $x=Gz+c$. Use $L=\log_2 M$ and $l=\log_2 G$ and denote bit reversal on a digit by rev. A's final lane order is
$$
 (\operatorname{rev}(c),\lambda_{z,c},z) .
$$
Indeed the last digit field lo identifies the entire digit in ordinary order after reversal. All earlier fields of that stage are then redundant, and one proceeds by the next less significant digit. The λ order is important.

* E emits $\operatorname{hi}(z,L)$. This leaves $(\operatorname{rev}(z),\operatorname{rev}(c))$ order because λ is fixed by each pair z,c. The incoming z keys are increasing within each c,λ group. At each of $O(M)$ prefix nodes, generate their two counts per c,λ from prefix counts over z. This costs $O(GM)$ in total and supplies the actual lists.
* F emits $\operatorname{lo}(x,L+l)$. Its order is now x. The first l levels split on the high bits of a counter repeated M times (the incoming copy coordinate is reversed). Their cost is $O(GM)$. At fixed copy the remaining choices split an increasing reversed-group-index counter with two runs per node. This costs $O(GM)$ again.
* J emits zero on the final lane, one elsewhere, rotating the lanes forward by one with wrap.

### Encoding the components without any free routing

In any component, the abstract binary operation at a level is a stable sort of all the current lanes by their next bit. Thus the order at the end is by the reversed paths with a stable tie break. Give each component three letters $0_c,1_c,s_c$, ordered as written with every component before the next one. Use one node interval per nonempty path prefix. Order **all** these intervals lexicographically by their reversed path followed by their component separator (empty path at a root). At internal nodes write the next choices with that component's two letters. At leaves write the next component's separator, wrapping J to A. Stable rank f maps these letters to the corresponding ordered children, since prepending a bit to a common order preserves it. The separators send leaves in their attained order to the next root. Primary is the first A root position.

Number letters 0 to 11. For letter c use the binary code $001c_1 1c_2 1c_3 1c_4 1$ with data bits high first. Begin the binary column with one boundary rank per old rank, in order, all carrying one. For each distinct nonempty proper suffix v of a code in lexicographic order filter the old ranks to those whose codes end in v and write the bit just preceding v. Under stable bit rank a source at a boundary (the empty suffix) goes to the length-one suffix group. Each step prepends the common bit and preserves suffix order. Full codes sort before all proper suffixes by their initial 00. They are ordered by letter and, within ties, by old source position. Hence eleven steps restore the original stable-rank map on boundaries, spelling each code backwards in f order. Every nonboundary position occurs on one such stretch. A full single cycle gives a primitive BWT. Indeed ranks sort their infinite forward words by the prepend rule. If there were a tie class, f or its inverse would have to transport the equal periodic phases in order, giving more than one cycle. Equivalently, equal forward rotations in this single cycle would imply equal periodic pasts and hence stable return of the entire class in order after a proper period.

The stable orbit from the first A lane is a full cycle. All component heights are $O(w)$ and A has height $\Theta(w)$. Using the three-letter tags per component, then the eleven-bit codes, gives a binary column of length $\Theta(mw)$ with $O(m)$ runs since each proper-suffix group is a stable subsequence with fixed relabelling. In fact there are $\Omega(m)$ runs. In the individual λ-dependent copy trees of A, at least $\max(0,n_0-1)+\max(0,n_1-1)\ge G-2$ distinct branching nodes occur in total per group, where $n_i$ counts copies selected by i. These changes survive in the length-one suffix group. Different choices of λ are recovered by reading the whole stable orbit at primary, since J fixes the lane sequence. The protected list intervals occur as actual contiguous binary boundary ranks, all emitting the same boundary bit. Restricting a schedule to those comparisons gives precisely the lower bound of §128. A cyclic schedule price including other levels cannot be smaller, even if additional changes between boundary ranks are possible.

### Certification without ordering the reversed keys

Generating the words from the input must not require parallel comparison sorting. Even though the λ bits are arbitrary and alter the sizes of the terminating copy nodes, there is a direct test using only prefix counts. Here are details.

1. A binary input must have the prescribed n and primary for declared parameters. To recover a proposed small-alphabet column, start with the first $n/11$ boundary ranks in numerical order. Group them successively by the next binary choice for eleven steps. Each filter group at depth j is contiguous in rank order by stable rank, since from one interval the ranks selecting a bit go to a consecutive interval. For each group obtain its packed bits and the two new intervals by binary prefix counts. Pass the choices back to the boundary ranks by packed deposits (the alphabet and number of steps are fixed). The eleven bits per starting rank specify an old letter, low bit first. Reject noncodes. Re-encode the resulting column using constant-many stable packed filters on code suffixes and compare to the whole binary input. This step alone verifies exactly the binary expansion, even on negative instances. Cost $O(1+n/w)$ work with logarithmic-size tables precomputed within that bound.
2. On the recovered letter column require each first-column separator to have frequency m. Begin the four roots at the corresponding first-column intervals. A node reached from a parent by a letter has its exact interval obtained by the ordinary one-letter rank formula. This holds for every proposed column. The node names in question are a sequence of bit letters terminated by the component separator. They are prefix-free since a separator is distinct from both bits. Hence the intervals are disjoint and in precisely the required order even for a false input. Compare all lists reached this way to the templates with their expected lengths, verifying the child counts and the separators at leaves. Require the four root frequencies and primary as above, and complete coverage. These conditions exactly characterize the component encoding.
3. In particular, find the A nodes first, one level at a time. Their addresses use a constant number of rank queries apiece. The fixed digit tree shapes are available by the template. Read the λ's at their true addresses, then generate and check all remaining nodes and lists including the E splits from the λ prefix counts. Empty expected subtrees contribute neither data nor communication. In A's terminal copy tries one can also inspect the entire pair of complete binary shapes per group at $O(G)$ cost. A list of size v with r runs can be checked in $O(1+r+v/w)$ work by checking every generated run against the actual packed interval or using prefix counts. Parallelize even long tests. E and F have fixed shapes.
4. Having verified membership, the whole binary inverse is the emitted path through A,E,F,J with separators for each x in consecutive order, replacing each letter by its reversed code. The G copies share the $O(1)$ packed words of the digit stages. Generating these on all M groups costs O(m) work. Remaining lanes, fixed alphabet expansion, word reversal and packing take O(m) by small tables and prefix sums. No list ranking or reconstruction of a full ordinal permutation is needed.

Use ordinary concurrent-read distinct-write work/span bounds. Constant-length alphabet processing on packed words uses tables on small constant fractions of $\log m$ input bits. Concatenation uses prefix lengths and segmented combinations of partial words. Known output addresses can be assigned by disjoint counts before writing each level. Any $\operatorname{poly}(k)$ sequential distance in the template or across levels is polylogarithmic in m. The constants and the asymptotic regime of k do not describe a competitive practical implementation.

Thus losing the apparent obligation to serve each trajectory of an instance can coincide with **both verification and simultaneous fast evaluation from raw bits**. The proof is not permission to ignore the service costs when an implementation really does use these events.
