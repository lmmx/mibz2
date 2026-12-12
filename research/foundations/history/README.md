# What can be known before the letters?

One move-to-front stream supports two different observations.

1. For a request at t, find the last request for that same symbol, or its starting ordinal if it is new. Also go the other way in time. With at most $O(w)$ live positions, the entire bidirectional index can be made in **linear packed work**, with **constant** time per query.
2. Recover the actual letter at every request, still in packed order. For alphabets up to $O(w)$, a linear packed construction is **equivalent** to transposing a batch of small square matrices of large cells in linear packed work. The number of rows in each matrix is $\lceil\log_2 w\rceil$, one word per row.

Here $w$ is the word size, logarithmic in input size. Tables are included. There is no superlinear lower bound in this note. The equivalence has a direction that might be surprising. Even four complete sweeps of positive moves per matrix suffice to turn an arbitrary payload transpose into spelling. No erasure of a permutation by a byte histogram is assumed.

The rank requests in bzip2 happen at runs. Tracking previous positions rather than their spelling also arises in the [position model](../../../docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-1.md) and the [prediction audit](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1206-inverse-prediction.md). The results here concern the exact equivalence classes of position histories, how to obtain and navigate the two orders at packed cost, and the computational status of spelling. The divergence matters if the consumer only needs certain connections. It is unresolved which parts of spelling a full delivery can actually avoid.

The numbers §80–84 follow the independent record. §80 is an exact finite state count at a fixed age. §81 constructs the general matching index. §82 applies separate ideas to rank and select on a packed string already spelt. §83 gives an unconditional propagation algorithm with a small extra logarithm, also updating modular per-name state. §84 proves the equivalence. All code is for checking combinatorial laws and measuring counts. The materialized test algorithms do more work than their packed counterparts. There is no claim of a fast implementation or a result about unbounded rank deletion.

For the opening motivation, take the last column cut into maximal constant runs. Let A cycle through these runs in column order and B cycle through them in the stable order by byte. The successor under $s=B^{-1}A$ is usually the previous run of the byte coming next in column order. First visits require separate wrap links. This is one place the anonymous matching already appears in the geometry of the inverse.

## §80 Returning to the input, forgetting every colour

The discrepancy s between rank and time moves to the previous occurrence of the run *after* i except at first visits. So ask a different question of the compressed input. Instead of decoding a rank to a byte, how little state is needed to connect the next edge of the discrepancy? Here is an exact quotient, independent of run lengths.

Give each entry of the initial move-to-front stack an old name, just its initial ordinal 0 through $\sigma-1$. On each move consume entry r, output its *position name* and insert this time as the new position name at the front. An old name denotes a fictive time before the stream. All consecutive moves are positive ($1\le r<\sigma$) after handling the possible initial run of zeros. A zero uses exactly the same rule outside this positive alphabet. Position names in the stack are always in decreasing time order. They do not say which bytes they represent.

A block of k moves has summary $(D,I,k)$. D marks the initial ordinals consumed, I the local insertions still live, indexed by age with bit zero newest. Both have d ones. Let $P(x,M)$ deposit bits of x into the one positions of M, low to high, ignoring excess. Any mask M of live past positions, newest first, advances by

$$
((M\mathbin{\rm xor}P(D,M))\ll k)\ \mathbin{\rm or}\ I.
$$

This is exact on *every truncation* to the lowest W positions, since ignored names come after every retained name. Writing $\overline D$ on the initial ordinal universe, the product in chronological order of $(D,I,k)$ with $(E,J,l)$ is

$$
\big(D\mathbin{\rm or}P(E\gg d,\overline D),\
 ((I\mathbin{\rm xor}P(E,I))\ll l)\mathbin{\rm or}J,\ k+l\big).
$$

Indeed the interface list is precisely the live local names of I followed by the complementary old names. These formulas extend to chunks with take-only and offer-only operations, updating the two lengths and using popcount(I) for d, without requiring the two populations to be equal. The nominal input list must be long enough.

**Exact minimality for positive moves.** For $\sigma\ge 2$ and fixed k, equivalence by the entire sequence of *future* answers has exactly $\binom{\sigma+k-2}k$ classes. Equal summaries suffice. Different ones have different last stacks of names. For $k>0$ the head is always the last time, so one positive rank request distinguishes any two. For $k=1$ every non-head initial ordinal is possible. For $k\ge2$ the last two times must survive. Conversely choose any d old ordinals and any d local times including the last two. Give the d times distinct abstract identities. Work backwards. At a time outside this set pick any identity with terminal time to the right, avoiding the next identity. There are at least two available before the last two. Name the identities bijectively by the d chosen old ordinals, ensuring the first is not 0. Every step is now positive and the required summary results. Vandermonde's identity gives
$$
\sum_{d\ge2}\binom{\sigma}d\binom{k-2}{d-2}=\binom{\sigma+k-2}k.
$$
The empty case is unique. At $\sigma=16,k=64$ this needs only 50 bits at a boundary. This counts states at a known age. It does not price updating an enumerative code.

**Cost of forgetting.** If $\sigma=d+1$ and the d moves visit each non-head identity once, all $d!$ orders have the same summary. Distinct run widths distinguish them even by the letter histogram. The quotient has genuinely erased part of the routing information. To make s, a first visit needs the *terminal* visit of the preceding nonempty letter bucket in cyclic alphabet order. The first visit's own old name is known immediately. The terminal identity can require propagating a name along an entire chain. Refinements of a run must also be wired up. In particular this argument alone gives neither the stable array of displacements nor a cheap inverse.

recency.cpp, recency.csv and slabs.csv. Of 15,141,602 large-block moves, 13,984,299 have an actual previous run at distance at most 64. 1,157,303 include all first occurrences among the misses. The g=1 row in slabs instead treats the value −1 as a shared location for firsts and tests distance from the start of the slab, giving 13,989,690 recent. With real initial seed positions the count is 13,986,749 (§81). Distinct letter instances over disjoint slabs of length 16, 64 and 256 number 9,424,461, 4,247,298 and 1,462,787. Going to longer slabs reduces the size of the remaining interface but quickly leaves a single cheap shuffle behind.

## §81 The whole history as an index of matched positions

A stack with arbitrary ranked removal starts empty. An event removes one given ordinal, offers a new item at the front, or does both, removal first. Only valid inputs with at most $\sigma$ items live at once. Interpret "item" as the time of an offer. A query asks which offer a removal consumed or which removal consumed an offer, returning absence when appropriate. A positive move-to-front input has one offer per run after $\sigma$ initial seed offers in reverse alphabet order.

**Theorem.** For m events and $\sigma=O(w)$, $w=\Theta(\log m)$ the machine word size, let $b=\max(1,\lceil\log_2(\sigma+1)\rceil)$. From the events packed in $O(b)$ bits each there is a deterministic construction in $O(1+mb/w)$ word work and words, with worst case constant time queries in **both** directions. Tables are charged. The order of the space bound is optimal over the class. Following $\sigma$ seed offers one can freely select a live ordinal and replace it for each subsequent event. The matching recovers every ordinal. For the unary case even independent choices between two valid constant-size event patterns give exponentially many matchings.

### A reduction with two origins per event

Take W a power of two at least $\max(w,8\sigma)$ and within a factor two of it. At time t retain a bitmap M for live offers in $[t-W,t)$, newest at bit zero. The residual list consists of older live offers. If a removal is beyond the population of M send its reduced rank into the residual list. Otherwise remove the chosen one locally. Then **if still live**, the oldest position $t-W$ moves from M to the front of the residual list. Shift M, inserting the new offer bit. Combine any residual removal and eviction at this time into a *single* event. Discard empty events. The residual problem starts empty and has the original type. Its removals come from a subsequence of the original removals. Its offers come from a subsequence of original offers, also in order, but usually from *different events* than the removals.

Every eviction pays W distinct live item-times. At most $\sigma m/W$ such items exist. Every residual removal requires a residual offer, so at most $2\sigma m/W\le m/4$ events remain. Iterate with the same parameters until at most $m/w^2$ events remain relative to the **original** m. Solve those explicitly by a list with linear time per operation in $\sigma$, keeping both answers indexed by residual removal or offer number. This fits the budget. There are $O(b)$ levels. If $\sigma\le\sqrt w$ then the ratio is at most $2/\sqrt w$ and a constant number suffice. Otherwise $b=\Omega(\log w)$ and the geometric bound suffices. Treat bounded m directly.

### Processing many events at once

Let K be a power of two of order $\log m/b$ dividing W, with a sufficiently small constant. For example take the largest power at most $(\log_2 m)/(64 b)$, for large m. Put $B=W/K=O(b)$. Bit operations, population, rank, select, reversal, extraction and deposition on an $O(w)$-bit set take constant time. One can split the operands into a constant number of pieces, tabulate a piece using a small fraction of $\log m$ bits of key, and advance any packed cursor by the piece population. This includes deposit and extract with a mask. All other tables below also have keys shorter than a fixed fraction of $\log m$ bits and use $\mathrm{poly}(w)$ work and bits per key. They can be fully constructed within the bound.

Save M before each chunk of $k\le K$ events. Use two independent tables.

* Simulate the chunk with a nominal initial list of $\sigma$ old items. Unused extras at its end have no effect. This gives D and I from §80, even if their populations differ. For each removal get the local offer or entering ordinal it consumes. For each consumed ordinal or local offer get the removing event. These latter maps are accessed as table queries with an additional $O(\log w)$ bits of key. They need no stored array per chunk.
* Only the oldest k bits of M may age out. Give a table those bits and the *count* of the remaining live positions. Take from the count if possible, otherwise from the exposed bits by rank, otherwise delegate the reduced rank. Evict a surviving oldest bit at each step, then add any new offer to the count. Return the packed residual events, masks U and V of delegations and evictions in local event time, and the original exposed positions actually removed before eviction. The count suffices since all items it includes remain younger than the exposed positions throughout this chunk.

Advance M by §80 truncated to W. Moving an item to the residual list never changes its order in the full list, so this first table works even if a removal consumes an entering ordinal that *aged out during this very chunk*. For the same reason one needs the second table's actual local service mask. On the younger $W-k$ positions $P(D,M)$ identifies all such services, while on the oldest k positions that expression could include a later delegated removal. Use the second answer there. Add the consumed local offers. We now know all positions consumed *here* by this chunk. Both tables and all writes cost constant work per chunk.

### Inverse local navigation

A removal served here uses the first table and, for an entering ordinal, select on its saved M. For a local offer we must find which chunk served it. For each W-event frame of offers maintain $2B$ initially empty W-bit masks for the chunks in this and the following frame, with the unassigned complement as one extra mask. Each chunk's service mask and local consumption mask contribute to a constant number of them by shifts and OR. The masks have disjoint supports per frame. The tag of each position is the number of its mask.

To pack all tags use a binary OR tree on the masks. The OR of the right children at each height gives one bitplane of all the tags. This takes $O(B)$ word operations per frame. Transpose h planes to h-bit fields by gathering strips of $\Theta(w/h)$ bits from each plane into a table key, followed by a table lookup per strip, choosing the fraction sufficiently small. Cost $O(h^2)=O(B)$ for $h=\lceil\log_2(2B+1)\rceil$. For a very short final frame one may pay the full frame overhead once per level. Polylogarithmic additive terms fit in the stated bound.

For a tagged offer i accepted in the chunk starting at s, invert via the first table, with local offer number $i-s$ if $i\ge s$. Otherwise M at s still includes it. The query uses the number of ones before bit $s-1-i$ in M as its entering ordinal. The extra tag denotes absence at this level.

### One query without climbing the hierarchy

Store local event-position masks for removals and offers at each level. Also store two masks per level over the **original** m positions, marking the included original removals and original offers separately. Each local set is order-isomorphic to its corresponding original set. Marking the next level requires extracting the U bits on removals and depositing into the current original removal set. For offers shift the V bits to mark the event W steps earlier, extract on offers, and deposit into the original offer set. These stream operations cost $O(1+m/w)$ per level. Combining the two operations in an event never identifies their original times.

Each of the two families of original masks is nested. Take successive differences and number the disjoint supports by the same bitplane construction to get a deepest level per original operation. It is the level where a match, if any, is served. Dereference by one rank in the original set and one select in the local set, use the local query, then rank locally and select in the opposite original set. Explicit residual answers can use the two ranks directly. An unused operation or never-consumed offer reports absence. The total cost of these dense directories, including their construction, is $O(1+mb/w)$ since there are $O(b)$ levels. Per-chunk storage and processing sum geometrically.

### Directory detail

An N-bit mask supports rank and select with $O(1+N/w)$ words and construction work plus shared tables. Here are details to avoid an implicit linear-in-bits indexing step. Store counts before words and use sliced tabulation within a word. Partition ones into superblocks of $w^2$ ones, starting at their first ones and ending before the next superblock, allowing the final one to be shorter. The starts and block counts come from the word scan. For spans exceeding $w^4$ store all positions explicitly. Scan their words and enumerate ones. There are at most $N/w^4$ such spans.

For a short superblock split into groups of $g=\Theta(w/\log w)$ ones. Relative starts and within-superblock counts occupy $O(\log w)$ bits each. Gather starts by scanning pieces of $c w$ bits for sufficiently small c with a table using the running residue modulo g. Each piece contributes $O(\log w)$ starts, fitting in a constant number of words. A table can take the relative base as well. Append a final boundary. Flag groups spanning more than $cw$ bits by adjacent packed differences and compute prefix counts of flagged groups within the superblock by tables on packed strips with a carried count. The total number of fields is $O(N/g+1+N/w^2)$, so the extra packed passes fit. Short groups admit a direct sliced select at the saved start. For each flagged group store its at most g relative positions explicitly in a constant number of words, referenced via the prefix count and one base per superblock. Scan each such span in table pieces and append only its ones, at most g in the whole group. The number of flagged groups is $O(N/w)$ and their spans are disjoint. Last groups use their actual sizes throughout. All relative integers can be rounded to a power-of-two field width. This proves the asserted bound without assuming a unit-cost instruction on variable length lists.

### Checks and limits

history.hpp and history_index.hpp implement the semantics, including bit deposition, simultaneous residual events, the two different embeddings, saved windows and inverse chunk tags. The reference simulates universal tables as needed and uses explicit integer arrays for ranks and positions. It tests the laws, not the word-RAM constant or throughput. test_history.cpp counts every short positive stack action up to length 9 and alphabet 6, compares both parenthesizations and the predicted state count, then tests both directions against a literal list on general event sequences. summary.txt has 2,821,483 strings, 2,997 distinct states summed across sizes, 14,855 matching cases, 5,493,425 event times, 5,355,120 pairs matched, 998,140 delegations and 594,730 joint events across levels.

history.cpp recovers the exact previous and next occurrences and checks the propagated colour at every run in all 431 blocks. The initial seed offers matter. history.csv and summary.txt. Over 233 large blocks and 15,162,135 event times including 20,533 seeds, the (64,16) first level sends on 1,154,853 removals and 1,174,713 offers with 117,017 combined, hence 2,212,549 events. The (256,32) version sends on 647,352 events. The (2048,64) version sends on 132,606 events with no next-level misses. These are discrete counts. A window as small as 64 does not meet the theorem's geometric worst-case condition on this alphabet. The reference stops on a small remainder, a level limit or poor shrinkage and solves the residue explicitly.

**Open.** The actual text remains unknown. We know each individual wire of the anonymous matching. Can we colour or displace the matching in its own packed cost? Can we *use* it directly in place of a letter-dependent order? Charging pointers or even a byte per event must be justified afresh.

## §82 A stable sort without storing its permutation

This independent consequence matters even if we change the way the column is decoded. Let $A[0..m)$ be a packed arbitrary string on an ordered alphabet of $\sigma=O(w)$, $w=\Theta(\log m)$. Pad the universe to a power of two $S\ge 2$ and write $b=\log_2 S$. The following construction takes $O(1+mb/w)$ deterministic time and words, including tables. It answers access, arbitrary prefix rank and select, and both directions of the stable sort (LF and its inverse) in worst-case constant time. No one row ever has to carry an address. This is a word-model bound. There are succinct rank and select results in the literature, and I have not checked priority. Here is a direct construction inspired by §81.

Use frames of length $W=\Theta(w)$, a power of two, and within them $B=\Theta(b)$ equal chunks of length $K=W/B=\Theta(w/b)$. Choose K small enough to perform any one chunk query and obtain its histogram by tabulation. The last frame and chunk can be short, with trailing empty chunks. Give a histogram the physical representation
$$
U(h)=1^{h_0}0\,1^{h_1}0\cdots 1^{h_{S-1}}0.
$$
A frame and *each prefix ending on a chunk boundary* have such a code in $S+W=O(w)$ bits. Accumulate the chunk histograms into prefix codes, keeping every code. Constant work for each addition. Read the two codes synchronously by cells, copy the first run of ones, copy the second run of ones and write one zero. A small table on two pieces plus a two-way phase does this until a piece ends. Advance the exhausted piece, resume at the other cursor. Each piece has a sufficiently small fixed fraction of $\log m$ bits. Use end guards or final lengths. A two-stream finite-state operation on $O(w)$ bits in each stream thus costs O(1).

### The global boundary

Concatenate the **complete** codes of the frames in frame order. We need the transposed order (letter, frame) of the same variable-length cells. Repeat b times the following step. Send every bit through a stable zero/one partition, where the controlling bit is the parity of the number of *preceding terminators*, excluding the current bit. Two streams, a single carried parity and a table on short pieces suffice. This takes one scan of $m+S\lceil m/W\rceil=O(m+w)$ bits each time.

The first pass selects the low bit of the letter. After j passes the cells are grouped by their j low bits in numeric order, then frame, then remaining high bits in increasing order. Each such group has an even number of cells **per frame** until the final pass. That is why the same parity rule always selects the next letter bit without tracking offsets or lengths. This operation transposes the needed information without permuting the actual letters or their payloads.

Build the rank and select directory of §81 on the result, for both zeroes and ones. For cell number $i=c\,\lceil m/W\rceil+f$, the number of ones before the cell is the number of global sorted positions before letter c and frame f. It is zero for the first cell, otherwise obtained at the preceding terminator. For a given global sorted position y, select its one and rank preceding zeroes. This gives the cell number, hence both its letter and frame. Subtract the prefix at that cell to get the local occurrence index. The same data give each letter's global base, including empty letters.

### The local inverse

The prefix codes and the chunk table now give arbitrary rank in constant time. Select still needs a chunk. For every prefix code P make a W-bit mask in frame-sorted order. For each letter place as many ones as its count in P, followed by zeroes up to its complete frame count. A two-code table can consume equal runs of ones in parallel until P's terminator, then emit zeroes against the remaining ones of the full code. As before this costs constant work per prefix. Take successive differences. The resulting masks are disjoint and name the requested chunk for every sorted position. Pack the chunk tags by the binary OR tree in §81, $O(B)$ operations in the frame, even when $\sigma$ is small.

For inversion take the local occurrence index of c from the transposed directory, add the earlier letters' count in this frame by the full code and look up the chunk tag. Subtract the count of c before that chunk from the prefix code. Select the resulting ordinal of c inside the chunk by table. This gives the original array position. Forward stable rank is global base plus occurrences in previous frames, previous chunks in the frame and the local prefix. Ordinary select within one letter just adds its base before inversion. All arguments include repeated letters, empty cells and a partial final frame.

There are $O(1+m/K)$ chunk operations. Temporary and final prefix codes, masks and tables cost $O(1+mb/w)$ words. Storing the tag at each position takes $O(m\log(B+1))$ bits and the global unary transposition costs $O((1+m/w)b)$ work. This is optimal in order of total work for reading and representing an arbitrary input in this query model. In particular, obtaining individual arrows need not cost one operation per arrow. Physically reading every arrow can still impose precisely that expense.

unary.hpp and test_unary.cpp. Real packed unary cells, a two-tape lookup on five bits of each input and one phase, and an eight-bit parity partition. Only the chunk histogram, short lookup operations, tag transpose and final rank/select directories are simulated directly. The synthetic ASan/UBSan test passes 97,493 cases, 1,924,455 routes in both directions, 2,671,589 additional ranks and 1,657,581 cells. Corpus checks use the letter of each run and S=256,W=128,K=16. All 15,148,086 routes, 15,368,758 extra ranks and 30,365,440 cells across 431 blocks passed. See summary.txt. This checks stable ordering of runs. The number of positions represented by a run still needs to be charged when one wants an actual LF query.

## §83 Reintroducing state only where needed

### A bound without a hypothesis

Let each name in a move-to-front stack of size $\sigma=O(w)$ carry $O(b)$ bits of data, $b=\max(1,\lceil\log_2 \sigma\rceil)$, $w=\Theta(\log m)$. Each of m moves comes with $O(b)$ bits of auxiliary input and a rank. It updates only the moving entry by a tabulable rule and emits $O(b)$ bits. Examples include its actual letter, a modular weight accumulator, a transition in a polynomial-size per-name automaton or a simultaneous observation of these. A table rule here may be computed in polynomial time in w on one tiny argument. Supply the initial labels in their packed order.

There is a deterministic construction taking
$$
O\!\left(1+\frac{(m+\sigma)b}w
  \big(1+\log(1+\sigma b/w)\big)\right)
$$
work and linear space in the packed input and output, charging the tables. In particular for $\sigma b=O(w)$ the work is optimal for the general output and at $\sigma=\Theta(w)$ the extra factor is $O(1+\log\log w)$.

Take leaf chunks of $K=\Theta(w/b)$ moves with sufficiently small constant. Put enough chunks in a frame to cover at least $\sigma$ moves, rounding their number to a power of two and allowing at least one chunk. Its length is $O(K+\sigma)=O(w)$. On a balanced binary tree compute $(D,I)$ from §80 bottom up. Leaf summaries need only the moves as a table key. Product formulas use $O(1)$ words.

Evaluate a node on just the data for inputs **selected** by its D, in increasing entering ordinal. Return just the data on I, in increasing age, with outputs emitted separately in chronological order. At a leaf use one tabulation including the selected input vector (at most K entries). For children L then R do the following.

1. Pass to L the subvector for $D_L$. Untouched values never enter its call.
2. The first $d_L=|I_L|$ possible entrances to R are the return from L. Select from that return the subset named by the low $d_L$ bits of $D_R$. Append the entries of the parent input **not** used in L, which are exactly the other inputs needed in R, already in the right order.
3. Return R's result followed by the complement of the selection from L's result. This is exactly the surviving data in order of age.

At the frame root reinstate the unused entrants after the return, preserving their order. This is enough for the next frame. To apply a mask to compacted fields, extract it on the support of their full positions, expand one bit per field to b equal bits by short tables, and extract the indicated data. Such a subvector takes $O(1+db/w)$ work for d input entries. In expanding a mask use short pieces of $O(w/b)$ bits each. At each tree height d sums to at most the number of moves in the frame. The number of nodes over all heights is linear in the number of chunks. This gives the bound and the bound on space follows by depth-first evaluation with disjoint emitted positions and geometrically decreasing temporary vectors. One can cap a partial frame's tree at its actual chunk count, or charge polylogarithmic slack to the table allowance.

The insertion of an initial zero or changes of weight never ask for a channel name unless the update rule needs it. This is the operational distinction from compiling a full alphabet permutation per short chunk. Having proved a positive packed result, the next issue is whether the small extra logarithm can always be removed.

## §84 The exact difficulty of spelling a recency stream

The extra logarithm in §83 has a particular meaning. This is an equivalence between two **packed construction problems**. It is independent of the conjectured difficulty of either one.

Use a deterministic word RAM with words of w bits, ordinary arithmetic, shifts and Boolean operations. Put $B=\lceil\log_2 w\rceil$. Consider large batches of total size N words with $w=\Theta(\log N)$ and addresses fitting a word. As usual take sufficient address space for linear scratch. The assertion of linear cost means $O(N)$ word operations including construction of tables. Treat any fixed constant in the word-size relation uniformly in the family of input sizes, allowing constants in bounds to depend on it. Small table keys may include $\delta w$ bits for a sufficiently small fixed $\delta>0$, plus $\mathrm{poly}(B)=o(w)$ bits. Polynomial work in w per key is allowed. Many small objects are concatenated in a batch. Equivalent uses of a batch algorithm on subbatches of at least $\sqrt N$ words still have $w=\Theta(\log(\text{batch size}))$. We will say how to pay for smaller subbatches.

**Theorem.** The following linear-cost assertions imply one another.

* Given m packed positive move-to-front ranks on a known initial alphabet of size $\sigma=O(w)$ in ordinal order, emit the m actual ordinals in chronological order in packed form. Cost linear in $1+m\max(1,\lceil\log_2\sigma\rceil)/w$ words.
* Given many arbitrary $B\times B$ matrices with $\lfloor w/B\rfloor$ **bits in each cell**, one row per word, transpose each matrix of cells. Preserve the order of bits inside a cell. Cost linear in the number of rows.

In the first direction it even suffices to handle positive inputs built out of repeated sweeps of *all* symbols, at a particular $\sigma=\Theta(w)$. In the second direction rank zero is permitted. This is a reduction at the level of packed scans. It asserts no unconditional lower bound larger than input size. It does not say that materializing all letters is required for an inverse BWT.

### From spelling to transposition

Take a matrix. Split the payload of every cell into the same constant number of slices, processing one slice for all cells at once. Choose
$$
g=\lfloor \epsilon w/B^2\rfloor,\qquad
q=\lfloor\log_2(g!)\rfloor,
$$
where $\epsilon>0$ is sufficiently small. Then $q=\Theta(w/B)$ for large w. Pad the last slice with zeroes to q bits. The stack has one guard and $B^2$ cells of g distinct identities each, in row-major order under the guard. A slice is encoded by one of the first $2^q$ permutations of its g identities. The original stack in ordinal order is the same for every matrix.

A sweep replacing the order under the guard by any permutation is possible with only **positive** moves. Visit every identity other than the guard exactly once, in reverse desired order, then the guard last. The initial head is the guard, so no request is for the current head. Each sweep ends with the guard as head. Use four sweeps.

1. Install the encoded permutations, keeping the cells in row-major order.
2. Change to column-major order, preserving the permutation *inside* each cell.
3. Return to the encoded row-major order.
4. Restore the original order.

The middle two sweeps have **fixed ranks**, since they only change positions independently of the data. The first and fourth are constructible one input row at a time. Rows are visited from last to first in these sweeps. When a row is reached all later rows have been moved, so their total size is the only displacement they cause. Its ranks can be computed from the row index and that row's data alone, even on the restoration sweep. The concatenated $Bg$ letter codes of a row occupy $O(\epsilon w)$ bits. A table keyed by one small slice-row and its index produces its ranks. Another table inverts the cell codes and handles reversal of an emitted column. Fixed ranks and the packing of the constant number of slices need only linear cost after tabulation.

The second sweep emits the requested transposed columns in reverse, with the order within a cell also reversed. Reading its packed output backwards by letters and decoding each column gives all the data. The fourth sweep allows *one* stream of positive ranks to encode the entire batch without resetting the decoder. Each slice costs $O(B)$ words to construct and to read. No transposition of payload was needed in the reduction.

### From transposition to routing

Work first at scale $L=O(w)$ records of $O(B)$ bits each, with a permutation of their destinations in the same form. Arbitrary routing of such a packet costs $O(B)$ words in a batch, given the asserted transposer. The fixed regular transposes here handle the most irregular requests.

Arrange the records in R rows of H slots, padding by an identity permutation on spare slots. Let $H=\lfloor\eta w/B\rfloor$ for small $\eta$ and $R=cB$ for a sufficiently large constant integer c. A row including original and destination ordinals, plus a constant number of data fields, is small enough for tabulation. Count the records of every (source row i, destination row j) pair by a table per row. Collect the $R^2$ counts as $O(B^3)$ bits. They fit in an additional key. For each such pair split its records as evenly as possible among R intermediate rows in their source order, giving one extra to the earliest intermediate rows until the remainder is exhausted.

For source i to intermediate k the total is at most $H/R+R$. This follows by summing the ceiling for each j. Likewise for k to destination j by summing over i, using **column** totals H. Each of the two links can therefore be padded to $\lceil H/R\rceil+R$ records. Each physical cell needs $O((H/R+R)B)$ bits, within $\lfloor w/B\rfloor$ by the choice of constants. The useful part of a whole row of links is small enough to look up, including all of these record pads. Extra zero padding to the physical matrix cells need not be part of any key. Insert and remove it in constant time per row of a $B\times B$ tile by bit deposit and extract on fixed masks, using sliced tables. An $R\times R$ transpose is a constant number of the prescribed $B\times B$ transposes.

The source row table makes its padded links from the destinations in that row. Transpose. Use one table per intermediate row to put the incoming records into destination links. Transpose again. One table per destination row places every record in its exact slot. Vacancies are distinguishable by a validity bit. The count metadata are more than sufficient for these steps, and in fact only per-pair counts local to a source row are required with explicit destination tags.

This also transports an injective partial map with holes, or fetches the distinct fields requested by an injection. Form the image mask by OR of the per-row tabulated masks on $O(w)$ positions. Its complement enumerates unused slots, using small tables in sequence to list set bits in increasing order, at cost $O(1+dB/w)$ for d emitted positions plus the $O(1)$ mask pieces. Append the corresponding dummy records and discard their outputs. For an inverse fetch send requests, append the replies and reverse the exchange. Arbitrary output indices in a short subset can also be compacted. Given an $O(w)$-bit subset mask and one short row of indices, a table on each mask piece returns its contributions to all their ranks. Add the constant number of packed vectors with sufficiently wide fields. No scalar per-record access is used.

### From routing to colouring path families

In a group of at most w vertices let the parent of each vertex be a smaller vertex or a distinct external root. Internal parents are also distinct. We have disjoint paths and want the root of each vertex. The following deterministic contraction uses $O(B)$ total packed work per full group in a batch, **including** the discovery of independent sets. It applies equally to carrying a prescribed colour from each external root.

If at least a quarter have external parents, select all such vertices. Otherwise there are more than three quarters as many internal edges as vertices. Assign each vertex index a binary code of $O(B)$ bits with any two differing on at least a quarter of the coordinates. Such a code on w indices can be generated in $\mathrm{poly}(w)$ time. For example greedily choose words of $16B$ bits deleting at each choice all within distance $4B$. The deleted volume per choice is at most $(4e)^{4B}<2^{14B}$ by the usual binomial bound. There are enough choices.

For some coordinate and one of its two directions at least an eighth of the internal edges go from the first bit value to the second. Select their children. No two selected vertices are adjacent. To find this coordinate, tabulate all directed counts on each short row of parent records and add the $O(B)$ counters in parallel, allowing $O(B)$ bits each. A table on the $O(B^2)$ total bits finds the best choice. A second pass gives the selection mask. Both rules remove a fixed positive fraction, including paths of length one under the first rule.

Fetch the selected parents' parent fields where required, skipping a selected parent of each surviving child. Each fetch is injective. Compact survivors by the mask, including relabelling their parent fields by ranks. Recurse. On return a selected vertex with external parent gets that root directly. Every other selected vertex takes the answer of its surviving parent by another injective fetch. The upward and downward calls require only a constant number of permutations and local scans per level. Ordinary filtering and scattering by a mask take linear packed work on sequential data.

For the cost detail, stop when one group fits a short lookup key, at $\Theta(w/B)$ remaining vertices or fewer with a sufficiently small constant. In the meantime the non-routing work per level per group of size a is $O(1+aB/w)$. Pack the independent routing problems of that level into routing packets of $O(w)$ records, concatenating local destination intervals with shifts, each problem kept intact. Greedy packing wastes at most a constant factor plus one final packet. A packet can mix groups because it realizes arbitrary permutations. The sizes of a given group's arrays decrease geometrically, so the sum of costs is $O(B)$ for a full group, and the same applies on restoration. No need to charge the whole packet cost for each small problem. Sizes and offsets of the groups are available by a scan with constant work per group per active level.

### From path families to spelling

If the whole alphabet and a short rank chunk fit together in one table key, process that many moves at a time by table, taking $\Theta(w/\max(1,\lceil\log_2\sigma\rceil))$ moves per chunk. In the other case $\log\sigma=\Theta(B)$. Work in frames of w moves with a possibly shorter final frame.

The parent records can be built in $O(B)$ work per frame **without any transpose**. Give the entering stack fictive negative times in order of age, and store the active positions as a mask on the $\sigma+w$ times. In each chunk of $\Theta(w/B)$ moves compute the §80 summary and the symbolic answer at every move by a table. That answer is either a time within the chunk or an entering ordinal. Deposit D into the live mask. Enumerate just these selected times in decreasing order. One short mask piece at a time, list its set bits as positions with offsets, by table. There are only $O(1)$ pieces per mask and only a chunk's worth of results. A lookup on this compact vector together with the chunk moves spells the actual **parent** at every move. Advance the mask. These are disjoint paths, since each time is consumed at most once.

Apply the path construction. The answer of each move is now its ordinal in the *frame's entering stack*. Select the final live times by the saved last mask, giving fictive times their initial ordinal. The labels read off in decreasing time order give the permutation from outgoing to incoming ordinals for this frame. Obtain every frame's actual incoming alphabet by an ordinary parallel prefix of permutations, batching the operations in each layer of a balanced binary tree. Composition of two permutations is a single injective fetch. The total number of such operations is linear in the frame count.

For the final emission there might be repeated demands for one entry in a frame's starting alphabet. Use only the distinct requests at the heads of the original paths to read from that alphabet, then propagate a second time along the same paths. This supplies all actual letters in packed order with only injective fetches. It also explains why a single application of an arbitrary scatter would not have sufficed.

At every stage take all active full-size transposes in batches. Across all stages the total number of transposed words and of other operations is $O(N)$, apart from polylogarithmic rounding. There are $O(\log N)$ stages including the permutation prefix. For a subbatch below $\sqrt N$ words direct simulation in $\mathrm{poly}(w)$ time per word still gives $o(N)$ total. Tables for the reduction are shared. Thus the second assertion implies the first. A word RAM implementation of transposition by pairwise exchange of index bits in $\lceil\log_2 B\rceil$ stages, padding to the next power of two if needed, would give the extra logarithm of §83 in the large alphabet case.

### Limits

The statement concerns emitting **every actual letter**, for varying alphabets. It does not settle the cost of the particular downstream observation asked for in §80 or a fixed 256-symbol codec. At w=64 the constants needed for the cell-permutation coding make the scaling argument purely mathematical. Conversely, using the same trick with just one sweep of arbitrary rank matches as a claimed transpose would be a mistake. Output letters can be moved through the stack without algorithmically evaluating their histories only when the desired observation permits it.

### Finite checks

sweeps.hpp constructs a four-sweep program from independent row encodings. Indeed the actual ordinal within a row has displacement *independent of the row number*. All identities outside the current row precede its unconsumed suffix, the ones already moved and the ones untouched alike. Fixed middle sweeps are computed on identities of positions alone. crossing.hpp examines all links in two explicit padded transposes. It forms the entering-parent graph from live masks and the chunk table simulation, contracts paths, computes frame prefixes on a binary tree, then colours entire paths. It uses the full binary parity code in the small tests instead of the compact code in the proof. The finite routing test cycles through intermediate destinations rather than giving consecutive sublists. It has identical per-link loads. The test represents packet contents explicitly and routes the groups individually. It is not a linear-cost implementation of batched transposition. frontier.hpp independently evaluates §83's recursion with 32-bit registers combining a name and a modular count.

test_crossing.cpp, summary.txt. ASan/UBSan, 23,263 streams and 720,420 moves. This includes all 2-by-2 payloads on 2 and 3 identities per cell and seeded examples on matrices up to 8-by-8, total 1,738 matrices and 12,616 cells. All sweeps positive, final guard and stack restored. A separate single-step test includes 382,001 positions, with holes, concentrated and shuffled destinations. The programs use 485,977 routing packets, 78,068 root-set and 12,252 directed-edge contractions, maximum recursion depth 10. Each decoded sequence equals literal move-to-front, including the modular per-name charges in §83.

crossing.cpp and crossing.csv. Actual decoded ordinals, bytes and per-letter prefix sums of widths checked on every run of all 431 blocks. W=128, K=16. The 233 large blocks have 22,886,735 named fields passed to tree calls under §83, of which 9,424,461 at leaves. Full alphabets on the same 1,774,509 calls would have used 157,488,155 fields. The routing construction including both colour passes touched **118,300,444** active link records, with maximum depth 11. Despite the equivalence of asymptotic scan costs, constructing this literal path solver would drown the intended physical gain. No speed interpretation.

## Reproduction

The first three tests need only the sources here and a C++20 compiler with GNU headers. Keep assertions enabled. The reference uses software bit deposit on machines without BMI2.

~~~sh
set -eu
d=$(mktemp -d)
flags="-O1 -no-pie -g1 -fsanitize=address,undefined -fno-sanitize-recover=all"
for f in test_history test_unary test_crossing; do
  g++ -std=c++20 $flags "$f.cpp" -o "$d/$f"
  "$d/$f"
done
~~~

The optional corpus drivers read the same trusted little-endian symbol records as the [halving tests](../connection-halving/README.md). WIKI points at one pinned stream (SHA256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915) and BASE at a local absolute path to b292a2add4cf6718ae054369fb510fead4fc6c84 of mibz2. I used Rust 1.90.0.

~~~sh
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$BASE"}
EOF
cargo run --release --manifest-path "$d/Cargo.toml" -- "$WIKI" >"$d/e"
for f in recency history test_unary crossing; do
  g++ -std=c++20 -O3 "$f.cpp" -o "$d/$f"
done
"$d/recency" <"$d/e" >"$d/recency.csv" 2>"$d/slabs.csv"
"$d/history" <"$d/e" >"$d/history.csv"
"$d/test_unary" corpus <"$d/e"
"$d/crossing" <"$d/e" >"$d/crossing.csv"
python3 summary.py "$d"
~~~

See summary.txt. The two CSV drivers with an n field use n > 500000 for the large-block counts. The recency driver filters internally. In that driver jump=256 includes first visits and every distance at least 256. The ranks in the histogram are zero-based, with zero possible for an initial move only.
