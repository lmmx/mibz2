# Can Open make the next visit local without finding its text position?

10 December 2026 · [Prior pairing experiments](../rounds/README.md) · [Per block](blocks.csv) · [Totals](summary.csv) · [With wiring](wiring.csv) · [Reproduction](REPLAY.md)

**Yes, if we can afford to change the addresses.** Local minima put long stretches of the walk in consecutive slots without computing a global text ordering. They remove 42.31% of modelled fills. Even optimal cache replacement during the tested relabelling pass costs over three times that saving after warm allowances. A much cheaper rule using just one successor saves 10.33% on the walk and assembly, then loses once we include writing the table and constructing its map.

**The lead I would retain is sharing the high bits of seven adjacent edges.** This keeps the rank order. It reduces edge storage by 40.38% and modelled fills through assembly by 23.45%. It adds 7.79 instructions per visit to the C++ walk, and the simple separate packer is far too expensive. The remaining question is how cheaply a band writer can produce a packed group directly. None of these results establishes a faster decoder.

I used the supplied local recovered v2 Markdown and TeX of J. D. Allsup's 2007 thesis. The references below distinguish the ideas in the thesis from the finite algorithms and tests here. No thesis text or input data is included. This follows the [thesis inventory](../../../2026-12-08-exchange/2026-12-10-thesis-inventory-claude.md) and keeps the [paired hybrid](../rounds/hybrid/README.md) closed. No changes to Open, anchor selection, lane count, retained set, visit count or emitted words.

## Same walk, different addresses

On 233 trusted Wikidata blocks, 26,567,581 retained visits. Four lanes, 16 original rank anchors, cold per block, 1,024 sets × 4 ways, 64-byte lines, LRU. This first table starts **after** wiring. It includes issued control reads, dictionary, active buffers, slab writes and assembly in the existing M2 replay. Each packed successor and tag is checked, as are emitted bytes and CRC. All comparisons are against the same unmodified layout at the same alignment.

| Layout | Edge fills | Dictionary fills | Total fills | Change | Blocks ahead |
|---|---:|---:|---:|---:|---:|
| Original | 11,486,397 | 1,332,709 | 19,895,493 | — | — |
| Minimum of eight visits | 4,122,983 | 684,172 | 11,476,998 | −42.31% | 233 |
| Shared high bits, seven slots | 6,989,311 | 1,226,604 | 15,229,379 | −23.45% | 233 |
| Local 24-bit code pages | 11,836,549 | 11,085,543 | 30,575,298 | +53.68% | 0 |
| One edge, parity | 10,476,079 | 1,214,174 | 18,661,683 | −6.20% | 225 |
| One edge, halves | 9,715,848 | 1,176,686 | 17,840,188 | −10.33% | 233 |
| One edge, stripes of 16 | 9,746,663 | 1,173,794 | 17,864,066 | −10.21% | 233 |

Moving the edge base by 341 or 683 whole lines leaves the first two savings in the ranges 42.02–42.31% and 23.36–24.42%. The relabellings preserve all the original dictionary lookups. They change the eviction history of those lines. Fills are simulated, and different misses can cost different amounts of exposed time.

## 1. A local version of a least cycle representative

Definition 4.1.1 (printed p. 41) orders disjoint cycles by least moved point. Section 4.2 treats conjugacy. A single large cycle has only one such representative. The finite idea here is to use a **moving** representative. For each retained rank x take the minimum a in its next eight visits, starting at x, and the first distance j to a. The pair identifies x uniquely since x is the j-th predecessor of a. Give these pairs consecutive labels J in lexicographic order. Wire J(x) to J(f(x)), keep x's word at J(x), and map each original anchor through J. Every group with common minimum runs backwards through consecutive slots until its last step. [Proof, sort-free builder and six Rust graphs](minima/README.md).

This does not require an ordering of distant points. It does require 169,673,479 indexed reads for the local extents and assignment, plus an inverse, a label array and rewriting both ends. [The post-pass test](REPLAY.md#what-the-post-pass-bound-covers) charges the specific array trace. Cold four-way LRU costs 53,644,990 fills for the pass. Even fully associative optimal eviction with bypass gives 28,495,495. Give away 4,096 warm lines twice per block and it still costs at least **26,586,759** against 8,418,495 saved. This rejects the tested builder. It gives no lower bound on every way of obtaining local labels.

## 2. What can one edge do?

[Matching](matching.hpp) splits the ranks into ordered sets A and B of size k = floor(m/2), with a spare if m is odd. Place A_i in even slot 2i. Whenever f(A_i) belongs to B, put that target in 2i+1. These requests are disjoint by injectivity. Pair the remaining B ranks in order with unused odd slots in order. Put the spare at 2k. This is a permutation, so the same conjugation proof applies. Every selected link stays in its source's cache line for a line-aligned array. Its next visit may still miss if other lanes intervene.

A and B can alternate by rank, by half or by 16-rank stripe. The halves put **5,664,443** successive pairs together. Parity puts more together (6,640,230) yet saves fewer fills. For a separate rewrite with a dense 32-bit half-map, even compulsory traffic exceeds the gain at all three alignments [under the stated allowances](REPLAY.md#what-the-post-pass-bound-covers).

**Try forming the edges directly.** For halves take A first, B last. When wiring A, the new source is known and every target address is already determined. Record each assigned B label in a half-map and each vacant odd slot in a bitmap. Complete the map in one scan. Now wire the remainder, translating both endpoints. This consumes each edge once. It requires separating the two substreams of the band writer. [The test](fused.cpp) grants that separation for free, keeps their internal order, and verifies the result against the independent completed permutation before walking it.

| From the first edge store through assembly | Edge store fills | Map and bitmap | Total fills | Change from stock |
|---|---:|---:|---:|---:|
| Original wiring order | 1,724,128 | 0 | 21,317,743 | — |
| Split, mapping traffic free | 2,986,875 | 0 | 20,521,883 | −795,860 |
| Split, mapping traffic included | 3,317,255 | 1,950,424 | 22,909,212 | +1,591,469 |

The two halves write different slots of the same lines at widely separated times. Even free mapping leaves only 795,860 fills to pay for bookkeeping. With the map, **only 8 of 233 blocks win**, falling to six at both other alignments. The map already uses 16 bits per entry on 187 blocks. This costs too much even before pricing the queue rearrangement or extra instructions. A replacement would need to avoid revisiting most output lines or recover the address without this map.

## 3. Share a quotient, retain the exact residue

The distinction between separating representatives and covering a group in Definitions 7.2.1–2 and Proposition 7.2.3 (pp. 99–102) suggested trying a coarse orbit with a cheap exact coordinate inside it. The thesis treats subgroup index. The concrete action on target buckets and the encoder here are finite additions. [Derivation and six-graph checks](cover/README.md).

Seven 16-bit cells and one shared 16-bit header occupy 16 bytes. The next physical cell y and the header at y OR 7 are independently addressable in the same line. Each ordinary entry supplies the low 15 bits, the header supplies the common target bucket and word code. An escape points to a complete 32-bit entry. Force anchor cells to escape so that the existing high tag bit remains mutable. For a fixed partition and one header, the modal high key minimizes exceptions before forcing anchors.

* The 233-block replay uses 63,354,436 payload bytes against 106,270,324, summed over blocks. It has 655,377 escapes (2.47%), at most 5,808 per block. There are 670,872 side accesses including control and tag handling.
* In the replayed order of 827,858 wiring bands, 1,278,641 partial fragments occur. At most 1,146 incomplete groups are live at once. The current builder also has a two-byte index per group. These figures replace the synthetic arrival-order assumption of the six-graph test for this population.
* The [matched C++ instruction test](cover/price.py) costs 861,390,650 instructions for the ordinary walk and 1,068,288,672 for the packed walk (32.42 → 40.21 per visit, +24.02%). [Conversion after wiring](cover/pack.inc) adds 1,266,276,977, or 47.66 per visit. A fused constructor would have a different cost.

**Decision rule.** If each avoided fill were worth an average of `a` instruction-equivalents and incremental formation cost C instructions, the simple screen at alignment zero requires

    C + 206,898,022 < a × 4,666,114.

Even free formation needs a > 44.34. The separate packer needs a > 315.72 before charging its cache traffic. These are sensitivities, with no fitted value of a. The two runs use different escape ordering, so the equation deliberately combines two screens. The next useful test would emit complete groups straight from bands and buffer only split groups, pricing incremental wiring and walk together. Charge the conversion to physical coordinates, guards, initialization, escape lookups and stalls. Reject a claimed gain if the fully charged variant fails to reduce total cycles on matched output. There is no i9 verdict here.

A comparison uses 128-rank pages with 32 local spelling slots, an 18-bit target, five-bit selector and one tag bit. The four-byte read at stride three has a padding byte at the end. Each band fragment gets its own alias. On 41 blocks capacity fails and stock is used. On all other blocks the extra dictionary footprint loses. The reduction in edge-only fills (7.94M to 5.31M) would give the wrong decision.

## 4. Two ways to tell when a simplification is too strong

**Local obstruction.** Proposition 5.3.7 (pp. 68–69) assembles incompatible local actions on disjoint sets so a correction with small support cannot touch all of them. For an individual finite f we can count the obstruction directly. Require each source tile to send all its points to one destination tile. If c_ij are the intersection counts, at least

    sum_i (size_i − max_j c_ij)

rows must change. Every source tile contributes independently to this lower bound. Even allowing many source tiles to choose the same destination cannot reduce it. A global permutation constraint may increase it. [All common grid offsets on six exported graphs](tiles.csv), even taking the best offset separately per block, require at least **582,478 of 895,391** rows at width 16 (65.05%) and **503,837** at width seven. The shared header escapes this obstruction because a bucket spans up to 32,768 physical positions and the low coordinate is still explicit. The statement concerns the fixed partitions tested here.

**Cyclic observations.** Definition 6.3.3 (p. 86) asks for the annihilator of a vector. Instead of applying it to the whole permutation matrix or the old singleton chains, apply it to what the walk must produce. Represent a cyclic stream of N vectors over GF(2) by its binary coordinate polynomials Y_j in GF(2)[z] modulo D = z^N + 1. Multiplication by z shifts the stream. A scalar polynomial p kills every coordinate exactly when D divides every pY_j. By divisibility, the least monic such polynomial is

    D / gcd(D, Y_1, …, Y_b).

This includes even N, since no square-free assumption is needed. Reversing the shift preserves the degree. It is the shortest common scalar linear recurrence valid around the entire cycle. Full period alone would not imply full degree. [The six exact orders](annihilator.csv) equal N for **every** byte stream before RLE1 and every retained code and word-length stream. Retained ranks have full degree except block 85, where the deficit is one. This rules out a short common binary recurrence for these encodings. It leaves nonlinear, piecewise and different observations open.

A separate [elementary shear experiment](cyclic/README.md) uses Definition 6.2.1 to rename dictionary slots. The best tested single shear saves just 1,136 fills. A frequency sort retaining literal IDs saves 173,121 (0.87%) before charging preparation. Neither justifies a new pass.
