# Inverting a run list at input plus packed output cost

Independent foundations inquiry, 12 December 2026. Companion to [Choices](../choices/README.md) and [Interruptions](../interruptions/README.md).

A column with r runs over a fixed alphabet can be inverted deterministically in $O(1+r+n/w)$ work, with $w=\Theta(\log n)$. Read explicit run pairs or the packed column. A batch of arbitrary positive first returns and all their packed spellings costs O(1) more per requested row. Even the general wavelet-tree problem admits linear work in its **run-list** input plus its output. The linear target for arbitrary dense **packed** split lists remains open.

The operation is to ask **how long the answer stays the same**. A run in a split list selects a child for a certain number of visits to this node. Only the path supplying the current root is ticking. Small vectors of clocks and their minima make changing a selected child cost O(1), independent of the length of the path it disconnects and the one it recruits. Interior requests are extra deadlines. One answer can settle many deadlines simultaneously.

Sections 1 and 2 prove a separation. There are exponentially large families of primitive binary columns on which even the best ordered binary grouping of interval products, allowing the best circular cut, requires a factor $\Theta(\log\log n)$ more listed intervals than this decoder takes word operations. This comparison charges explicit records. It leaves open sharing, packing and methods of evaluation which never list such intervals. Section 3 shows the costs on finite columns. The gap on the pinned file remains very large.

## 1. A run-sensitive wavelet decoder and the full inverse

**Theorem.** Work on an addressable word RAM with $w=\Theta(\log n)$, a fixed alphabet and the ordinary constant-time word operations (short tables can be built inside the bounds). Given any n-letter last column L with r equal-letter runs, one can invert at a primary deterministically in
$$
 O(1+r+n/w)
$$
operations and $O(1+n/w)$ words of workspace. Input may be packed or explicit run pairs. The output consists of n packed symbols read in stable-rank order from the primary and reversed. No single-cycle assumption. With Q arbitrarily marked rows, return in addition, for each such row, the **next** marked row in the same direction at strictly positive distance, that distance, and every intervening letter including the departure and excluding the arrival. Charge $O(Q)$ additional time and space. This is input plus output time for explicit run pairs and dense packed inversion, and is scan time from packed input if $r=O(1+n/w)$.

The underlying result is a run-sensitive full wavelet decoder. The following description includes two ways of handling interior marks. The more direct one is useful because the results on interruption supply an equivalence for *arbitrary* columns and the cost of that reduction need not be paid here.

### Time counted at the requesting node

In an ordered rooted tree each internal vertex v carries an array of child choices, called its list. Each visit to v consumes one choice and goes to that child. Child visits are in arrival order. The root receives m requests and all list lengths agree with the counts at the parents. Empty subtrees may be assigned arbitrary dummy paths, or removed. Each leaf has a name. The problem is to report the leaf reached from each of the m root positions, in order, and its local ordinal. A binary wavelet tree on m h-bit words is the complete binary special case. Its path names are precisely the original words.

Assume constant arity, height $h=O(w)$, N vertices with direct child and O(1) path-ancestor addressing, and R total maximal runs across the lists. An example of the addressing is the heap representation of a binary tree on $h\le\lfloor\log_2 m\rfloor$ levels of decisions. In a small forest we may simply tabulate all ancestors of each leaf at cost $O(N(h+1))$. Suppose we also want the root position behind each of q individual list positions. The time bound, excluding prepared addressing and including reading the lists, is
$$
 O(1+N+m+R+q)
$$
with $O(1+N+m+q)$ more words. No ranks on the split tapes, sorting of the requests or global pointer jumping required. Unordered queries can set bits in a mask per list, with IDs scattered to sorted slots by a word prefix count and in-word rank. This takes $O(N+q+mh/w)$, since the sum of all the list lengths is at most mh. The leaves can be queried by ordinal as well.

Cut each run locally after every requested item, and split all the resulting pieces into lengths at most w. The number of pieces is at most
$$
 R+q+\lfloor mh/w\rfloor .
$$
Fetch a piece by looking at the next w choices (a constant number of packed words) and query bits. For a run pair keep a remainder. In either case one can stop on the first change of digit or after the first request with constant work. In particular a nondense query set does not induce a scan of every earlier entry. Use a bit width $\lceil\log_2(w+2)\rceil$ per remaining length including zero and a separate maximum sentinel.

Every internal vertex selects one child. The selected edges divide the tree into disjoint downward paths. Every head is the root or an unselected child. At a head store the path's leaf name, which supplies all its vertex addresses by ancestor lookup. Each internal vertex has a positive timer, the length left of its current piece. Initialize by loading the first pieces and combining paths bottom-up. An empty or exhausted list keeps an arbitrary legal child and a dummy positive timer. Such a vertex will never be visited again, since the total number of times its parent will send to it is exactly the list length. It cannot obstruct an actual root request.

One iteration outputs the current root leaf as many times as the minimum timer on the root path and decrements all timers on it by this minimum. A root that is itself a leaf supplies all m answers directly. For a nontrivial tree the minimum is at most the remaining number of requests, by the root's own timer. Each of the successive paths until this minimum is reached really has the same selected edges. Service **all** zero timers deepest first, including at the final iteration when there are questions. A question at the end of an expiring piece learns the index of the last root item emitted. If the next piece selects the same child, refresh the timer alone. On a change, detach the old child path and attach the path headed by the new child. The incoming path is fully positive. The detached path is fully positive since deeper zeros have already been serviced. Thus no due item is lost or invented. The leaf of the detached head is the former root leaf and the new root takes the incoming leaf. A counter per leaf recovers the stable ordinal. Induction gives the entire required output.

### Constant work per event

Partition the depth numbers of internal vertices into aligned ranges of $B=\lceil\sqrt w\rceil$ levels. Give each path head a vector of the minimum timer in each of its ranges. Unused fields carry the sentinel. Inside each nonempty range put a vector of the individual timers **at the first vertex of that path in that range**, also with sentinels for unoccupied depths. Each vector has $O(\sqrt w\log w)=o(w)$ bits. Stored heads and range starts which cease to be active can be ignored. Initializing one vertex above an existing path requires one update to the local vector at the new head and one to the minima.

Subtract just from the vector of minima. A local vector, when opened, owes exactly its stored minimum minus its current entry in the head vector. All its real fields have had the same decrement since it was stored. Find the deepest zero by two vector queries. Its range starts at a level boundary on the root path and can be found by ancestor address. Split after the switching vertex and replace the suffix. Only the range containing that vertex can split. Its suffix if present, with earlier levels masked out, is written at the outgoing child. Open the incoming head's first range if it overlaps this one. Join it to the retained prefix, installing the new timer. A leaf child may have no range. Every complete range strictly below this one already lives at the correct vertex and keeps the same debt. Update both head vectors by masking and joining, recomputing only the one affected entry in each. For a switch on the last level of a range no local suffix is transferred. An expiration with no switch simply edits one field after opening its range.

All operations on a constant number of these vectors have direct short tables costing $2^{o(w)}$ to build, including address calculations within the vectors. Packed word searches, deposit, extraction and prefix counts use a constant number of tables on sufficiently small constant fractions of $\log_2 n$ as in [Choices](https://github.com/lmmx/mibz2/tree/e4f60f24388d7f2f4d88607fb1a9ef8266ad4778/research/foundations/choices). Share tables over a forest. The logarithmic word assumption relates to the whole problem size. Each iteration ends at least one piece. Charging each repair to its unique piece proves the claim. No assumption about a favourite child or a distribution of requests enters this argument.

### Acquisition from the column

Use Sections 1 and 2 of Choices and Section 2 of [Interruptions](https://github.com/lmmx/mibz2/tree/ddefc0c7f34f383bc1b67abc2730d3a355f1d91d/research/foundations/interruptions). The essential accounting follows. Input pairs are streamed to a packed column by emitting whole word repetitions and a constant number of boundary words per run. A one-letter rank directory gives all nonempty extensions $I(cu)$ of any interval $I(u)$ by a constant number of queries. All tables in the construction use $o(n/w)$ operations and words for large n. Handle bounded lengths directly.

Take $b\ge1$ bits per letter, $k=\lfloor(\log_2 n)/(64b)\rfloor$. The ordinary roots selected by the weighted endpoint rule and the entrances from periodic stretches have total multiplicity $m=O(n/k)$. There are at most $O(2^{6bk})$ tree vertices through depth $2k$ since the roots are $4k$-letter prefixes. This pays for all ancestor arrays and small context computations even with polynomial factors in $\log n$. Each internal vertex takes its list from the original L on one interval. Every ordinary row occurs exactly once among the internal vertices, including the marked ordinary roots. These **disjoint intervals** have at most
$$
 r+\#\{\text{ordinary internal vertices}\}
$$
total runs. Indeed every change within one is a distinct change in L. The missing vertices are periodic, paid separately. No enumeration of the entries of these lists, no writing of propagated labels, and no scan through a sequence of joins to acquire the timers. The next capped run is available directly in L. A leaf header supplies a short packed spelling, its length, and the start of the reached interval. The ordinal adds to that start to give the reached rank.

Apply the forest algorithm with a query at each externally requested ordinary row, taken from a single packed query mask. The root position and original depth now locate every query within an ordinary segment. For comparison the more general terminating-copy compiler in Interruptions would also preserve this work bound. A b-bit expansion of an original run contributes at most b runs. Copying the choices of visits leaves every original choice run intact, and the new stop lists introduce at most two changes per copy at its actual stop. All-zero padding and the runs for root labels have $O((h+1)2^h)$ cost for the original short height h or its doubled expansion, still sublinear within the allowance. No copy needs to be expanded for the direct argument above.

The periodic complement is a family of cycles of stable survivor filters with births at the ends. The number of births is $O(n/k)$. Packed deposits on the open sweep and on the two closing queues, including observations on each, return all periodic pieces and query locations for $O(1+n/w+Q)$, including repeated passes and wholly periodic cycles. Cut the two kinds of pieces at the recovered locations. One can order cuts by piece and offset by linear radix sorting with a constant number of digits of at most $(\log_2 n)/2$ bits. Link the split pieces by an n-bit mask and word prefix counts. Each marked lap is discharged once in total over its queries. Unmarked laps require no traversal for that batch. Periodic substrings and ordinary strings can both be appended at $O(1+\text{packed size})$ per piece. The primary may itself be one extra query; its lap repeats if too short. These facts give the stated time and storage without storing a full word per input run when the input is already packed.

### Scope

The guarantee holds over fixed alphabets, including binary. It supplies deterministic linear work on the **explicit run input with dense packed output** in a model with logarithmic words. For a dense binary column the term r can be as large as n. The previously established packed sublinear bound can be used there. No general linear packed wavelet decoder follows. If entropy parsing, inverse MTF, RLE1 and verification are required they must be charged too. A physical implementation must in particular pay for the choice of ordinary roots. The stated k is a proof parameter, zero before rounding up for most finite inputs of interest. The finite checks will look at meaningful alternatives and expose what each costs.

### What an entropy stream changes

There is a useful corollary for the bzip2 pipeline in a scaling model. bzip2 itself has bounded block sizes. Consider a legal, nonrandomized block with the same fixed alphabet, number of code tables, bounds on code lengths, selector group size, bijective base-two run convention, RLE1 and checksums. Let only the integer capacities for positions, selector counts and block sizes grow, in word-sized fields. Let n count the bytes before RLE1 expansion, r the number of L runs and C the compressed bit count. Include $\lceil C/w\rceil$ for header or selector slack. For a block at the logarithmic word scale, the entire decode including the stored checks can be done in deterministic
$$
 O(1+C/w+r+n/w)
$$
work. This statement concerns decoding a valid block, with no claim concerning error precedence or recovery on corrupt input. It does not use unbounded in-block integers as lookup table keys. The scale parameter can be an upper bound comparable to n, and all input sizes must be addressable.

1. The code-length changes are finite-state, even with no-op padding. Reading a known number of selectors can be split at the last terminating bit by counting terminators in short slices, keeping a scalar remaining count. The selector move-to-front machine is finite. The resulting tape of selectors may be kept packed, with the actual used prefix read by the entropy machine. On valid input only O(n) selectors are needed, so surplus selectors can be skipped during the first step.
2. Huffman tables themselves have bounded descriptions. With a fixed number of possible tables, the partial code, selector phase and offset modulo the group size are also bounded. Decode entropic bits to a stream of fixed-width tokens by a short table on selector slices, source slices and state. Stop each step at an input slice boundary or EOB. Every data token accounts for at least one L position, so the working tape has O(n) bits. The constants in finite-state tabulation are asymptotic, including the number of possible Huffman tables.
3. In that tape find each maximal RUNA/B series at packed scan cost plus one per series. The sequence of low bits is a binary integer to which $2^j-1$ is added for length j in bijective binary. Its entire representation fits O(1) words, by validity. A nonzero move emits a letter different from the preceding one, except that the first emitted letter has no predecessor. The run digits extend the same letter, or create an initial run of the initial head. Thus the total number of nonzero moves and the number of digit series are each at most r. Fixed-alphabet MTF, width calculation and writing packed L cost $O(1+r+n/w)$.
4. Invert as above. To follow the forward convention, reverse a **single** complete f lap at the primary before repeating and truncating. This yields exactly the first-column letters along $f^{-1}$ at that primary, also in a multicycle column for which the lap length does not divide n. For ordinary encoder images it agrees with reversing the whole n-letter f trace. RLE1 has bounded state and bounded amplification. Include the 32-bit CRC register in the transition or use its linear update. Apply short tables and append the packed output. Check the stored value and update the stream CRC.

Steps 1–4 are compatible with constant-fraction logarithmic table keys and precomputation inside the allowance by choosing small slices and handling bounded sizes directly. States can be large constants without being cheap in a machine. The corollary addresses the acquisition question in the work model. The following tests check the new combinatorial operation with trusted columns separately from physical scanner performance.

## 2. An obstruction for ordered interval products

### Price a precise mode of evaluation

Decompression by combining intervals has a subtle mismatch with the machine. I will make a separation. It holds even with the best parenthesization and optimal merging of adjacent equal spellings. Membership in the easy family will be verifiable from the binary column within the bound. There is no hardness assertion about inversion in general.

Consider a succession of layers on m lanes. At a layer emit a symbol on every lane and reorder by a stable sort of these symbols. Lanes at the next layer are in the resulting order. At the end start again at the first layer. The maps around this circle are bijections. In a binary product plan cut the circle anywhere and take a full binary tree on the consecutive layers, with ordered children and each internal node representing the consecutive product of its children. Each internal result has to **list** its maximal consecutive intervals of equal spelling on the m source lanes, or any refinement. One record per such interval. The terminal images on these intervals are consecutive translations, since neighbours emitting the same symbol remain neighbours. Give away the best cut, all the layers and their rank orders, all parenthesization decisions, and the discovery of equal words.

There is an explicit family of primitive binary last columns, length n, with $m=\Theta(n/\log n)$, $\Theta(\log n)$ binary layers and $\Theta(m)$ last-column runs, on which

* Every such product plan lists $\Omega(m\log\log n)$ records.
* The optimum in that model is $\Theta(m\log\log n)$. Balanced bracketing suffices.
* There are at least $2^{m/2}$ distinct members at the same length. They admit inversion in $O(m)$ word operations from packed input, on a logarithmic word RAM including tables, membership and packed output. The expensive part of the first product can in fact handle arbitrary interleavings instead of the special switches used below.

The result also applies to products listing their images on a forest of lanes sorted by a common layer, or spelling partial products starting at any rotation of the full binary circuit, with one convention per product as above. It does **not** price persistent sharing of a run listing or products whose small parts are deliberately left unlisted. It is a literal lower bound on the total number of listed intervals. If packed in short fields the number of records need not equal the work. The easy inversion will use a different representation of the operations themselves.

### The ladder

Let $m=2^k$ and $h=2^d$ with $8\le h\le k<2h$. There are $B=m/h$ frames of h inputs each. Choose a permutation $p_j$ of the lanes of each frame j by swapping any subset of the adjacent pairs $(0,1),(2,3),\ldots$ independently. At layer $t=0,\ldots,h-1$ of component A the item originally at $jh+i$ emits a one iff $p_j(i)=t$. Already identified items emit only zeroes for the rest of this component. Before layer u the survivors form a contiguous prefix in original order. Each frame has $h-u$ survivors. Output order after h layers is first by t and then by j, because stable sorting the one-hot words puts the most recent one last. Compile A as a wavelet tree with one bifurcating spine, continuing along zeroes. At level t that list has exactly one one per frame, with the other two possibilities at the last pair handled in the same rule. There are at most $2B+1$ runs in each spine list. All lists after a one contain zeroes. There are $O(h^2)$ nodes outside the spine including leaves, so this component uses $O(m)$ runs.

The construction of A itself need not follow individual survivors. At an even t the next pair is still at the front of the residual frame. The position of the one is 0 or 1 according to the swap bit. At odd t it is 0. In fact the analysis of the product price needs only that each frame sees every t once. This allows completely arbitrary permutations within a frame when looking just at A.

### A primitive circuit

We will use a fixed map on p groups of q consecutive lanes each, $pq=m$, where q is a power of two. Emit the within-group index j in **most significant bit first** order in component $R(p,q)$. The final lane is $\operatorname{rev}(j)\,p+i$ for initial lane $iq+j$, by stability and bit reversal. A list at any depth of the wavelet tree is p repetitions of equal runs of zeroes then ones, so there are at most $2p(q-1)+q$ runs counting leaf headers. Next apply $R(1,q)$ on the new leading digit with a trailing coordinate of size p held untouched. That is, for each leading value v emit its bits high first at all p lanes. The output lane is $\operatorname{rev}(v)\,p+i$. The list at any node has just two runs accounting for all the p repetitions, and there are q leaves. Together this pair transposes the two digits, sending $iq+j$ to $jp+i$. Denote these two successive components by $\operatorname{Tr}(p,q)$. Even bit reversal requires no rearrangement of an *input* in this construction. All those control lists are fixed runs.

Use the following seven components, each followed by one separating layer with a constant symbol.

1. A.
2. The two components of $\operatorname{Tr}(h,B)$.
3. D, one bit taking each current lane $x=jh+t$ to the low bit of the desired lane $jh+p_j^{-1}(t)$, with one zero and one one per pair. Its stable sort maps x to $b(m/2)+\lfloor x/2\rfloor$ with that bit b.
4. The two components of $\operatorname{Tr}(2,m/2)$.
5. G, a single bit that is zero only on the last lane.

After the first three components the original lane $jh+i$ is at $jh+p_j(i)$. After the first six components it is back at $jh+i$. The last component increments with wrap. A full round therefore takes lane x to lane $x+1\bmod m$. All positions of all layers are visited on a single orbit.

Use the column construction of Choices Section 3. For each component a separate ordered alphabet $0_c,1_c,s_c$. Place its wavelet node intervals in order of the reversed split names followed by $s_c$. Write the next split bits with the component's two letters. At a leaf write the separator of the next component. Sorted ranks within each individual layer are exactly the ones in the preceding analysis, by the prepend rule. Use primary the first root lane of A. All seven components are constructible from the $m/2$ choices in $O(m)$ operations on runs, including placement by reversed name. Visit only nonempty nodes in A, for example by sorting its polynomial in h number of short path names. No interior bit of the h-letter spelling needs explicit processing per lane.

There are 21 letters. Give the letters of A codes numbered 0,1,2 and so on by component. Apply the binary expansion $001a_1 1\cdots a_5 1$ of Choices Section 3. There are now
$$
 H=13(h+4k-2d+7)\quad\text{binary layers},\qquad n=Hm.
$$
They are considered in f order, consuming codes low bit first. Every projected ordering on a phase equals that obtained from the previous phase by a stable sort. This follows by restriction since the one-step sort maps the entire previous phase bijectively onto this one. The global rank order can interleave different phases. The binary column has $O(m)$ runs. Each proper-suffix group is a relabelled stable subsequence of the 21-letter column and there are constantly many groups. Conversely every adjacent difference in the original column appears as an adjacent difference at the group of the longest common suffix of the two codes, with the two preceding bits different. Different adjacencies of the original column charge different pairs of positions. A alone has $\Omega(m)$ original run boundaries, from its first h/2 split lists. Thus there are $\Theta(m)$ binary runs. The orbit is primitive, since it is the entire stable-rank cycle with a constant stretch. Identical expanded inputs imply identical original courses in through-lane order at the fixed primary, which recovers every swap.

### Lower bound

If two lanes agree on an emitted word, and are neighbours, they are neighbours at every intermediate phase. Thus the image of an equal-word interval at a later phase is a consecutive interval there. Consequently extending a product on *either* side never decreases its minimum listing size. More directly, projection to an internal subproduct carries a partition of m lanes into equal-word intervals to another such partition, possibly in a different order.

Distinguish one binary layer in each of the first $h/2$ A steps, that emitting the low data bit of the code. The two A letters differ there. The earlier code bit was constant. Let a product cover l such distinguished layers. Even starting at the first of them, each of the l values of t has exactly B surviving representatives in the active prefix, one per frame. Those representatives spell a one in its distinguished position and zeroes at all the other such positions. Each frame there has at least two survivors. Therefore a constant word interval can contain at most two of these representatives of a given t and cannot mix distinct t. There are at least $Bl/2$ intervals. The same bound holds from the actual start by the preceding projection. For a product passing through the cyclic end, take its larger uninterrupted portion of the distinguished layers. This gives $Bl/4$ for every starting cut.

Summing l over internal nodes charges each distinguished layer once per ancestor. The sum of those depths is at least $(h/2)\log_2(h/2)$ by the prefix inequality for a binary tree. This proves the lower bound. Conversely composition of two projections of listing lengths $a,b$ uses at most $a+b$ intervals. Translate the first list to its ordered images, refine there by the second and return. The total number of runs across the single phases is $O(m)$ including the 13 binary layers of each letter. To see this for intermediate code positions, a fixed suffix class is a stable subsequence of the original phase, and there are only constantly many such subsequences and layers per phase. The sums for the seven components were given above. A balanced tree has height $O(\log h)$ and hence total listing cost $O(m\log h)$. This is an upper bound on entries, independent of how those entries are ordered in memory.

### Solve the ladder directly

All unknown lists in the 21-letter column are in known positions with known sizes. In the binary expansion the entire group of the one-bit suffix '1' begins precisely at the total zero count of the binary L (every nonempty code and suffix ends in one). Subscript this group by original rank x to get the low data bit of the x-th original L letter. This supplies the split masks on A directly. The other positions are determined by the family description.

Start with a mask of all m lanes present. At each t take the spine list of its current length. Deposit its ones into the current live mask. The marked positions are exactly the original lane numbers receiving t. Write their results and erase them from the live mask. Across h layers this takes $O(mh/w+h+m)=O(m)$ operations, including the cost of enumerating and naming the lanes. This algorithm allows an arbitrary sequence of stable deletions of the right sizes. It also implements general unranking by rounds, where a round supplies the positions of all deletions in a bitmap. There is no per-lane operation on a success inside a whole-word deposit.

Verify pair swaps if required. Rebuild the seven components by the formulas above, compile their binary masks and compare for exact equality to the input, including the designated primary. Thus membership can be checked without relying on any promise. From the length, k and h are found by testing $O(\log n)$ integer values with h the largest power of two at most k. The length is strictly increasing in k. All headers, controls, code comparisons and optional rejected preliminary work cost $O(m)$ on inputs of a matching length. For each actual lane, the first-visit order is known, one-hot word given by the recovered t, the two reversed ordinals from each transpose and the two control bits obtained by the formulas. Emit each full course in $O(1)$ word operations, including all separator symbols and code expansion. A small fixed number of tables with $k/4$-bit keys plus $O(\log k)$ control bits suffices for bit reversal, code expansion and word reversal. Unaligned stream writing pays O(1) per word. Output in f order or reverse as appropriate.

Independent masks here have enough entropy for an exponential family but can also be read individually by the pair formulas for this restricted source. This is an example of a general method winning over a specified type of explicit product. The proof does not require that deposit is the only way to beat that product, or that every inexpensive solution must detect a ladder.

### Exact optimization checks

ladder.hpp and test_ladder.cpp. The constructor uses a sparse tree of prefixes and packed suffix-group writes from runs. The recognizer reads the first variable bit group directly, solves the ladder by deposits, certifies the switches and compares against a fresh construction. A full round is then available as frequencies, bits of the two block transposes and the other known control bits. The finite emitter uses a four-letter table. For $k=8,\dots,16$ every bit matched a full dense traversal, which was also checked for a first return only at n. All 158 single-bit corruptions tried were rejected. Independently 180 general sets of frame permutations were recovered via the same deposits. These are checks of inverse BWT on mathematical inputs, not complete bzip2 streams.

For four sizes I also solved the global optimization over every binary grouping and cyclic cut. For each phase i let $D_i(x)$ be the number of initial agreements on adjacent lanes x and x+1, capped at H. Compute them by two backward passes (initial suffix unknown at distance H), retaining the exact histograms from the second. Different bits give 0. Equal bits give one plus the number at the consecutive images. For each length q the exact listing cost is one plus the number with $D_i(x)<q$. I checked every subproduct against the distinguished-layer bound and sampled small explicit word lists. Ordinary dynamic programming over (i,q), children $(i,j)$ and $(i+j\bmod H,q-j)$, gives the optimum with cost zero on a single layer. Minimize over i at length H. Here worst is the maximum *over cuts of the optimum for each cut*. These numbers count internal results only.

k | binary n | full-column runs | layer runs | best | worst | deposit words
---:|---:|---:|---:|---:|---:|---:
8|136,448|2,360|2,487|4,911|5,166|32
10|652,288|9,220|8,501|18,251|19,274|128
13|6,496,256|73,246|63,727|141,979|150,170|1,024
16|67,305,472|579,548|506,740|1,205,140|1,270,675|16,384

The last column prices only the ladder's masks. It excludes writing all m assignments, recovering known layers, certification, inversion and output. The actual full-column and per-phase counts differ because the projected phases need not be contiguous. Timings of these proof checkers have no standing as a decoder comparison.

## 3. Finite costs

I tested two separate versions. Both use finite caps and 64-bit vectors of eight byte lanes, with 255 unused. A lane decrements by a masked scalar. One unsigned minimum and one last zero lookup are enough to find the affected range. The comparison and zero selection are also implemented without any unusual instructions.

* timers.hpp and test_timers.cpp. Full binary tree with both a packed and a run-list input on each case, range widths from 1 through 8 with selected values, and caps from 1 through 64. The packed fetch is a word extraction and a scan for the first bit opposite to the low bit. The run-list version takes widths and alternates. Paths are addressed by prefix. The audit independently enumerates *all paths* after initialization and every nonfinal emission for the small cases. It checks coverage, timers, selected edge, sentinels, range debts and head vectors against the actual consumed counts. The large cases include repeated values, long alternating sweeps and uniform values, to height 17. **130,092 cases**, 129,996 audited, 45,720,280 path checks, 4,927,368 words, 62,699,134 split bits. Both inputs yield the same sequence, 12,127,773 capped pieces, 3,285,954 batches, 6,508,153 switches serviced, 17 expirations tied at once. This version skips repairs after the last answer.
* timed_orbit.hpp and test_timed_orbit.cpp. The actual fixed-alphabet forest is grown directly from a packed column index. At a single-child node with no request, bypass the timer, retaining its letter in the terminal word. Keep a table of ancestors along the remaining path at each leaf. Use the union of bit-plane mismatches and a separate first-request mask to stop the next timer. This version services **every** expiration, including the last. A cut on a marked occurrence recovers its location in the last answer of that same batch. The periodic solver of Interruptions and the scalar verification of assembly are reused. 22,594 cases, including every mark subset through length six for binary and four for ternary, random columns through 256 letters, perturbed repeated stretches and high multiplicity rotations. 2,592,391 rows, 1,340,419 marks including 173,811 on open periodic paths and 125,110 in closed periodic components. Maximum retained height and simultaneous expirations **54**. All 2,230,635 letters on the requested paths, all departures and arrivals checked against direct counting sort. Both versions checked under ASan and UBSan.

### Comparison with the interval obstruction

The ladder examples from Section 2 can be solved economically without first recognizing them. The proof is the new $O(r+n/w)$ bound, since their $r=\Theta(n/\log n)$. Here is what actually happens on the four *same inputs* used for the cut and parenthesization optimization. test_ladder.cpp now also accepts the compile-time TIMED switch. In addition to the mask solution and dense comparison, it runs the general algorithm on the **binary column and the primary alone** at window width 32. The answer is checked at every position.

k in ladder | n | context intervals generated | internal intervals | active timers | capped pieces | marked segments
---:|---:|---:|---:|---:|---:|---:
8 |136,448|1,504,639|48,376|711|1,794|7,039
10|652,288|2,682,456|128,176|2,631|7,660|34,107
13|6,496,256|3,628,364|332,001|13,757|73,623|348,614
16|67,305,472|3,639,307|400,607|21,013|528,390|3,340,523

Here marked segments include all auxiliary cuts and the primary. The $k=16$ case involves 4,142,887 decisions at retained vertices, 511,192 original runs at them and 490,179 switches. Listing 1,205,140 product intervals is a lower bound on **one part of another operation**. The finite timer program visits more contexts than this. The strict separation is asymptotic. No speed ratio follows.

### Acquisition dominates on actual columns

One pinned Wikidata copy. Take the primary and the final 256 L ranks, clipped to the block, without withholding any of their data. Window width 4. All 431 blocks verified. Inverse text and every query's spelling, next mark and first return compare exactly with stable sort. On the 233 large blocks, 209,697,662 rows and 59,881 marks:

* 26,223,325 internal nodes, 25,797,617 bypassed. **425,708 active timers** including 3,569 single-choice nodes with marks.
* 12,361,830 visits at those nodes. 2,887,883 local runs. **3,023,523 expirations**, 2,462,175 actual switches. Maximum retained depth and maximum simultaneous expirations both 3.
* But 256,379,837 contexts generated, 11,518,157 roots, 12,407,707 terminals. 93,846,164 root requests. Even combining equal consecutive terminal names within each emission gives 13,493,640 emission batches including the 11,231,310 roots collapsed to a single terminal. 93,863,742 segments after cutting. Private serial proof checker, with scalar topological construction, output and sorting. No timing credit.

The dynamic choices really can be reduced to a few million. The roots and the final composition have to be addressed together. The context budget and the window that the proof requires are impractical at this scale. Finite widths in these checks are experimental choices. No physical claim, no comparison of priority with the literature and no conclusion about worker throughput.

### Reproduction

The test directories use the headers in the adjacent choices, packed-inversion and interruptions directories. In this directory on Linux with GCC, run the following. Optional -msse4.1 and -mbmi2 on supported CPUs.

~~~sh
set -e
d=$(mktemp -d)
for name in test_timers test_timed_orbit test_ladder; do
  g++ -DTIMED -std=c++20 -Wall -Wextra -O1 -g1 -no-pie -fno-omit-frame-pointer \
      -fsanitize=address,undefined -fno-sanitize-recover=all "$name.cpp" -o "$d/$name"
  if [ "$name" = test_ladder ]
  then "$d/$name" 13 32
  else "$d/$name"
  fi
done
~~~

To limit memory and time on the largest binary case use 13 as the first argument of the sanitizer build of test_ladder and use the optimized build below through 16. The first argument is the maximum exponent. The second is the context window. Standard output gives the comparison for interval products, standard error the timer counts.

~~~sh
g++ -DTIMED -std=c++20 -O3 test_ladder.cpp -o "$d/ladder"
"$d/ladder" 16 32
~~~

For Wikidata generate the trusted observation file following the [instructions in Interruptions](../interruptions/README.md#reproduction). Use the complete observation, without withholding the suffix. Set E to the observation file. Use the same primary and last ranks as marks.

~~~sh
g++ -std=c++20 -O3 test_timed_orbit.cpp -o "$d/solve"
"$d/solve" 4 256 < "$E" > "$d/columns.csv"
python3 - "$d/columns.csv" <<'PY'
from csv import DictReader
import sys
a = list(DictReader(open(sys.argv[1])))
assert len(a) == 431
for z in (a, [x for x in a if int(x["n"]) > 500000]):
    print(len(z), {k: (max if k in {"height", "peak"} else sum)(int(x[k]) for x in z)
                   for k in z[0] if k not in {"id", "k"}})
PY
~~~

The C++ programs test the inverse semantics and count finite operations. They take column and trusted entropy inputs, with no hostile-input or parser claim.
