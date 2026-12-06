# Permutation localisation and navigation expense

3 December 2026 — conversation response preserved verbatim in prose, with the chat visualisations represented as Markdown tables and Mermaid, and the interactive cache-capacity control represented by its options and default example. Section numbering is retained as in the response. This is an exploratory journal record, not an atlas submission, standing instruction, registered experiment or production result.

## Preamble: from the invariant subspace problem to navigation expenditure

The conversation began with the owner's question about the relevance to mibz2 of Anthropic's announcement that an internal Claude model had solved the invariant subspace problem for Hilbert spaces. The [paper and Lean formalisation](https://github.com/anthropics/formal-math/tree/main/isp-hilbert-spaces) construct a bounded operator on complex ℓ² without a nontrivial closed invariant subspace. The initial discussion identified possible parallels with the project's [mathematical dictionary for BWT inversion](../site/blog/2026-11-16-mathematical-dictionary.md), labelled permutation operators and nested return induction.

The owner permitted a closer reading of Lemma 3.2, its polynomial localisation machinery and the operator towers, but explicitly withheld permission for atlas submission without further evidence. The subsequent read-only investigation examined [Reach](https://github.com/anthropics/formal-math/blob/main/isp-hilbert-spaces/Minimal/Lemma2Reach.lean), [Split](https://github.com/anthropics/formal-math/blob/main/isp-hilbert-spaces/Minimal/Lemma2Split.lean) and the [tower](https://github.com/anthropics/formal-math/blob/main/isp-hilbert-spaces/Minimal/Tower.lean). It found a direct obstruction to transferring the polynomial localisation mechanism: for a single-cycle permutation operator $P$ and a nonempty proper coordinate subset $A$, the best operator-norm approximation of its coordinate projection $E_A$ by a polynomial in $P$ has error $1/2$. The discussion instead considered rank as a discrete measure of coupling: if $b$ edges leave $A$ for its complement, exchanging the destinations of paired crossing edges gives a partition-preserving permutation $Q$ with $\operatorname{rank}(P-Q)=b$, the minimum possible rank difference for a block-diagonal operator on that partition. This is elementary finite permutation algebra inspired by, not a consequence of, the Hilbert-space breakthrough.

The owner then asked, “can you establish anything about expense nav”. The response below follows that question. It shifts attention from rank-optimal splitting to the expense of consuming a partitioned permutation, drawing on the already archived near-Monge partition census and the selective partial contraction consumer timings. In particular, it distinguishes an ideal excursion-count budget from a measured decoder time. The new finite checks were executed in the conversation; no new decoder benchmark or corpus acquisition took place. Counts reconstructed from decimal locality fractions are approximate, and cycles confined to one region require separate handling (one excursion for a complete marked single cycle with no crossings). No atlas admission is authorised by this journal entry.

---

Yes. I've found a fairly substantial negative result using your **actual corpus evidence**, rather than inventing another hypothetical permutation representation.

The important discovery is that structural locality does not necessarily translate into economical navigation. In fact, I can quantify precisely where this proposed decomposition would struggle against OpenCells.

## 1. Coupling determines the minimum number of local excursions

Suppose we partition a single-cycle permutation into regions $A$ and $B$, with coupling rank $b$ as defined previously.

During one complete traversal:

- The orbit enters $A$ exactly $b$ times.
- The orbit enters $B$ exactly $b$ times.
- There are exactly $2b$ maximal excursions confined to one region.

Even if we could magically replace every excursion with one inexpensive navigation operation, we would still need $2b$ such operations per complete cycle in a representation that stops at every region boundary.

The average excursion length is therefore

$$
\boxed{\bar{\ell}=\frac{n}{2b}}
$$

For an arbitrary partition into multiple regions, this generalises to

$$
\bar{\ell}=\frac{n}{C},
$$

where $C$ is the total number of edges crossing between regions, provided the cycle crosses at least one boundary.

This gives us an exact structural measure of the potential navigation reduction, independent of the details of the constructor.

## 2. I've recalculated this on your held-out Wikidata corpus

Your [near-Monge partition investigation](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md) already contains the necessary observations.

I extracted and aggregated its [per-block locality measurements](https://github.com/lmmx/mibz2/blob/master/research/permutation-product-probes/near-monge-partitions/data/baseline_q3_blocks.tsv) across all 116 held-out Wikidata blocks, comprising 104.4 million BWT rows.

**Navigation visits across the held-out corpus**

*Millions of visits. Hypothetical slab excursions versus existing recorded consumer visit counts.*

| Representation | Visits |
|---|---:|
| Raw FL traversal | 104.40M |
| Ideal slab excursions · n/2 | 81.29M |
| Ideal slab excursions · 3n/4 | 57.06M |
| Ideal slab excursions · 1n | 29.42M |
| Ideal slab excursions · 3n/2 | 26.89M |
| Ideal slab excursions · 2n | 20.87M |
| Existing OpenCells | 13.53M |
| Prebuilt complete top3 | 2.83M |

The `n/2` through `2n` labels are the objective scales used in your existing partition investigation, not fixed region sizes.

**Even the most favourable of these recorded partitions requires 54% more excursions than OpenCells already requires navigation visits.** And that grants our hypothetical constructor free internal contraction, free word construction and no extra navigation within a region.

| Partition scale | Cross-region transitions | Mean excursion length |
|---|---:|---:|
| n/2 | 77.87% | 1.28 rows |
| 3n/4 | 54.65% | 1.83 rows |
| 1n | 28.18% | 3.55 rows |
| 3n/2 | 25.75% | 3.88 rows |
| 2n | 19.99% | 5.00 rows |
| OpenCells (comparison) | 12.96% visits per row | 7.72 rows per visit |

OpenCells' comparison figures come from your [selective partial contraction receipt](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-selective-partial-contraction.md), using the same held-out block set.

This does not prove that every spatial partition is uneconomic, nor that cheaper local operations cannot compensate for additional visits. But it establishes a strong obstruction to the straightforward architecture on these particular partitions.

## 3. The economic constraint is quite severe

Using the existing OpenCells warm consumer measurement of 211.32 ms, we can calculate the maximum affordable cost per excursion, even assuming zero construction cost.

| Representation | Available time per visit |
|---|---:|
| Existing OpenCells | 15.62 ns |
| Ideal slab contraction, scale 1n | 7.18 ns |
| Ideal slab contraction, scale 2n | 10.13 ns |

These are aggregate time budgets, not measured operation latencies. Construction, discovery and additional output handling would consume part of that budget.

So even the ideal slab contraction must make its individual navigation operations substantially cheaper than OpenCells' existing operations.

There is also a storage problem. If each excursion's emitted word is materialised separately, the total expanded word payload is still 104.4 MB. The splitting operation itself provides no mechanism for discovering reusable words.

## 4. I have established a cheap rejection test for future decompositions

This is potentially more valuable than the splitting construction itself.

Suppose the maximum permitted region width is $w$ rows, and the permutation is represented by translation bands of widths $\lambda_i$ and displacements $\delta_i$.

Every edge whose displacement is at least $w$ must cross a region boundary, regardless of how cleverly we choose the contiguous regions.

Therefore:

$$
\boxed{C\geq \sum_{i:\,|\delta_i|\geq w}\lambda_i}
$$

This is a universal lower bound on boundary visits for **every contiguous partition respecting that width limit**.

It can be computed in $O(r)$ time over $r$ bands, without constructing a partition, traversing an orbit or materialising shortcuts.

**Cache-constrained rejection test**

*For a dense local navigation representation*

Available cache capacity: 32 KiB / 256 KiB / 1 MiB / 2 MiB

Navigation record size: 2 bytes / 4 bytes / 8 bytes

Maximum theoretical region width:

| Available cache capacity | 2 bytes | 4 bytes | 8 bytes |
|---|---:|---:|---:|
| 32 KiB | 16,384 | 8,192 | 4,096 |
| 256 KiB | 131,072 | 65,536 | 32,768 |
| 1 MiB | 524,288 | 262,144 | 131,072 |
| 2 MiB | 1,048,576 | 524,288 | 262,144 |

**65,536 rows** (default: 256 KiB, 4 bytes)

Every transition displaced by at least 65,536 rows necessarily crosses a region boundary.

*Optimistic capacity calculation before dictionaries, scratch space and other cache occupants.*

I've checked this bound, the exact excursion identity and the band-based crossing formula exhaustively in this session.

| | Count |
|---|---:|
| Finite permutations | 5,913 |
| Contiguous partitions | 347,741 |
| Crossing-cycle checks | 489,286 |
| Failures | 0 |

## 5. Where I would now look

I would stop investigating decomposition of raw LF and instead investigate decomposition of the **residual permutation after Open contraction**.

~~~mermaid
flowchart TD
    P["Raw permutation<br/>104.4M visits"]
    R["Raw localisation<br/>20.87M+ visits"]
    O["Open contraction<br/>13.53M visits"]
    S["Residual localisation<br/>Unmeasured"]
    P --> R
    P --> O
    O -.-> S
~~~

The question is whether Open's elimination of thick strips reveals a new geometry in which previously expensive navigation regions become cheaply separable.

We can use the displacement rejection test before spending anything on finding optimal cuts. If it passes, we can calculate the exact boundary visit budget using your existing band-overlap machinery.

Crucially, an excursion contraction is itself a first-return map onto the region-entry rows. So we would be discovering a potentially valuable **anchor selection criterion for your existing mathematics**, not introducing an entirely new product.

## Verdict

The evidence against raw localisation is stronger than I expected. Even allowing an oracle to select the most favourable of the six recorded partition scales independently for each Wikidata block does not improve the aggregate boundary-visit budget. There were 24 blocks with no boundary crossings at scale `2n`; accounting for their single local excursions does not materially change the result.

The residual Open geometry remains untested. I haven't run a new decoder benchmark or accessed the original corpus blocks themselves; the empirical conclusions here come from reprocessing your archived measurements.

**I still wouldn't submit this to the atlas.** But we now have an exact, inexpensive mathematical test for rejecting uneconomic navigation decompositions before constructing them, and a much more specific idea of where to look for a positive result.
