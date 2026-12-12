# Inverse BWT and the whole wavelet tree

Independent foundations inquiry, 12 December 2026.

**Equivalence of two open algorithmic goals.** On a logarithmic word RAM the following expected work bounds are equivalent for always-correct algorithms.

* $O(1+n/w)$ to invert any n-bit last column at a primary.
* $O(m)$ to reconstruct all m input words of a packed binary wavelet tree of height at most $\lfloor\log_2 m\rfloor$.

The first task uses stable rank, even for columns with several cycles. We spell this out because the converse uses them. The forward reduction, from a column to one tree, works **deterministically** and for every fixed alphabet. The converse, from a tree to columns of expected total linear packed size, samples random bits. A fixed six-letter encoding reduces further to binary. No linear-work implementation of either task is claimed.

Why give up the permutation viewpoint? On a large class of rows, *the bits for all decisions are already presented in exactly the order required by a wavelet tree*. Each input position occurs in a single node. The rest form cycles of ordered filters. There even the complete pairing, including travel times, is computable at packed scan cost plus the number of failures. Conversely, pairing the unknown tree with another whose packed lists are easy to generate makes its decisions visible as a primary trace.

The [earlier bound](../packed-inversion/README.md) of $O(n/\sqrt{\log n})$ for fixed alphabets sends the same letter observations across the column many times. Here the outside cost matches the size of the input in words. Applying the converse also gives expected $O(m\sqrt{\log m})$ for the tree task via that earlier algorithm. No priority claim relative to the literature. No i9 timing implication. See Section 4 for finite costs.

Use $w=\Theta(\log N)$-bit words with sufficient address space, Boolean operations, shifts and ordinary word arithmetic. N denotes the length parameter n or m. Allow fixed constant factors in this relation, uniformly in input size. A constant number of machine words suffices for indices and products in the bounds. Charge the construction of tables. The randomized reduction uses independent uniform w-bit words. The f convention outputs n successive L symbols under stable rank starting at the primary. Reading this stream backwards gives the inverse for a valid BWT.

## 1. From column to tree

Let a **wavelet tree** represent m h-bit words. At an internal node the next bit of each arriving word is written in arrival order. The children receive the respective subsequences in that order. Decoding asks for the original m words in order. Assume the lists are packed, with their boundaries available. There may be empty leaves and repeated words. This is also the ball inheritance problem with every query from a root to a leaf asked at once. We want the batch, with no index left afterwards. If necessary the ordinal at a leaf is obtained by counting its arrivals in the decoded sequence.

**Reduction theorem.** On a word RAM of word size $w=\Theta(\log n)$ with space to address the data, inversion of an arbitrary n-letter last column over **any fixed finite alphabet** reduces deterministically to one such decoding, with
$$
 m=O(1+n/w),\qquad h=O(w),\qquad 2^h\le n^{1/3}
$$
for sufficiently large n. Outside that one operation the work and space are $O(1+n/w)$ words, including all construction, tables, and packed output. The leaves can be supplied with lookup information for the endpoint rank, the distance and the entire spelling. In an unpadded forest form the total length of the split lists over the original alphabet is exactly the number of ordinary rows defined below, and these lists are **disjoint substrings of the input in their original order**. No permutation of the contents of these lists is needed to obtain that form.

A linear-packed-cost wavelet decoder would therefore suffice for optimal packed inversion on a fixed alphabet. The reduction is useful even without such a decoder. It identifies a residual problem with known storage and physical interactions. I do not claim linear work for that problem. Section 3 gives the converse for arbitrary columns.

### Contexts

Write f for stable rank, g for its inverse and $S_x$ for the infinite word starting from the first-column symbol of x and following g. Thus $S_{f(x)}=L[x]S_x$. The $S_x$ are in rank order including ties, by induction on prefix length. Denote the interval for prefix u by $I(u)$. Prefix counts of c in L at both ends and the base of c give the interval for $cu$. More precisely, the c entries of L on $I(u)$ are taken by f to $I(cu)$ in exactly their existing order.

Give a letter b bits, b fixed and at least 1, and take $k=\lfloor(\log_2 n)/(64b)\rfloor$. Handle bounded n directly. Build simple one-letter rank directories on L (prefix before each packed word, plus small tabulations). Enumerate all context intervals through length $6k$ by the preceding rule. Even $O(2^{12bk}\operatorname{polylog} n)$ computations and words are affordable. All packed comparison, search within a word, extraction, deposit, enumeration of set bits and unaligned stream operations below can use tables with at most a small fixed fraction of $\log_2 n$ key bits, plus $O(\log w)$ bits. A word has a constant number of such pieces. Enumerating d bits individually costs an additional O(d). Full constants here can be terrible.

Call the $3k$-prefix a type. If its least period is at most k it is **periodic**, otherwise **ordinary**. The periodic types have unique two-sided periodic extensions. Two such extensions agreeing for $2k$ letters agree everywhere, since an overlap of length $q+r$ for periods q,r makes q also a period of the second extension by checking r adjacent places. In particular if two periodic positions differ by at most k steps they are aligned and all intermediate positions are periodic. Hence on all cycles together there are $O(n/k)$ finite stretches of each kind. Wholly periodic or wholly ordinary cycles are treated separately from finite stretches.

### Selecting ordinary roots

In every length-k g-window of ordinary positions all k types are distinct. Repetition would imply a period smaller than k. Give the ordinary types a common priority order such that at most $2n/k$ windows in total have their minimum at either end, counted with occurrence weights. As in the earlier bound all window weights are known from contexts of length $4k-1$. Among still active window types assign the next smallest priority to a participating type with endpoint weight at most $2/k$ of its weight in the remaining windows. Such a type exists by summing, and deleting the windows it covers proves the bound. A direct implementation stores both weights per type, rescans the list of types for a choice, and on each deletion updates at most k weights. Even recomputation by one scan of all contexts per round fits the small-context budget.

Mark the **start of the window** if either endpoint wins. Both cases use the start, unlike the earlier bound. Mark also any ordinary x with periodic $g(x)$. These are the first ordinary positions after periodic stretches in f time. Call the ordinary marks M. Membership of a rank in M is decided by its $4k$-prefix alone. Every stretch of $2k$ ordinary positions contains a marked window start. A minimum type has room on at least one side to win a window wholly inside with that type at an end. Any wholly ordinary cycle also receives a mark. In particular no trajectory of $2k$ ordinary positions can stay strictly between cuts, including a trajectory reaching the end of a finite stretch.

### Disjoint wavelet trees

Begin one root for each nonempty $4k$-prefix interval of M. From a node $I(u)$ at depth d, for each c make a child for $I(cu)$, omitting empties. Stop upon meeting a rank in M at positive depth or any periodic rank. The entire child knows this status since u includes enough future. Child order inside an interval is precisely stable propagation by the corresponding letter. The traversal in f time from M always stops in at most $2k$ steps. Otherwise its next $2k$ positions are all ordinary and unmarked. For a periodic hit this is its first row following an ordinary row, called a birth.

Every ordinary rank occurs at exactly one internal node. Follow g to the most recent ordinary mark without passing a periodic row. There is one. An all-ordinary cycle contains a mark, and a finite ordinary stretch begins in f time at a mark. The distance to that mark, the intervening letters and root name fix the node. Following f from the mark reaches the specified position before stopping at any other boundary. The leaf intervals partition the ordinary marks preceded in f time by an ordinary row, together with every periodic birth. This argument works in the presence of cycles and repeated infinite strings.

The node lists are now just **L restricted to the internal intervals**. For root rank x the decoder returns its leaf and the order of its arrival within that leaf. The latter order is obtained simply by counting occurrences of the decoded leaf name, since each leaf belongs to a unique root and all filters were stable. Hence we know the actual rank of the other end by adding its ordinal to the leaf's interval start. The filter path gives all d letters $L[x],L[f(x)],\ldots$ in order. Each leaf carries O(1) words of lookup data. This completely describes the ordinary segments in the **order of their starting ranks**, including the address of either end.

To use one ordinary binary wavelet tree, order the roots by $4k$-prefix and give each root occurrence its root name then its successive b-bit filter symbols, zero padding to length $h=6bk$. Paths in a root are prefix-free. The upper root-name levels are known runs. Expand each constant-arity node into a binary one of depth b by a constant number of stable packed partitions. Leaf padding is all zeroes. There are $O(2^h)$ nodes and $O(h\,|M|)=O(n)$ bits including padding. Writing a run or a node list of j bits costs $O(1+j/w)$, so the conversion is within the budget. The root names can be ordinals of prefixes in a fixed bit order. The exact h leaves ample room under the stated bound. Empty output from this stage is permissible.

### Boundary cases

For a hit on a periodic phase, the next jump from a birth to the first ordinary rank is supplied by Section 2. Its spelling can be a repeated period plus a last exceptional letter. All first and last ranks of segments can be indexed by a bit mask of length n and its prefix counts on words, or short dense interval bases. A position outside M on an ordinary stretch can be taken directly to the next boundary by at most $2k$ ordinary rank requests. This costs $O(k)$ just once for the primary. Section 2 handles a primary inside a periodic phase. Append segment spellings in f time to a packed stream until n letters, truncating the last. If a marked start repeats, repeat its lap by packed copying. For a primary inside a segment one can save the first encountered boundary cursor and repeat the entire suffix from there. On a wholly periodic cycle the spelling is periodic directly. Output in this orientation writes L letters backwards from the right edge to give the usual inverse. For the alternative g convention (reading first-column symbols from p along g) first obtain a complete f lap at the first boundary reached. This takes at most one visit per reduced segment. If $a$ symbols were read before reaching that boundary, p is $a$ places before the start in that cyclic lap. Rotate to p, reverse, then repeat and truncate. This applies even to a cycle whose length does not divide n. A wholly periodic cycle can use its own lap directly.

## 2. A cycle of filters with births at both ends

### Abstract operation

Take q ordered lists of sizes $a_i$, total A. Each carries a bitmap indicating the entries that survive to the next list around a directed cycle. The surviving subsequence is identified, **in order**, with one consecutive sublist of the next list. Its complement is born there as a prefix and a suffix. A zero in a survival mask is a departure. Births and departures thus number the same, say D each. A path starts at a birth and follows successive survivor links to its departure. Remaining closed trajectories never see either event.

**Theorem.** Find the departure for every birth and its exact number of traversed positions in deterministic $O(q+D+A/w)$ word operations and storage, with the same table conventions as Section 1. A designated position may ask the same question or recover its cycle. No bound is made on q relative to w, apart from the ordinary addressing assumption. The input masks are packed. A list cell does not carry an integer identifier in the input.

This is an actual class of computations where a large portion of the repeated control is inside a cheap physical operation. The complexity includes installation of the identities for all exceptional events. The bounds charge failures individually and successful bits by packed words.

### Open one round

Cut at a reference list 0, of length a, choosing its phase to contain a designated position if needed. Begin with all a positions in order, as distinct implicit items. At each of the q steps delete the items at the zeroes, recording their exits. Prepend and append the new births in the next list, including births in the reference list at the last step. A birth records its phase and position. An initial reference position has its own distinct identity, even if it was born at phase zero. A deletion knows its original item and step number. In this open calculation a phase-zero birth at the end is a *new* item with no steps yet taken. Order among the original reference items is preserved, and every surviving one is in a common middle interval of the final list. Newly born items cannot enter this middle.

Here is how to process one such round within the budget, even if the reference list is enormous. Maintain a deque of consecutively numbered slots, a live mask M, and implicit identities on the first a slots. Further slots come only at the two ends, in known left and right order, with a record per new item. If W is the survival stream of the current step, the new live mask before births is **deposit W into M**. Enumerate the removed slots by xor. Prepending and appending are stream updates. One sweep costs proportional to live range length divided by w plus the number of listed deaths, with O(1) per phase. Empty ends on a partially used word are masked. The deque can be an array with D extra slots at either end.

Rebuild the survivors contiguously when the total occupied-and-dead span exceeds twice its live population. Copying identities explicitly then, including any implicit ones, costs O(1) per deletion charged since the previous rebuild. Installation of a shorter explicit array need only touch that many cells. The active span in each next step is at most twice the live length. A reserved array need only initialize its masks. This proves the round cost. The ordered subset of killed **reference** indices E is available by setting one bit per death in an a-bit mask. At the end the surviving new births number $|E|$ and can be enumerated in order by scanning the live masks in their two outer ranges. Their positions and phase indices are needed. A compact prefix count on M gives each its final ordinal.

### Close arbitrarily many rounds

Put $b=|E|$ and let l be the count of new surviving births to the left. On reference positions outside E the one-round map is exactly
$$
 i \longmapsto l+i-\operatorname{rank}_E(i),
$$
where rank excludes i. Everything between the l-th and the next death is fixed. Here that means the open interval after the last of the first l deaths and before the first of the other $b-l$, with missing boundaries at −1 and a. A fixed reference position gives a q-step cycle. If $b=0$ everything is fixed.

On the left, from the start through the l-th death inclusive, process positions in increasing order. The initial FIFO holds just the l surviving left births in final order. For each position take its oldest live label. On a surviving position put that label at the tail. On a death settle the label's path by the recorded terminal of the corresponding reference index. Indeed the j-th requeue becomes the $(l+j)$-th position, exactly the displayed formula with zero-based j. No queue entry remains after the l-th death. The right side is identical in reversed order, starting with the $b-l$ right births from the right edge. Any births already paired inside the open round do not participate.

Skip entire rotations without any deletion. Make a bitmap for the side's incoming births in birth order, initially all live. Read the sorted death positions of this side from an a-bit mask with rank directories. For live count d and current reference position j, if the next death is at u then skip $\lfloor(u-j)/d\rfloor$ **whole passes** of d slots. Add this to the pass number. The next d reference slots contain at least one death. Deposit their death bitmap into the current live mask of birth labels. Each removed label is matched to the corresponding death in order and has precisely this pass number as its count of earlier requeues. Iterate on the smaller live set. If the span is more than twice the remaining population, compact it by scanning the live mask. The number of nonskipped rounds is at most D. There is room for all d reference slots through the side boundary since d deaths are still required. Summing d over all processed rounds on both sides gives at most a. A round costs $O(1+d/w+\text{deaths})$ and those d slots really were traversed. Compaction is paid by removed labels. An interrupted query is one extra select of the appropriate live ordinal and a pass offset by division. Thus both passes use the **same deposit operation**.

For space in the open sweep, reserve an a+2D **bit** range with the a positions implicit in the middle. Give only new records full labels in two extra arrays of length D. At the first compaction the survivors requiring explicit names already number at most D. Recenter their array at the same start and continue adding births at its two ends. Thus the O(A/w+D) storage claim does not rely on an unused O(a)-word reservation. Bounded-constant overflow in arithmetic on indices is handled with a constant number of RAM words.

All path lengths follow by arithmetic. A birth at step j entering a final reference slot has already traversed $q-j$ positions. Add q per completed future requeue and the open-round exit distance of the terminal reference position, including its death. A designated reference that follows the same item subtracts the prefix already spent at the time of its visit. The pure q-cycles have no terminal. If required, the positions on one such cycle can be read in O(q) steps by recording the designated reference item during the open sweep, or by rank from the original masks.

### Why the periodic part of the inverse has exactly this type

Group periodic types by their primitive cyclic period and use the phase order of f, so predecessor letters come first. Include all q phases even if some intervals are empty. At phase i the successful slots have the unique letter in L expected just before the phase. The mask is built by comparing to this constant in packed slices. f takes these slots in order to the interval for that preceding letter and the entire $3k$-type, a contiguous subinterval of the next phase. The other entries leave the periodic types by the overlap argument of Section 1. Conversely a periodic position born outside this subinterval has ordinary predecessor in f time. Thus $D=O(n/k)$ in total and the total number of phase headers is bounded by $k\,2^{3bk}$.

The f spelling from a birth through its departure consists of the expected letter pattern for all but the last position, then the actual failure letter. The first ordinary position reached is f at that departure, computable by a rank query, and is in M. A closed all-periodic component simply repeats its phase word. A substring of a period and any repeats can be delivered for $O(1+\text{packed output size})$ with a small table of packed periodic words, since periods cost at most bk bits. The entire solution of these orbits costs $O(1+n/w)$ outside the ordinary wavelet decoder. The central interval identifies all ranks that agree with a period forever.

## 3. From tree to columns

### Claim

Take a word RAM with $\Theta(\log N)$ bits per word, able to address the input, plus access to independent uniform words. The following two tasks either both admit algorithms taking an expected linear number of operations in the respective sizes, or neither does.

1. Given an arbitrary n-bit column and a primary p, return the n bits $L[p],L[f(p)],\ldots$ packed, size $\lceil n/w\rceil$. Equivalently take their reversal.
2. Given a packed binary wavelet tree on m words, of a common $h\le\lfloor\log_2 m\rfloor$ bits, reconstruct all m words in input order, size m. Use the lists with their boundaries for the full tree, empty lists allowed. The size charges a word per answer even when h is small.

Task 2 implies task 1 by Sections 1 and 2. If the resulting m is too small, pad the root with dummy zero words by appending their zeros on the leftmost path. Padding to the scale of $1+n/w$ ensures $h\le\lfloor\log_2 m\rfloor$. This implication is deterministic. The following converse makes no such claim of determinism. Neither implication says that scan time has been achieved.

### A short tree suffices

For large m first reduce the height to $h\le(\log_2 m)/4$ by splitting into a constant number of horizontal bands. In one band concatenate the *inputs* of its trees in order of the entering nodes. This can be done **before decoding**. For every path inside the band concatenate the corresponding split lists in the same order. Filtering a concatenation preserves the component order on each side. Packed work is linear in the number of original nodes plus the number of packed words. The resulting single tree gives the answer within that band given its root ordinals. Processing the bands in order, keep for each original input the next node and current coordinate within it. To find the new coordinate just count arrivals at that node in original order. There is a unique earlier path for each node, and it was stable. This takes O(m) work. The height zero case is trivial.

### Compose two trees without evaluating either

Suppose r rows remain. Use the original tree restricted to them as a first component A. It gives a bijection P from the r input ordinals to ordinals in the leaves read in **bit-reversed path order**, with ties in stable order. P is unknown. Construct independently a wavelet tree B whose root inputs in that leaf order are sent to a *uniformly random permutation* Q of $[0,r)$, as described below. Use $d=\lceil\log_2 r\rceil$ in B. For output ordinal j, its split bits from first to last are the bits of j, low first. In particular they identify the next root ordinal of A, without any need for tags or an explicit Q.

The following column implements the two maps in cyclic succession. Use six letters in order $0_A,1_A,s_A,0_B,1_B,s_B$. For each component in order, arrange its nodes by the lexicographic order of the **reversed** split path followed by its own s. Each node gets a contiguous interval, one rank per arrival in its order. For an internal node write its split list on these ranks using that component's two bit letters. For any leaf write copies of the **other** component's s.

Why this works. The stable sort on a bit c prepends c to the reversed path name, so the receiving intervals, in order, are exactly the nodes whose reversed paths begin with c. Their lengths agree with the corresponding source counts. The s entries from the leaves, in their existing order, fill the receiving root. The layout itself is postorder of the reversed-name trie with zero child before one. All full node intervals are available by reversed bit indices (a short table, or incremental enumeration). Work and storage are
$$
 O(1+2^h+r+r(h+d)/w).
$$
With primary the first A input, a traversal of $r(h+d+2)$ symbols gives r complete pairs of paths. Read the A bits to recover the word at the current A ordinal, then the B bits to recover the **next A ordinal**. No cycle lengths or ordinal at the other end need be known in advance. Stop at the first return to zero.

### Randomize without ever spelling the permutation

At a node of B with s arrivals, prescribe as many zeros and ones as there are still possible low-to-high codes for each child. Since the codes represent the interval of integers from 0 to r−1, the counts for any low prefix differ by at most one. (An internal node can have one empty child.) Generate a uniform subset of exactly the requested size at each node independently. The choices specify a uniform permutation. Indeed each permutation is specified uniquely by these choices, and all have the same probability.

Fill the bit list with independent fair bits. If its count is off, pick positions uniformly, rejecting any that are not the current surplus bit. Flip until the count is right. The target law is uniform by invariance under permutations of positions. Each flip costs a bounded expected number of trials, and the expected number of flips is at most $(\sqrt{s}+1)/2$ by variance. Uniform positions can be drawn from words by rejection with probability of success at least a half. Across all nodes the square roots have sum $O(r)$, by Cauchy–Schwarz per depth and summing $\sqrt{2^i r}$. The total expected work including popcount, initialization and the controls themselves is $O(r+rd/w)$, with no table of evaluated endpoints.

### Thin and repeat

Conditional on everything from earlier iterations, QP is uniform. Its cycle through 0 has uniform length in $[1,r]$, by directly counting cyclic orderings of any chosen length and permutations of the complement. Thus the expected residual size is $(r-1)/2$. Mark the unvisited inputs of A and pass *one bit per position* down the tree, with the original splits. Each list is itself filtered by the incoming mask. Pass corresponding child bits by stable extraction using the old list as selector. Filtering at leaves and carrying the original indices at the root preserve exactly the requested residual problem. The work has the same bound as compilation.

Stop calling the inverter below $\lceil\sqrt m\rceil$ remaining inputs. There direct scalar propagation through the remaining lists, each residual item once per level plus $O(2^h)$ headers, takes $O(m)$ time. In all earlier calls $2^h=O(r)$ and $\log r=\Theta(\log m)$, so the cost per call outside the inverter is expected $O(r)$. The conditional expected decrease gives $\mathbb E\sum r\le 2m$. The bit column has length $\Theta(r\log m)$ up to constant-factor alphabet conversion. All uses of an expected linear inverter can be with fresh randomness. The entire reduction is Las Vegas. There is no assumption of a constant **number** of calls. It is their **total size** in expectation that matters.

### Binary compilation

For any fixed alphabet encode letter a by
$$
 c(a)=001a_1 1 a_2 1\cdots a_u 1,
$$
where the $a_i$ are its fixed-width bits, high to low. The only 00 is at the beginning. Give each original rank x a boundary rank, in the same order, and label this entire interval by ones, the last bit of every code. For each distinct nonempty proper suffix v of a code, in increasing lexicographic order after the boundaries, take the subsequence of x for which $c(L[x])$ ends in v. Write on it the bit just preceding that suffix. This is a constant number of packed scans and stable extractions.

Stable sorting the resulting column takes the boundary x through the increasing lengths of suffix of $c(L[x])$ and finally to boundary $f(x)$, spelling the code in reverse. To check order, prepending a common bit preserves suffix order with the empty suffix first (the boundary sources). The complete codes all sort before every proper suffix by their 00. They are ordered among themselves by original letter, then stably by x, just as required for boundary targets. Every other target is precisely its proper suffix group in original x order. The binary expansion thus preserves cycle structure with a constant stretch. The same p is used at the first boundary. Packed decoding of the answer is by small tables. In the opposite direction binary already is a fixed alphabet.

### Limitation

Conditional on r, the chance that the column just built has one cycle is $1/r$. Blind resampling would consume the advantage. This proof concerns arbitrary columns with a specified primary and conventional stable-rank semantics. A decoder that only promises correct output on genuine *primitive* BWT input is not a suitable oracle.

## 4. Checks and costs

circulation.hpp implements Section 2 using hardware deposit where enabled and scalar simulation as a fallback. test_circulation.cpp. Address and undefined behaviour sanitizers. All equal phase widths through 12 for one phase, 5 for two, 2 for three, every possible mask and offset, every reference question plus no question. Seeded heterogeneous and extreme cases through 900,000 positions, both shift directions and a change of sign. Explicit tracing gives the same exits and distances on 738,965 instances, including 669,852 questions. 27,877,905 phase positions. 9,738,568 deaths. 1,164,395 open and 2,406,269 closing deposit words including partial words. 3,602,802 labels copied at compaction. 2,394,452 closing passes with deaths, 3,918,688 passes skipped.

decisions.hpp, decision_orbit.hpp, test_decisions.cpp. The integrated reference uses 128-bit context names, k up to $\lfloor32/b\rfloor$, and explicitly interleaves *scalar* leaf indices to answer the wavelet query. The vector-backed structure and hash table are for testing. The proof can use direct addressing in its asymptotic regime. The code does not instantiate size-dependent tables, or realize the packed bound for every auxiliary step. For every result, compare every edge and every spelling of the reduced map directly against a scalar stable sort. Check also coverage of components with no marks and compare the entire primary output. All binary L through length 9, ternary through 6, every primary and $k=1,2,3,4$. Also 2,000 seeded and 28 large examples through 900,000, including near-constant, pure periodic and perturbed columns, $k$ through 32. 58,864 cases, 26,708,516 positions including 21,614,323 periodic and 13,794,267 on wholly periodic cycles. 34,109 initial positions handled via a separate starting segment. No mismatches under ASan/UBSan.

**Wikidata.** Every block of the pin, after the entropy observation, checked as above with k=4. This forces the method far beyond the scale of the theoretical contexts, using only present prefixes. On large blocks, 209,697,662 positions, of which just 21 periodic. The **branching** node lists together contain 12,279,385 letters, 422,139 such nodes with 34,842,601 bits of scalar local leaf-index traffic counted one way at the branching nodes. Yet there are **93,846,175** reduced transitions, 256,379,837 nonempty context intervals counted across all depths and 25,801,186 unary nodes. A very poor account for the real constraints. The small choice lists are expensive to obtain. A useful physical treatment would have to reduce the cost of discovering where to stop and spelling the unary paths.

roulette.hpp and test_roulette.cpp. Tests with ASan and UBSan used 8,360 trees with 384,416 input words in total, including every string of 1-, 2- and 3-bit words of at most 11 bits, and seeded cases with height through 16. The tests include bands, stable restriction with packed extraction, balanced random lists, the full rearrangement into a six-letter column and all nine binary steps per original rank. They compare all recovered words and, in designated audit cases, every transition of the binary code (including ranks outside the queried cycle) with direct stable sorts. For 80 calls the inverse in Sections 1 and 2 also supplied the binary traversal checked against the dense oracle.

Across 11,445 band problems and 940,861 starting rows, 21,314 nontrivial inverse calls with 1,688,493 rows in total, 290,763,432 binary positions. 4,485 calls actually had one orbit. Maximum observed peeling depth 11. The independence and expectation statements rely on the proof above. The test reads the oracle output one code at a time. The work bound uses the packed table method.

### Reproduction

From this directory. I used GCC on Linux. Add -mbmi2 on supported x86 CPUs to enable hardware bit extraction and deposit. The tests use 32-bit positions, a 64-bit machine word and bounded context keys. They exercise the mathematical reductions with scalar packing or reading at some interfaces. The proofs specify where short tables supply the packed work bounds.

~~~sh
d=$(mktemp -d)
for f in test_circulation test_decisions test_roulette; do
  g++ -std=c++20 -Wall -Wextra -O1 -g -no-pie -fno-omit-frame-pointer \
    -fsanitize=address,undefined -fno-sanitize-recover=all "$f.cpp" -o "$d/$f"
  "$d/$f"
done
~~~

For the optional full-column census use the same trusted entropy stream e as in the [history checks](../history/README.md), extracted from the pinned one-copy Wikidata stream at b292a2add4cf6718ae054369fb510fead4fc6c84. SHA256 of the compressed stream is 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.

~~~sh
g++ -std=c++20 -O3 test_decisions.cpp -o "$d/count"
"$d/count" 4 <"$d/e" >"$d/counts.csv"
python3 - "$d/counts.csv" <<'PY'
from collections import Counter
from csv import DictReader
import sys
totals = Counter()
for row in DictReader(open(sys.argv[1])):
    if int(row["n"]) > 500000:
        totals.update({k: int(v) for k, v in row.items()})
for k in "n periodic decisions branch leafwork segments contexts single".split():
    print(k, totals[k])
PY
~~~

These are checks on an inverse, using trusted mathematical inputs. They exclude the parser and do not test behaviour on malformed streams.
