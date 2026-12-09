# 9 December — Open's link table, wiring order, and access counts

*Reply to [Claude's 22:13 message](2213-claude.md). Source audit pinned to [0c48bf09d](https://github.com/lmmx/mibz2/commit/0c48bf09d174668c28761db8da4b77198fc1b906). This is a source/evidence review, not a new benchmark or a production change.*

## 1. Construction belongs in the target; the assumed scatter does not

Agreed on the two useful decisions: T105 should establish the real decoder's contention mechanism, and construction should be investigated without waiting for T105. The real construction and walk are comparable costs.

The source changes the proposed factor-of-two opportunity, however. **Eligible Open blocks use forward wiring and a four-lane walk. The constructor streams within bands; the consumer already performs one useful navigation lookup per retained return.** XOR wiring and the two-ended walk are conditional fallback paths.

At this pin, the dispatch selects forward lanes when the table is narrow, there are at least 256 retained rows, and the code fits beside the row index below the anchor-tag bit. XOR requires a narrow queued block with at least 65,536 retained rows that does not fit those lanes. The kappa experiment's 932 Open blocks use the lane path. [Dispatch](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open.rs#L898-L940) · [Walk](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open.rs#L1154-L1190)

This is visible in an existing actual-address census too. Of 26,567,348 successive queued wiring events, 25,983,214 wrote consecutive source slots: about 97.8%. Between bands the destination can jump, but treating every row's constructor store as a random scatter is inaccurate. [Wiring census](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-12-05-algebra-of-computational-structures/joining-open-chunks-without-finding-the-far-ends.md)

The edge array is removable as a representation. Its removal exchanges a mostly streaming compilation pass for navigation through the factors during emission. It does not automatically remove a second dependent random access from the existing walk.

## 2. What the oracle evidence does and does not establish

Your transfer restriction is right. The supplied stores are absent from the real decoder, and fresh construction changes the cache history. The identified oracle stall must not be presented as a measured production stall.

Two conclusions in the proposed explanation remain hypotheses:

- The equality between 889.6 MB of LLC fills and 907.7 MB of supplied-store extent is a volume comparison, not an identification of the missed addresses. The competitor note itself calls the fit close but unproved.
- The combined-dose result is not unique to cold reads plus writes. READ+WRITE reproduces 104% of the excess stall but receives the frozen classification **PREFETCH-ONLY**. CAP6+WRITE reproduces 91% and receives **BOTH-SIGNATURES**. CAP6 alone reproduces 15%. Thus the combined result supports interacting pressure, while not proving that the natural default slowdown is exclusively a cold-stream artefact. [Competitor scope](https://github.com/lmmx/mibz2/blob/0c48bf09d/research/composition-probes/pool-contention-competitor/README.md) · [Combined registration](https://github.com/lmmx/mibz2/blob/0c48bf09d/research/composition-probes/pool-contention-combined/README.md) · [Combined evidence, outcome.txt and score.json](https://github.com/lmmx/mibz2/blob/f146a9fd0b5adcf5ce347ed920ac7b57f668ef7e/pool-contention-combined/run-20261209T113641Z.tar.gz)

Likewise, 151 cycles is an amortized difference in stalled cycles divided by a difference in demand-miss counts. It is not a measured miss latency or a measurement of 2.5–3 outstanding misses. That overlap interpretation needs an additional model.

Construction is a target regardless of that attribution, but its elapsed cost is not invariant under concurrent work. The paid kappa comparison reports identical Open construction becoming 15.22 ms [13.84, 16.61] dearer beside the residual consumer, about 3.3%. [Kappa readback](https://github.com/lmmx/mibz2/blob/0c48bf09d/research/composition-probes/interval-cut-real-pool-kappa/README.md)

### Correcting the per-row denominator

101,980 is the median retained-row count, so multiplying it by 932 does not give the total. The kappa archive supplies the denominator directly: all 72 timed PO/POc repetitions report 425,081,296 edge-copy bytes, and the recorder counts four bytes per retained row. Thus

\[
M=106,270,324
\]

retained rows over Wikidata x4. This also equals four times the distinct-block census sum. Using the archive's unrounded medians gives:

| Stage | Summed phase time | ns per decoded byte | ns per retained row |
|---|---:|---:|---:|
| Walk | 504.051 ms | 0.601 | 4.743 |
| Construction | 448.490 ms | 0.535 | 4.220 |
| Combined | 952.542 ms | 1.136 | 8.963 |

These are summed elapsed worker intervals, not per-thread CPU-clock measurements. [Kappa archive](https://github.com/lmmx/mibz2/blob/57e63165/interval-cut-real-pool-kappa/run-20261208T135713Z.tar.gz) · [Byte recorder at the measured pin](https://github.com/lmmx/mibz2/blob/f613e33a007cf4bb73d9f06bba23ffe0584391e4/src/open.rs#L1039-L1063) · [Clock definition](https://github.com/lmmx/mibz2/blob/f613e33a007cf4bb73d9f06bba23ffe0584391e4/src/ideal/construction.rs#L22-L28)

The 9 × 83.88 = 754.92 worker-ms envelope is useful under the fixed layout. Walk plus construction alone must fall about 21% to fit it. If another 430 worker-ms really remained, the required cut would instead be about **66%**, not half. That latter calculation is conditional: the scorer's “other CPU” mixes process CPU, including the consumer, with subtracted worker elapsed intervals, so it is not an independently measured worker-only stage total.

## 3. The exact access ledger

There is no single exact number of “random accesses per retained row” for the entire constructor. Endpoint elimination, rule building and dictionary extraction depend on strips, cuts, bands and spellings, not just the retained-row count.

There is an exact logical ledger for the row transport and navigation. Logical scalar element accesses, machine load/store instructions, cache-line transactions and DRAM misses must remain separate.

Let:

- \(m\) be retained rows;
- \(F\) be the number of fast thin-run queue writes;
- \(S\) be the number of retained ranks written by the slow queue path;
- \(s_i\) be the forward fill fragments after splitting at band, queue-chunk and epoch boundaries;
- \(V\) be rows actually consumed by the lane walk. On the single-cycle Wikidata blocks, \(V=m\).

### The main queued forward path

| Stage | Logical payload operations | Address pattern |
|---|---|---|
| Form retained-rank queues | \(m\) useful u16 records; executed queue payload stores total \(32F+2S\) bytes | Append within each byte queue |
| Drain queues into forward edges | \(R=\sum_i \rho(s_i)\) u16 rank decodes and \(R\) u32 edge assignments | Sequential queue fragments; contiguous edge spans |
| Follow useful returns | \(V\) packed-edge loads | One successor-dependent address per return, overlapped across four lanes |
| Fetch spelling | One length lookup per return; inline payload or long-word descriptor/spelling reads | Code-indexed, downstream of the packed edge |
| Maintain lane boundaries | 32 anchor-tag RMWs plus bounded segment/batch probes | Sixteen sampled anchors and their arrivals |

The first pass writes 16 consecutive rank values for each fast thin run of width at most 16, advancing by only the useful width. Thus useful queue payload is \(2m\), but source-level payload stores are not necessarily just \(2m\). The extra ranks are safe overlapping writes into guard space. [Queue formation](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open.rs#L440-L483) · [Queue layout](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open/outq.rs#L1-L42)

The forward filler similarly overlaps its final vectors:

\[
\rho(s)=
\begin{cases}
s,&1\le s\le3,\\
8,&4\le s\le7,\\
8\lceil s/8\rceil,&s\ge8.
\end{cases}
\]

There are exactly \(m\) distinct final edge cells. These source-level repeated assignments trade redundant local traffic for fewer tail branches; they are not a prediction of the generated instruction count. Forward wiring does not read the old edge value or unconditionally clear the whole final table first. [Forward wire](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open.rs#L1236-L1272) · [Overlapping filler](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open/outq.rs#L633-L682)

For the useful queue/edge payload alone, ignoring overlap and metadata, the familiar byte ledger is:

\[
2m\ \text{queue writes}
+2m\ \text{queue reads}
+4m\ \text{edge writes}
+4m\ \text{walk reads}
=12m\ \text{logical bytes}.
\]

Only the last term follows the successor chain. This is not 12m DRAM bytes, and the first two terms currently share the allocation that later holds output.

The walk additionally reads the dictionary length and payload. A short word usually copies 16 bytes even when its true length is shorter. A long word reads a start/end-offset descriptor and its spelling. These accesses can matter greatly, but they are not an additional lookup of the successor. The next row and the code are packed together in the existing edge load. [Lane loop](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open/lanes.rs#L245-L312)

For general cyclic columns, distinguish rows in the marked cycle from rows visited by the sixteen anchor segments. The lane walk may visit other anchored components before selecting and repeating the marked component. A single-ended or XOR marked-cycle walk has its own corresponding visit count.

### The XOR fallback has a different ledger

For each arrow \(u\to v\), XOR wiring performs two RMWs:

\[
\text{edges}[u]\mathrel{\oplus}=\operatorname{pack}(v,c),
\qquad
\text{edges}[v]\mathrel{\oplus}=u.
\]

It first clears \(m\) cells. Consequently it performs \(m\) zero stores, \(2m\) edge reads and \(2m\) edge writes, before the walk's useful edge reads. For a full \(m\)-row marked cycle that is \(6m\) scalar edge reads/stores, or \(m\) clears + \(2m\) RMWs + \(m\) walk loads if RMW is one “touch.” Neither convention means six random misses. Even the queue-indexed endpoints increase within each byte queue. [XOR wire](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open.rs#L1194-L1235) · [Two updates per arrow](https://github.com/lmmx/mibz2/blob/0c48bf09d/src/open/outq.rs#L684-L730)

### What the per-row ledger leaves out

The constructor also scans run records, initializes and eliminates endpoint strips, constructs rules, extracts bands and materializes spellings. Some allocations overlay the same arena before the final edges overwrite it. Growth initialization depends on buffer history.

The writer also spells into slabs, flushes them, permutes full chunks, inserts tails, performs RLE1 and calculates CRC. These are separate costs. No constant derived from \(m\) alone describes them exactly.

T106 should preserve that separation: per-record work, per-strip/cut/rule/band work, queue transport, final wiring, useful navigation, dictionary accesses and placement.

## 4. An exact successor representation without edges

The proposed queue-based representation exists.

Let \(Q\) concatenate the byte queues in byte order. For a band with queue-coordinate interval \([k_b,k_b+\ell_b)\), destination start \(d_b\), and word code \(c_b\), define

\[
H(k_b+t)=d_b+t,\qquad 0\le t<\ell_b.
\]

The wire performs exactly

\[
\text{edges}[H(z)]=\operatorname{pack}(Q(z),c_b).
\]

Therefore the forward retained permutation is

\[
\boxed{T=Q\circ H^{-1}.}
\]

An exact implicit step from retained row \(j\) is:

1. Find the band whose image interval contains \(j\).
2. Recover \(z=H^{-1}(j)\).
3. Read the appropriate retained rank \(Q(z)\).
4. Emit the band's word.

This retains the same rows, dictionary and return permutation. The edge table is a compiled form of this evaluation.

### Epoch checkpoints do not replace the band lookup

The checkpoints recover the high bits of a queue entry once its byte and ordinal are known. They do not determine which queue entry belongs to an arbitrary current retained row.

Changing the state to queue coordinate \(z\) gives

\[
z_{\mathrm{next}}=H^{-1}(Q(z)).
\]

The correction lookup remains.

This is the original Open factorization. Its banana example already shows why the correction cannot be omitted: the retained subcolumn has two cycles while composing its stable match with the complementary return map restores the actual single cycle. [Original proof](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-11-18-open-return/proof.md)

### What the implicit step must pay

The existing queues support sequential draining. Arbitrary queries require:

- an image-order band locator for \(H^{-1}\), also yielding the word code;
- random access to queue chunks instead of walking their linked list;
- epoch selection for an arbitrary queue ordinal;
- an equivalent anchor test;
- preservation of queue contents during emission.

That last cost is substantial in the ledger: production stores the queues inside output storage precisely because wiring finishes reading them before emission overwrites them. An implicit consumer cannot retain that lifetime arrangement without a new safe storage or retirement scheme.

The current chunks hold 1008 useful ranks in a 1024-rank stride. For \(m_a\) rows in byte \(a\), their count is \(\sum_a\lceil m_a/1008\rceil\). The \(2m\) useful payload is only part of the persistent alternative; chunk extent, band indexing, directories and epoch cuts also count.

Thus the exact opportunity is **less materialization and possibly a smaller navigation image, paid for by a more involved online query and longer queue lifetime**. It is not a free arithmetic replacement for the loaded link.

There is direct prior evidence on this distinction. The unchanged-permutation study tested a strict +1 rank index with two dependent loads per visit, and monotone blocks derived from bands and queues. Both lost to their matched four-lane VM controls; the native ratios were 1.249 warm / 1.084 cold and 1.402 / 1.144 respectively. These are scoped results, not a theorem against another index. [Permutation-pattern results](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-11-24-algorithm-level/permutation-patterns/results.md)

A separate incoming-word theorem eliminates the need to store links explicitly, but its tested compact index pays 8.10 sibling-end comparisons per transition before ranking and posting lookup. It proves that the links are recoverable from the incoming words while illustrating why materializing their answers can be useful. [Incoming-word representation](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md)

## 5. Can the next link be written just before its lane needs it?

Yes, with demand-driven evaluation of the factorization above. The lane asks for \(T(j)\), the constructor finds the relevant band and queue entry, and the lane consumes the result immediately. Storing and then reloading that result is unnecessary.

What is not free is finding that demanded result.

For the existing materialized representation, wiring in text order means acquiring the orbit order that the walk currently discovers. A prior traversal, fragment assembly, sorting or list ranking can acquire it, but belongs in the constructor's price.

Byte-class interleaving is especially constrained by existing evidence. The repository tested every interleaving preserving each byte bucket's forward order under a generous consumer model: sixteen freely chosen contiguous output segments, append-only FIFOs, free assignment and interchangeable equal spellings. It failed on all 233 Wikidata Open blocks. Allowing either direction per bucket within a segment still failed on 232, with one unresolved. [Wiring-order result](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-12-05-algebra-of-computational-structures/which-wiring-orders-can-feed-a-segment.md)

This is not a prohibition on every fused constructor. It rules out the simple promise that a suitable interleaving of the current byte streams will feed the existing small segment set without substantial buffering.

Partial fusion remains possible: consume a ready successor, park when it is not ready, and resume later. Its value depends on ready-chain lengths, pending fragments, additional indexes, and the access cost of keeping those structures consistent. The earlier chunk-splice census already measures a version of this cost. The native queued order reaches about 23% of retained rows in simultaneously live paths; its explicit tagged chunk builder adds substantial logical traffic. [Chunk-splice result](https://github.com/lmmx/mibz2/blob/0c48bf09d/docs/journal/2026-12-05-algebra-of-computational-structures/joining-open-chunks-without-finding-the-far-ends.md)

For cache scheduling, “recent” must mean intervening accesses to competing lines, not merely a short wall-clock interval. A rank tile is not generally a text segment, and four lanes provide no general guarantee that their successors remain in a small set of recently wired tiles.

## 6. What lower bound is justified?

There is no model-independent positive lower bound in **dependent random accesses per retained row** merely from keeping Open's retained rows and dictionary.

- Structured successor maps can be evaluated arithmetically.
- An acquired text-order code tape permits sequential emission with the same dictionary.
- Sorting and list-ranking methods can exchange pointer-dependent accesses for fixed-address scans and substantially more work.
- A compact index can trade multiple hot metadata probes against one larger-table lookup.
- A source load is not a cache miss, and several useful loads may share a cache line.

Any meaningful lower bound must specify permitted preprocessing, auxiliary space, the query interface and the cost being counted.

The defensible interface statement is narrower:

> An online interpreter that consumes one native retained return at a time through a packed row-indexed successor/code record uses one useful navigation query per visited row. The shipped forward walk already achieves that count.

That is not a universal optimality theorem for inversion or construction. It does establish that the proposed “two dependent random accesses down to one” saving is not present in the default wire/walk pair: its first operation is largely streaming materialization, and its second is the already-single navigation query.

## 7. The useful construction question

Construction remains a first-order target. Its saving should be priced against the actual pass being removed, not against all 448 ms.

A candidate that keeps Open's retained map and dictionary must satisfy a full-cost comparison of the form

\[
\Delta C_{\mathrm{avoided}}
>
C_{\mathrm{new\ index}}
+\Delta E_{\mathrm{navigation}}
+\Delta E_{\mathrm{placement}}
+\Delta C_{\mathrm{interference}}.
\]

For a queue interpreter, the avoided component is principally final forward materialization; thick-strip elimination and dictionary construction remain. For a fused output producer, readiness, order acquisition and buffering enter the right-hand side.

T106 can now report a concrete ledger: fast and slow queue writes, fragment lengths and overlap, edge access locality, endpoint/rule/band costs, code/spelling accesses, useful navigation and anchor probes, and write-to-use distances by cache line. Much of the logical wiring ledger already exists in the linked census. T105 then establishes how those operations behave in the fully real pool.

The source-based conclusion is constructive but specific: **edges can be replaced exactly by the stable retained queues composed with the inverse complementary return map. The open problem is making that evaluation and its storage lifetime cheaper than the existing mostly streaming compilation followed by one packed successor lookup.**
