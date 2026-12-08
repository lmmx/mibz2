# Field width changes the comparison between return bands and direct edges

The sparse-interval census found a BWT trigram interval that retains few anchors on Wikidata. On those same anchors, a direct four-byte edge removes the balanced band's fast-forward loop and reduces the held-out footprint from 39.393 to 36.823 MB. The earlier atlas valuation identified two band fields that could fit in 16 bits. Applying that observation to the newer census reverses the aggregate space comparison on both halves of the registered split.

| Interval and split | Blocks | Direct edges (MB) | 16-byte bands (MB) | 12-byte bands (MB) | Blocks smaller than direct, 16 / 12 bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Most frequent bigram, train | 117 | 40.481 | 36.594 | 32.730 | 103 / 111 |
| Most frequent bigram, held out | 116 | 40.782 | 37.150 | 33.308 | 96 / 111 |
| Most frequent trigram, train | 117 | 35.976 | 38.511 | 35.010 | 12 / 97 |
| Most frequent trigram, held out | 116 | 36.823 | 39.393 | 35.919 | 10 / 93 |

For a block with `B` balanced bands and `m` anchors, the 16-byte table beats a direct table when `4B < m`. Packing changes that test to `3B < m`. The source and destination row starts remain 32 bits. The destination-band index and dictionary word ID each use 16 bits, including 256 codes reserved for literals. Across all 233 primary blocks for both gram families, the largest band count is 17,034 and the largest dictionary has 8,565 distinct nonliteral words. This is a representability check for these blocks. An implementation supporting other inputs would need a wider fallback.

Every column charges the same payload and eight bytes per nonliteral dictionary entry. Values use the sparse census's `tot8` convention and decimal MB. Headers and allocator rounding are excluded. On the held-out trigram cells the packed table saves 0.904 MB relative to direct edges, about 2.5%. Picking the smaller table separately for every block would save at most another 0.658 MB before any selector or construction cost. On bigrams that extra saving is 0.088 MB. These bounds help scope the existing prebuilt-consumer comparison. Measure the fixed packed layout alongside direct edges on identical anchors before investing in a per-block selector. The packed and wide tables have the same navigation steps. Direct edges remove fast-forward work. Emission time, constructor time and default decoder impact remain open.

Run `python3 docs/notebook/2026-11-30-synthesis-fifty-fifth-pass/compare.py` from the repository root. It checks both archived TSV digests, verifies all shared fields on the 466 primary control cells, then calculates footprints and representability from the newer census. The controls are the most frequent first-byte bucket and the 12.5% prefix, each at balancing parameter two.

[Balanced-band valuation](../../../frontier/atlas/valuations/2026-11-30-return-band-balancing.md) · [Sparse-interval product and accounting](../../../frontier/atlas/products/2026-11-30-return-band-sparse-limits.md)
