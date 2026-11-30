# Registration: a census of labelled first-return bands on real blocks

Frozen on 30 November 2026, before any block was read. Claim `permutation-product-discovery`. It follows the [band bound receipt](../../../frontier/atlas/products/2026-11-30-labelled-return-bands.md), whose stated next question this answers:

> On a fixed retained set, count reusable width-two-or-wider bands and charge all singleton words and lookup bytes before considering a consumer benchmark.

## Question

On real bzip2 blocks, with the anchors the historical F1a/F1b witnesses start from, do bands make a smaller successor table than one edge per anchor once every band is fully charged?

## Contract (the same as the bound's)

- **Rows:** the n rows of one block's BWT matrix. **Map:** `p = FL`, the forward step (row of F to the row of L holding the same character occurrence), as in `compute_fl` of `examples/ideal_permutation_structures.rs`. **Label of row x:** the byte emitted on leaving x, `L[FL[x]] = F[x]`.
- **Anchors (primary, decision-bearing):** `A16` = every row in a maximal run of L of width at most 16, plus `orig_ptr`. That is `width_limit_mask` at `PROD_LIMIT = 16`, the anchor set the F1a/F1b witnesses were built on (`DictReturnMap.m` rows before RePair).
- **Anchors (secondary, reported only):** the same rule at widths 2, 4, 8, 32 and 64. They carry no verdict.
- **Word, destination, band:** as in `research/permutation-product-probes/return-bands/check.py`. W(x) is emitted from x up to and including the label of the step that reaches the next anchor R(x). A band is a maximal run of contiguous anchor rows with equal `R(x) − x` and equal W(x).

## Population

`corpora/wikidata.bz2`, built by `bench/wikidata.py build` from the `bench-data` windows, SHA-256 `82f65ace…c29915` (`bench/wikidata.json`), all 431 blocks. The **primary population** is the blocks whose L has `1/64 ≤ r/n < 0.21`, where r counts maximal runs of L. That band is `OpenCellsOf::cap`'s admission band (#1222). It is a proxy, not the production admission decision, and it is labelled as one. No parameter is chosen from the data, so there is no train/held-out split.

## Charges

- **Per-anchor edge table (control):** 4 B per anchor, `4m`. That is the witness's `edges` charge without the 48 B lane header.
- **Band table:** 12 B per band (start row, displacement and word code, 4 B each). With a 4 B destination-band index for move-structure navigation, it is 16 B. Both are reported. The decision uses 16 B.
- **Words:** the distinct words of length at least 2, charged at full length. They are reported for both tables. Every anchor's word is some band's word, so the dictionary is the same set either way and cancels from the comparison. Singleton bands are charged in full at 16 B each. Nothing is free.
- **Lookup work (diagnostic, not a time):** the walk from `orig_ptr` goes band to band. At each visit it starts from the stored destination band of the current band and steps forward until the band contains the destination row. The census reports total and maximum forward steps per visit.

## Exactness (VOID if any fails)

On every block:

- the band walk from `orig_ptr` reproduces `mibz2::bwt::walk`'s output byte for byte;
- every anchor is covered by exactly one band;
- `B ≤ min(m, a+d+e)` holds, which is the proved bound on real data. A violation is a probe bug or a disproof, and it stops the census.

## Decision rule (primary population, `A16`, summed over blocks)

- **PASS (structural witness):** `16·B ≤ 4·m`, that is `B ≤ m/4`. A band table with navigation is then no larger than the edge table. That justifies a follow-on prebuilt consumer comparison with the fast-forward steps charged. It is still not a decoder price.
- **OBSTRUCTION:** `12·B > 4·m`, that is `B > m/3`. Even without navigation, bands lose to edges on these anchors. Record it as a scoped negative for `A16` bands on Wikidata.
- **Between the two:** report it as inconclusive for the edge table. Name the navigation charge as the deciding cost.

Also reported: d against r−1 (the expected identity on a BWT: FL translates exactly inside one run of L), width histograms, the share of anchors in bands of width at least 2, and dictionary bytes.

## Out of scope

No timings, no constructor cost, no consumer benchmark, no workstation run, no changes to `src/`, and no catalogue import (`permutation-atlas-valuation` owns that).
