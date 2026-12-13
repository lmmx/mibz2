# Open endpoint induction: transferred geometry, rule demand, and state size

**9 December 2026. Source audit at 08cf2a0162a163bfd5dcaa5f17606e818c28fca4.**

Open admits the width-prefix certificate and the direct transfers between strict phases and ties. There is also a smaller change worth putting ahead of tie batching: replace the current insert-then-cut sequence of a tie by a direct replacement. It reduces the ordinary nonadjacent case from ten logical link updates to eight, with no new index, grammar, or deferred state.

The rule question has a different answer. The historical inline-15 census has no unused-record budget: every long record, and consequently every promoted short child, was demanded. The shipped representation does have a narrower opportunity: a two-byte word can fit directly in its existing 32-bit handle.

These are source-level results. I have not run a new performance experiment or changed a kernel.

## 1. First fix the measured target

Three distinctions matter before attaching a percentage saving.

**The 251.3 ms timer covers the entire induced constructor.** T97 wraps the call to the induced path: setup, elimination, bottom-coordinate assignment, dictionary materialization and band extraction. The function named inline_words in open.rs belongs to the other, tracing branch. The shipped endpoint path uses Dictionary::code and singular inline_word. T97's 251.3 ms belongs to its shipped eight-worker stream configuration, not an independently measured PRL subphase. T108 should retain that baseline and split the timer on each route it measures; 251.3 ms is not an isolated eliminate measurement. Its summed Instant intervals also remain sensitive to concurrency. Fixed operation counts do not make elapsed phase time concurrency-independent. [Dispatch and timer placement](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open.rs#L859-L892) · [T97 instrumentation](https://github.com/lmmx/mibz2/blob/08cf2a016/research/composition-probes/shipped-parallel-phase-table/harness/build.rs#L144-L156)

**The 268/209 figures and the 747,845 records describe the #1046 experimental inline-15 representation.** Default Narrow at this pin stores a four-byte word handle in a sixteen-byte node. The experimental representation keeps a sixteen-byte inline word per node. Their rule-allocation counts differ substantially. The research feature is not enabled by default. [Features](https://github.com/lmmx/mibz2/blob/08cf2a016/Cargo.toml) · [Default layout and join](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L28-L104) · [Historical census and its baseline](https://github.com/lmmx/mibz2/blob/08cf2a016/docs/journal/2026-11-27-explore/a6b-v2-dissection.md)

**“Adjacent ties: 0.13%” is spatial adjacency.** It counts the condition that the source predecessor of x is y: 1,291 of 986,872 equal-width steps. It does not count a tie following another tie. The temporal tie-streak distribution remains to be measured for this exchange.

The geometry counts transfer between implementations when their auxiliary exchange, retained set and elimination policy agree. They are not invariants of arbitrary future pins. Rule births are additionally representation-dependent.

## 2. What transfers exactly

Write the two current tails as x and y, their widths as a and b, and their words as X and Y. Side 0 is source order; side 1 is image order. For distinct tails the new word is XY.

| Comparison | Word destination | Width update | List operation |
|---|---|---|---|
| a > b | y | x becomes a − b | Move side-1 tail y immediately after x |
| a < b | x | y becomes b − a | Move side-0 tail x immediately after y |
| a = b | x | None | Replace y by x in the remaining side-0 list; remove y from side 1 |
| x = y | No join | None | Remove the common tail from both lists |

The last row is a separate common-tail removal, not an ordinary joining tie. The historical Wikidata census recorded none, but the general implementation must retain it. [Current elimination](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L394-L458)

### 2.1 The tie width certificate survives survivor reuse

At a proper tie, both tails lose one width. Replacing y's source position by x leaves the width at that position unchanged, because a = b.

Thus, after one tie, each width sequence is precisely its previous sequence with its last width deleted. Inductively, a matched prefix of the two inward tail-width sequences certifies equal-width steps. Reusing a survivor changes the node identity and word, but not this width statement.

Stop an ordinary tie batch at a common-tail removal, at the end of the matched prefix, or at Open's semantic stopping boundary. That boundary is the remaining-row counter: the auxiliary exchange starts with n + m rows and removes n, leaving the retained m. Arena exhaustion is an additional implementation boundary at which any deferred state must be committed.

There is no Cells mark bit or unsettled slot to transport here. The retained original row is already represented in the auxiliary construction. The corresponding Open condition is not to eliminate beyond the protected terminal prefix.

At the first unequal exposed pair, the larger width selects the strict winner. **“Tie streak” therefore has the same width meaning, but its frequency on this route is not given by the 0.13% statistic.**

### 2.2 Direct tie replacement: an improvement without batching

The current proper tie executes:

\[
\operatorname{pop\_tail}(x,0)
+\operatorname{insert}(y,x,0)
+\operatorname{cut}(y,0)
+\operatorname{pop\_tail}(y,1).
\]

These helpers make respectively 2, 4, 2 and 2 link-setter calls: ten in total. The insertion writes links for y immediately before y is removed. [Link helpers](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L275-L297)

Let p be x's source predecessor.

**If p is not y**, detach x from the source tail, replace y directly by x at y's source position, and pop y from the image tail. The counts are

\[
2+4+2=\boxed{8}.
\]

**If p is y**, the source suffix is u, y, x and its final form is u, x. Only u's successor and x's predecessor change on that side; x's successor and the sentinel's tail pointer are already correct. Including the image pop gives

\[
2+2=\boxed{4}.
\]

The word join and its destination assignment remain. No width store is removed: the current endpoint tie already performs none.

Applied to the historical geometry counts, this rewrite avoids

\[
2(986{,}872-1{,}291)+6(1{,}291)
=\boxed{1{,}978{,}908}
\]

logical link-setter calls over the x1 corpus. That is an arithmetic consequence of the recorded trace, not a new timing or instruction count.

Narrow packs a side's predecessor and successor into one u32. Assigning the replacement node's entire packed word once gives seven arena-word writes in the generic nonadjacent schedule instead of eight half-link setters. Aliases can permit further coalescing. Assembly must determine how much the compiler already removes and how much survives as machine stores.

This is the first change I would price: it needs local neighbors already used by the current tie, with no cross-disjointness detector or longer-lived state.

### 2.3 Strict phases admit a range splice

Suppose x remains the strict winner against k distinct image-tail losers, encountered as y1, …, yk. Their original suffix order is yk, …, y1.

For initial winner width A and loser widths v1, …, vk, require

\[
\sum_{i=1}^{k}v_i<A,\qquad
\sum_{i=1}^{k}v_i\le\mathrm{remaining}.
\]

Each scalar step pops one loser and inserts it immediately after x. The final result is exactly the original suffix moved, in its existing order, after x.

For a suffix separated from x, this takes six link updates:

1. Close the remaining image list at the predecessor of yk.
2. Connect x to yk.
3. Connect y1 to x's former successor.

There are two reciprocal link updates at each boundary. Consequently,

\[
\boxed{6k\longrightarrow6\ \text{link updates}},\qquad
\boxed{k\longrightarrow1\ \text{winner-width stores}}.
\]

The winner remainder stays in a register until the splice is committed. Its word is constant during the phase; each loser still gets its own concatenation, in the original scalar order.

There is an important seam. If that suffix was already immediately after x, a complete turn leaves the list order unchanged and needs no link writes. The next exposed loser is then y1 again. A conservative implementation can stop before this reentry. A full-turn implementation must handle it explicitly; the generic splice formula cannot use a cached successor lying inside the moved suffix.

Arena growth, the retained-prefix boundary and a chosen batch cap also require a commit. They can end an implementation batch while the mathematical next step still has the same strict winner.

The current SPIRALS branch contracts repeated encounters with a single adjacent partner. It is not a replacement for these distinct-loser range splices. Its absence on Wikidata does not rule out ordinary same-winner phases.

### 2.4 Cross-disjoint tie zips transfer, with a different price

For k matched tail pairs, let Xset and Yset be their respective node sets. If

\[
Xset\cap Yset=\varnothing,
\]

their word joins use independent operand identities. Also require the sum of the matched widths to be at most remaining. Remove both selected tails, then replace every yi by xi in the surviving source prefix, preserving scalar join order when rule-ID parity is required. If the sum exhausts remaining, commit and stop before choosing another entry.

An exact geometry schedule costs

\[
\boxed{4k+4\ \text{link-setter calls versus }10k}.
\]

The four boundary updates detach the two tails; each of k replacements takes four. Narrow can assign each replacement's packed source links once, giving 3k + 4 arena-word writes in that schedule.

Cross-disjoint operands do **not** imply disjoint geometry write addresses. Two selected yi can be adjacent in the surviving source prefix. Their replacements must use current neighbors, or an explicitly renamed boundary map. Issuing all replacements with stale neighbor IDs is unsafe.

The selection has a cost: saved identities, extra reads and a cross-disjointness check. Those need pricing against the observed streaks before taking this beyond the scalar direct-replacement loop.

The Cells result “k + 1 stores instead of 2k” was about returning a retired source chain to a particular free pool. **Endpoint has no corresponding pool or saved-bottom field.** That exact storage count does not transfer. The Open counts are the tie and strict-splice counts above.

### 2.5 Three-entry transfers also survive

For pre-update predecessors p = prev0(x) and q = prev1(y), and distinct x and y:

| Current comparison | Next source tail | Next image tail |
|---|---|---|
| a > b | x | y if q = x; otherwise q |
| a < b | x if p = y; otherwise p | y |
| a = b | x if p = y; otherwise p | q |

Use the surviving winner remainder and the other tail's width to select the next entry. After a tie, test common-tail identity before treating equal widths as another joining tie.

Equivalently, inside a strict phase with original winner width A and consumed loser-width sum Sj, compare the remainder Rj = A − Sj with the next loser width v:

\[
R_j>v:\ \text{continue};\qquad
R_j=v:\ \text{tie};\qquad
R_j<v:\ \text{reverse strict direction}.
\]

This supports direct entries for both strict directions and ties. It does not remove the exit-direction decision or promise a branch-prediction improvement.

Current endpoint widths are settled in the shared node array. Register-held remainders introduce a new commit obligation; they do not inherit Cells' stale-slot convention automatically.

## 3. Rule demand: the historical grammar is already fully demanded

The counters reconcile as follows:

| Historical quantity | Count | Allocation meaning |
|---|---:|---|
| Any-empty joins | 1,021,224 | Already allocate nothing |
| Both-nonempty joins | 1,647,746 | Each allocates a record in the ordinary default representation |
| Long joins, result length at least 16 | 393,324 | Long records in the inline-15 redesign |
| Short operands promoted for a long parent | 354,521 | Additional records in that redesign |
| Total inline-15 records | 747,845 | 393,324 + 354,521 |
| Literal-plus-literal joins | 348,292 | Allocated in default; already inline in the redesign |

The corresponding default count of 1,647,746 is independently listed in the later footprint comparison. These are historical counts for matched geometry, not a fresh current-pin census. [Structural census](https://github.com/lmmx/mibz2/blob/08cf2a016/docs/journal/2026-11-27-explore/a6b-v2-dissection.md#L41-L82) · [Default versus redesigned rule counts](https://github.com/lmmx/mibz2/blob/08cf2a016/docs/journal/2026-11-27-explore/a6b-compact-l3-rescue.md#L65-L88)

### 3.1 Reachability supplies the relevant fixed-grammar bound

The census records exactly 393,324 first expansions of long records, equal to their creation count. Each long record switches from an unexpanded sentinel to a memoized offset at its first expansion, so it can contribute at most one first-expansion event. Every created long record was therefore consumed.

Each of the 354,521 historical short promotions is a fresh child of a long parent. Since every long parent was consumed, those promotion records were consumed too. The matching count of inline visits corroborates this; equality of visit totals alone would not suffice without the promotion ownership invariant. [Expansion and memoization](https://github.com/lmmx/mibz2/blob/08cf2a016/examples/a6b_v2_dissection.rs#L1790-L1814)

There is a preservation theorem behind those counts. Assume no common-tail removal discards a nonempty excursion. Every ordinary strict step retains the winner word and installs a concatenation containing the overwritten loser word. A tie installs both old words in its survivor. Empty joins preserve the nonempty operand. Short flattening cannot erase a long dependency, because a word containing a long operand is already at least sixteen bytes long.

Consequently every allocated long rule remains reachable from a live node word at each completed step. At termination every positive-width surviving node is covered by the band loop, so the rule reaches a final band root. The power routine also preserves this property: it only squares while exponent bits remain, and each allocated power enters the returned result. Every promoted short record is a child of a long parent and inherits its reachability. The historical census has no common-tail removals or spirals, so the plain-loop argument already applies. [Power routine and ordinary updates](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L366-L455) · [Final band coverage](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L809-L849)

This concerns all final band roots. Pair-cache hits avoid repeated processing of a previously handled root; the content-cache comparison occurs after materialization. Neither supplies a way for an otherwise reachable long record to avoid its first expansion.

Thus the reachable-record count of that particular inline-15 graph is

\[
\boxed{G_{\rm reachable}=747{,}845}.
\]

There is no dead-record pruning saving in that graph.

This is not a universal lower bound on representing its output words. Bands can share roots; a nonliteral band can have an immediate literal excursion; a chain of single-use binary concatenations can have another representation. The counts 827,858 bands and 368,867 nonliteral requests do not give a corresponding lower bound on allocated rule records.

The default representation also flattens short children into larger short records. A record can disappear from the final reachable graph after its bytes were read during construction. Calling it “unused” would overlook that read. Avoiding those records requires changing how short values are represented, rather than collecting dead records afterwards.

### 3.2 Empty operands are already lazy enough to avoid allocation

Default join starts with join(0,Y) = Y and join(X,0) = X. Empty-excursion bands bypass word materialization and return the retained-byte code directly. [Empty joins](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L332-L339) · [Literal-band bypass](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L525-L528)

The remaining exact saving is a redundant destination-word store in some cases:

- With a ≤ b, x receives the result. If Y is empty, x already contains that result.
- With a > b, y receives the result. If X is empty, y already contains that result.

Using exclusive one-empty categories, the count is

\[
Z=E_{00}
 +E_{\text{right empty only},\,a\le b}
 +E_{\text{left empty only},\,a>b}.
\]

T107 needs that joint census. It cannot be recovered from the marginal 38.26%.

The opposite one-empty cases must transfer the nonempty handle to another node. Even a both-empty join still changes the exchange topology. It is not a width-only step, and the new branch or predicate needed to skip a store must cost less than the store it skips.

### 3.3 A pending literal must replace work, not merely postpone it

An immutable value such as “base word plus pending suffix bytes” is exact. A prepend needs the opposite orientation; two pending values need a concatenation rule; sharing requires preserving the earlier value before extending it.

A fixed-size pair therefore needs a flush policy and immutable versions. If it eventually allocates every same binary node, it has added deferred state without reducing the graph. To save records it must combine several concatenations or embed a short operand directly.

The useful census is **long-plus-short chains whose intermediate results have one use and are not separate band roots**. Those records may all be reachable while their binary metadata is contractible. The existing inline-15 feature already performs the simpler deferral for words shorter than sixteen bytes.

Also distinguish the two digram counts: a 1 + 1 excursion join produces a two-byte excursion; adding a band's retained byte makes a three-byte emitted word. The 84,072 emitted two-byte dictionary requests instead have a one-byte excursion, already represented by an immediate literal handle.

### 3.4 A narrow alternative: immediate two-byte handles

There is room for a small exact change to default without increasing the node width.

The current rule bound, including SPIRALS, is

\[
\text{allocated ID}\le256+2n\le1{,}800{,}256<2^{21}.
\]

The handle reserves twenty-two low bits for the ID. Bit 21 can therefore distinguish an immediate two-byte value from an allocated rule under the existing n ≤ 900,000 entry contract. Encode bytes a,b as

\[
i=(1\ll21)\;|\;a\;|\;(b\ll8),\qquad
h=(2\ll22)\;|\;i.
\]

The flag makes even the zero/zero byte pair nonempty; the cached length remains two. Ordinary allocated IDs stay below the flag. [Existing allocation bound](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L81-L107) · [Block-size contract](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open.rs#L1003-L1013)

Three plain-ID consumers must recognize it: length lookup, short payload extraction, and append traversal. It never indexes the arena as a rule. A short parent extracts the immediate bytes; a long parent can keep the tagged child ID. Numeric child-before-parent ordering is no longer a valid assumption, but the existing stack traversal does not require it.

On the recorded default trace, this would avoid one sixteen-byte record at each of the 348,292 literal/literal joins:

\[
\boxed{5{,}572{,}672\ \text{bytes of rule-record writes}}
\]

plus subsequent reads of those records. This is an allocation counterfactual, not measured cache traffic. It introduces no table and no larger node.

The price is tag decoding at the relevant consumers and changed rule IDs. The dictionary's exact pair key still fits in u32, but its cache collisions, hit pattern and code numbering can change. The existing long-rule memo lifetime remains necessary. This candidate preserves words, not necessarily the exact dictionary or rule-ID stream. It needs its own accounting; no clock gain is claimed.

## 4. The state-size question needs a lifetime ledger

For default Narrow, let D0 count initial node slots including the sentinel and G count allocated rules. The node/rule extent is

\[
\boxed{16D_0+16G\ \text{bytes}}.
\]

Wide uses 24 bytes per node. The historical comparison gives the following means:

| Accounting | Mean |
|---|---:|
| Default nodes and rules | 231.4 KiB |
| Those records plus the two dictionary caches | 255.4 KiB |
| Experimental inline-15 nodes and rules | About 268,021 bytes = 261.7 KiB |
| Experimental inline-7 nodes and rules | About 209 kB, before its caches and outputs |

The original “268 KiB” arithmetic used decimal thousands. More importantly, these are averages and include different representations. The historical maximum is 12,835 non-sentinel nodes: twenty-byte inline-7 nodes alone use 256,700 bytes, leaving only 5,444 bytes under a 256 KiB budget. Average fit does not establish fit for every block. [Corrected footprint distribution](https://github.com/lmmx/mibz2/blob/08cf2a016/docs/journal/2026-11-27-explore/a6b-compact-l3-rescue.md#L65-L88)

The current code already overlays lifetimes:

- Node/rule storage is later overwritten by the final edge table.
- The strip/order header is dead after construction and can hold dictionary caches.
- Bottom-coordinate assignment overwrites image links.
- Dictionary outputs grow while demanded rules and surviving node records remain needed.

The two caches are initialized after elimination. Adding all allocated regions is not an instantaneous hot-set measurement; retired nodes can be cold, and append-only rules can wait until dictionary expansion. Nor does a total below 256 KiB prove that all accesses hit L2. [Arena and dictionary lifetime reuse](https://github.com/lmmx/mibz2/blob/08cf2a016/src/open/endpoint.rs#L740-L849)

### 4.1 Shorter inline words have already shifted cost into materialization

The u64 experiment's paired subphase figures make the trade explicit: elimination fell from 45.79 to 43.27 ms, while dictionary time rose from 29.49 to 31.26 ms. Full construction-plus-emission CPU was 378.87 versus 381.58 ms in that comparison. Reducing inline capacity spilled more 8–15-byte results into rules. It was not a free cache-fit change. [Paired results](https://github.com/lmmx/mibz2/blob/08cf2a016/docs/journal/2026-11-27-explore/a6b-v2-dissection.md#L130-L165)

Later compact-layout attempts have physical i9 STOP receipts, including the combined overlay/dictionary attempt and its route-scoped successor. Their exact gates and limitations remain binding; a new attempt needs a distinct mechanism rather than another run of the same layout. [November readback](https://github.com/lmmx/mibz2/blob/08cf2a016/frontier/deltas/2026-11-30-a6b-overlay-dict-readback.md) · [December readback](https://github.com/lmmx/mibz2/blob/08cf2a016/frontier/deltas/2026-12-06-a6b-aos6-perch-readback.md)

### 4.2 A footprint mechanism that preserves the grammar: reuse retired node slots

Default Narrow nodes and rules are both sixteen bytes. An ordinary tie retires y from both lists. After its handles and neighbors have been consumed, that physical slot can hold an immutable rule record. A common-tail removal similarly frees a node slot. Rule expansion does not need numeric creation-order IDs.

An exact arena design can therefore:

1. Leave live node IDs and positions fixed.
2. Put retired node slots on a free list; never retire the sentinel.
3. Allocate a rule in a free slot before extending the arena.
4. Never recycle a rule during construction or dictionary extraction.

Using physical-slot rule IDs gives direct rule addressing, without a relocation table. This proposal is for Narrow; Wide can keep its present layout. A separate rule-birth counter replaces the current count inferred from a contiguous rule tail. To reuse the current tie's slot immediately, save its operands, finish the required geometry, and then publish the new record. Final list traversal never visits retired slots.

Let Gt be cumulative rule births and Ft cumulative retired node slots, ordered at the actual allocation/retirement microsteps. If no other free region is used, the required high-water extent in sixteen-byte slots is

\[
\boxed{
A_t=D_0+\max_{u\le t}(G_u-F_u)_+.
}
\]

The proof is inventory accounting: when no free retired slot remains, the current excess of births over retirements must extend the arena; later retirements cannot undo its high-water mark.

This gives T107 one useful prefix statistic. End totals are insufficient. The historical final occupied node/rule payload would be about 165.2 KiB versus the un-reused 231.4 KiB. The arena can retain an earlier peak and empty slots: **165.2 KiB is neither an extent nor a peak estimate**.

This does not promise a work reduction. It adds free-list operations and allocation control. Physical-slot IDs alter the dictionary pair-cache hash history; preserving old IDs through a map would add the navigation cost we want to avoid. It preserves the expanded words and memo requirements, but cannot promise unchanged dictionary timing.

It also need not reduce RSS: the arena must later provide the retained edge table, and current allocation can already be larger than the node/rule extent. The exact fit condition is sixteen times the measured high-water slot count, plus other concurrently accessed data, below the intended budget. If combined with immediate digrams, the ID proof must include the node slots: for Narrow, 256 + D0 + 2n is at most 1,865,792, still below bit 21.

Thus there is a coherent way to reduce the footprint without shortening inline words, adding grammar records, or lengthening grammar paths. Whether it fits the real blocks and pays for its free-list operations is a census question, not a consequence of the mean 209 kB figure.

## 5. Ranking and the next receipts

Ranked by demonstrated removal of source-level work, the three directions are:

| Rank | Direction | What is provably removed | What must be charged |
|---|---|---|---|
| 1 | Geometry: direct tie replacement, then strict range splicing | Two link setters in every generic proper tie; six in its adjacent case; 6k to 6 link setters and k to 1 winner-width stores for a suitable strict batch | Neighbor handling, seam commits, extra live registers; machine code may already eliminate some stores |
| 2 | Word representation | No dead-record saving in the recorded inline-15 graph; immediate two-byte handles avoid one default record per 1 + 1 join; single-use chains may admit further contraction | Tag handling, flushes/sharing for pending values, changed dictionary-cache behavior |
| 3 | State layout and lifetime reuse | A no-larger physical node/rule extent under slot reuse, with savings determined by the retirement/birth trace | Free-list or packing work, cache behavior, dictionary overlap; no general decrease in operations follows |

For **T95**, start with the local tie replacement and the direct-transfer contract. They require no independent-batch census. Strict suffix splicing is the next geometry arm; cross-disjoint tie batching comes after a real temporal-streak census.

For **T107**, the useful additions are small and specific:

- Record the actual implementation and feature; distinguish default handles from inline-15.
- Measure temporal ties and distinct-loser phases, including reentry seams.
- Count empty-operand cases jointly with direction and destination-word equality.
- Separate short, long and promotion births; record distinct reachable IDs and construction-only short-record reads.
- Count single-use long-plus-short chains and the high-water prefix of births minus node retirements.

For **T108**, separate setup, eliminate, bottom assignment, and dictionary/band extraction inside the induction timer. Preserve worker count and route; measure PRL's own induction total rather than assigning it the T97 stream total. The old 24/75/55 ms split belongs to a different implementation and cannot apportion the current 251.3 ms.

The immediate engineering lead is concrete: the same Rauzy algebra removes intermediate link states from Open's existing loop. That lead survives the representation corrections and leaves the current words, dictionary and writer intact.
